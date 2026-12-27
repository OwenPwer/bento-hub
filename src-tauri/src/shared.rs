//! Shared Bento Suite storage: `%LOCALAPPDATA%\Bento\`.
//!
//! Owns the common paths, the shared language setting, Hub's own manifest
//! and the error type used by every Tauri command.

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, Runtime};

// Stable error codes. The frontend translates them into EN / RU messages.
pub const ERR_STATE: &str = "ERR_STATE";
pub const ERR_IO: &str = "ERR_IO";
pub const ERR_NETWORK: &str = "ERR_NETWORK";
pub const ERR_RATE_LIMIT: &str = "ERR_RATE_LIMIT";
pub const ERR_NO_RELEASE: &str = "ERR_NO_RELEASE";
pub const ERR_ASSET_MISSING: &str = "ERR_ASSET_MISSING";
pub const ERR_DOWNLOAD: &str = "ERR_DOWNLOAD";
pub const ERR_INSTALL: &str = "ERR_INSTALL";
pub const ERR_START: &str = "ERR_START";
pub const ERR_STOP: &str = "ERR_STOP";
pub const ERR_NOT_INSTALLED: &str = "ERR_NOT_INSTALLED";
pub const ERR_EXE_MISSING: &str = "ERR_EXE_MISSING";
pub const ERR_UNKNOWN_MODULE: &str = "ERR_UNKNOWN_MODULE";
pub const ERR_COMING_SOON: &str = "ERR_COMING_SOON";
pub const ERR_BUSY: &str = "ERR_BUSY";
pub const ERR_LANG: &str = "ERR_LANG";
pub const ERR_UNINSTALL: &str = "ERR_UNINSTALL";
pub const ERR_FOLDER: &str = "ERR_FOLDER";

static TMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Serializable command error. On the wire it looks like `ERR_CODE|technical detail`.
#[derive(Debug, Clone)]
pub struct HubError {
    pub code: &'static str,
    pub detail: String,
}

impl HubError {
    pub fn new(code: &'static str, detail: impl Into<String>) -> Self {
        Self {
            code,
            detail: detail.into(),
        }
    }

    pub fn io(code: &'static str, context: &str, err: impl std::fmt::Display) -> Self {
        Self::new(code, format!("{context}: {err}"))
    }
}

impl std::fmt::Display for HubError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} ({})", self.code, self.detail)
    }
}

impl std::error::Error for HubError {}

impl Serialize for HubError {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        let detail = self.detail.replace(['\r', '\n'], " ");
        serializer.serialize_str(&format!("{}|{}", self.code, detail))
    }
}

pub type HubResult<T> = Result<T, HubError>;

pub fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Formats a Unix timestamp as an ISO-8601 UTC string without extra dependencies.
pub fn iso8601_utc(epoch: u64) -> String {
    let days = (epoch / 86_400) as i64;
    let seconds = epoch % 86_400;
    let (hour, minute, second) = (seconds / 3600, (seconds % 3600) / 60, seconds % 60);

    // Howard Hinnant's civil-from-days algorithm.
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let mut year = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    if month <= 2 {
        year += 1;
    }

    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z")
}

/// All paths inside `%LOCALAPPDATA%\Bento\`.
#[derive(Clone, Debug)]
pub struct BentoPaths {
    pub root: PathBuf,
    pub shared_dir: PathBuf,
    pub settings: PathBuf,
    pub hub_dir: PathBuf,
    pub hub_state: PathBuf,
    pub hub_manifest: PathBuf,
}

impl BentoPaths {
    pub fn resolve() -> HubResult<Self> {
        let base = dirs::data_local_dir()
            .or_else(|| std::env::var_os("LOCALAPPDATA").map(PathBuf::from))
            .ok_or_else(|| HubError::new(ERR_IO, "cannot resolve LOCALAPPDATA"))?;
        let root = base.join("Bento");
        let shared_dir = root.join("_shared");
        let hub_dir = root.join("bento-hub");
        Ok(Self {
            settings: shared_dir.join("settings.json"),
            hub_state: hub_dir.join("hub_state.json"),
            hub_manifest: hub_dir.join("manifest.json"),
            hub_dir,
            shared_dir,
            root,
        })
    }

    pub fn ensure_dirs(&self) -> HubResult<()> {
        fs::create_dir_all(&self.shared_dir)
            .map_err(|e| HubError::io(ERR_IO, "create _shared directory", e))?;
        fs::create_dir_all(&self.hub_dir)
            .map_err(|e| HubError::io(ERR_IO, "create bento-hub directory", e))?;
        Ok(())
    }

    pub fn module_dir(&self, id: &str) -> PathBuf {
        self.root.join(id)
    }
}

pub fn read_json<T: DeserializeOwned>(path: &Path) -> Option<T> {
    let raw = fs::read_to_string(path).ok()?;
    let raw = raw.trim_start_matches('\u{feff}');
    serde_json::from_str(raw).ok()
}

pub fn write_bytes_atomic(path: &Path, bytes: &[u8]) -> HubResult<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| HubError::io(ERR_IO, "create parent directory", e))?;
    }

    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "bento".to_string());
    let unique = TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let tmp = path.with_file_name(format!(".{name}.{}.{unique}.tmp", std::process::id()));

    if let Err(err) = fs::write(&tmp, bytes) {
        let _ = fs::remove_file(&tmp);
        return Err(HubError::io(ERR_IO, "write temporary file", err));
    }

    if let Err(first_err) = fs::rename(&tmp, path) {
        // Windows can refuse to replace a file that another process is reading.
        if path.exists() {
            if let Err(remove_err) = fs::remove_file(path) {
                let _ = fs::remove_file(&tmp);
                return Err(HubError::io(
                    ERR_IO,
                    "replace existing file",
                    format!("{first_err}; {remove_err}"),
                ));
            }
            if let Err(second_err) = fs::rename(&tmp, path) {
                let _ = fs::remove_file(&tmp);
                return Err(HubError::io(ERR_IO, "replace file", second_err));
            }
        } else {
            let _ = fs::remove_file(&tmp);
            return Err(HubError::io(ERR_IO, "rename temporary file", first_err));
        }
    }
    Ok(())
}

pub fn write_json_atomic<T: Serialize>(path: &Path, value: &T) -> HubResult<()> {
    let mut bytes = serde_json::to_vec_pretty(value)
        .map_err(|e| HubError::io(ERR_IO, "serialize JSON", e))?;
    bytes.push(b'\n');
    write_bytes_atomic(path, &bytes)
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct SharedSettings {
    #[serde(default = "default_lang")]
    pub language: String,
}

fn default_lang() -> String {
    "en".to_string()
}

/// Reads the shared language. Missing or damaged settings fall back to English.
pub fn load_lang() -> String {
    let Ok(paths) = BentoPaths::resolve() else {
        return default_lang();
    };
    match read_json::<SharedSettings>(&paths.settings) {
        Some(settings) if settings.language.eq_ignore_ascii_case("ru") => "ru".to_string(),
        _ => default_lang(),
    }
}

pub fn normalize_lang(lang: &str) -> HubResult<&'static str> {
    match lang.trim().to_ascii_lowercase().as_str() {
        "en" => Ok("en"),
        "ru" => Ok("ru"),
        _ => Err(HubError::new(ERR_LANG, format!("unsupported language: {lang}"))),
    }
}

#[derive(Serialize, Clone)]
struct LanguageChanged {
    language: String,
}

/// Saves the language into `_shared\settings.json`, preserving any other keys,
/// then notifies both windows (`main` and `menu`).
pub fn save_lang<R: Runtime>(app: &AppHandle<R>, lang: &str) -> HubResult<()> {
    let lang = normalize_lang(lang)?;
    let paths = BentoPaths::resolve()?;
    paths.ensure_dirs()?;

    let mut value = fs::read_to_string(&paths.settings)
        .ok()
        .and_then(|raw| {
            serde_json::from_str::<Value>(raw.trim_start_matches('\u{feff}')).ok()
        })
        .filter(Value::is_object)
        .unwrap_or_else(|| json!({}));
    value["language"] = json!(lang);
    write_json_atomic(&paths.settings, &value)?;

    let _ = app.emit(
        "language-changed",
        LanguageChanged {
            language: lang.to_string(),
        },
    );
    Ok(())
}

/// Creates / refreshes Hub's own `manifest.json` on every launch.
pub fn ensure_hub_manifest(paths: &BentoPaths) -> HubResult<()> {
    paths.ensure_dirs()?;
    let exe = std::env::current_exe()
        .map_err(|e| HubError::io(ERR_IO, "resolve current executable", e))?;
    let manifest = json!({
        "id": "bento-hub",
        "name": "Bento Hub",
        "version": env!("CARGO_PKG_VERSION"),
        "author": "OwenPers",
        "description": "Control center for the Bento Suite",
        "exe_path": exe.to_string_lossy(),
        "supports_hub": true
    });
    write_json_atomic(&paths.hub_manifest, &manifest)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_iso_timestamp() {
        assert_eq!(iso8601_utc(0), "1970-01-01T00:00:00Z");
        assert_eq!(iso8601_utc(1_704_067_200), "2024-01-01T00:00:00Z");
    }

    #[test]
    fn validates_language() {
        assert_eq!(normalize_lang("RU").unwrap(), "ru");
        assert_eq!(normalize_lang(" en ").unwrap(), "en");
        assert!(normalize_lang("de").is_err());
    }
}
