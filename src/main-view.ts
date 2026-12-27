import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import {
  api,
  autostart,
  onDownloadProgress,
  onLanguageChanged,
  onStateChanged,
} from "./api";
import { errorText, formatBytes, normalizeLang, t } from "./i18n";
import { icons, moduleIcon } from "./icons";
import type {
  CheckResponse,
  Dashboard,
  DownloadProgress,
  Lang,
  ModuleView,
} from "./types";
import { accentStyle, esc, resolveLang } from "./util";

const CACHE_TTL_SECS = 600;
const POLL_MS = 5000;
const TOAST_MS = 3800;
const TOAST_ERROR_MS = 5600;

type Dict = ReturnType<typeof t>;
type ToastKind = "success" | "error" | "info";
type PendingMode = "install" | "update";

interface Toast {
  id: number;
  kind: ToastKind;
  text: string;
}

interface ModalState {
  id: string;
  name: string;
  busy: boolean;
  error: string | null;
}

interface MainState {
  lang: Lang;
  dashboard: Dashboard | null;
  loadError: unknown;
  checking: boolean;
  pending: Record<string, PendingMode>;
  downloads: Record<string, number>;
  busy: Record<string, boolean>;
  autostart: boolean;
  autostartBusy: boolean;
  modal: ModalState | null;
  toasts: Toast[];
}

/** Main dashboard (780×500): module cards, autostart and folder footer, modals. */
export async function mountMainView(root: HTMLElement): Promise<void> {
  const win = getCurrentWebviewWindow();
  const state: MainState = {
    lang: "en",
    dashboard: null,
    loadError: null,
    checking: false,
    pending: {},
    downloads: {},
    busy: {},
    autostart: false,
    autostartBusy: false,
    modal: null,
    toasts: [],
  };
  let toastSeq = 0;
  let dashboardSig = "";
  let autoCheckStarted = false;
  let silentChecking = false;
  let refreshInFlight = false;
  let refreshQueued = false;
  let dragInFlight = false;

  // -------------------------------------------------------------------------
  // Rendering
  // -------------------------------------------------------------------------

  function render(focusOverride?: string | null): void {
    const active = document.activeElement as HTMLElement | null;
    const focusKey =
      focusOverride !== undefined ? focusOverride : (active?.dataset?.focus ?? null);
    root.innerHTML = template();
    if (focusKey) {
      const target = Array.from(root.querySelectorAll<HTMLElement>("[data-focus]")).find(
        (node) => node.dataset.focus === focusKey,
      );
      target?.focus({ preventScroll: true });
    }
    renderToasts();
  }

  function renderToasts(): void {
    const stack = root.querySelector<HTMLElement>(".toast-stack");
    if (!stack) {
      return;
    }
    stack.innerHTML = state.toasts
      .map((toast) => {
        const icon =
          toast.kind === "success"
            ? icons.checkCircle
            : toast.kind === "error"
              ? icons.alertCircle
              : icons.info;
        return `<div class="toast toast--${toast.kind}" data-toast-id="${toast.id}" role="${toast.kind === "error" ? "alert" : "status"}">${icon}<span>${esc(toast.text)}</span></div>`;
      })
      .join("");
  }

  function pushToast(kind: ToastKind, text: string): void {
    const id = ++toastSeq;
    state.toasts = [...state.toasts.slice(-3), { id, kind, text }];
    renderToasts();
    window.setTimeout(() => dismissToast(id), kind === "error" ? TOAST_ERROR_MS : TOAST_MS);
  }

  function dismissToast(id: number): void {
    if (!state.toasts.some((toast) => toast.id === id)) {
      return;
    }
    state.toasts = state.toasts.filter((toast) => toast.id !== id);
    renderToasts();
  }

  function template(): string {
    const dict = t(state.lang);
    const board = state.dashboard;
    let body: string;
    if (board) {
      body = `
        <main class="workspace">
          <div class="module-grid">${board.modules.map((module) => renderCard(module, dict)).join("")}</div>
        </main>
        ${renderFooter(board, dict)}`;
    } else if (state.loadError !== null) {
      body = `
        <main class="workspace workspace--center">
          <div class="error-panel bento-card" role="alert">
            <span class="error-icon">${icons.alertTriangle}</span>
            <h2 class="error-title">${esc(dict.loadErrorTitle)}</h2>
            <p class="error-text">${esc(errorText(state.lang, state.loadError))}</p>
            <button class="btn btn--primary" type="button" data-action="retry" data-focus="retry">${icons.refresh}<span>${esc(dict.retry)}</span></button>
          </div>
        </main>`;
    } else {
      body = `
        <main class="workspace">
          <div class="module-grid" aria-busy="true" aria-label="${esc(dict.loadingModules)}">${renderSkeletons()}</div>
        </main>`;
    }

    return `
      <div class="bento-window main-window">
        ${renderTitlebar(board, dict)}
        ${body}
        <div class="toast-stack" aria-live="polite"></div>
        ${state.modal ? renderModal(dict) : ""}
      </div>`;
  }

  function renderTitlebar(board: Dashboard | null, dict: Dict): string {
    const active = board?.activeCount ?? 0;
    const badge = board
      ? `<span class="active-badge${active > 0 ? " is-live" : ""}" title="${esc(dict.activeBadgeTitle(active))}">${esc(dict.activeBadge(active))}</span>`
      : "";
    const refreshLabel = state.checking ? dict.checking : dict.checkUpdates;
    return `
      <header class="titlebar">
        <div class="titlebar-left">
          <span class="pulse-dot" role="img" aria-label="${esc(dict.pulseLabel)}" title="${esc(dict.pulseLabel)}"></span>
          <span class="app-title">Bento Hub</span>
          ${badge}
        </div>
        <div class="titlebar-actions">
          <button class="tb-btn refresh-btn${state.checking ? " is-busy" : ""}" type="button"
            data-action="check" data-focus="refresh" ${!board ? "disabled" : ""}
            aria-disabled="${state.checking || !board}" aria-busy="${state.checking}"
            title="${esc(dict.checkUpdatesTooltip)}">
            <span class="refresh-icon">${icons.refresh}</span>
            <span>${esc(refreshLabel)}</span>
          </button>
          <div class="lang-switch" role="group" aria-label="${esc(dict.language)}">
            <button class="lang-btn${state.lang === "en" ? " is-active" : ""}" type="button"
              data-action="lang" data-lang="en" data-focus="lang-en" aria-pressed="${state.lang === "en"}">EN</button>
            <button class="lang-btn${state.lang === "ru" ? " is-active" : ""}" type="button"
              data-action="lang" data-lang="ru" data-focus="lang-ru" aria-pressed="${state.lang === "ru"}">RU</button>
          </div>
          <button class="tb-btn tb-btn--icon" type="button" data-action="minimize" data-focus="minimize"
            title="${esc(dict.minimizeToTray)}" aria-label="${esc(dict.minimizeToTray)}">${icons.minimize}</button>
        </div>
      </header>`;
  }

  function renderCard(module: ModuleView, dict: Dict): string {
    const description = state.lang === "ru" ? module.descriptionRu : module.descriptionEn;
    const pending = state.pending[module.id];
    const busy = state.busy[module.id] === true;
    const soon = module.status === "coming_soon";

    let capsule = "";
    if (soon) {
      capsule = `<span class="capsule capsule--soon">${esc(dict.comingSoon)}</span>`;
    } else if (module.installed && module.hasUpdate && module.latestVersion) {
      capsule = `<span class="capsule capsule--update" title="${esc(dict.updateAvailableTip(module.latestVersion))}">${esc(dict.updateAvailable(module.latestVersion))}</span>`;
    } else if (module.installed && module.version) {
      capsule = `<span class="capsule" title="${esc(dict.installedVersionTip)}">v${esc(module.version)}</span>`;
    } else if (!module.installed && module.latestVersion) {
      capsule = `<span class="capsule capsule--muted" title="${esc(dict.latestVersionTip)}">v${esc(module.latestVersion)}</span>`;
    }

    return `
      <article class="bento-card module-card${soon ? " is-soon" : ""}${module.running ? " is-running" : ""}"
        style="${accentStyle(module.accent)}" data-module="${esc(module.id)}">
        <header class="card-head">
          <span class="module-badge">${moduleIcon(module.id)}</span>
          <h2 class="module-name">${esc(module.name)}</h2>
          ${capsule}
        </header>
        <p class="module-desc">${esc(description)}</p>
        <footer class="card-actions">${renderActions(module, pending, busy, dict)}</footer>
      </article>`;
  }

  function renderActions(
    module: ModuleView,
    pending: PendingMode | undefined,
    busy: boolean,
    dict: Dict,
  ): string {
    const id = esc(module.id);

    if (module.status === "coming_soon") {
      return `<div class="soon-badge">${icons.clock}<span>${esc(dict.comingSoonFooter)}</span></div>`;
    }

    if (pending) {
      const pct = Math.max(0, Math.min(100, Math.round(state.downloads[module.id] ?? 0)));
      const action = pending === "update" ? dict.updating : dict.installing;
      const label = pct > 0 ? `${action} · ${pct}%` : `${action}…`;
      return `
        <button class="btn install-btn install-btn--progress" type="button" disabled
          data-progress-id="${id}" aria-label="${esc(dict.progressAria(module.name, action))}">
          <span class="install-fill" data-progress-fill style="width:${pct}%"></span>
          <span class="install-label">${icons.download}<span data-progress-label>${esc(label)}</span></span>
        </button>`;
    }

    if (!module.installed) {
      return `
        <button class="btn install-btn" type="button" data-action="install" data-id="${id}"
          data-focus="install-${id}" aria-label="${esc(dict.installAria(module.name))}" title="${esc(dict.installAria(module.name))}">
          <span class="install-label">${icons.download}<span>${esc(dict.install)}</span></span>
        </button>`;
    }

    const toggle = `
      <button class="toggle${module.running ? " is-on" : ""}" type="button" role="switch"
        aria-checked="${module.running}" data-action="toggle" data-id="${id}" data-focus="toggle-${id}"
        ${busy ? "disabled" : ""} title="${esc(module.running ? dict.toggleOffHint : dict.toggleOnHint)}">
        <span class="toggle-dot"></span><span>${esc(module.running ? dict.active : dict.stopped)}</span>
      </button>`;
    const open = `
      <button class="btn btn--ghost" type="button" data-action="open" data-id="${id}"
        data-focus="open-${id}" ${busy ? "disabled" : ""} title="${esc(dict.openTooltip)}">
        ${icons.openExternal}<span>${esc(dict.open)}</span>
      </button>`;
    const update = module.hasUpdate
      ? `<button class="btn btn--update" type="button" data-action="update" data-id="${id}"
          data-focus="update-${id}" ${busy ? "disabled" : ""}>${icons.updateSmall}<span>${esc(dict.update)}</span></button>`
      : "";
    const remove = `
      <button class="icon-btn icon-btn--danger" type="button" data-action="uninstall" data-id="${id}"
        data-focus="trash-${id}" ${busy ? "disabled" : ""} title="${esc(dict.uninstall)}"
        aria-label="${esc(`${dict.uninstall} ${module.name}`)}">${icons.trash}</button>`;
    return `${toggle}${open}${update}${remove}`;
  }

  function renderFooter(board: Dashboard, dict: Dict): string {
    return `
      <footer class="bento-card footer-strip">
        <button class="autostart" type="button" role="switch" aria-checked="${state.autostart}"
          data-action="autostart" data-focus="autostart" ${state.autostartBusy ? "disabled" : ""}
          title="${esc(state.autostart ? dict.autostartOnTip : dict.autostartOffTip)}">
          <span class="switch-track"><span class="switch-thumb"></span></span>
          <span class="autostart-label">${esc(dict.autostartLaunch)}</span>
        </button>
        <div class="footer-right">
          <button class="folder-btn" type="button" data-action="folder" data-focus="folder"
            title="${esc(dict.openFolderTooltip)}">
            ${icons.folder}<span>${esc(dict.bentoFolder)}</span><span class="folder-ext">${icons.arrowUpRight}</span>
          </button>
          <span class="size-chip" title="${esc(dict.totalSizeTip)}">${icons.disk}<span>${esc(formatBytes(board.totalSizeBytes, state.lang))}</span></span>
        </div>
      </footer>`;
  }

  function renderSkeletons(): string {
    return Array.from({ length: 4 })
      .map(
        () => `
          <div class="bento-card module-card skeleton-card" aria-hidden="true">
            <div class="card-head">
              <span class="skeleton-block skeleton-block--badge"></span>
              <span class="skeleton-line" style="width:104px"></span>
              <span class="skeleton-line skeleton-line--capsule"></span>
            </div>
            <div class="skeleton-line" style="width:92%;margin-top:16px"></div>
            <div class="skeleton-line" style="width:66%;margin-top:7px"></div>
            <div class="skeleton-block skeleton-block--btn"></div>
          </div>`,
      )
      .join("");
  }

  function renderModal(dict: Dict): string {
    const modal = state.modal;
    if (!modal) {
      return "";
    }
    return `
      <div class="modal-backdrop" data-action="modal-backdrop">
        <div class="bento-card modal-card" role="alertdialog" aria-modal="true"
          aria-labelledby="modal-title" aria-describedby="modal-body">
          <span class="modal-icon">${icons.trash}</span>
          <h2 class="modal-title" id="modal-title">${esc(dict.uninstallTitle(modal.name))}</h2>
          <p class="modal-body" id="modal-body">${esc(dict.uninstallBody)}</p>
          ${modal.error ? `<p class="modal-error" role="alert">${esc(modal.error)}</p>` : ""}
          <div class="modal-actions">
            <button class="btn btn--ghost" type="button" data-action="modal-cancel"
              data-focus="modal-cancel" ${modal.busy ? "disabled" : ""}>${esc(dict.cancel)}</button>
            <button class="btn btn--danger" type="button" data-action="modal-confirm"
              data-focus="modal-confirm" ${modal.busy ? "disabled" : ""}>${esc(modal.busy ? dict.removing : dict.remove)}</button>
          </div>
        </div>
      </div>`;
  }

  // -------------------------------------------------------------------------
  // Data loading
  // -------------------------------------------------------------------------

  function isCacheStale(board: Dashboard): boolean {
    const now = Math.floor(Date.now() / 1000);
    return board.modules
      .filter((module) => module.status === "available")
      .some((module) => module.checkedAt === null || now - module.checkedAt >= CACHE_TTL_SECS);
  }

  async function loadDashboard(options: { silent?: boolean } = {}): Promise<void> {
    try {
      const dashboard = await api.getDashboard();
      const sig = JSON.stringify(dashboard);
      const changed = sig !== dashboardSig;
      dashboardSig = sig;
      state.dashboard = dashboard;
      state.loadError = null;
      const lang = resolveLang(dashboard, state.lang);
      const langChanged = lang !== state.lang;
      state.lang = lang;
      const stale = isCacheStale(dashboard);
      if (!options.silent || changed || langChanged) {
        render();
      }
      // Runs once per session, even when the first successful load arrives via
      // a silent refresh (for example the startup `state-changed` event).
      if (stale && !autoCheckStarted) {
        autoCheckStarted = true;
        void runSilentCheck();
      }
    } catch (err) {
      console.error("[bento-hub] dashboard load failed", err);
      if (!state.dashboard) {
        state.loadError = err;
        render();
      } else if (!options.silent) {
        pushToast("error", errorText(state.lang, err));
      }
    }
  }

  async function refreshDashboard(): Promise<void> {
    if (refreshInFlight) {
      refreshQueued = true;
      return;
    }
    refreshInFlight = true;
    try {
      await loadDashboard({ silent: true });
    } finally {
      refreshInFlight = false;
    }
    if (refreshQueued) {
      refreshQueued = false;
      void refreshDashboard();
    }
  }

  async function runSilentCheck(): Promise<void> {
    if (silentChecking || state.checking) {
      return;
    }
    silentChecking = true;
    try {
      const response = await api.checkUpdates();
      if (response.failures.length > 0) {
        console.warn("[bento-hub] some update checks failed", response.failures);
      }
      dashboardSig = JSON.stringify(response.dashboard);
      state.dashboard = response.dashboard;
      state.lang = resolveLang(response.dashboard, state.lang);
      if (!state.checking) {
        render();
      }
    } catch (err) {
      // Background refresh is best-effort; the dashboard keeps cached data.
      console.error("[bento-hub] background update check failed", err);
    } finally {
      silentChecking = false;
    }
  }

  async function loadAutostart(): Promise<void> {
    try {
      state.autostart = await autostart.isEnabled();
    } catch {
      state.autostart = false;
    }
    if (state.dashboard) {
      render();
    } else {
      renderToasts();
    }
  }

  // -------------------------------------------------------------------------
  // Actions
  // -------------------------------------------------------------------------

  async function handleCheck(): Promise<void> {
    if (state.checking || !state.dashboard) {
      return;
    }
    autoCheckStarted = true;
    state.checking = true;
    render("refresh");
    try {
      const response = await api.checkUpdates();
      state.checking = false;
      dashboardSig = JSON.stringify(response.dashboard);
      state.dashboard = response.dashboard;
      state.lang = resolveLang(response.dashboard, state.lang);
      render("refresh");
      reportCheckResult(response);
    } catch (err) {
      state.checking = false;
      render("refresh");
      pushToast("error", errorText(state.lang, err));
    }
  }

  function reportCheckResult(response: CheckResponse): void {
    const dict = t(state.lang);
    const updates = response.dashboard.modules.filter((module) => module.hasUpdate).length;
    const shown = new Set<string>();
    let errorsShown = 0;
    for (const failure of response.failures) {
      if (shown.has(failure.code)) {
        continue;
      }
      shown.add(failure.code);
      pushToast("error", errorText(state.lang, failure.code));
      errorsShown += 1;
      if (errorsShown >= 2) {
        break;
      }
    }
    if (response.failures.length === 0) {
      pushToast(
        updates > 0 ? "info" : "success",
        updates > 0 ? dict.updatesAvailable(updates) : dict.updatesCurrent,
      );
    } else if (updates > 0) {
      pushToast("info", dict.updatesAvailable(updates));
    }
  }

  function applyLanguage(value: unknown): void {
    const lang = normalizeLang(typeof value === "string" ? value : null);
    if (lang === state.lang) {
      return;
    }
    state.lang = lang;
    if (state.dashboard) {
      state.dashboard = { ...state.dashboard, lang };
    }
    if (state.modal?.error) {
      state.modal = { ...state.modal, error: null };
    }
    render();
  }

  async function handleLanguage(lang: Lang): Promise<void> {
    if (state.lang === lang || state.modal) {
      return;
    }
    try {
      await api.setLanguage(lang);
      applyLanguage(lang);
    } catch (err) {
      pushToast("error", errorText(state.lang, err));
    }
  }

  async function handleToggle(module: ModuleView, nextRunning: boolean): Promise<void> {
    if (state.busy[module.id] || state.pending[module.id]) {
      return;
    }
    state.busy[module.id] = true;
    render(`toggle-${module.id}`);
    try {
      const dashboard = await api.setModuleEnabled(module.id, nextRunning);
      dashboardSig = JSON.stringify(dashboard);
      state.dashboard = dashboard;
      state.lang = resolveLang(dashboard, state.lang);
    } catch (err) {
      pushToast("error", errorText(state.lang, err));
    } finally {
      delete state.busy[module.id];
      render(`toggle-${module.id}`);
    }
  }

  async function handleOpen(module: ModuleView): Promise<void> {
    if (state.busy[module.id] || state.pending[module.id]) {
      return;
    }
    state.busy[module.id] = true;
    render(`open-${module.id}`);
    try {
      const dashboard = await api.openModule(module.id);
      dashboardSig = JSON.stringify(dashboard);
      state.dashboard = dashboard;
      state.lang = resolveLang(dashboard, state.lang);
    } catch (err) {
      pushToast("error", errorText(state.lang, err));
    } finally {
      delete state.busy[module.id];
      render(`open-${module.id}`);
    }
  }

  async function handleInstall(module: ModuleView, mode: PendingMode): Promise<void> {
    if (state.pending[module.id]) {
      return;
    }
    state.pending[module.id] = mode;
    state.downloads[module.id] = 0;
    render(null);
    try {
      const dashboard = await api.installModule(module.id);
      dashboardSig = JSON.stringify(dashboard);
      state.dashboard = dashboard;
      state.lang = resolveLang(dashboard, state.lang);
      delete state.pending[module.id];
      delete state.downloads[module.id];
      render(`toggle-${module.id}`);
      const dict = t(state.lang);
      pushToast(
        "success",
        mode === "update" ? dict.updateSuccess(module.name) : dict.installSuccess(module.name),
      );
    } catch (err) {
      delete state.pending[module.id];
      delete state.downloads[module.id];
      const message = errorText(state.lang, err);
      let installedNow = mode === "update";
      try {
        const fresh = await api.getDashboard();
        dashboardSig = JSON.stringify(fresh);
        state.dashboard = fresh;
        state.lang = resolveLang(fresh, state.lang);
        installedNow = fresh.modules.find((item) => item.id === module.id)?.installed ?? installedNow;
      } catch {
        // Keep the previous dashboard snapshot when the refresh also fails.
      }
      render(installedNow ? `toggle-${module.id}` : `install-${module.id}`);
      pushToast("error", `${module.name}: ${message}`);
    }
  }

  function handleDownloadProgress(payload: DownloadProgress): void {
    if (!payload || typeof payload.id !== "string" || typeof payload.pct !== "number") {
      return;
    }
    const pct = Math.max(0, Math.min(100, payload.pct));
    state.downloads[payload.id] = pct;
    const button = Array.from(root.querySelectorAll<HTMLElement>("[data-progress-id]")).find(
      (node) => node.dataset.progressId === payload.id,
    );
    if (!button) {
      return;
    }
    const rounded = Math.round(pct);
    const fill = button.querySelector<HTMLElement>("[data-progress-fill]");
    if (fill) {
      fill.style.width = `${rounded}%`;
    }
    const label = button.querySelector<HTMLElement>("[data-progress-label]");
    if (label) {
      const dict = t(state.lang);
      const mode = state.pending[payload.id] ?? "install";
      const action = mode === "update" ? dict.updating : dict.installing;
      label.textContent = rounded > 0 ? `${action} · ${rounded}%` : `${action}…`;
    }
  }

  function openUninstallModal(module: ModuleView): void {
    if (state.busy[module.id] || state.pending[module.id]) {
      return;
    }
    state.modal = { id: module.id, name: module.name, busy: false, error: null };
    render("modal-cancel");
  }

  function closeModal(): void {
    const modal = state.modal;
    if (!modal || modal.busy) {
      return;
    }
    state.modal = null;
    render(`trash-${modal.id}`);
  }

  async function confirmUninstall(): Promise<void> {
    const modal = state.modal;
    if (!modal || modal.busy) {
      return;
    }
    modal.busy = true;
    modal.error = null;
    render("modal-confirm");
    try {
      const dashboard = await api.uninstallModule(modal.id);
      dashboardSig = JSON.stringify(dashboard);
      state.dashboard = dashboard;
      state.lang = resolveLang(dashboard, state.lang);
      state.modal = null;
      render(`install-${modal.id}`);
      pushToast("success", t(state.lang).uninstallSuccess(modal.name));
    } catch (err) {
      if (state.modal && state.modal.id === modal.id) {
        state.modal.busy = false;
        state.modal.error = errorText(state.lang, err);
      }
      render("modal-cancel");
    }
  }

  async function toggleAutostart(): Promise<void> {
    if (state.autostartBusy) {
      return;
    }
    const next = !state.autostart;
    state.autostartBusy = true;
    render("autostart");
    try {
      if (next) {
        await autostart.enable();
      } else {
        await autostart.disable();
      }
      state.autostart = await autostart.isEnabled();
    } catch {
      pushToast("error", t(state.lang).autostartError);
      try {
        state.autostart = await autostart.isEnabled();
      } catch {
        // Keep the previous value when the registry cannot be read.
      }
    } finally {
      state.autostartBusy = false;
      render("autostart");
    }
  }

  async function handleFolder(): Promise<void> {
    try {
      await api.openBentoFolder();
    } catch (err) {
      pushToast("error", errorText(state.lang, err));
    }
  }

  async function handleMinimize(): Promise<void> {
    try {
      await win.hide();
    } catch (err) {
      pushToast("error", errorText(state.lang, err));
    }
  }

  // -------------------------------------------------------------------------
  // Events
  // -------------------------------------------------------------------------

  root.addEventListener("click", (event) => {
    const target = event.target as HTMLElement | null;
    if (!target) {
      return;
    }
    const toastEl = target.closest<HTMLElement>("[data-toast-id]");
    if (toastEl) {
      dismissToast(Number(toastEl.dataset.toastId));
      return;
    }
    const actionEl = target.closest<HTMLElement>("[data-action]");
    if (!actionEl) {
      return;
    }
    const action = actionEl.dataset.action;
    if (action === "modal-backdrop") {
      if (event.target === actionEl) {
        closeModal();
      }
      return;
    }
    const id = actionEl.dataset.id ?? "";
    const module = state.dashboard?.modules.find((item) => item.id === id);
    switch (action) {
      case "check":
        void handleCheck();
        break;
      case "lang": {
        const lang = actionEl.dataset.lang;
        if (lang === "en" || lang === "ru") {
          void handleLanguage(lang);
        }
        break;
      }
      case "minimize":
        void handleMinimize();
        break;
      case "retry":
        state.loadError = null;
        render();
        void loadDashboard();
        break;
      case "autostart":
        void toggleAutostart();
        break;
      case "folder":
        void handleFolder();
        break;
      case "install":
        if (module) {
          void handleInstall(module, "install");
        }
        break;
      case "update":
        if (module) {
          void handleInstall(module, "update");
        }
        break;
      case "toggle":
        if (module && !state.busy[module.id]) {
          void handleToggle(module, !module.running);
        }
        break;
      case "open":
        if (module) {
          void handleOpen(module);
        }
        break;
      case "uninstall":
        if (module) {
          openUninstallModal(module);
        }
        break;
      case "modal-cancel":
        closeModal();
        break;
      case "modal-confirm":
        void confirmUninstall();
        break;
      default:
        break;
    }
  });

  window.addEventListener("keydown", (event) => {
    if (!state.modal) {
      return;
    }
    if (event.key === "Escape") {
      event.preventDefault();
      closeModal();
      return;
    }
    if (event.key === "Tab") {
      const focusables = Array.from(
        root.querySelectorAll<HTMLElement>(".modal-card button:not(:disabled)"),
      );
      if (focusables.length === 0) {
        event.preventDefault();
        return;
      }
      const first = focusables[0];
      const last = focusables[focusables.length - 1];
      const active = document.activeElement as HTMLElement | null;
      const inside = active ? focusables.includes(active) : false;
      if (event.shiftKey && (!inside || active === first)) {
        event.preventDefault();
        last.focus();
      } else if (!event.shiftKey && (!inside || active === last)) {
        event.preventDefault();
        first.focus();
      }
    }
  });

  // Frameless window: drag by the titlebar, never from its buttons.
  root.addEventListener("mousedown", (event) => {
    if (event.button !== 0 || dragInFlight) {
      return;
    }
    const target = event.target as HTMLElement | null;
    if (!target || !target.closest(".titlebar") || target.closest("button")) {
      return;
    }
    dragInFlight = true;
    void win
      .startDragging()
      .catch(() => undefined)
      .finally(() => {
        dragInFlight = false;
      });
  });

  window.addEventListener("focus", () => {
    if (state.dashboard) {
      void refreshDashboard();
    }
  });

  // -------------------------------------------------------------------------
  // Boot
  // -------------------------------------------------------------------------

  render();

  await Promise.all([
    onDownloadProgress(handleDownloadProgress),
    onLanguageChanged((payload) => applyLanguage(payload?.language)),
    onStateChanged(() => {
      void refreshDashboard();
    }),
    loadAutostart(),
    loadDashboard(),
  ]).catch((err: unknown) => {
    console.error("[bento-hub] boot failed", err);
  });

  window.setInterval(() => {
    if (
      document.visibilityState === "visible" &&
      state.dashboard &&
      !state.checking &&
      !silentChecking &&
      !refreshInFlight &&
      Object.keys(state.pending).length === 0 &&
      Object.keys(state.busy).length === 0 &&
      !state.modal
    ) {
      void refreshDashboard();
    }
  }, POLL_MS);
}
