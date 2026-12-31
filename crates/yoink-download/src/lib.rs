use anyhow::{Context, Result, bail, ensure};
use percent_encoding::percent_decode_str;
use reqwest::{Client, Response, StatusCode, Url, header::*};
use sha2::{Digest, Sha256};
use std::{
    path::{Path, PathBuf},
    time::Duration,
};
use tokio::{
    fs,
    io::{AsyncReadExt, AsyncWriteExt},
};
use yoink_core::{Artifact, DownloadPlan, DownloadRequest, Resource, YoinkEvent};

fn header(r: &Response, key: HeaderName) -> Option<&str> {
    r.headers().get(key)?.to_str().ok()
}

fn filename(r: &Response) -> String {
    let disposition = header(r, CONTENT_DISPOSITION).unwrap_or("");
    let param = |key: &str| {
        disposition.split(';').skip(1).find_map(|p| {
            let (k, v) = p.trim().split_once('=')?;
            k.eq_ignore_ascii_case(key)
                .then(|| v.trim().trim_matches('"'))
        })
    };
    let raw = param("filename*")
        .and_then(|s| s.split_once("''").map(|(_, v)| v))
        .or_else(|| param("filename"))
        .or_else(|| r.url().path_segments()?.next_back())
        .unwrap_or("");
    let decoded = percent_decode_str(raw).decode_utf8_lossy();
    let name = decoded
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or("")
        .trim_matches([' ', '.']);
    let mut safe: String = name
        .chars()
        .take(100)
        .map(|c| {
            if c.is_control() || "<>:\"|?*".contains(c) {
                '_'
            } else {
                c
            }
        })
        .collect();
    // Leave room for collision suffixes on filesystems with 255-byte names.
    safe.truncate(safe.floor_char_boundary(240));
    safe.truncate(safe.trim_end_matches([' ', '.']).len());
    let stem = safe
        .split('.')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_uppercase();
    if safe.is_empty()
        || matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || ["COM", "LPT"].iter().any(|prefix| {
            stem.strip_prefix(prefix).is_some_and(|n| {
                matches!(
                    n,
                    "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
                )
            })
        })
    {
        return "download.bin".into();
    }
    safe
}

fn vacant(path: &Path) -> Result<bool> {
    match std::fs::symlink_metadata(path) {
        Ok(_) => Ok(false),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(true),
        Err(e) => Err(e.into()),
    }
}

fn destination(dir: &Path, name: &str) -> Result<PathBuf> {
    let path = dir.join(name);
    if vacant(&path)? {
        return Ok(path);
    }
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    let ext = path
        .extension()
        .map(|s| format!(".{}", s.to_string_lossy()))
        .unwrap_or_default();
    for n in 1..=9999 {
        let candidate = dir.join(format!("{stem} ({n}){ext}"));
        if vacant(&candidate)? {
            return Ok(candidate);
        }
    }
    bail!("too many filename conflicts")
}

#[derive(Clone)]
pub struct Downloader(Client);

impl Downloader {
    pub fn new() -> Result<Self> {
        Self::with_proxy(None)
    }

    pub fn with_proxy(proxy: Option<&str>) -> Result<Self> {
        let mut builder = Client::builder()
            .connect_timeout(Duration::from_secs(15))
            .read_timeout(Duration::from_secs(30))
            .user_agent("Yoink/0.1");
        if let Some(raw) = proxy.map(str::trim).filter(|s| !s.is_empty()) {
            let parsed = Url::parse(raw).context("invalid proxy URL")?;
            ensure!(
                matches!(parsed.scheme(), "http" | "https" | "socks5" | "socks5h")
                    && parsed.host_str().is_some(),
                "proxy must use http, https, socks5, or socks5h with a host"
            );
            builder = builder.proxy(reqwest::Proxy::all(raw).context("invalid proxy URL")?);
        }
        Ok(Self(builder.build()?))
    }

    async fn resolve(&self, req: &DownloadRequest) -> Result<(DownloadPlan, Response)> {
        let url = Url::parse(&req.url)?;
        ensure!(
            matches!(url.scheme(), "http" | "https")
                && url.username().is_empty()
                && url.password().is_none(),
            "expected an HTTP(S) URL without embedded credentials"
        );
        let r = self
            .0
            .get(url)
            .header(ACCEPT_ENCODING, "identity")
            .send()
            .await
            .and_then(Response::error_for_status)
            .map_err(reqwest::Error::without_url)?;
        ensure!(
            r.status() == StatusCode::OK,
            "unexpected HTTP status {}",
            r.status()
        );
        let resource = Resource {
            filename: filename(&r),
            size: r.content_length(),
            content_type: header(&r, CONTENT_TYPE).map(String::from),
        };
        let destination = destination(&req.directory, &resource.filename)?;
        Ok((
            DownloadPlan {
                resource,
                destination,
                format: "original",
            },
            r,
        ))
    }

    pub async fn inspect(&self, req: &DownloadRequest) -> Result<DownloadPlan> {
        Ok(self.resolve(req).await?.0)
    }

    pub async fn probe(&self, url: &str) -> Result<u64> {
        let parsed = Url::parse(url)?;
        ensure!(
            matches!(parsed.scheme(), "http" | "https")
                && parsed.username().is_empty()
                && parsed.password().is_none(),
            "expected HTTP(S) URL"
        );
        let started = std::time::Instant::now();
        let response = tokio::time::timeout(Duration::from_secs(4), self.0.head(parsed).send())
            .await
            .context("timed out")?
            .map_err(reqwest::Error::without_url)?;
        ensure!(
            response.status().as_u16() < 500,
            "HTTP {}",
            response.status().as_u16()
        );
        Ok(started.elapsed().as_millis() as u64)
    }

    pub async fn download(
        &self,
        req: &DownloadRequest,
        mut emit: impl FnMut(YoinkEvent),
    ) -> Result<Artifact> {
        if let Some(sum) = &req.sha256 {
            ensure!(
                sum.len() == 64 && sum.bytes().all(|b| b.is_ascii_hexdigit()),
                "invalid SHA-256"
            );
        }
        for attempt in 0..=req.retries {
            match self.transfer(req, &mut emit).await {
                Err(e)
                    if attempt < req.retries
                        && e.downcast_ref::<reqwest::Error>().is_some_and(|err| {
                            err.is_timeout()
                                || err.is_connect()
                                || err.is_body()
                                || err.is_decode()
                                || err
                                    .status()
                                    .is_some_and(|s| s.is_server_error() || s.as_u16() == 429)
                        }) =>
                {
                    emit(YoinkEvent::Retrying(attempt + 1));
                    tokio::time::sleep(Duration::from_millis(300 << attempt.min(5))).await;
                }
                result => return result,
            }
        }
        unreachable!()
    }

    async fn transfer(
        &self,
        req: &DownloadRequest,
        emit: &mut impl FnMut(YoinkEvent),
    ) -> Result<Artifact> {
        let (plan, mut r) = self.resolve(req).await?;
        let total = plan.resource.size;
        let tag = header(&r, ETAG)
            .filter(|s| s.starts_with('"') && s.ends_with('"'))
            .map(String::from);
        let key = Sha256::digest(format!(
            "{}\n{}\n{:?}",
            req.url,
            tag.as_deref().unwrap_or(""),
            total
        ));
        fs::create_dir_all(&req.directory).await?;
        let part = req.directory.join(format!(".yoink-{key:x}.part"));
        if let Ok(meta) = fs::symlink_metadata(&part).await {
            ensure!(meta.is_file(), "partial path is not a regular file");
        }
        let file = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(&part)?;
        file.try_lock().context("partial file is in use")?;
        let mut file = fs::File::from_std(file);
        let mut offset = file.metadata().await?.len();
        if let (Some(tag), Some(size)) = (&tag, total)
            && offset > 0
            && offset < size
        {
            let url = r.url().clone();
            let ranged = self
                .0
                .get(url)
                .header(ACCEPT_ENCODING, "identity")
                .header(RANGE, format!("bytes={offset}-"))
                .header(IF_RANGE, tag)
                .send()
                .await
                .map_err(reqwest::Error::without_url)?;
            if ranged.status() != StatusCode::RANGE_NOT_SATISFIABLE {
                ranged
                    .error_for_status_ref()
                    .map_err(reqwest::Error::without_url)?;
            }
            if ranged.status() == StatusCode::PARTIAL_CONTENT && header(&ranged, ETAG) == Some(tag)
            {
                let expected = format!("bytes {offset}-{}/{size}", size - 1);
                ensure!(
                    header(&ranged, CONTENT_RANGE) == Some(expected.as_str()),
                    "invalid Content-Range"
                );
                r = ranged;
            } else {
                // Reuse the original full response if the server ignored Range
                // or the validator changed. Never append an unverified suffix.
                offset = 0;
            }
        } else {
            offset = 0;
        }
        file.set_len(offset).await?;
        emit(YoinkEvent::Started(total));
        let mut hash = Sha256::new();
        let mut buf = vec![0; 65536];
        let mut remaining = offset;
        while remaining > 0 {
            let n = file.read(&mut buf).await?;
            ensure!(n > 0, "partial file truncated");
            remaining -= n as u64;
            hash.update(&buf[..n]);
        }
        emit(YoinkEvent::Progress(offset));
        let started_transfer = std::time::Instant::now();
        let mut transferred: u64 = 0;
        while let Some(chunk) = r.chunk().await.map_err(reqwest::Error::without_url)? {
            file.write_all(&chunk).await?;
            hash.update(&chunk);
            let n = chunk.len() as u64;
            offset += n;
            transferred += n;
            emit(YoinkEvent::Progress(offset));
            if let Some(limit) = req.rate_limit.filter(|&v| v > 0) {
                let expected = Duration::from_secs_f64(transferred as f64 / limit as f64);
                let elapsed = started_transfer.elapsed();
                if expected > elapsed {
                    tokio::time::sleep(expected - elapsed).await;
                }
            }
        }
        file.flush().await?;
        ensure!(total.is_none_or(|size| size == offset), "size mismatch");
        let sha256 = format!("{:x}", hash.finalize());
        if req
            .sha256
            .as_ref()
            .is_some_and(|sum| !sha256.eq_ignore_ascii_case(sum))
        {
            drop(file);
            fs::remove_file(part).await?;
            bail!("SHA-256 mismatch")
        }
        file.sync_all().await?;
        // Publish without replacing a destination created by another process.
        let mut temp = tempfile::TempPath::try_from_path(part)?;
        let mut path = plan.destination;
        let mut conflicts = 0;
        loop {
            match temp.persist_noclobber(&path) {
                Ok(()) => break,
                Err(e) if e.error.kind() == std::io::ErrorKind::AlreadyExists => {
                    conflicts += 1;
                    ensure!(conflicts <= 100, "too many concurrent filename conflicts");
                    temp = e.path;
                    path = destination(&req.directory, &plan.resource.filename)?;
                }
                Err(e) => return Err(e.error).context("cannot publish completed file"),
            }
        }
        Ok(Artifact {
            path,
            bytes: offset,
            sha256,
        })
    }

    /// Perform a small HTTP(S) GET/POST request with custom headers using Yoink's proxy config.
    pub async fn request_bytes(
        &self,
        method: &str,
        raw_url: &str,
        headers: &[(&str, &str)],
        body: Option<&[u8]>,
    ) -> Result<Vec<u8>> {
        let parsed = Url::parse(raw_url)?;
        ensure!(
            matches!(parsed.scheme(), "http" | "https")
                && parsed.username().is_empty()
                && parsed.password().is_none(),
            "expected HTTP(S) URL without credentials"
        );
        let http_method =
            reqwest::Method::from_bytes(method.as_bytes()).context("invalid HTTP method")?;
        let mut req = self
            .0
            .request(http_method, parsed)
            .timeout(Duration::from_secs(12));
        for &(k, v) in headers {
            if !v.trim().is_empty() {
                req = req.header(k, v);
            }
        }
        if let Some(payload) = body {
            req = req.body(payload.to_vec());
        }
        let mut resp = req.send().await.context("HTTP metadata request failed")?;
        ensure!(
            resp.status().is_success(),
            "HTTP {}",
            resp.status().as_u16()
        );
        const MAX_BYTES: usize = 2 * 1024 * 1024;
        let mut buf = Vec::new();
        while let Some(chunk) = resp.chunk().await? {
            ensure!(
                buf.len() + chunk.len() <= MAX_BYTES,
                "metadata response exceeded 2 MiB"
            );
            buf.extend_from_slice(&chunk);
        }
        Ok(buf)
    }

    /// Fetch a small binary payload (e.g. account avatar or metadata) using Yoink's proxy config.
    pub async fn get_bytes(
        &self,
        raw_url: &str,
        cookie: Option<&str>,
        referer: Option<&str>,
    ) -> Result<Vec<u8>> {
        let mut headers = Vec::new();
        if let Some(c) = cookie.map(str::trim).filter(|s| !s.is_empty()) {
            headers.push(("Cookie", c));
        }
        if let Some(r) = referer.map(str::trim).filter(|s| !s.is_empty()) {
            headers.push(("Referer", r));
        }
        self.request_bytes("GET", raw_url, &headers, None).await
    }

    /// Fetch a small UTF-8 response body (e.g. account/folder metadata) using Yoink's proxy config.
    pub async fn get_text(
        &self,
        raw_url: &str,
        cookie: Option<&str>,
        referer: Option<&str>,
    ) -> Result<String> {
        let bytes = self.get_bytes(raw_url, cookie, referer).await?;
        Ok(String::from_utf8(bytes)?)
    }
}
