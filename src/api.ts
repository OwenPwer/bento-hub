import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { disable, enable, isEnabled } from "@tauri-apps/plugin-autostart";
import type {
  CheckResponse,
  Dashboard,
  DownloadProgress,
  LanguageChanged,
} from "./types";

/** Typed wrappers around the Rust commands registered in `lib.rs`. */
export const api = {
  getDashboard: () => invoke<Dashboard>("get_dashboard"),
  checkUpdates: () => invoke<CheckResponse>("check_updates"),
  setLanguage: (lang: string) => invoke<void>("set_language", { lang }),
  setModuleEnabled: (id: string, enabled: boolean) =>
    invoke<Dashboard>("set_module_enabled", { id, enabled }),
  openModule: (id: string) => invoke<Dashboard>("open_module", { id }),
  installModule: (id: string) => invoke<Dashboard>("install_module", { id }),
  uninstallModule: (id: string) => invoke<Dashboard>("uninstall_module", { id }),
  openBentoFolder: () => invoke<void>("open_bento_folder"),
  showMainWindow: () => invoke<void>("show_main_window_cmd"),
  quitHub: () => invoke<void>("quit_hub"),
};

export const autostart = {
  isEnabled: () => isEnabled(),
  enable: () => enable(),
  disable: () => disable(),
};

export function onDownloadProgress(
  handler: (payload: DownloadProgress) => void,
): Promise<UnlistenFn> {
  return listen<DownloadProgress>("download-progress", (event) => handler(event.payload));
}

export function onLanguageChanged(
  handler: (payload: LanguageChanged) => void,
): Promise<UnlistenFn> {
  return listen<LanguageChanged>("language-changed", (event) => handler(event.payload));
}

export function onStateChanged(handler: () => void): Promise<UnlistenFn> {
  return listen("state-changed", () => handler());
}

export function onRefreshMenu(handler: () => void): Promise<UnlistenFn> {
  return listen("refresh-menu", () => handler());
}
