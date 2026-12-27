//! Zero-NSIS installer: streams standalone `.exe` assets from GitHub Releases
//! into `%LOCALAPPDATA%\Bento\<id>\`, updates manifests and uninstalls modules
//! without ever touching `_shared\`.

use crate::process::{self, AppState};
use crate::registry::{self, LocalManifest, RegistryModule};
use crate::shared::{
    self, BentoPaths, HubError, HubResult, ERR_ASSET_MISSING, ERR_BUSY, ERR_COMING_SOON,
    ERR_DOWNLOAD, ERR_INSTALL, ERR_NOT_INSTALLED, ERR_UNINSTALL, ERR_UNKNOWN_MODULE,
};
use futures_util::StreamExt;
use serde::Serialize;
use std::fs;
use std::path::Path;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Runtime};
use tokio::io::AsyncWriteExt;

const DOWNLOAD_TIMEOUT_SECS: u64 = 600;

#[derive(Serialize, Clone, Debug)]
struct DownloadProgress {
    id: String,
    pct: u8,
}

fn emit_progress<R: Runtime>(app: &AppHandle<R>, id: &str, pct: u8) {
    let _ = app.emit(
        "download-progress",
        DownloadProgress {
            id: id.to_string(),
            pct: pct.min(100),
        },
    );
}

fn progress_pct(received: u64, total: Option<u64>) -> u8 {
    match total {
        Some(total) if total > 0 => {
            (((received as u128) * 100 / (total as u128)).min(100)) as u8
        }
        _ => 0,
    }
}

/// Downloads `url` into `dest` in streaming chunks, emitting `download-progress`.
async fn download_to_part<R: Runtime>(
    app: &AppHandle<R>,
    state: &AppState,
    id: &str,
    url: &str,
    dest: &Path,
    expected_size: Option<u64>,
) -> HubResult<()> {
    emit_progress(app, id, 0);

    let response = state
        .http
        .get(url)
        .header(reqwest::header::USER_AGENT, "Bento-Hub")
        .header(reqwest::header::ACCEPT, "application/octet-stream")
        .timeout(Duration::from_secs(DOWNLOAD_TIMEOUT_SECS))
        .send()
        .await
        .map_err(|err| HubError::new(ERR_DOWNLOAD, format!("GET {url}: {err}")))?;

    if !response.status().is_success() {
        return Err(HubError::new(
            ERR_DOWNLOAD,
            format!("GET {url}: HTTP {}", response.status()),
        ));
    }

    let total = response
        .content_length()
        .or(expected_size)
        .filter(|size| *size > 0);
    let mut file = tokio::fs::File::create(dest)
        .await
        .map_err(|err| HubError::io(ERR_DOWNLOAD, "create .part file", err))?;

    let mut stream = response.bytes_stream();
    let mut received: u64 = 0;
    let mut last_pct: Option<u8> = Some(0);

    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|err| HubError::new(ERR_DOWNLOAD, format!("stream {url}: {err}")))?;
        file.write_all(&chunk)
            .await
            .map_err(|err| HubError::io(ERR_DOWNLOAD, "write .part file", err))?;
        received += chunk.len() as u64;

        let pct = progress_pct(received, total);
        if last_pct != Some(pct) {
            emit_progress(app, id, pct);
            last_pct = Some(pct);
        }
    }

    file.flush()
        .await
        .map_err(|err| HubError::io(ERR_DOWNLOAD, "flush .part file", err))?;
    file.sync_all()
        .await
        .map_err(|err| HubError::io(ERR_DOWNLOAD, "sync .part file", err))?;
    drop(file);

    if received == 0 {
        return Err(HubError::new(ERR_DOWNLOAD, "downloaded file is empty"));
    }
    if last_pct != Some(100) {
        emit_progress(app, id, 100);
    }
    Ok(())
}

async fn replace_with_part(part: &Path, dest: &Path) -> HubResult<()> {
    if let Err(first_err) = tokio::fs::rename(part, dest).await {
        // On Windows a rename over an existing executable can fail if a scanner
        // or Explorer still holds a handle. The module process is already stopped.
        if tokio::fs::try_exists(dest).await.unwrap_or(false) {
            tokio::fs::remove_file(dest).await.map_err(|err| {
                HubError::io(ERR_INSTALL, "remove old executable", format!("{first_err}; {err}"))
            })?;
            tokio::fs::rename(part, dest)
                .await
                .map_err(|err| HubError::io(ERR_INSTALL, "rename .part to .exe", err))?;
        } else {
            return Err(HubError::io(ERR_INSTALL, "rename .part to .exe", first_err));
        }
    }
    Ok(())
}

async fn install_inner<R: Runtime>(
    app: &AppHandle<R>,
    state: &AppState,
    module: &RegistryModule,
) -> HubResult<()> {
    let id = module.id;
    let paths = BentoPaths::resolve()?;
    let module_dir = paths.module_dir(id);
    tokio::fs::create_dir_all(&module_dir)
        .await
        .map_err(|err| HubError::io(ERR_INSTALL, "create module directory", err))?;

    // 1. A running executable cannot be replaced: stop it first.
    process::stop_module(state, id)?;

    // 2. Resolve the release asset from GitHub (or the fresh 10-minute cache).
    let release = registry::release_for_install(state, module).await?;
    let download_url = release.download_url.clone().ok_or_else(|| {
        HubError::new(
            ERR_ASSET_MISSING,
            format!("asset {} not found in {}", module.asset, release.html_url),
        )
    })?;

    // 3. Stream into `<id>.exe.part`.
    let part = module_dir.join(format!("{id}.exe.part"));
    let final_exe = module_dir.join(format!("{id}.exe"));
    if let Err(err) = download_to_part(
        app,
        state,
        id,
        &download_url,
        &part,
        release.asset_size,
    )
    .await
    {
        let _ = tokio::fs::remove_file(&part).await;
        return Err(err);
    }

    // 4. Atomically promote the finished download and refresh the manifest.
    if let Err(err) = replace_with_part(&part, &final_exe).await {
        let _ = tokio::fs::remove_file(&part).await;
        return Err(err);
    }

    let manifest = LocalManifest {
        id: id.to_string(),
        name: module.name.to_string(),
        version: release.version.clone(),
        author: "OwenPers".to_string(),
        description: module.description_en.to_string(),
        exe_path: final_exe.to_string_lossy().into_owned(),
        supports_hub: true,
    };
    let manifest_path = module_dir.join("manifest.json");
    if let Err(err) = shared::write_json_atomic(&manifest_path, &manifest) {
        return Err(HubError::new(
            ERR_INSTALL,
            format!("write manifest {}: {}", manifest_path.display(), err.detail),
        ));
    }

    // 5. Launch in background mode. This also marks the module enabled.
    process::start_module(state, id, false)?;
    Ok(())
}

/// Installs or updates a module. Concurrent installs of the same module are rejected.
pub async fn install_module<R: Runtime>(
    app: &AppHandle<R>,
    state: &AppState,
    id: &str,
) -> HubResult<()> {
    let module = registry::find_module(id)
        .ok_or_else(|| HubError::new(ERR_UNKNOWN_MODULE, format!("unknown module: {id}")))?;
    if !module.available() {
        return Err(HubError::new(
            ERR_COMING_SOON,
            format!("module {id} is not released yet"),
        ));
    }

    {
        let mut installing = state.lock_installing()?;
        if !installing.insert(id.to_string()) {
            return Err(HubError::new(
                ERR_BUSY,
                format!("module {id} is already being installed"),
            ));
        }
    }

    let result = install_inner(app, state, module).await;

    if let Ok(mut installing) = state.lock_installing() {
        installing.remove(id);
    }
    result
}

fn is_safe_module_id(id: &str) -> bool {
    !id.is_empty()
        && id != "bento-hub"
        && !id.starts_with('_')
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// Stops the module, deletes `%LOCALAPPDATA%\Bento\<id>\` and clears its managed
/// state. `_shared\` is never touched.
pub fn uninstall_module(state: &AppState, id: &str) -> HubResult<()> {
    let module = registry::find_module(id)
        .ok_or_else(|| HubError::new(ERR_UNKNOWN_MODULE, format!("unknown module: {id}")))?;
    if !module.available() {
        return Err(HubError::new(ERR_COMING_SOON, format!("module {id} has no release")));
    }
    if !is_safe_module_id(id) {
        return Err(HubError::new(ERR_UNINSTALL, format!("unsafe module id: {id}")));
    }

    let paths = BentoPaths::resolve()?;
    paths.ensure_dirs()?;
    let installed = registry::scan_installed(&paths)?;
    if !installed.contains_key(id) {
        return Err(HubError::new(
            ERR_NOT_INSTALLED,
            format!("module {id} is not installed"),
        ));
    }

    process::stop_module(state, id)?;

    let target = paths.root.join(id);
    let safe_target = target.parent() == Some(paths.root.as_path())
        && target.file_name().and_then(|name| name.to_str()) == Some(id);
    if !safe_target {
        return Err(HubError::new(
            ERR_UNINSTALL,
            format!("refusing to remove unexpected path: {}", target.display()),
        ));
    }

    if target.exists() {
        fs::remove_dir_all(&target)
            .map_err(|err| HubError::io(ERR_UNINSTALL, "remove module directory", err))?;
    }

    {
        let mut hub = state.lock_hub()?;
        hub.managed_modules.remove(id);
    }
    process::persist_hub_state(state)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn computes_progress_percent() {
        assert_eq!(progress_pct(0, Some(100)), 0);
        assert_eq!(progress_pct(50, Some(100)), 50);
        assert_eq!(progress_pct(200, Some(100)), 100);
        assert_eq!(progress_pct(50, None), 0);
        assert_eq!(progress_pct(50, Some(0)), 0);
    }

    #[test]
    fn module_ids_are_safe_path_segments() {
        for module in registry::OFFICIAL_MODULES {
            assert!(is_safe_module_id(module.id));
        }
        assert!(!is_safe_module_id("_shared"));
        assert!(!is_safe_module_id(".."));
        assert!(!is_safe_module_id("bento-hub"));
        assert!(!is_safe_module_id("a/b"));
    }
}
