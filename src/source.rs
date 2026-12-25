//! Embedded snapshot, cached snapshot and updates from codeload.

use crate::config::Update;
use crate::index::Store;
use crate::writer::write_atomic;
use std::env;
use std::fs;
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const EMBEDDED: &[u8] = include_bytes!("../vendor/templates.tar.gz");
pub const URL: &str = "https://codeload.github.com/github/gitignore/tar.gz/refs/heads/main";
const MAX_DOWNLOAD: u64 = 10 * 1024 * 1024;
/// A truncated or wrong archive must not replace a good cache.
const MIN_TEMPLATES: usize = 100;

pub fn embedded() -> Store {
    Store::from_tar_gz(EMBEDDED).expect("embedded snapshot is checked by tests")
}

pub fn cache_dir() -> Option<PathBuf> {
    let var = |k| env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    var("XDG_CACHE_HOME")
        .or_else(|| var("LOCALAPPDATA"))
        .or_else(|| var("HOME").map(|h| h.join(".cache")))
        .map(|d| d.join("gitignore-cli"))
}

/// The newer of the cached and embedded snapshots, so upgrading `gi` never
/// leaves an old cache in charge.
pub fn load() -> Store {
    let cached = cache_dir()
        .and_then(|d| fs::read(d.join("templates.tar.gz")).ok())
        .and_then(|b| Store::from_tar_gz(&b).ok());
    let embedded = embedded();
    match cached {
        Some(c) if c.committed_at >= embedded.committed_at => c,
        _ => embedded,
    }
}

/// Whether to refresh `store` now without being asked.
pub fn needs_refresh(store: &Store, settings: &Update) -> bool {
    let checked = cache_dir()
        .and_then(|d| fs::metadata(d.join("checked")).ok())
        .and_then(|m| m.modified().ok());
    let built = UNIX_EPOCH + Duration::from_secs(store.committed_at);
    refresh_due(settings, built, checked, SystemTime::now())
}

/// The rule behind `needs_refresh`, with every time passed in: automatic updates
/// are on, and nothing was built or checked within the last `max_age_days`.
pub fn refresh_due(
    settings: &Update,
    built: SystemTime,
    checked: Option<SystemTime>,
    now: SystemTime,
) -> bool {
    let max_age = Duration::from_secs(u64::from(settings.max_age_days) * 24 * 60 * 60);
    let newest = checked.map_or(built, |c| c.max(built));
    settings.auto && now.duration_since(newest).is_ok_and(|age| age > max_age)
}

#[derive(Debug, PartialEq)]
pub enum Updated {
    Fresh(usize),
    Unchanged,
}

pub fn update(url: &str, dir: &std::path::Path, timeout: Duration) -> Result<Updated, String> {
    let io = |e: std::io::Error| format!("cannot write cache: {e}");
    let archive = dir.join("templates.tar.gz");
    let etag_file = dir.join("etag");
    // Record the attempt first, so a failing network is not retried on every run.
    write_atomic(&dir.join("checked"), b"").map_err(io)?;

    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(timeout))
        .http_status_as_error(false)
        .tls_config(
            ureq::tls::TlsConfig::builder()
                .root_certs(ureq::tls::RootCerts::PlatformVerifier)
                .build(),
        )
        .build()
        .into();
    let mut request = agent.get(url).header("user-agent", "gitignore-cli");
    if archive.exists()
        && let Ok(etag) = fs::read_to_string(&etag_file)
    {
        request = request.header("if-none-match", etag.trim());
    }
    let mut response = request.call().map_err(|e| e.to_string())?;
    let header = |name: &str| {
        response
            .headers()
            .get(name)
            .and_then(|v| v.to_str().ok())
            .map(str::to_string)
    };
    match response.status().as_u16() {
        200 => {}
        304 => return Ok(Updated::Unchanged),
        status @ (403 | 429) => {
            let wait = header("retry-after")
                .map(|s| format!("; retry after {s} seconds"))
                .unwrap_or_default();
            return Err(format!("GitHub refused the request (HTTP {status}){wait}"));
        }
        status => return Err(format!("download failed (HTTP {status})")),
    }
    let etag = header("etag");
    let bytes = response
        .body_mut()
        .with_config()
        .limit(MAX_DOWNLOAD)
        .read_to_vec()
        .map_err(|e| e.to_string())?;
    let store = Store::from_tar_gz(&bytes).map_err(|e| format!("bad archive: {e}"))?;
    if store.templates.len() < MIN_TEMPLATES {
        return Err(format!(
            "archive has only {} templates; keeping the old copy",
            store.templates.len()
        ));
    }
    write_atomic(&archive, &bytes).map_err(io)?;
    write_atomic(&etag_file, etag.unwrap_or_default().as_bytes()).map_err(io)?;
    Ok(Updated::Fresh(store.templates.len()))
}
