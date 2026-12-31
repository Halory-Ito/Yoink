mod accounts_api;
mod artifact;
mod fonts;
mod preferences;
mod profile;
mod profile_extra;
mod status;
mod window;
mod worker;

pub use preferences::UiPreferences;
pub use window::{WindowCommand, WindowHandler, WindowState};

use anyhow::{Context, Result, ensure};
use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Path, Query, Request, State},
    http::StatusCode,
    middleware::{self, Next},
    response::{
        IntoResponse, Response, Sse,
        sse::{Event, KeepAlive},
    },
    routing::{delete, get, post},
};
use futures_util::stream;
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    convert::Infallible,
    sync::{Arc, RwLock},
};
use tokio::sync::broadcast;
use yoink_core::DownloadRequest;
use yoink_download::Downloader;
use yoink_engine::{
    accounts::AccountStore,
    process,
    queue::{Config, Job, Queue},
};
use yoink_plugin::Registry;

pub(crate) struct App {
    auth: String,
    config: RwLock<Config>,
    pub(crate) accounts: RwLock<AccountStore>,
    registry: RwLock<Arc<Registry>>,
    client: RwLock<Downloader>,
    pub(crate) events: broadcast::Sender<Value>,
    pub(crate) window: Option<WindowHandler>,
    deps_lock: Arc<tokio::sync::Mutex<()>>,
}

pub(crate) type Shared = Arc<App>;
pub(crate) type Api = Result<Json<Value>, (StatusCode, Json<Value>)>;

pub(crate) fn error(code: StatusCode, msg: &str) -> (StatusCode, Json<Value>) {
    (code, Json(json!({"error": msg})))
}

pub(crate) fn internal(_: anyhow::Error) -> (StatusCode, Json<Value>) {
    error(
        StatusCode::INTERNAL_SERVER_ERROR,
        "storage operation failed",
    )
}

async fn auth(State(app): State<Shared>, request: Request, next: Next) -> Response {
    if request.headers().get("authorization").map(|v| v.as_bytes()) != Some(app.auth.as_bytes()) {
        return error(StatusCode::UNAUTHORIZED, "Bearer token required").into_response();
    }
    next.run(request).await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Input {
    pub(crate) url: String,
    pub(crate) plugin: Option<String>,
    pub(crate) quality: Option<String>,
    pub(crate) directory: Option<String>,
    #[serde(default)]
    pub(crate) audio_only: bool,
    #[serde(default)]
    pub(crate) subtitles: bool,
    #[serde(default)]
    pub(crate) thumbnail: bool,
}

impl App {
    pub(crate) fn config_snapshot(&self) -> Config {
        self.config
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    pub(crate) fn accounts_snapshot(&self) -> AccountStore {
        self.accounts
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    pub(crate) fn client_snapshot(&self) -> Downloader {
        self.client
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    pub(crate) fn registry_snapshot(&self) -> Arc<Registry> {
        self.registry
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    fn reload_registry(&self) -> Result<Arc<Registry>> {
        let next = Arc::new(Registry::load()?);
        *self.registry.write().unwrap_or_else(|e| e.into_inner()) = next.clone();
        Ok(next)
    }

    pub(crate) fn job(&self, input: Input) -> Result<Job> {
        let cfg = self.config_snapshot();
        let accounts = self.accounts_snapshot();
        let reg = self.registry_snapshot();
        let id = reg.route(&input.url, input.plugin.as_deref())?;
        let quality = input.quality.unwrap_or_else(|| cfg.quality.clone());
        if matches!(id, "http" | "gallery-dl") {
            ensure!(
                matches!(quality.as_str(), "best" | "original"),
                "invalid quality"
            )
        }
        let target_dir = match input.directory {
            Some(dir) => {
                let trimmed = dir.trim();
                ensure!(!trimmed.is_empty(), "directory cannot be empty");
                std::path::absolute(trimmed)?
            }
            None => std::path::absolute(&cfg.directory)?,
        };
        let platform_auth = accounts
            .auth_for_url(&input.url)
            .or_else(|| accounts.auth_for_platform(id));
        Ok(Job {
            request: DownloadRequest {
                url: input.url,
                directory: target_dir,
                sha256: None,
                retries: cfg.retries,
                proxy: cfg.proxy,
                video_cookies: cfg.video_cookies,
                gallery_config: cfg.gallery_config,
                platform_auth,
                rate_limit: cfg
                    .rate_limit_kbps
                    .filter(|&v| v > 0)
                    .map(|kbps| kbps.saturating_mul(1024)),
                output_template: cfg.output_template,
                audio_only: input.audio_only,
                subtitles: input.subtitles,
                thumbnail: input.thumbnail,
            },
            plugin: Some(id.to_owned()),
            quality,
        })
    }

    pub(crate) fn notify(&self, id: i64, state: &str) {
        let _ = self.events.send(json!({"id": id, "state": state}));
    }

    pub(crate) fn notify_resync(&self) {
        let _ = self.events.send(json!({"state": "resync"}));
    }
}

async fn add(State(app): State<Shared>, Json(input): Json<Input>) -> Api {
    let job = app
        .job(input)
        .map_err(|e| error(StatusCode::BAD_REQUEST, &e.to_string()))?;
    let id = Queue::open()
        .and_then(|q| q.add(&[job]))
        .map_err(internal)?[0];
    app.notify(id, "queued");
    Ok(Json(json!({"id": id, "state": "queued"})))
}

async fn resolve(State(app): State<Shared>, Json(input): Json<Input>) -> Api {
    let job = app
        .job(input)
        .map_err(|e| error(StatusCode::BAD_REQUEST, &e.to_string()))?;
    let client = app.client_snapshot();
    let reg = app.registry_snapshot();
    process(&reg, &client, &job, true, |_| {})
        .await
        .map(Json)
        .map_err(|e| error(StatusCode::BAD_GATEWAY, &e.to_string()))
}

#[derive(Deserialize)]
struct Page {
    before: Option<i64>,
}

async fn list(Query(page): Query<Page>) -> Api {
    Ok(Json(Value::Array(
        Queue::open()
            .and_then(|q| q.records(None, page.before))
            .map_err(internal)?,
    )))
}

async fn detail(Path(id): Path<i64>) -> Api {
    Queue::open()
        .and_then(|q| q.records(Some(id), None))
        .map_err(internal)?
        .pop()
        .map(Json)
        .ok_or_else(|| error(StatusCode::NOT_FOUND, "unknown task"))
}

fn control(app: &App, id: i64, state: &str) -> Api {
    let q = Queue::open().map_err(internal)?;
    if q.records(Some(id), None).map_err(internal)?.is_empty() {
        return Err(error(StatusCode::NOT_FOUND, "unknown task"));
    }
    q.change(id, state)
        .map_err(|_| error(StatusCode::CONFLICT, "invalid state transition"))?;
    app.notify(id, state);
    Ok(Json(json!({"id": id, "state": state})))
}

async fn events(State(app): State<Shared>) -> impl IntoResponse {
    let stream = stream::unfold(app.events.subscribe(), |mut rx| async move {
        let value = match rx.recv().await {
            Ok(v) => v,
            Err(broadcast::error::RecvError::Lagged(_)) => json!({"state": "resync"}),
            Err(_) => return None,
        };
        Some((
            Ok::<_, Infallible>(Event::default().data(value.to_string())),
            rx,
        ))
    });
    Sse::new(stream).keep_alive(KeepAlive::default())
}

include!(concat!(env!("OUT_DIR"), "/web.rs"));

async fn asset(uri: axum::http::Uri) -> Response {
    let key = uri.path().trim_start_matches('/');
    match web(if key.is_empty() { "index.html" } else { key }) {
        Some((mime, bytes)) => (
            [
                ("content-type", mime),
                ("x-frame-options", "DENY"),
                ("referrer-policy", "no-referrer"),
                (
                    "content-security-policy",
                    "default-src 'self'; img-src 'self' blob: data:; style-src 'self' 'unsafe-inline'; frame-ancestors 'none'; object-src 'none'",
                ),
            ],
            bytes,
        )
            .into_response(),
        None => (
            StatusCode::NOT_FOUND,
            "Build with vp run build before cargo build",
        )
            .into_response(),
    }
}

async fn get_config(State(app): State<Shared>) -> Api {
    Ok(Json(json!(app.config_snapshot())))
}

async fn update_config(State(app): State<Shared>, Json(mut next): Json<Config>) -> Api {
    next.normalize();
    next.validate_existing_files()
        .map_err(|e| error(StatusCode::BAD_REQUEST, &e.to_string()))?;
    let next_client = Downloader::with_proxy(next.proxy.as_deref())
        .map_err(|e| error(StatusCode::BAD_REQUEST, &e.to_string()))?;
    next.save().map_err(internal)?;
    *app.config.write().unwrap_or_else(|e| e.into_inner()) = next.clone();
    *app.client.write().unwrap_or_else(|e| e.into_inner()) = next_client;
    Ok(Json(json!(next)))
}

async fn delete_record(State(app): State<Shared>, Path(id): Path<i64>) -> Api {
    let q = Queue::open().map_err(internal)?;
    if q.records(Some(id), None).map_err(internal)?.is_empty() {
        return Err(error(StatusCode::NOT_FOUND, "unknown task"));
    }
    q.delete_record(id)
        .map_err(|e| error(StatusCode::CONFLICT, &e.to_string()))?;
    artifact::cleanup_thumbnail(id);
    app.notify_resync();
    Ok(Json(json!({"id": id, "deleted": true})))
}

async fn clear_history(State(app): State<Shared>) -> Api {
    let deleted = Queue::open()
        .and_then(|q| q.clear_history())
        .map_err(internal)?;
    artifact::clear_thumbnails();
    app.notify_resync();
    Ok(Json(json!({"deleted": deleted})))
}

async fn get_preferences() -> Api {
    let prefs = UiPreferences::load().map_err(internal)?;
    Ok(Json(json!(prefs)))
}

async fn update_preferences(State(app): State<Shared>, Json(prefs): Json<UiPreferences>) -> Api {
    prefs
        .validate()
        .map_err(|e| error(StatusCode::BAD_REQUEST, &e.to_string()))?;
    prefs.save().map_err(internal)?;
    if let Some(handler) = &app.window {
        let _ = handler(WindowCommand::SetDecorations(prefs.native_titlebar));
    }
    Ok(Json(json!(prefs)))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DepsInput {
    #[serde(default)]
    names: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PluginInstallInput {
    path: String,
}

fn plugin_details_json(registry: &Registry) -> Value {
    let details: Vec<_> = registry
        .details()
        .into_iter()
        .map(|p| {
            json!({
                "id": p.id,
                "name": p.name,
                "kind": p.kind,
                "source": p.source,
                "domains": p.domains,
                "priority": p.priority,
                "capabilities": p.capabilities,
            })
        })
        .collect();
    Value::Array(details)
}

async fn install_plugin(State(app): State<Shared>, Json(input): Json<PluginInstallInput>) -> Api {
    let raw = input.path.trim();
    if raw.is_empty() {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "plugin path cannot be empty",
        ));
    }
    let info = yoink_plugin::install(std::path::Path::new(raw))
        .map_err(|e| error(StatusCode::BAD_REQUEST, &e.to_string()))?;
    app.reload_registry()
        .map_err(|e| error(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()))?;
    Ok(Json(json!({
        "id": info.id,
        "name": info.name,
        "kind": info.kind,
        "source": info.source,
        "domains": info.domains,
        "priority": info.priority,
        "capabilities": info.capabilities,
    })))
}

async fn remove_plugin(State(app): State<Shared>, Path(id): Path<String>) -> Api {
    yoink_plugin::remove(&id).map_err(|e| error(StatusCode::BAD_REQUEST, &e.to_string()))?;
    app.reload_registry()
        .map_err(|e| error(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()))?;
    Ok(Json(json!({"id": id, "removed": true})))
}

async fn reload_plugins(State(app): State<Shared>) -> Api {
    let reg = app
        .reload_registry()
        .map_err(|e| error(StatusCode::BAD_REQUEST, &e.to_string()))?;
    Ok(Json(plugin_details_json(&reg)))
}

async fn manage_deps(app: Shared, input: DepsInput, upgrade: bool) -> Api {
    let Ok(_guard) = app.deps_lock.try_lock() else {
        return Err(error(
            StatusCode::CONFLICT,
            "dependency operation already in progress",
        ));
    };
    yoink_plugin::tools::install(&input.names, upgrade)
        .await
        .map_err(|e| error(StatusCode::BAD_GATEWAY, &e.to_string()))?;
    let cfg = app.config_snapshot();
    let accounts = app.accounts_snapshot();
    let reg = app.registry_snapshot();
    Ok(Json(json!(status::collect(&reg, &cfg, &accounts))))
}

async fn get_status(State(app): State<Shared>) -> Api {
    let cfg = app.config_snapshot();
    let accounts = app.accounts_snapshot();
    let reg = app.registry_snapshot();
    Ok(Json(json!(status::collect(&reg, &cfg, &accounts))))
}

async fn probe_status(State(app): State<Shared>) -> Api {
    let cfg = app.config_snapshot();
    let accounts = app.accounts_snapshot();
    let reg = app.registry_snapshot();
    let client = app.client_snapshot();
    Ok(Json(json!(
        status::probe_all(&reg, &cfg, &accounts, &client).await
    )))
}

fn router(app: Shared) -> Router {
    let api = Router::new()
        .route("/tasks", get(list).post(add))
        .route("/tasks/batch", post(accounts_api::add_batch))
        .route("/accounts", get(accounts_api::list_accounts))
        .route(
            "/accounts/{platform}",
            axum::routing::put(accounts_api::bind_account).delete(accounts_api::unbind_account),
        )
        .route(
            "/accounts/{platform}/verify",
            post(accounts_api::verify_account),
        )
        .route(
            "/accounts/{platform}/avatar",
            get(accounts_api::get_account_avatar),
        )
        .route("/collections/fetch", post(accounts_api::fetch_collection))
        .route(
            "/collections/inspect-batch",
            post(accounts_api::inspect_batch),
        )
        .route(
            "/tasks/{id}",
            get(detail).delete(
                |State(app): State<Shared>, Path(id): Path<i64>| async move {
                    control(&app, id, "cancelled")
                },
            ),
        )
        .route(
            "/tasks/{id}/pause",
            post(
                |State(app): State<Shared>, Path(id): Path<i64>| async move {
                    control(&app, id, "paused")
                },
            ),
        )
        .route(
            "/tasks/{id}/resume",
            post(
                |State(app): State<Shared>, Path(id): Path<i64>| async move {
                    control(&app, id, "queued")
                },
            ),
        )
        .route("/tasks/{id}/record", delete(delete_record))
        .route("/tasks/{id}/thumbnail", get(artifact::task_thumbnail))
        .route(
            "/tasks/{id}/open",
            post(|id: Path<i64>| async move { artifact::open_task_artifact(id, false).await }),
        )
        .route(
            "/tasks/{id}/reveal",
            post(|id: Path<i64>| async move { artifact::open_task_artifact(id, true).await }),
        )
        .route("/history", delete(clear_history))
        .route("/resolve", post(resolve))
        .route("/events", get(events))
        .route(
            "/openapi.json",
            get(|| async {
                (
                    [(axum::http::header::CONTENT_TYPE, "application/json")],
                    include_str!("../../../docs/openapi.json"),
                )
            }),
        )
        .route(
            "/plugins",
            get(|State(app): State<Shared>| async move {
                let reg = app.registry_snapshot();
                Json(json!(reg.list().collect::<Vec<_>>()))
            }),
        )
        .route(
            "/plugins/details",
            get(|State(app): State<Shared>| async move {
                let reg = app.registry_snapshot();
                Json(plugin_details_json(&reg))
            }),
        )
        .route("/plugins/install", post(install_plugin))
        .route("/plugins/reload", post(reload_plugins))
        .route("/plugins/{id}", delete(remove_plugin))
        .route("/config", get(get_config).put(update_config))
        .route("/preferences", get(get_preferences).put(update_preferences))
        .route("/status", get(get_status))
        .route("/status/probe", post(probe_status))
        .route(
            "/deps/install",
            post(
                |State(app): State<Shared>, Json(input): Json<DepsInput>| async move {
                    manage_deps(app, input, false).await
                },
            ),
        )
        .route(
            "/deps/update",
            post(
                |State(app): State<Shared>, Json(input): Json<DepsInput>| async move {
                    manage_deps(app, input, true).await
                },
            ),
        )
        .route(
            "/window",
            get(window::get_window).post(window::control_window),
        )
        .route(
            "/fonts",
            get(|| async {
                let items = tokio::task::spawn_blocking(|| fonts::list().to_vec())
                    .await
                    .unwrap_or_default();
                Json(json!(items))
            }),
        )
        .layer(DefaultBodyLimit::max(1024 * 1024))
        .layer(middleware::from_fn_with_state(app.clone(), auth))
        .with_state(app);
    Router::new().nest("/api/v1", api).fallback(asset)
}

pub fn configured_port() -> Result<Option<u16>> {
    Ok(Config::load()?.port)
}

pub fn env_port() -> Result<Option<u16>> {
    match std::env::var("YOINK_PORT") {
        Ok(raw) => {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                return Ok(None);
            }
            let port = trimmed
                .parse::<u16>()
                .with_context(|| format!("invalid YOINK_PORT: {trimmed}"))?;
            Ok(Some(port))
        }
        Err(std::env::VarError::NotPresent) => Ok(None),
        Err(e) => Err(e.into()),
    }
}

pub async fn serve(port: u16) -> Result<()> {
    let token = std::env::var("YOINK_TOKEN").context("set YOINK_TOKEN for the local API")?;
    serve_with(port, token, None, |_| {}).await
}

pub async fn serve_with(
    port: u16,
    token: String,
    default_dir: Option<std::path::PathBuf>,
    ready: impl FnOnce(u16),
) -> Result<()> {
    serve_with_window(port, token, default_dir, None, ready).await
}

pub async fn serve_with_window(
    port: u16,
    token: String,
    default_dir: Option<std::path::PathBuf>,
    window: Option<WindowHandler>,
    ready: impl FnOnce(u16),
) -> Result<()> {
    ensure!(
        token.len() >= 24 && token.bytes().all(|b| b.is_ascii_graphic()),
        "YOINK_TOKEN must contain at least 24 printable ASCII characters without spaces"
    );
    let mut config = Config::load()?;
    if let Some(dir) = default_dir
        && config.directory == std::path::Path::new(".")
    {
        config.directory = dir;
    }
    config.validate()?;
    let accounts = AccountStore::load()?;
    let client = Downloader::with_proxy(config.proxy.as_deref())?;
    let app = Arc::new(App {
        auth: format!("Bearer {token}"),
        config: RwLock::new(config),
        accounts: RwLock::new(accounts),
        registry: RwLock::new(Arc::new(Registry::load()?)),
        client: RwLock::new(client),
        events: broadcast::channel(256).0,
        window,
        deps_lock: Arc::new(tokio::sync::Mutex::new(())),
    });
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", port)).await?;
    let q = Queue::open()?;
    let runner = q.runner()?;
    eprintln!("Yoink API http://{}/api/v1", listener.local_addr()?);
    ready(listener.local_addr()?.port());
    tokio::select! {
        result = axum::serve(listener, router(app.clone())).into_future() => Ok(result?),
        result = worker::run(&app, &q, &runner) => result,
    }
}
