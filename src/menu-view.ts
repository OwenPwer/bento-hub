import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import { api, onLanguageChanged, onRefreshMenu, onStateChanged } from "./api";
import { errorText, normalizeLang, t } from "./i18n";
import { icons, moduleIcon } from "./icons";
import type { Dashboard, Lang, ModuleView } from "./types";
import { accentStyle, esc, resolveLang } from "./util";

interface Notice {
  text: string;
  error: boolean;
}

interface MenuState {
  lang: Lang;
  dashboard: Dashboard | null;
  loadError: unknown;
  notice: Notice | null;
}

type Dict = ReturnType<typeof t>;

const NOTICE_MS = 4200;

/** Tray popup (236×310): installed modules, quick actions and Quit. */
export async function mountMenuView(root: HTMLElement): Promise<void> {
  const win = getCurrentWebviewWindow();
  const state: MenuState = { lang: "en", dashboard: null, loadError: null, notice: null };
  let noticeTimer: number | undefined;
  let refreshSeq = 0;
  let actionLock = false;

  function setNotice(text: string, error: boolean): void {
    state.notice = { text, error };
    if (noticeTimer !== undefined) {
      window.clearTimeout(noticeTimer);
    }
    noticeTimer = window.setTimeout(() => {
      noticeTimer = undefined;
      state.notice = null;
      render();
    }, NOTICE_MS);
    render();
  }

  async function refresh(): Promise<void> {
    const seq = ++refreshSeq;
    try {
      const dashboard = await api.getDashboard();
      if (seq !== refreshSeq) {
        return;
      }
      state.dashboard = dashboard;
      state.loadError = null;
      state.lang = resolveLang(dashboard, state.lang);
      render();
    } catch (err) {
      if (seq !== refreshSeq) {
        return;
      }
      if (!state.dashboard) {
        state.loadError = err;
        render();
      }
    }
  }

  function renderModuleRow(module: ModuleView, dict: Dict): string {
    const hint = dict.menuModuleHint(module.name, module.running);
    return `
      <button class="menu-module" type="button" data-action="module" data-id="${esc(module.id)}"
        style="${accentStyle(module.accent)}" title="${esc(hint)}" aria-label="${esc(hint)}">
        <span class="menu-module-icon">${moduleIcon(module.id)}</span>
        <span class="menu-module-name">${esc(module.name)}</span>
        <span class="menu-dot${module.running ? " is-on" : ""}"></span>
      </button>`;
  }

  function render(): void {
    const dict = t(state.lang);
    const board = state.dashboard;
    const installed = board ? board.modules.filter((module) => module.installed) : [];

    let statusText: string;
    let statusError = false;
    if (board) {
      statusText = dict.menuStatus(board.activeCount, installed.length);
    } else if (state.loadError) {
      statusText = errorText(state.lang, state.loadError);
      statusError = true;
    } else {
      statusText = "…";
    }
    if (state.notice) {
      statusText = state.notice.text;
      statusError = state.notice.error;
    }

    let listHtml: string;
    if (installed.length > 0) {
      listHtml = installed.map((module) => renderModuleRow(module, dict)).join("");
    } else if (board) {
      listHtml = `
        <div class="menu-empty">
          <span class="menu-empty-icon">${icons.hub}</span>
          <span class="menu-empty-title">${esc(dict.menuEmptyTitle)}</span>
          <span class="menu-empty-sub">${esc(dict.menuEmptySub)}</span>
        </div>`;
    } else if (state.loadError) {
      listHtml = `
        <div class="menu-empty">
          <span class="menu-empty-icon is-error">${icons.alertTriangle}</span>
          <span class="menu-empty-title">${esc(dict.loadErrorTitle)}</span>
          <button class="menu-retry" type="button" data-action="retry">${icons.refresh}<span>${esc(dict.retry)}</span></button>
        </div>`;
    } else {
      listHtml = `
        <div class="menu-skeleton" aria-hidden="true">
          <div class="skeleton-line skeleton-line--row"></div>
          <div class="skeleton-line skeleton-line--row"></div>
        </div>`;
    }

    root.innerHTML = `
      <div class="bento-window menu-window">
        <header class="menu-head">
          <div class="menu-title-row">
            <span class="menu-logo">${icons.hub}</span>
            <span class="menu-title">Bento Hub</span>
          </div>
          <div class="menu-status${statusError ? " is-error" : ""}" role="status">${esc(statusText)}</div>
        </header>
        <div class="menu-list">${listHtml}</div>
        <footer class="menu-foot">
          <div class="menu-divider"></div>
          <button class="menu-item" type="button" data-action="open-hub" data-focus="menu-open-hub">
            ${icons.hub}<span>${esc(dict.menuOpenHub)}</span>
          </button>
          <button class="menu-item" type="button" data-action="folder" data-focus="menu-folder">
            ${icons.folder}<span>${esc(dict.menuFolder)}</span><span class="menu-ext">${icons.arrowUpRight}</span>
          </button>
          <button class="menu-item menu-item--danger" type="button" data-action="quit" data-focus="menu-quit">
            ${icons.power}<span>${esc(dict.menuQuit)}</span>
          </button>
        </footer>
      </div>`;
  }

  async function runAction(
    action: () => Promise<void>,
    options: { lockMs?: number; refreshAfter?: boolean } = {},
  ): Promise<void> {
    if (actionLock) {
      return;
    }
    actionLock = true;
    try {
      await action();
      if (options.refreshAfter) {
        await refresh();
      }
    } catch (err) {
      setNotice(errorText(state.lang, err), true);
    } finally {
      const lockMs = options.lockMs ?? 450;
      if (lockMs > 0) {
        window.setTimeout(() => {
          actionLock = false;
        }, lockMs);
      }
    }
  }

  root.addEventListener("click", (event) => {
    const target = (event.target as HTMLElement).closest<HTMLElement>("[data-action]");
    if (!target) {
      return;
    }
    const id = target.dataset.id ?? "";
    switch (target.dataset.action) {
      case "module": {
        if (!id) {
          return;
        }
        void runAction(async () => {
          const dashboard = await api.openModule(id);
          state.dashboard = dashboard;
          state.lang = resolveLang(dashboard, state.lang);
          render();
        });
        break;
      }
      case "open-hub":
        void runAction(() => api.showMainWindow());
        break;
      case "folder":
        void runAction(() => api.openBentoFolder());
        break;
      case "quit":
        void runAction(() => api.quitHub(), { lockMs: 0 });
        break;
      case "retry":
        void runAction(() => refresh());
        break;
      default:
        break;
    }
  });

  window.addEventListener("keydown", (event) => {
    if (event.key === "Escape") {
      void win.hide().catch(() => undefined);
    }
  });

  window.addEventListener("focus", () => {
    void refresh();
  });

  await Promise.all([
    onRefreshMenu(() => {
      void refresh();
    }),
    onStateChanged(() => {
      void refresh();
    }),
    onLanguageChanged((payload) => {
      const lang = normalizeLang(payload?.language);
      state.lang = lang;
      if (state.dashboard) {
        state.dashboard = { ...state.dashboard, lang };
      }
      render();
    }),
  ]);

  render();
  await refresh();
}
