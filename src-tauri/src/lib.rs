//! Bento Hub — Tauri assembly, commands, tray icon and window lifecycle.

mod installer;
mod process;
mod registry;
mod shared;

use process::AppState;
use registry::{CheckResponse, Dashboard};
use shared::{BentoPaths, HubError, HubResult, ERR_FOLDER};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{
    AppHandle, Emitter, Manager, PhysicalPosition, State, WindowEvent,
};

const MENU_WIDTH: f64 = 236.0;
const MENU_HEIGHT: f64 = 310.0;
const TRAY_ID: &str = "bento-hub-tray";

fn emit_state_changed(app: &AppHandle) {
    let _ = app.emit("state-changed", ());
}

// ---------------------------------------------------------------------------
// Tray & windows
// ---------------------------------------------------------------------------

fn show_main_window(app: &AppHandle) {
    if let Some(menu) = app.get_webview_window("menu") {
        let _ = menu.hide();
    }
    if let Some(main) = app.get_webview_window("main") {
        let _ = main.unminimize();
        let _ = main.show();
        let _ = main.set_focus();
    }
}

/// Shows the tray menu above / below the cursor, clamped to the monitor work area.
fn toggle_menu_window(app: &AppHandle, cursor: PhysicalPosition<f64>) {
    let Some(menu) = app.get_webview_window("menu") else {
        return;
    };
    if menu.is_visible().unwrap_or(false) {
        let _ = menu.hide();
        return;
    }

    let monitor = menu
        .monitor_from_point(cursor.x, cursor.y)
        .ok()
        .flatten()
        .or_else(|| menu.primary_monitor().ok().flatten());
    let scale = monitor
        .as_ref()
        .map(|m| m.scale_factor())
        .unwrap_or_else(|| menu.scale_factor().unwrap_or(1.0));
    let menu_w = (MENU_WIDTH * scale).round() as i32;
    let menu_h = (MENU_HEIGHT * scale).round() as i32;
    let margin = (8.0 * scale).round() as i32;

    let (left, top, right, bottom) = match monitor.as_ref() {
        Some(monitor) => {
            let area = monitor.work_area();
            (
                area.position.x,
                area.position.y,
                area.position.x + area.size.width as i32,
                area.position.y + area.size.height as i32,
            )
        }
        None => (0, 0, 1920, 1080),
    };

    let cursor_x = cursor.x.round() as i32;
    let cursor_y = cursor.y.round() as i32;
    let min_x = left + margin;
    let max_x = (right - menu_w - margin).max(min_x);
    let min_y = top + margin;
    let max_y = (bottom - menu_h - margin).max(min_y);

    // The menu's right edge sits just to the right of the tray cursor, like a
    // native Windows 11 tray flyout.
    let x = (cursor_x + margin - menu_w).clamp(min_x, max_x);
    let y = if cursor_y > top + (bottom - top) / 2 {
        (cursor_y - menu_h - margin).clamp(min_y, max_y)
    } else {
        (cursor_y + margin).clamp(min_y, max_y)
    };

    let _ = menu.set_position(PhysicalPosition::new(x, y));
    let _ = app.emit_to("menu", "refresh-menu", ());
    let _ = menu.show();
    let _ = menu.set_focus();
}

fn setup_tray(app: &AppHandle) -> tauri::Result<()> {
    let Some(icon) = app.default_window_icon().cloned() else {
        eprintln!("[bento-hub] default window icon is unavailable; tray icon was not created");
        return Ok(());
    };

    TrayIconBuilder::with_id(TRAY_ID)
        .icon(icon)
        .tooltip("Bento Hub")
        .show_menu_on_left_click(false)
        .on_tray_icon_event(|tray, event| {
            let TrayIconEvent::Click {
                button,
                button_state: MouseButtonState::Up,
                position,
                ..
            } = event
            else {
                return;
            };
            let app = tray.app_handle();
            match button {
                MouseButton::Left => show_main_window(app),
                MouseButton::Right => toggle_menu_window(app, position),
                _ => {}
            }
        })
        .build(app)?;
    Ok(())
}

fn setup_window_events(app: &tauri::App) -> tauri::Result<()> {
    if let Some(main) = app.get_webview_window("main") {
        let main_window = main.clone();
        main.on_window_event(move |event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                // The X button is not shown, but Alt+F4 / system close still
                // minimizes Hub into the tray instead of quitting.
                api.prevent_close();
                let _ = main_window.hide();
            }
        });
    }

    if let Some(menu) = app.get_webview_window("menu") {
        let menu_window = menu.clone();
        menu.on_window_event(move |event| {
            if let WindowEvent::Focused(false) = event {
                let _ = menu_window.hide();
            }
        });
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Tauri commands
// ---------------------------------------------------------------------------

#[tauri::command]
fn get_dashboard(state: State<'_, AppState>) -> HubResult<Dashboard> {
    registry::build_dashboard(state.inner())
}

#[tauri::command]
async fn check_updates(
    state: State<'_, AppState>,
) -> HubResult<CheckResponse> {
    let report = registry::check_updates(state.inner()).await?;
    let dashboard = registry::build_dashboard(state.inner())?;
    Ok(CheckResponse {
        dashboard,
        failures: report.failures,
        fetched: report.fetched,
        from_cache: report.from_cache,
    })
}

#[tauri::command]
fn set_language(app: AppHandle, lang: String) -> HubResult<()> {
    shared::save_lang(&app, &lang)
}

#[tauri::command]
fn set_module_enabled(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    enabled: bool,
) -> HubResult<Dashboard> {
    process::set_module_enabled(state.inner(), &id, enabled)?;
    emit_state_changed(&app);
    registry::build_dashboard(state.inner())
}

#[tauri::command]
fn open_module(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> HubResult<Dashboard> {
    process::open_module(state.inner(), &id)?;
    emit_state_changed(&app);
    registry::build_dashboard(state.inner())
}

#[tauri::command]
async fn install_module(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> HubResult<Dashboard> {
    let result = installer::install_module(&app, state.inner(), &id).await;
    emit_state_changed(&app);
    result?;
    registry::build_dashboard(state.inner())
}

#[tauri::command]
fn uninstall_module(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> HubResult<Dashboard> {
    let result = installer::uninstall_module(state.inner(), &id);
    emit_state_changed(&app);
    result?;
    registry::build_dashboard(state.inner())
}

#[tauri::command]
fn open_bento_folder() -> HubResult<()> {
    let paths = BentoPaths::resolve()?;
    std::fs::create_dir_all(&paths.root)
        .map_err(|err| HubError::io(ERR_FOLDER, "create Bento directory", err))?;

    #[cfg(windows)]
    {
        std::process::Command::new("explorer.exe")
            .arg(&paths.root)
            .spawn()
            .map_err(|err| HubError::io(ERR_FOLDER, "open Explorer", err))?;
        Ok(())
    }
    #[cfg(not(windows))]
    {
        Err(HubError::new(
            ERR_FOLDER,
            "Bento Hub supports Windows Explorer only",
        ))
    }
}

#[tauri::command]
fn show_main_window_cmd(app: AppHandle) {
    show_main_window(&app);
}

#[tauri::command]
fn quit_hub(app: AppHandle, state: State<'_, AppState>) {
    if let Some(menu) = app.get_webview_window("menu") {
        let _ = menu.hide();
    }
    if let Some(main) = app.get_webview_window("main") {
        let _ = main.hide();
    }

    // Stop all background modules enabled in Hub so nothing is left without a
    // tray icon. Their enabled flag is kept for the next Hub launch.
    for err in process::stop_enabled_before_quit(state.inner()) {
        eprintln!("[bento-hub] quit cleanup: {err}");
    }
    app.exit(0);
}

fn bootstrap_state() -> HubResult<AppState> {
    let paths = BentoPaths::resolve()?;
    paths.ensure_dirs()?;
    shared::ensure_hub_manifest(&paths)?;
    let hub_state = process::load_hub_state(&paths);
    let http = registry::build_http_client()?;
    Ok(AppState::new(hub_state, http))
}

pub fn run() {
    // Register state on the builder so it exists before any webview window is
    // created. Otherwise a fast first paint can call commands before `setup`
    // has managed `AppState`, and the boot requests fail with "state not managed".
    let state = match bootstrap_state() {
        Ok(state) => state,
        Err(err) => {
            eprintln!("[bento-hub] failed to initialize: {err}");
            std::process::exit(1);
        }
    };

    tauri::Builder::default()
        .manage(state)
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            show_main_window(app);
        }))
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec![]),
        ))
        .setup(|app| {
            setup_tray(app.handle())?;
            setup_window_events(app)?;

            let handle = app.handle().clone();
            std::thread::spawn(move || {
                let state = handle.state::<AppState>();
                let report = process::autostart_enabled_modules(state.inner());
                for err in report.errors {
                    eprintln!("[bento-hub] module autostart: {err}");
                }
                let _ = handle.emit("state-changed", ());
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_dashboard,
            check_updates,
            set_language,
            set_module_enabled,
            open_module,
            install_module,
            uninstall_module,
            open_bento_folder,
            show_main_window_cmd,
            quit_hub
        ])
        .run(tauri::generate_context!())
        .expect("error while running Bento Hub");
}
