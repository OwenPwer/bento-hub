import type { Lang } from "./types";

function ruActiveWord(n: number): string {
  const mod10 = n % 10;
  const mod100 = n % 100;
  return mod10 === 1 && mod100 !== 11 ? "активен" : "активны";
}

const en = {
  pulseLabel: "Bento Pulse · online",
  activeBadge: (n: number): string => `${n} active`,
  activeBadgeTitle: (n: number): string =>
    n === 0 ? "No modules are running" : `${n} of your modules ${n === 1 ? "is" : "are"} running`,
  checkUpdates: "Check Updates",
  checking: "Checking…",
  checkUpdatesTooltip: "Check GitHub Releases for new versions",
  minimizeToTray: "Minimize to tray",
  language: "Interface language",

  loadingModules: "Loading modules…",
  loadErrorTitle: "Could not load Bento Hub",
  retry: "Try again",

  installedVersionTip: "Installed version",
  latestVersionTip: "Latest release on GitHub",
  updateAvailable: (version: string): string => `Update v${version}`,
  updateAvailableTip: (version: string): string => `Version v${version} is available`,
  comingSoon: "Soon",
  comingSoonFooter: "Coming Soon",

  install: "Install",
  installing: "Installing",
  updating: "Updating",
  active: "Active",
  stopped: "Stopped",
  open: "Open",
  update: "Update",
  uninstall: "Remove",
  toggleOnHint: "Start module in the background",
  toggleOffHint: "Stop module and its background process",
  openTooltip: "Open module window",
  exeMissingHint: "Module executable is missing. Reinstall or update it.",
  installAria: (name: string): string => `Install ${name}`,
  progressAria: (name: string, action: string): string => `${action} ${name}`,

  uninstallTitle: (name: string): string => `Remove ${name}?`,
  uninstallBody:
    "The module will be stopped and its folder removed. Shared Bento settings and exclusions will be kept.",
  cancel: "Cancel",
  remove: "Remove",
  removing: "Removing…",

  autostartLaunch: "Launch Bento Hub with Windows",
  autostartOnTip: "Autostart is on — click to turn off",
  autostartOffTip: "Autostart is off — click to turn on",
  autostartError: "Could not change the Windows autostart setting.",
  bentoFolder: "Bento Folder",
  openFolderTooltip: "Open %LOCALAPPDATA%\\Bento in Explorer",
  totalSizeTip: "Disk space used by installed modules",

  updatesCurrent: "All modules are up to date",
  updatesAvailable: (n: number): string => (n === 1 ? "1 update available" : `${n} updates available`),
  installSuccess: (name: string): string => `${name} installed`,
  updateSuccess: (name: string): string => `${name} updated`,
  uninstallSuccess: (name: string): string => `${name} removed`,

  menuStatus: (active: number, installed: number): string =>
    `${active} active · ${installed} installed`,
  menuEmptyTitle: "No modules installed yet",
  menuEmptySub: "Install them from Bento Hub",
  menuOpenHub: "Open Bento Hub",
  menuFolder: "Bento Folder",
  menuQuit: "Quit",
  menuRunning: "Running",
  menuStopped: "Stopped",
  menuModuleHint: (name: string, running: boolean): string =>
    `Open ${name} (${running ? "running" : "stopped"})`,
};

type Messages = typeof en;

const ru: Messages = {
  pulseLabel: "Bento Pulse · онлайн",
  activeBadge: (n: number): string => `${n} ${ruActiveWord(n)}`,
  activeBadgeTitle: (n: number): string =>
    n === 0 ? "Ни один модуль не запущен" : `Запущено модулей: ${n}`,
  checkUpdates: "Проверить",
  checking: "Проверка…",
  checkUpdatesTooltip: "Проверить новые версии в GitHub Releases",
  minimizeToTray: "Свернуть в трей",
  language: "Язык интерфейса",

  loadingModules: "Загрузка модулей…",
  loadErrorTitle: "Не удалось загрузить Bento Hub",
  retry: "Повторить",

  installedVersionTip: "Установленная версия",
  latestVersionTip: "Последний релиз на GitHub",
  updateAvailable: (version: string): string => `Доступна v${version}`,
  updateAvailableTip: (version: string): string => `Доступна версия v${version}`,
  comingSoon: "Скоро",
  comingSoonFooter: "В разработке",

  install: "Установить",
  installing: "Установка",
  updating: "Обновление",
  active: "Активен",
  stopped: "Остановлен",
  open: "Открыть",
  update: "Обновить",
  uninstall: "Удалить",
  toggleOnHint: "Запустить модуль в фоне",
  toggleOffHint: "Остановить модуль и его фоновый процесс",
  openTooltip: "Открыть окно модуля",
  exeMissingHint: "Исполняемый файл модуля не найден. Переустановите или обновите модуль.",
  installAria: (name: string): string => `Установить ${name}`,
  progressAria: (name: string, action: string): string => `${action}: ${name}`,

  uninstallTitle: (name: string): string => `Удалить ${name}?`,
  uninstallBody:
    "Модуль будет остановлен, а его папка удалена. Общие настройки и исключения Bento сохранятся.",
  cancel: "Отмена",
  remove: "Удалить",
  removing: "Удаление…",

  autostartLaunch: "Запускать Bento Hub вместе с Windows",
  autostartOnTip: "Автозапуск включён — нажмите, чтобы выключить",
  autostartOffTip: "Автозапуск выключен — нажмите, чтобы включить",
  autostartError: "Не удалось изменить автозапуск Bento Hub вместе с Windows.",
  bentoFolder: "Папка Bento",
  openFolderTooltip: "Открыть %LOCALAPPDATA%\\Bento в Проводнике",
  totalSizeTip: "Размер установленных модулей на диске",

  updatesCurrent: "Все модули обновлены",
  updatesAvailable: (n: number): string => `Доступно обновлений: ${n}`,
  installSuccess: (name: string): string => `${name} установлен`,
  updateSuccess: (name: string): string => `${name} обновлён`,
  uninstallSuccess: (name: string): string => `${name} удалён`,

  menuStatus: (active: number, installed: number): string =>
    `Активно: ${active} · Установлено: ${installed}`,
  menuEmptyTitle: "Модули ещё не установлены",
  menuEmptySub: "Установите их в Bento Hub",
  menuOpenHub: "Открыть Bento Hub",
  menuFolder: "Папка Bento",
  menuQuit: "Выход",
  menuRunning: "Работает",
  menuStopped: "Остановлен",
  menuModuleHint: (name: string, running: boolean): string =>
    `Открыть ${name} (${running ? "работает" : "остановлен"})`,
};

const dictionaries: Record<Lang, Messages> = { en, ru };

export function normalizeLang(value: string | null | undefined): Lang {
  return value === "ru" ? "ru" : "en";
}

export function t(lang: Lang): Messages {
  return dictionaries[lang] ?? dictionaries.en;
}

type ErrorKey =
  | "ERR_STATE"
  | "ERR_IO"
  | "ERR_NETWORK"
  | "ERR_RATE_LIMIT"
  | "ERR_NO_RELEASE"
  | "ERR_ASSET_MISSING"
  | "ERR_DOWNLOAD"
  | "ERR_INSTALL"
  | "ERR_START"
  | "ERR_STOP"
  | "ERR_NOT_INSTALLED"
  | "ERR_EXE_MISSING"
  | "ERR_UNKNOWN_MODULE"
  | "ERR_COMING_SOON"
  | "ERR_BUSY"
  | "ERR_LANG"
  | "ERR_UNINSTALL"
  | "ERR_FOLDER"
  | "ERR_UNKNOWN";

const errors: Record<Lang, Record<ErrorKey, string>> = {
  en: {
    ERR_STATE: "Hub state is unavailable. Restart Bento Hub and try again.",
    ERR_IO: "Could not read or write Bento files. Check access to %LOCALAPPDATA%\\Bento.",
    ERR_NETWORK: "Could not reach GitHub. Check your connection and try again.",
    ERR_RATE_LIMIT: "GitHub temporarily limited requests. Cached data will be used for now.",
    ERR_NO_RELEASE: "No published release was found on GitHub yet.",
    ERR_ASSET_MISSING: "The release does not contain the module executable.",
    ERR_DOWNLOAD: "Download failed. Check your connection and try again.",
    ERR_INSTALL: "Could not install the module. Close apps using its files and try again.",
    ERR_START: "The module could not be started. Try again.",
    ERR_STOP: "Could not stop the module. Try again.",
    ERR_NOT_INSTALLED: "The module is not installed.",
    ERR_EXE_MISSING: "The module executable is missing. Reinstall or update the module.",
    ERR_UNKNOWN_MODULE: "Unknown module.",
    ERR_COMING_SOON: "This module is still in development.",
    ERR_BUSY: "This module is already being installed.",
    ERR_LANG: "Could not save the language setting.",
    ERR_UNINSTALL: "Could not remove the module. Close apps using its files and try again.",
    ERR_FOLDER: "Could not open the Bento folder in Explorer.",
    ERR_UNKNOWN: "Something went wrong. Please try again.",
  },
  ru: {
    ERR_STATE: "Внутреннее состояние Bento Hub недоступно. Перезапустите приложение и повторите попытку.",
    ERR_IO: "Не удалось прочитать или сохранить файлы Bento. Проверьте доступ к %LOCALAPPDATA%\\Bento.",
    ERR_NETWORK: "Не удалось связаться с GitHub. Проверьте подключение и повторите попытку.",
    ERR_RATE_LIMIT: "GitHub временно ограничил запросы. Пока используются кэшированные данные.",
    ERR_NO_RELEASE: "На GitHub пока нет опубликованного релиза.",
    ERR_ASSET_MISSING: "В релизе не найден исполняемый файл модуля.",
    ERR_DOWNLOAD: "Не удалось скачать модуль. Проверьте подключение и повторите попытку.",
    ERR_INSTALL: "Не удалось установить модуль. Закройте программы, использующие его файлы, и повторите попытку.",
    ERR_START: "Не удалось запустить модуль. Повторите попытку.",
    ERR_STOP: "Не удалось остановить модуль. Повторите попытку.",
    ERR_NOT_INSTALLED: "Модуль не установлен.",
    ERR_EXE_MISSING: "Исполняемый файл модуля не найден. Переустановите или обновите модуль.",
    ERR_UNKNOWN_MODULE: "Неизвестный модуль.",
    ERR_COMING_SOON: "Этот модуль ещё в разработке.",
    ERR_BUSY: "Этот модуль уже устанавливается.",
    ERR_LANG: "Не удалось сохранить язык интерфейса.",
    ERR_UNINSTALL: "Не удалось удалить модуль. Закройте программы, использующие его файлы, и повторите попытку.",
    ERR_FOLDER: "Не удалось открыть папку Bento в Проводнике.",
    ERR_UNKNOWN: "Что-то пошло не так. Попробуйте ещё раз.",
  },
};

const errorCodes = (Object.keys(errors.en) as ErrorKey[]).filter((key) => key !== "ERR_UNKNOWN");

/** Turns a Tauri rejection (`ERR_CODE|detail`) or a check failure into localized text. */
export function errorText(lang: Lang, raw: unknown): string {
  const text =
    typeof raw === "string" ? raw : raw instanceof Error ? raw.message : String(raw ?? "");
  const separator = text.indexOf("|");
  let code = separator > 0 ? text.slice(0, separator) : "";
  if (!(code in errors[lang])) {
    code = errorCodes.find((candidate) => text.includes(candidate)) ?? "ERR_UNKNOWN";
  }
  return errors[lang][code as ErrorKey] ?? errors[lang].ERR_UNKNOWN;
}

export function formatBytes(bytes: number, lang: Lang): string {
  const units = lang === "ru" ? ["Б", "КБ", "МБ", "ГБ"] : ["B", "KB", "MB", "GB"];
  if (!Number.isFinite(bytes) || bytes <= 0) {
    return `0 ${units[0]}`;
  }
  let value = bytes;
  let unit = 0;
  while (value >= 1024 && unit < units.length - 1) {
    value /= 1024;
    unit += 1;
  }
  const fractionDigits = unit === 0 ? 0 : value >= 100 ? 0 : 1;
  const formatted = value.toLocaleString(lang === "ru" ? "ru-RU" : "en-US", {
    minimumFractionDigits: fractionDigits,
    maximumFractionDigits: fractionDigits,
  });
  return `${formatted} ${units[unit]}`;
}
