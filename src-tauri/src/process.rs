//! Process orchestration, persistent Hub state and `--hub-mode` lifecycle.

use crate::registry;
use crate::shared::{
    self, BentoPaths, HubError, HubResult, ERR_COMING_SOON, ERR_EXE_MISSING,
    ERR_NOT_INSTALLED, ERR_START, ERR_STATE, ERR_STOP, ERR_UNKNOWN_MODULE,
};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::process::Command;
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

/// Hides console windows for every child process spawned by Hub.
pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct ManagedModule {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub auto_start: bool,
}

/// Release metadata cached for 10 minutes (in memory and in `hub_state.json`).
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct CachedRelease {
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub tag_name: String,
    #[serde(default)]
    pub html_url: String,
    #[serde(default)]
    pub download_url: Option<String>,
    #[serde(default)]
    pub asset_size: Option<u64>,
    #[serde(default)]
    pub published_at: Option<String>,
    #[serde(default)]
    pub checked_at: u64,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct HubState {
    #[serde(default)]
    pub managed_modules: HashMap<String, ManagedModule>,
    #[serde(default)]
    pub last_update_check: Option<String>,
    #[serde(default)]
    pub releases: HashMap<String, CachedRelease>,
}

/// Managed Tauri state shared by all commands.
pub struct AppState {
    pub hub: Mutex<HubState>,
    pub installing: Mutex<HashSet<String>>,
    pub http: reqwest::Client,
}

impl AppState {
    pub fn new(hub: HubState, http: reqwest::Client) -> Self {
        Self {
            hub: Mutex::new(hub),
            installing: Mutex::new(HashSet::new()),
            http,
        }
    }

    pub fn lock_hub(&self) -> HubResult<MutexGuard<'_, HubState>> {
        self.hub
            .lock()
            .map_err(|_| HubError::new(ERR_STATE, "hub state mutex is poisoned"))
    }

    pub fn lock_installing(&self) -> HubResult<MutexGuard<'_, HashSet<String>>> {
        self.installing
            .lock()
            .map_err(|_| HubError::new(ERR_STATE, "installer mutex is poisoned"))
    }

    pub fn snapshot_hub(&self) -> HubResult<HubState> {
        Ok(self.lock_hub()?.clone())
    }
}

pub fn load_hub_state(paths: &BentoPaths) -> HubState {
    shared::read_json::<HubState>(&paths.hub_state).unwrap_or_default()
}

pub fn persist_hub_state(state: &AppState) -> HubResult<()> {
    let snapshot = state.snapshot_hub()?;
    let paths = BentoPaths::resolve()?;
    paths.ensure_dirs()?;
    shared::write_json_atomic(&paths.hub_state, &snapshot)
}

fn configure_hidden(cmd: &mut Command) {
    #[cfg(windows)]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    #[cfg(not(windows))]
    {
        let _ = cmd;
    }
}

fn hidden_command(program: &str) -> Command {
    let mut cmd = Command::new(program);
    configure_hidden(&mut cmd);
    cmd
}

pub fn parse_tasklist_csv(output: &str) -> HashSet<String> {
    let mut images = HashSet::new();
    for raw_line in output.lines() {
        let line = raw_line.trim().trim_start_matches('\u{feff}');
        let Some(rest) = line.strip_prefix('"') else {
            continue;
        };
        let Some(end) = rest.find('"') else {
            continue;
        };
        let name = rest[..end].trim().to_ascii_lowercase();
        if !name.is_empty() {
            images.insert(name);
        }
    }
    images
}

/// Returns lower-cased image names currently visible to `tasklist /FO CSV /NH`.
pub fn list_running_images() -> HashSet<String> {
    match hidden_command("tasklist")
        .args(["/FO", "CSV", "/NH"])
        .output()
    {
        Ok(output) if output.status.success() => {
            parse_tasklist_csv(&String::from_utf8_lossy(&output.stdout))
        }
        Ok(output) => {
            eprintln!(
                "[bento-hub] tasklist exited with {}: {}",
                output.status,
                String::from_utf8_lossy(&output.stderr).trim()
            );
            HashSet::new()
        }
        Err(err) => {
            eprintln!("[bento-hub] failed to run tasklist: {err}");
            HashSet::new()
        }
    }
}

pub fn is_process_running(exe_name: &str) -> bool {
    list_running_images().contains(&exe_name.to_ascii_lowercase())
}

pub fn exe_name_from_path(path: &Path) -> HubResult<String> {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .filter(|name| !name.is_empty())
        .ok_or_else(|| HubError::new(ERR_EXE_MISSING, format!("invalid exe path: {}", path.display())))
}

fn fallback_exe_name(id: &str) -> String {
    format!("{id}.exe")
}

fn wait_for_process(exe_name: &str, expected_running: bool, timeout: Duration) -> bool {
    let started = Instant::now();
    loop {
        if is_process_running(exe_name) == expected_running {
            return true;
        }
        if started.elapsed() >= timeout {
            return false;
        }
        std::thread::sleep(Duration::from_millis(30));
    }
}

/// Spawns `<exe_path> --hub-mode [--show]` without a console window.
fn spawn_module_process(exe_path: &Path, show: bool) -> HubResult<()> {
    if !exe_path.is_file() {
        return Err(HubError::new(
            ERR_EXE_MISSING,
            format!("executable not found: {}", exe_path.display()),
        ));
    }

    let mut cmd = Command::new(exe_path);
    cmd.arg("--hub-mode");
    if show {
        cmd.arg("--show");
    }
    if let Some(parent) = exe_path.parent() {
        cmd.current_dir(parent);
    }
    configure_hidden(&mut cmd);

    cmd.spawn()
        .map(|_| ())
        .map_err(|e| HubError::io(ERR_START, "spawn module process", e))
}

/// Kills every process with the given image name (`taskkill /IM ... /F /T`).
pub fn stop_process_by_name(exe_name: &str, timeout: Duration) -> HubResult<()> {
    if !is_process_running(exe_name) {
        return Ok(());
    }

    let output = hidden_command("taskkill")
        .args(["/IM", exe_name, "/F", "/T"])
        .output()
        .map_err(|e| HubError::io(ERR_STOP, "run taskkill", e))?;

    if wait_for_process(exe_name, false, timeout) {
        return Ok(());
    }

    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    Err(HubError::new(
        ERR_STOP,
        format!(
            "process {exe_name} is still running (taskkill status {}, {stderr})",
            output.status
        ),
    ))
}

fn set_enabled_pref(state: &AppState, id: &str, enabled: bool) -> HubResult<()> {
    {
        let mut hub = state.lock_hub()?;
        hub.managed_modules.insert(
            id.to_string(),
            ManagedModule {
                enabled,
                auto_start: enabled,
            },
        );
    }
    persist_hub_state(state)
}

/// Starts a module in the background (`--hub-mode`) or asks its single-instance
/// handler to show the window (`--hub-mode --show`).
pub fn start_module(state: &AppState, id: &str, show: bool) -> HubResult<()> {
    let module = registry::find_module(id)
        .ok_or_else(|| HubError::new(ERR_UNKNOWN_MODULE, format!("unknown module: {id}")))?;
    if !module.available() {
        return Err(HubError::new(
            ERR_COMING_SOON,
            format!("module {id} is not released yet"),
        ));
    }

    let paths = BentoPaths::resolve()?;
    let installed = registry::scan_installed(&paths)?;
    let entry = installed.get(id).ok_or_else(|| {
        HubError::new(ERR_NOT_INSTALLED, format!("module {id} is not installed"))
    })?;
    let exe_path = entry.exe_path.clone();
    if !exe_path.is_file() {
        return Err(HubError::new(
            ERR_EXE_MISSING,
            format!("executable not found: {}", exe_path.display()),
        ));
    }
    let exe_name = exe_name_from_path(&exe_path)?;
    let already_running = is_process_running(&exe_name);

    if show || !already_running {
        spawn_module_process(&exe_path, show)?;
        if !wait_for_process(&exe_name, true, Duration::from_millis(1500)) {
            return Err(HubError::new(
                ERR_START,
                format!("{exe_name} exited before it became visible to tasklist"),
            ));
        }
    }

    set_enabled_pref(state, id, true)
}

/// Stops a module process and marks it disabled. Safe to call when the module
/// is already stopped; unknown ids are rejected.
pub fn stop_module(state: &AppState, id: &str) -> HubResult<()> {
    if registry::find_module(id).is_none() {
        return Err(HubError::new(
            ERR_UNKNOWN_MODULE,
            format!("unknown module: {id}"),
        ));
    }

    let exe_name = BentoPaths::resolve()
        .ok()
        .and_then(|paths| registry::scan_installed(&paths).ok())
        .and_then(|installed| installed.get(id).map(|entry| entry.exe_path.clone()))
        .and_then(|path| exe_name_from_path(&path).ok())
        .unwrap_or_else(|| fallback_exe_name(id));

    stop_process_by_name(&exe_name, Duration::from_millis(1800))?;
    set_enabled_pref(state, id, false)
}

pub fn set_module_enabled(state: &AppState, id: &str, enabled: bool) -> HubResult<()> {
    if registry::find_module(id).is_none() {
        return Err(HubError::new(
            ERR_UNKNOWN_MODULE,
            format!("unknown module: {id}"),
        ));
    }
    if enabled {
        start_module(state, id, false)
    } else {
        stop_module(state, id)
    }
}

pub fn open_module(state: &AppState, id: &str) -> HubResult<()> {
    start_module(state, id, true)
}

#[derive(Default)]
pub struct AutostartReport {
    pub started: usize,
    pub errors: Vec<HubError>,
}

/// Starts every installed module whose `managed_modules[id].enabled` is true.
pub fn autostart_enabled_modules(state: &AppState) -> AutostartReport {
    let mut report = AutostartReport::default();

    let paths = match BentoPaths::resolve() {
        Ok(paths) => paths,
        Err(err) => {
            report.errors.push(err);
            return report;
        }
    };
    let installed = match registry::scan_installed(&paths) {
        Ok(installed) => installed,
        Err(err) => {
            report.errors.push(err);
            return report;
        }
    };
    let snapshot = match state.snapshot_hub() {
        Ok(snapshot) => snapshot,
        Err(err) => {
            report.errors.push(err);
            return report;
        }
    };

    let mut enabled_ids: Vec<String> = snapshot
        .managed_modules
        .iter()
        .filter(|(_, managed)| managed.enabled)
        .map(|(id, _)| id.clone())
        .collect();
    enabled_ids.sort();

    for id in enabled_ids {
        let Some(module) = registry::find_module(&id) else {
            continue;
        };
        if !module.available() {
            continue;
        }
        let Some(entry) = installed.get(&id) else {
            continue;
        };
        if !entry.exe_path.is_file() {
            report.errors.push(HubError::new(
                ERR_EXE_MISSING,
                format!("autostart skipped, executable missing: {}", entry.exe_path.display()),
            ));
            continue;
        }
        let exe_name = match exe_name_from_path(&entry.exe_path) {
            Ok(name) => name,
            Err(err) => {
                report.errors.push(err);
                continue;
            }
        };
        if is_process_running(&exe_name) {
            continue;
        }
        match spawn_module_process(&entry.exe_path, false) {
            Ok(()) => {
                if wait_for_process(&exe_name, true, Duration::from_millis(1500)) {
                    report.started += 1;
                } else {
                    report.errors.push(HubError::new(
                        ERR_START,
                        format!("autostart failed for {id}: process did not stay running"),
                    ));
                }
            }
            Err(err) => report.errors.push(err),
        }
    }
    report
}

/// Stops every running module enabled in Hub before Hub exits. Preferences stay
/// intact so enabled modules are restored on the next Hub launch.
pub fn stop_enabled_before_quit(state: &AppState) -> Vec<HubError> {
    let mut errors = Vec::new();
    let snapshot = match state.snapshot_hub() {
        Ok(snapshot) => snapshot,
        Err(err) => {
            errors.push(err);
            return errors;
        }
    };
    let installed = BentoPaths::resolve()
        .ok()
        .and_then(|paths| registry::scan_installed(&paths).ok())
        .unwrap_or_default();

    let mut enabled_ids: Vec<String> = snapshot
        .managed_modules
        .iter()
        .filter(|(_, managed)| managed.enabled)
        .map(|(id, _)| id.clone())
        .collect();
    enabled_ids.sort();

    for id in enabled_ids {
        if registry::find_module(&id).is_none() {
            continue;
        }
        let exe_name = installed
            .get(&id)
            .and_then(|entry| exe_name_from_path(&entry.exe_path).ok())
            .unwrap_or_else(|| fallback_exe_name(&id));
        if let Err(err) = stop_process_by_name(&exe_name, Duration::from_millis(1800)) {
            errors.push(err);
        }
    }
    errors
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn create_no_window_flag_is_correct() {
        assert_eq!(CREATE_NO_WINDOW, 0x0800_0000);
    }

    #[test]
    fn parses_tasklist_csv_output() {
        let sample = "\"bento-drop.exe\",\"4242\",\"Console\",\"1\",\"12 345 K\"\r\n\"BENTO-CLEANER.EXE\",\"77\",\"Console\",\"1\",\"9 000 K\"\r\n\"chrome.exe\",\"1\",\"Console\",\"1\",\"1 K\"";
        let images = parse_tasklist_csv(sample);
        assert!(images.contains("bento-drop.exe"));
        assert!(images.contains("bento-cleaner.exe"));
        assert!(images.contains("chrome.exe"));
        assert_eq!(images.len(), 3);
    }

    #[test]
    fn ignores_tasklist_info_lines() {
        let images = parse_tasklist_csv("INFO: No tasks are running which match the specified criteria.\r\n");
        assert!(images.is_empty());
    }
}
