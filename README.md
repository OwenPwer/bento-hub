# Bento Hub

Control center for the **Bento Suite** by OwenPers (GitHub `OwenPwer`). Bento Hub is a small Windows 10/11 desktop app that installs, updates, starts and stops the official Bento modules from one quiet tray window.

Built with **Rust + Tauri v2** and **Vanilla TypeScript / HTML / CSS** (no UI framework).

## Modules

| Module | Repository | Status | Accent |
| --- | --- | --- | --- |
| Bento Cleaner | `OwenPwer/bento-cleaner` | Available | `#73DACA` |
| Bento Drop | `OwenPwer/bento-drop` | Available | `#7AA2F7` |
| Bento Decode | `OwenPwer/bento-decode` | Coming soon | `#BB9AF7` |
| Bento Shell | `OwenPwer/bento-shell` | Coming soon | `#E0AF68` |

## Features

- **Main window (780×500, frameless, transparent):** Bento Pulse indicator, active module badge, *Check Updates*, EN/RU switch, minimize to tray.
- **Module cards:** description, version capsule (amber *Update available* badge), background toggle, *Open*, *Update*, remove with confirmation, and an install button that turns into a live progress bar.
- **Footer strip:** *Launch Bento Hub with Windows* autostart switch, *Bento Folder* shortcut and total installed size.
- **Tray popup (236×310):** installed modules with green/gray running dots (click opens the module), *Open Bento Hub*, *Bento Folder*, *Quit*.
- **Zero-NSIS module installation:** streams the standalone `<module>.exe` asset from GitHub Releases into `%LOCALAPPDATA%\Bento\<id>\<id>.exe.part`, then atomically renames it to `<id>.exe`, writes `manifest.json` and starts `<id>.exe --hub-mode`.
- **Background lifecycle:** Hub launches modules with `--hub-mode`, forwards *Open* as `--hub-mode --show`, stops them with `taskkill /F /T`, restores enabled modules on launch and stops them on quit (preferences preserved).
- **Release cache:** GitHub `releases/latest` responses are cached for 10 minutes in memory and in `hub_state.json`; versions are compared with SemVer.
- **English / Russian UI** stored in `%LOCALAPPDATA%\Bento\_shared\settings.json`; both windows update instantly.
- **Soft Bento design system:** `#121419` base, `#1A1D26` cards, concentric radii (14/9/6), inset highlights, 130 ms `cubic-bezier(0.2, 0, 0, 1)` motion.

## Data layout

```
%LOCALAPPDATA%\Bento\
├─ _shared\settings.json      # {"language":"en"|"ru"} — shared, never removed by uninstall
├─ _shared\hub.json           # module-shared data
├─ bento-hub\hub_state.json   # managed modules, cached releases, last check
├─ bento-hub\manifest.json    # Hub's own manifest
├─ bento-cleaner\bento-cleaner.exe + manifest.json
└─ bento-drop\bento-drop.exe + manifest.json
```

A module manifest contains `id`, `name`, `version`, `author`, `description`, `exe_path` and `supports_hub`. Hub scans `%LOCALAPPDATA%\Bento\*\manifest.json` to discover installed modules.

## Project structure

```
bento-hub/
├─ index.html                 # single Vite entry (views chosen by window label)
├─ src/
│  ├─ main.ts                 # boots "main" or "menu" view
│  ├─ api.ts                  # typed invoke/event wrappers
│  ├─ types.ts                # DTOs shared with Rust (camelCase)
│  ├─ i18n.ts                 # EN/RU strings + localized error codes
│  ├─ icons.ts                # inline SVG icon set
│  ├─ util.ts                 # escaping + accent CSS variables
│  ├─ main-view.ts            # dashboard, modals, toasts, progress
│  ├─ menu-view.ts            # tray popup
│  └─ styles.css              # Soft Bento design system
└─ src-tauri/
   ├─ tauri.conf.json         # windows, NSIS bundle, identifier
   ├─ capabilities/default.json
   └─ src/
      ├─ main.rs              # Windows subsystem entry
      ├─ lib.rs               # setup, tray, window events, commands
      ├─ shared.rs            # paths, atomic JSON, language, errors
      ├─ registry.rs          # module catalog, manifests, GitHub checks, SemVer
      ├─ process.rs           # HubState, --hub-mode process orchestration
      └─ installer.rs         # streaming install/update/uninstall
```

## Development

Requirements: Windows 10/11 with WebView2, Rust (MSVC toolchain), Node.js 20+.

```powershell
npm install
npm run tauri dev
```

## Build

```powershell
npm run build                      # tsc + vite build -> dist/
cd src-tauri; cargo check; cargo test
cd ..; npx tauri build             # NSIS installer + release exe in src-tauri/target/release
npx tauri build --no-bundle        # release exe only (embeds dist/)
```

## Backend commands

| Command | Purpose |
| --- | --- |
| `get_dashboard` | Module list, versions, running/enabled flags, totals |
| `check_updates` | Cached GitHub release check for available modules |
| `set_language` | Saves language and emits `language-changed` to both windows |
| `set_module_enabled` | Starts (`--hub-mode`) or stops a module |
| `open_module` | Starts/forwards `--hub-mode --show` |
| `install_module` | Downloads, atomic replace, manifest update, launch |
| `uninstall_module` | Stops module and removes only its own folder |
| `open_bento_folder` | Opens `%LOCALAPPDATA%\Bento` in Explorer |
| `show_main_window_cmd` / `quit_hub` | Tray menu helpers |

Events: `download-progress` (`{ id, pct }`), `language-changed` (`{ language }`), `state-changed`, `refresh-menu`.

Backend errors serialize as `"ERR_CODE|technical detail"`; the frontend maps every `ERR_*` code to a localized message and never shows raw details.

## Notes

- Update checks use `https://api.github.com/repos/<repo>/releases/latest` with `User-Agent: Bento-Hub` and `Accept: application/vnd.github+json`, because the HTML `releases/latest` page does not expose asset URLs or a machine-readable version.
- GitHub's unauthenticated rate limit (60 requests/hour) is reported as a localized `ERR_RATE_LIMIT` message; cached releases remain usable.
- Module processes are always spawned with `CREATE_NO_WINDOW` (0x08000000); `tasklist`/`taskkill` likewise run hidden.
