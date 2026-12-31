use crate::{Api, Input, Shared, error, internal, profile};
use axum::{
    Json,
    extract::{Path, State},
    http::{StatusCode, header},
    response::{IntoResponse, Response},
};
use futures_util::{StreamExt, stream};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use yoink_core::DownloadRequest;
use yoink_engine::{
    accounts::{
        BindAccountInput, StoredAuth, detect_image_format, platform_for_url, platform_spec,
    },
    process,
    queue::Queue,
};
use yoink_plugin::{
    collection::{CollectionItem, CollectionListing, fetch},
    tools,
};

#[derive(Debug, Clone, Serialize)]
pub(crate) struct RemoteFolder {
    pub id: String,
    pub title: String,
    pub count: u64,
    pub url: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct FetchCollectionInput {
    url: String,
    #[serde(default)]
    platform: Option<String>,
    #[serde(default)]
    limit: Option<usize>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct BatchInspectItem {
    url: String,
    #[serde(default)]
    plugin: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct BatchInspectInput {
    items: Vec<BatchInspectItem>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct BatchTasksInput {
    items: Vec<Input>,
}

pub(crate) async fn list_accounts(State(app): State<Shared>) -> Api {
    let store = app.accounts_snapshot();
    let reg = app.registry_snapshot();
    let external = reg.external_account_plugins();
    Ok(Json(json!(store.summaries_with_plugins(&external))))
}

pub(crate) async fn bind_account(
    State(app): State<Shared>,
    Path(platform): Path<String>,
    Json(input): Json<BindAccountInput>,
) -> Api {
    let reg = app.registry_snapshot();
    let external_plugin = reg
        .external_account_plugins()
        .into_iter()
        .find(|p| p.id == platform);
    let summary = {
        let mut store = app.accounts.write().unwrap_or_else(|e| e.into_inner());
        if let Some(plugin) = external_plugin.as_ref() {
            store
                .bind_for_plugin(plugin, input)
                .map_err(|e| error(StatusCode::BAD_REQUEST, &e.to_string()))?
        } else {
            store
                .bind(&platform, input)
                .map_err(|e| error(StatusCode::BAD_REQUEST, &e.to_string()))?
        }
    };
    Ok(Json(json!(summary)))
}

pub(crate) async fn unbind_account(State(app): State<Shared>, Path(platform): Path<String>) -> Api {
    let reg = app.registry_snapshot();
    let external_plugin = reg
        .external_account_plugins()
        .into_iter()
        .find(|p| p.id == platform);
    let summary = {
        let mut store = app.accounts.write().unwrap_or_else(|e| e.into_inner());
        if let Some(plugin) = external_plugin.as_ref() {
            store
                .unbind_for_plugin(plugin)
                .map_err(|e| error(StatusCode::BAD_REQUEST, &e.to_string()))?
        } else {
            store
                .unbind(&platform)
                .map_err(|e| error(StatusCode::BAD_REQUEST, &e.to_string()))?
        }
    };
    Ok(Json(json!(summary)))
}

pub(crate) async fn get_account_avatar(
    State(app): State<Shared>,
    Path(platform): Path<String>,
) -> Response {
    let store = app.accounts_snapshot();
    let Some(path) = store.avatar_path(&platform).map(std::path::Path::to_owned) else {
        return error(StatusCode::NOT_FOUND, "account avatar not available").into_response();
    };
    let Ok(bytes) = std::fs::read(&path) else {
        return error(StatusCode::NOT_FOUND, "account avatar missing").into_response();
    };
    let Some((_, mime)) = detect_image_format(&bytes) else {
        return error(StatusCode::NOT_FOUND, "invalid cached avatar").into_response();
    };
    (
        [
            (header::CONTENT_TYPE, mime),
            (header::CACHE_CONTROL, "private, max-age=3600"),
        ],
        bytes,
    )
        .into_response()
}

pub(crate) async fn verify_account(State(app): State<Shared>, Path(platform): Path<String>) -> Api {
    let store = app.accounts_snapshot();
    let reg = app.registry_snapshot();
    let external_plugin = reg
        .external_account_plugins()
        .into_iter()
        .find(|p| p.id == platform);

    let Some(account) = store.accounts.get(&platform).cloned() else {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "account is not bound for this platform",
        ));
    };

    if let Some(plugin) = external_plugin {
        let Some(auth) = store.auth_for_platform(&platform) else {
            return Err(error(StatusCode::BAD_REQUEST, "account auth unavailable"));
        };
        let cfg = app.config_snapshot();
        let data = reg
            .verify_account(&platform, &auth, cfg.proxy.as_deref())
            .await
            .map_err(|e| error(StatusCode::BAD_GATEWAY, &e.to_string()))?;
        let label = data["label"]
            .as_str()
            .or_else(|| data["username"].as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned);
        let handle = data["handle"]
            .as_str()
            .or_else(|| data["uid"].as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned);
        let avatar_url = data["avatar_url"]
            .as_str()
            .map(str::trim)
            .filter(|s| s.starts_with("http://") || s.starts_with("https://"))
            .map(str::to_owned);
        let avatar_referer = data["avatar_referer"]
            .as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty());
        let client = app.client_snapshot();
        let avatar_bytes = match avatar_url.as_deref() {
            Some(url) => client.get_bytes(url, None, avatar_referer).await.ok(),
            None => None,
        };
        let folders: Vec<RemoteFolder> = data["folders"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|item| {
                Some(RemoteFolder {
                    id: item["id"].as_str()?.to_owned(),
                    title: item["title"].as_str()?.to_owned(),
                    count: item["count"].as_u64().unwrap_or(0),
                    url: item["url"].as_str()?.to_owned(),
                })
            })
            .collect();
        let summary = {
            let mut guard = app.accounts.write().unwrap_or_else(|e| e.into_inner());
            if let Some(bytes) = avatar_bytes.as_deref() {
                let _ = guard.save_avatar(&platform, bytes);
            }
            guard
                .update_identity_for_plugin(
                    &plugin,
                    if account.label.is_none() {
                        label.clone()
                    } else {
                        None
                    },
                    handle.clone(),
                )
                .map_err(internal)?
        };
        return Ok(Json(json!({
            "ok": true,
            "username": label,
            "uid": handle,
            "account": summary,
            "folders": folders,
        })));
    }

    let Some(spec) = platform_spec(&platform) else {
        return Err(error(
            StatusCode::BAD_REQUEST,
            &format!("unsupported platform: {platform}"),
        ));
    };
    if tools::find(spec.plugin).is_none() {
        return Err(error(
            StatusCode::BAD_REQUEST,
            &format!("required tool {} is not installed", spec.plugin),
        ));
    }
    match &account.auth {
        StoredAuth::CookiesFile { path }
        | StoredAuth::CookieText {
            managed_path: path, ..
        }
        | StoredAuth::PixivToken { managed_path: path }
        | StoredAuth::GalleryConfig { path } => {
            if !path.is_file() {
                return Err(error(
                    StatusCode::BAD_REQUEST,
                    &format!("configured credential file not found: {}", path.display()),
                ));
            }
        }
        StoredAuth::Browser { .. } => {}
    }

    // Live profile, username, avatar, and folder verification across all supported platforms
    let client = app.client_snapshot();
    if let Some(resolved) = profile::fetch_profile(&platform, &store, &client)
        .await
        .map_err(|e| error(StatusCode::BAD_GATEWAY, &e.to_string()))?
    {
        let avatar_bytes = match resolved.avatar_url.as_deref() {
            Some(url) => client
                .get_bytes(url, None, resolved.avatar_referer)
                .await
                .ok(),
            None => None,
        };
        let summary = {
            let mut guard = app.accounts.write().unwrap_or_else(|e| e.into_inner());
            if let Some(bytes) = avatar_bytes.as_deref() {
                let _ = guard.save_avatar(&platform, bytes);
            }
            guard
                .update_identity(
                    &platform,
                    if account.label.is_none() {
                        resolved.label.clone()
                    } else {
                        None
                    },
                    resolved.handle.clone(),
                )
                .map_err(internal)?
        };
        return Ok(Json(json!({
            "ok": true,
            "username": resolved.label,
            "uid": resolved.handle,
            "account": summary,
            "folders": resolved.folders,
        })));
    }

    let summary = store.summary(&platform).expect("validated platform");
    Ok(Json(json!({
        "ok": true,
        "account": summary,
        "folders": [],
    })))
}

pub(crate) async fn fetch_collection(
    State(app): State<Shared>,
    Json(input): Json<FetchCollectionInput>,
) -> Api {
    let trimmed = input.url.trim();
    if trimmed.is_empty() {
        return Err(error(StatusCode::BAD_REQUEST, "collection URL is required"));
    }
    let cfg = app.config_snapshot();
    let accounts = app.accounts_snapshot();
    let reg = app.registry_snapshot();
    let plugin_id = reg
        .route(trimmed, None)
        .map_err(|e| error(StatusCode::BAD_REQUEST, &e.to_string()))?
        .to_owned();
    let limit = input.limit.unwrap_or(50).clamp(1, 200);
    let platform = input
        .platform
        .as_deref()
        .or_else(|| platform_for_url(trimmed));
    let platform_auth = platform
        .and_then(|p| accounts.auth_for_platform(p))
        .or_else(|| accounts.auth_for_platform(&plugin_id));

    let req = DownloadRequest {
        url: trimmed.to_owned(),
        directory: std::path::absolute(&cfg.directory).map_err(|e| internal(e.into()))?,
        sha256: None,
        retries: cfg.retries,
        proxy: cfg.proxy,
        video_cookies: cfg.video_cookies,
        gallery_config: cfg.gallery_config,
        platform_auth,
        rate_limit: None,
        output_template: None,
        audio_only: false,
        subtitles: false,
        thumbnail: false,
    };

    if plugin_id == "http" {
        let client = app.client_snapshot();
        let plan = client
            .inspect(&req)
            .await
            .map_err(|e| error(StatusCode::BAD_GATEWAY, &e.to_string()))?;
        let listing = CollectionListing {
            plugin: "http".into(),
            source_url: trimmed.to_owned(),
            title: plan.resource.filename.clone(),
            total: 1,
            truncated: false,
            items: vec![CollectionItem {
                id: "item-1".into(),
                title: plan.resource.filename,
                url: trimmed.to_owned(),
                author: None,
                duration: None,
                item_count: None,
                media_type: "file",
            }],
        };
        return Ok(Json(json!(listing)));
    }

    if matches!(plugin_id.as_str(), "yt-dlp" | "gallery-dl") {
        let listing = fetch(&plugin_id, &req, limit)
            .await
            .map_err(|e| error(StatusCode::BAD_GATEWAY, &e.to_string()))?;
        return Ok(Json(json!(listing)));
    }

    if reg.supports(&plugin_id, "collection") {
        let listing = reg
            .fetch_collection(&plugin_id, &req, limit)
            .await
            .map_err(|e| error(StatusCode::BAD_GATEWAY, &e.to_string()))?;
        return Ok(Json(json!(listing)));
    }

    Err(error(
        StatusCode::BAD_REQUEST,
        &format!("plugin '{plugin_id}' does not support collection listing"),
    ))
}

pub(crate) async fn inspect_batch(
    State(app): State<Shared>,
    Json(input): Json<BatchInspectInput>,
) -> Api {
    if input.items.is_empty() || input.items.len() > 50 {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "batch inspect expects between 1 and 50 items",
        ));
    }
    let client = app.client_snapshot();
    let reg = app.registry_snapshot();

    let mut indexed: Vec<(usize, Value)> = stream::iter(input.items.into_iter().enumerate())
        .map(|(idx, item)| {
            let app = app.clone();
            let client = client.clone();
            let reg = reg.clone();
            async move {
                let url = item.url.trim().to_owned();
                let job_res = app.job(Input {
                    url: url.clone(),
                    plugin: item.plugin,
                    quality: None,
                    directory: None,
                    audio_only: false,
                    subtitles: false,
                    thumbnail: false,
                });
                let result = match job_res {
                    Ok(job) => match process(&reg, &client, &job, true, |_| {}).await {
                        Ok(data) => json!({ "url": url, "ok": true, "data": data }),
                        Err(e) => json!({ "url": url, "ok": false, "error": e.to_string() }),
                    },
                    Err(e) => json!({ "url": url, "ok": false, "error": e.to_string() }),
                };
                (idx, result)
            }
        })
        .buffer_unordered(3)
        .collect()
        .await;

    indexed.sort_by_key(|(idx, _)| *idx);
    let results: Vec<Value> = indexed.into_iter().map(|(_, v)| v).collect();
    Ok(Json(json!({ "results": results })))
}

pub(crate) async fn add_batch(
    State(app): State<Shared>,
    Json(input): Json<BatchTasksInput>,
) -> Api {
    if input.items.is_empty() || input.items.len() > 200 {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "batch import expects between 1 and 200 items",
        ));
    }
    let mut valid_jobs = Vec::new();
    let mut valid_urls = Vec::new();
    let mut failed = Vec::new();
    let reg = app.registry_snapshot();
    for mut item in input.items {
        let url = item.url.clone();
        if let Ok(plugin_id) = reg.route(&item.url, item.plugin.as_deref())
            && matches!(plugin_id, "http" | "gallery-dl")
            && item
                .quality
                .as_deref()
                .is_some_and(|q| !matches!(q, "best" | "original"))
        {
            item.quality = Some("best".into());
        }
        match app.job(item) {
            Ok(job) => {
                valid_urls.push(url);
                valid_jobs.push(job);
            }
            Err(e) => failed.push(json!({ "url": url, "error": e.to_string() })),
        }
    }
    let mut created = Vec::new();
    if !valid_jobs.is_empty() {
        let ids = Queue::open()
            .and_then(|q| q.add(&valid_jobs))
            .map_err(internal)?;
        for (id, url) in ids.into_iter().zip(valid_urls) {
            created.push(json!({ "id": id, "url": url, "state": "queued" }));
        }
        app.notify_resync();
    }
    Ok(Json(json!({ "created": created, "failed": failed })))
}
