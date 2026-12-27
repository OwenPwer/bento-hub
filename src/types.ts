export type Lang = "en" | "ru";

export interface ModuleView {
  id: string;
  name: string;
  repo: string;
  accent: string;
  descriptionEn: string;
  descriptionRu: string;
  status: "available" | "coming_soon";
  asset: string;
  installed: boolean;
  exeExists: boolean;
  version: string | null;
  latestVersion: string | null;
  hasUpdate: boolean;
  running: boolean;
  enabled: boolean;
  exePath: string | null;
  sizeBytes: number;
  releaseUrl: string | null;
  assetSize: number | null;
  checkedAt: number | null;
}

export interface Dashboard {
  lang: string;
  modules: ModuleView[];
  activeCount: number;
  totalSizeBytes: number;
  lastUpdateCheck: string | null;
  bentoDir: string;
  hubVersion: string;
}

export interface CheckFailure {
  id: string;
  code: string;
  detail: string;
}

export interface CheckResponse {
  dashboard: Dashboard;
  failures: CheckFailure[];
  fetched: number;
  fromCache: number;
}

export interface DownloadProgress {
  id: string;
  pct: number;
}

export interface LanguageChanged {
  language: string;
}
