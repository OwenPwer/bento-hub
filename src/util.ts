import type { Dashboard, Lang } from "./types";
import { normalizeLang } from "./i18n";

const HTML_ESCAPES: Record<string, string> = {
  "&": "&amp;",
  "<": "&lt;",
  ">": "&gt;",
  '"': "&quot;",
  "'": "&#39;",
};

/** Escapes a value for safe interpolation into HTML text or attributes. */
export function esc(value: unknown): string {
  return String(value ?? "").replace(/[&<>"']/g, (ch) => HTML_ESCAPES[ch] ?? ch);
}

/** Builds `--accent` / `--accent-rgb` custom properties from a `#RRGGBB` string. */
export function accentStyle(hex: string): string {
  const match = /^#?([0-9a-f]{6})$/i.exec(hex.trim());
  if (!match) {
    return "--accent:#7AA2F7;--accent-rgb:122,162,247;";
  }
  const value = Number.parseInt(match[1], 16);
  const r = (value >> 16) & 255;
  const g = (value >> 8) & 255;
  const b = value & 255;
  return `--accent:#${match[1].toUpperCase()};--accent-rgb:${r},${g},${b};`;
}

export function resolveLang(dashboard: Dashboard | null, fallback: Lang): Lang {
  return normalizeLang(dashboard?.lang ?? fallback);
}
