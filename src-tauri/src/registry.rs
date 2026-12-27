//! Built-in module catalog, local manifest discovery, GitHub release checks
//! and SemVer comparison.

use crate::process::{self, AppState, CachedRelease};
use crate::shared::{
    self, now_unix, BentoPaths, HubError, HubResult, ERR_NETWORK, ERR_NO_RELEASE,
    ERR_RATE_LIMIT,
};
use futures_util::future::join_all;
use reqwest::header::{ACCEPT, USER_AGENT};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::time::Duration;

pub const CACHE_TTL_SECS: u64 = 600;
const USER_AGENT_VALUE: &str = "Bento-Hub";
const GITHUB_API: &str = "https://api.github.com/repos";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModuleStatus {
    Available,
    ComingSoon,
}

impl ModuleStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Available => "available",
            Self::ComingSoon => "coming_soon",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct RegistryModule {
    pub id: &'static str,
    pub name: &'static str,
    pub repo: &'static str,
    pub asset: &'static str,
    pub accent: &'static str,
    pub status: ModuleStatus,
    pub description_en: &'static str,
    pub description_ru: &'static str,
}

impl RegistryModule {
    pub fn available(&self) -> bool {
        self.status == ModuleStatus::Available
    }
}

/// Official Bento Suite modules, in display order.
pub static OFFICIAL_MODULES: &[RegistryModule] = &[
    RegistryModule {
        id: "bento-cleaner",
        name: "Bento Cleaner",
        repo: "OwenPwer/bento-cleaner",
        asset: "bento-cleaner.exe",
        accent: "#73DACA",
        status: ModuleStatus::Available,
        description_en: "Smart Downloads autopilot, desktop sweep, and safe cache cleanup in one quiet tray tool.",
        description_ru: "Умная сортировка Загрузок, порядок на рабочем столе и безопасная очистка кэша.",
    },
    RegistryModule {
        id: "bento-drop",
        name: "Bento Drop",
        repo: "OwenPwer/bento-drop",
        asset: "bento-drop.exe",
        accent: "#7AA2F7",
        status: ModuleStatus::Available,
        description_en: "Instant file and clipboard transfer between PC and phone over local Wi-Fi via QR code.",
        description_ru: "Передача файлов и буфера обмена между ПК и телефоном по Wi-Fi — подключение по QR-коду.",
    },
    RegistryModule {
        id: "bento-decode",
        name: "Bento Decode",
        repo: "OwenPwer/bento-decode",
        asset: "bento-decode.exe",
        accent: "#BB9AF7",
        status: ModuleStatus::ComingSoon,
        description_en: "A focused workspace for reading, transforming, and exporting encoded data. In development.",
        description_ru: "Рабочее пространство для чтения, преобразования и экспорта закодированных данных. В разработке.",
    },
    RegistryModule {
        id: "bento-shell",
        name: "Bento Shell",
        repo: "OwenPwer/bento-shell",
        asset: "bento-shell.exe",
        accent: "#E0AF68",
        status: ModuleStatus::ComingSoon,
        description_en: "A fast, keyboard-first command palette and file navigator for your daily Windows workflow. Planned.",
        description_ru: "Командная палитра и файловый навигатор с управлением с клавиатуры для Windows. В планах.",
    },
];

pub fn find_module(id: &str) -> Option<&'static RegistryModule> {
    OFFICIAL_MODULES.iter().find(|module| module.id == id)
}

pub fn build_http_client() -> HubResult<Client> {
    Client::builder()
        .user_agent(USER_AGENT_VALUE)
        .connect_timeout(Duration::from_secs(10))
        .build()
        .map_err(|err| HubError::io(ERR_NETWORK, "build HTTP client", err))
}

// ---------------------------------------------------------------------------
// SemVer
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
enum PreId {
    Numeric(u64),
    Alpha(String),
}

impl Ord for PreId {
    fn cmp(&self, other: &Self) -> Ordering {
        match (self, other) {
            (Self::Numeric(a), Self::Numeric(b)) => a.cmp(b),
            (Self::Numeric(_), Self::Alpha(_)) => Ordering::Less,
            (Self::Alpha(_), Self::Numeric(_)) => Ordering::Greater,
            (Self::Alpha(a), Self::Alpha(b)) => a.cmp(b),
        }
    }
}

impl PartialOrd for PreId {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SemVer {
    major: u64,
    minor: u64,
    patch: u64,
    pre: Vec<PreId>,
}

impl SemVer {
    pub fn parse(input: &str) -> Option<Self> {
        let trimmed = input.trim();
        let stripped = trimmed.strip_prefix(['v', 'V']).unwrap_or(trimmed);
        let without_build = stripped.split('+').next().unwrap_or(stripped);
        let (core, pre_raw) = match without_build.split_once('-') {
            Some((core, pre)) => (core, Some(pre)),
            None => (without_build, None),
        };

        let mut parts = core.split('.');
        let major = parts.next()?.parse::<u64>().ok()?;
        let minor = parts.next()?.parse::<u64>().ok()?;
        let patch = parts.next()?.parse::<u64>().ok()?;
        if parts.next().is_some() {
            return None;
        }

        let mut pre = Vec::new();
        if let Some(raw) = pre_raw {
            if raw.is_empty() {
                return None;
            }
            for identifier in raw.split('.') {
                if identifier.is_empty() {
                    return None;
                }
                if identifier.chars().all(|c| c.is_ascii_digit()) {
                    pre.push(PreId::Numeric(identifier.parse::<u64>().ok()?));
                } else {
                    pre.push(PreId::Alpha(identifier.to_string()));
                }
            }
        }

        Some(Self {
            major,
            minor,
            patch,
            pre,
        })
    }
}

impl Ord for SemVer {
    fn cmp(&self, other: &Self) -> Ordering {
        self.major
            .cmp(&other.major)
            .then_with(|| self.minor.cmp(&other.minor))
            .then_with(|| self.patch.cmp(&other.patch))
            .then_with(|| match (self.pre.is_empty(), other.pre.is_empty()) {
                (true, true) => Ordering::Equal,
                (true, false) => Ordering::Greater,
                (false, true) => Ordering::Less,
                (false, false) => {
                    for (left, right) in self.pre.iter().zip(other.pre.iter()) {
                        let ordering = left.cmp(right);
                        if ordering != Ordering::Equal {
                            return ordering;
                        }
                    }
                    self.pre.len().cmp(&other.pre.len())
                }
            })
    }
}

impl PartialOrd for SemVer {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// `v0.1.2` -> `0.1.2`; trims whitespace and build-independent tag prefixes.
pub fn normalize_version(version: &str) -> String {
    version
        .trim()
        .strip_prefix(['v', 'V'])
        .unwrap_or(version.trim())
        .to_string()
}

pub fn compare_versions(local: &str, remote: &str) -> Option<Ordering> {
    let local = SemVer::parse(local)?;
    let remote = SemVer::parse(remote)?;
    Some(local.cmp(&remote))
}

/// True only when the remote SemVer is strictly newer than the local one.
pub fn has_update(local: &str, remote: &str) -> bool {
    matches!(compare_versions(local, remote), Some(Ordering::Less))
}

// ---------------------------------------------------------------------------
// Local manifests
// ---------------------------------------------------------------------------

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct LocalManifest {
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub exe_path: String,
    #[serde(default)]
    pub supports_hub: bool,
}

#[derive(Clone, Debug)]
pub struct InstalledModule {
    pub manifest: LocalManifest,
    pub exe_path: PathBuf,
    pub exe_exists: bool,
    pub size_bytes: u64,
}

/// Scans `%LOCALAPPDATA%\Bento\*\manifest.json`. `_shared` and Hub itself are skipped.
pub fn scan_installed(paths: &BentoPaths) -> HubResult<HashMap<String, InstalledModule>> {
    let mut installed = HashMap::new();
    let entries = match fs::read_dir(&paths.root) {
        Ok(entries) => entries,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(installed),
        Err(err) => return Err(HubError::io(shared::ERR_IO, "read Bento directory", err)),
    };

    for entry in entries.flatten() {
        let dir = entry.path();
        if !dir.is_dir() {
            continue;
        }
        let dir_name = entry.file_name().to_string_lossy().into_owned();
        if dir_name == "bento-hub" || dir_name.starts_with('_') {
            continue;
        }
        let Some(manifest) = shared::read_json::<LocalManifest>(&dir.join("manifest.json")) else {
            continue;
        };
        if manifest.id.trim().is_empty()
            || manifest.id == "bento-hub"
            || manifest.id.starts_with('_')
        {
            continue;
        }

        let manifest_exe = if manifest.exe_path.trim().is_empty() {
            None
        } else {
            Some(PathBuf::from(manifest.exe_path.trim()))
        };
        let local_exe = paths
            .root
            .join(&manifest.id)
            .join(format!("{}.exe", manifest.id));

        let exe_path = match manifest_exe {
            Some(path) if path.is_file() => path,
            _ if local_exe.is_file() => local_exe,
            Some(path) => path,
            None => local_exe,
        };
        let meta = fs::metadata(&exe_path).ok();
        let exe_exists = meta.as_ref().map(|m| m.is_file()).unwrap_or(false);
        let size_bytes = if exe_exists {
            meta.map(|m| m.len()).unwrap_or(0)
        } else {
            0
        };

        installed.insert(
            manifest.id.clone(),
            InstalledModule {
                manifest,
                exe_path,
                exe_exists,
                size_bytes,
            },
        );
    }
    Ok(installed)
}

// ---------------------------------------------------------------------------
// GitHub Releases
// ---------------------------------------------------------------------------

#[derive(Deserialize)]
struct GhRelease {
    #[serde(default)]
    tag_name: String,
    #[serde(default)]
    html_url: Option<String>,
    #[serde(default)]
    published_at: Option<String>,
    #[serde(default)]
    assets: Vec<GhAsset>,
}

#[derive(Deserialize)]
struct GhAsset {
    name: String,
    browser_download_url: String,
    #[serde(default)]
    size: Option<u64>,
}

/// Fetches `releases/latest` from the GitHub API with `User-Agent: Bento-Hub`.
pub async fn fetch_latest_release(
    client: &Client,
    module: &RegistryModule,
) -> HubResult<CachedRelease> {
    let url = format!("{GITHUB_API}/{}/releases/latest", module.repo);
    let response = client
        .get(&url)
        .header(USER_AGENT, USER_AGENT_VALUE)
        .header(ACCEPT, "application/vnd.github+json")
        .timeout(Duration::from_secs(20))
        .send()
        .await
        .map_err(|err| HubError::new(ERR_NETWORK, format!("GET {url}: {err}")))?;

    let status = response.status();
    let remaining = response
        .headers()
        .get("x-ratelimit-remaining")
        .and_then(|value| value.to_str().ok())
        .map(str::to_string);
    let body = response.text().await.unwrap_or_default();

    if status == reqwest::StatusCode::TOO_MANY_REQUESTS
        || (status == reqwest::StatusCode::FORBIDDEN
            && (remaining.as_deref() == Some("0")
                || body.to_ascii_lowercase().contains("rate limit")))
    {
        return Err(HubError::new(
            ERR_RATE_LIMIT,
            format!("{url}: HTTP {status} (GitHub rate limit)"),
        ));
    }
    if status == reqwest::StatusCode::NOT_FOUND || status == reqwest::StatusCode::UNPROCESSABLE_ENTITY
    {
        return Err(HubError::new(
            ERR_NO_RELEASE,
            format!("{url}: HTTP {status} (no published release)"),
        ));
    }
    if !status.is_success() {
        return Err(HubError::new(
            ERR_NETWORK,
            format!("{url}: HTTP {status}"),
        ));
    }

    let release: GhRelease = serde_json::from_str(&body)
        .map_err(|err| HubError::new(ERR_NETWORK, format!("{url}: invalid JSON: {err}")))?;
    let version = normalize_version(&release.tag_name);
    if version.is_empty() {
        return Err(HubError::new(
            ERR_NO_RELEASE,
            format!("{url}: release has an empty tag_name"),
        ));
    }

    let asset = release
        .assets
        .iter()
        .find(|asset| asset.name.eq_ignore_ascii_case(module.asset));
    let html_url = release
        .html_url
        .filter(|url| !url.is_empty())
        .unwrap_or_else(|| format!("https://github.com/{}/releases", module.repo));

    Ok(CachedRelease {
        version,
        tag_name: release.tag_name,
        html_url,
        download_url: asset.map(|asset| asset.browser_download_url.clone()),
        asset_size: asset.and_then(|asset| asset.size),
        published_at: release.published_at,
        checked_at: now_unix(),
    })
}

pub fn is_cache_fresh(release: &CachedRelease, now: u64) -> bool {
    now.saturating_sub(release.checked_at) < CACHE_TTL_SECS
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct CheckFailure {
    pub id: String,
    pub code: String,
    pub detail: String,
}

#[derive(Default, Debug)]
pub struct CheckReport {
    pub failures: Vec<CheckFailure>,
    pub fetched: u32,
    pub from_cache: u32,
}

/// Re-checks GitHub releases for every available module. Cached answers younger
/// than 10 minutes are reused without touching the network.
pub async fn check_updates(state: &AppState) -> HubResult<CheckReport> {
    let now = now_unix();
    let snapshot = state.snapshot_hub()?;
    let mut report = CheckReport::default();
    let mut pending: Vec<&'static RegistryModule> = Vec::new();

    for module in OFFICIAL_MODULES.iter().filter(|module| module.available()) {
        if let Some(cached) = snapshot.releases.get(module.id) {
            if is_cache_fresh(cached, now) {
                report.from_cache += 1;
                continue;
            }
        }
        pending.push(module);
    }

    if pending.is_empty() {
        return Ok(report);
    }

    let results = join_all(
        pending
            .iter()
            .map(|module| fetch_latest_release(&state.http, module)),
    )
    .await;

    {
        let mut hub = state.lock_hub()?;
        for (module, result) in pending.iter().zip(results) {
            match result {
                Ok(release) => {
                    hub.releases.insert(module.id.to_string(), release);
                    report.fetched += 1;
                }
                Err(err) => {
                    eprintln!("[bento-hub] update check failed for {}: {err}", module.id);
                    report.failures.push(CheckFailure {
                        id: module.id.to_string(),
                        code: err.code.to_string(),
                        detail: err.detail,
                    });
                }
            }
        }
        hub.last_update_check = Some(shared::iso8601_utc(now_unix()));
    }

    process::persist_hub_state(state)?;
    Ok(report)
}

/// Resolves release metadata for an install. Fresh cache is reused; stale or
/// missing cache triggers a network request with a stale fallback on failure.
pub async fn release_for_install(
    state: &AppState,
    module: &RegistryModule,
) -> HubResult<CachedRelease> {
    let now = now_unix();
    let cached = state.snapshot_hub()?.releases.get(module.id).cloned();

    if let Some(cached) = &cached {
        if is_cache_fresh(cached, now) && cached.download_url.is_some() {
            return Ok(cached.clone());
        }
    }

    match fetch_latest_release(&state.http, module).await {
        Ok(release) => {
            {
                let mut hub = state.lock_hub()?;
                hub.releases.insert(module.id.to_string(), release.clone());
                hub.last_update_check = Some(shared::iso8601_utc(now_unix()));
            }
            process::persist_hub_state(state)?;
            Ok(release)
        }
        Err(err) => match cached.filter(|release| release.download_url.is_some()) {
            Some(stale) => {
                eprintln!(
                    "[bento-hub] using cached release for {} after fetch error: {err}",
                    module.id
                );
                Ok(stale)
            }
            None => Err(err),
        },
    }
}

// ---------------------------------------------------------------------------
// Dashboard DTO
// ---------------------------------------------------------------------------

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ModuleView {
    pub id: String,
    pub name: String,
    pub repo: String,
    pub accent: String,
    pub description_en: String,
    pub description_ru: String,
    pub status: String,
    pub asset: String,
    pub installed: bool,
    pub exe_exists: bool,
    pub version: Option<String>,
    pub latest_version: Option<String>,
    pub has_update: bool,
    pub running: bool,
    pub enabled: bool,
    pub exe_path: Option<String>,
    pub size_bytes: u64,
    pub release_url: Option<String>,
    pub asset_size: Option<u64>,
    pub checked_at: Option<u64>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Dashboard {
    pub lang: String,
    pub modules: Vec<ModuleView>,
    pub active_count: u32,
    pub total_size_bytes: u64,
    pub last_update_check: Option<String>,
    pub bento_dir: String,
    pub hub_version: String,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct CheckResponse {
    pub dashboard: Dashboard,
    pub failures: Vec<CheckFailure>,
    pub fetched: u32,
    pub from_cache: u32,
}

pub fn build_dashboard(state: &AppState) -> HubResult<Dashboard> {
    let paths = BentoPaths::resolve()?;
    let installed = scan_installed(&paths)?;
    let hub = state.snapshot_hub()?;
    let running_images = process::list_running_images();

    let mut modules = Vec::with_capacity(OFFICIAL_MODULES.len());
    for spec in OFFICIAL_MODULES {
        let installed_entry = installed.get(spec.id);
        let managed = hub.managed_modules.get(spec.id);

        let (version, exe_path, exe_exists, size_bytes) = match installed_entry {
            Some(entry) => (
                Some(entry.manifest.version.clone()).filter(|v| !v.is_empty()),
                Some(entry.exe_path.to_string_lossy().into_owned()),
                entry.exe_exists,
                entry.size_bytes,
            ),
            None => (None, None, false, 0),
        };

        let exe_name = installed_entry
            .and_then(|entry| process::exe_name_from_path(&entry.exe_path).ok())
            .map(|name| name.to_ascii_lowercase());
        let running = installed_entry.is_some()
            && exe_exists
            && exe_name
                .as_ref()
                .map(|name| running_images.contains(name))
                .unwrap_or(false);

        let release = if spec.available() {
            hub.releases.get(spec.id)
        } else {
            None
        };
        let latest_version = release
            .map(|release| release.version.clone())
            .filter(|version| !version.is_empty());
        let has_update = installed_entry.is_some()
            && version
                .as_deref()
                .zip(latest_version.as_deref())
                .map(|(local, remote)| has_update(local, remote))
                .unwrap_or(false);

        modules.push(ModuleView {
            id: spec.id.to_string(),
            name: spec.name.to_string(),
            repo: spec.repo.to_string(),
            accent: spec.accent.to_string(),
            description_en: spec.description_en.to_string(),
            description_ru: spec.description_ru.to_string(),
            status: spec.status.as_str().to_string(),
            asset: spec.asset.to_string(),
            installed: installed_entry.is_some(),
            exe_exists,
            version,
            latest_version,
            has_update,
            running,
            enabled: installed_entry.is_some() && managed.map(|m| m.enabled).unwrap_or(false),
            exe_path,
            size_bytes,
            release_url: release.map(|release| release.html_url.clone()),
            asset_size: release.and_then(|release| release.asset_size),
            checked_at: release.map(|release| release.checked_at),
        });
    }

    let active_count = modules
        .iter()
        .filter(|module| module.installed && module.running)
        .count() as u32;
    let total_size_bytes = modules.iter().map(|module| module.size_bytes).sum();

    Ok(Dashboard {
        lang: shared::load_lang(),
        modules,
        active_count,
        total_size_bytes,
        last_update_check: hub.last_update_check.clone(),
        bento_dir: paths.root.to_string_lossy().into_owned(),
        hub_version: env!("CARGO_PKG_VERSION").to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_release_tags() {
        assert_eq!(normalize_version(" v0.1.2 "), "0.1.2");
        assert_eq!(normalize_version("V1.0.0"), "1.0.0");
        assert_eq!(normalize_version("0.2.0"), "0.2.0");
    }

    #[test]
    fn compares_semver_correctly() {
        assert!(has_update("0.1.0", "0.1.1"));
        assert!(has_update("0.1.9", "0.2.0"));
        assert!(has_update("0.9.9", "1.0.0"));
        assert!(!has_update("0.1.2", "0.1.2"));
        assert!(!has_update("0.2.0", "0.1.9"));
        assert!(!has_update("1.0.0", "1.0.0-rc.1"));
        assert!(has_update("1.0.0-rc.1", "1.0.0"));
        assert!(has_update("1.0.0-alpha.1", "1.0.0-alpha.2"));
        assert!(has_update("1.0.0-alpha.2", "1.0.0-alpha.10"));
        assert!(has_update("1.0.0-1", "1.0.0-alpha"));
        assert!(has_update("1.0.0-alpha", "1.0.0-alpha.1"));
        assert!(!has_update("not-a-version", "0.1.0"));
        assert!(compare_versions("v1.2.3+build.5", "1.2.3").is_some());
    }

    #[test]
    fn cache_ttl_is_ten_minutes() {
        let release = CachedRelease {
            checked_at: 10_000,
            ..CachedRelease::default()
        };
        assert!(is_cache_fresh(&release, 10_599));
        assert!(!is_cache_fresh(&release, 10_600));
        assert!(is_cache_fresh(&release, 9_000));
    }

    #[test]
    fn registry_ids_match_assets() {
        assert_eq!(OFFICIAL_MODULES.len(), 4);
        assert_eq!(find_module("bento-cleaner").unwrap().asset, "bento-cleaner.exe");
        assert_eq!(find_module("bento-drop").unwrap().accent, "#7AA2F7");
        assert!(!find_module("bento-decode").unwrap().available());
        assert!(!find_module("bento-shell").unwrap().available());
        assert!(find_module("_shared").is_none());
    }
}
