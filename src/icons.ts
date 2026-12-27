const OPEN =
  '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" focusable="false">';

function svg(body: string): string {
  return `${OPEN}${body}</svg>`;
}

export const icons = {
  refresh: svg(
    '<path d="M20 11a8 8 0 0 0-14.6-3.7L4 9"/><path d="M4 4.5V9h4.5"/><path d="M4 13a8 8 0 0 0 14.6 3.7L20 15"/><path d="M20 19.5V15h-4.5"/>',
  ),
  minimize: svg('<path d="M6 12h12"/>'),
  download: svg(
    '<path d="M12 4v10.5"/><path d="m7.5 10.5 4.5 4.5 4.5-4.5"/><path d="M5 19.5h14"/>',
  ),
  openExternal: svg(
    '<path d="M13.5 5H19v5.5"/><path d="M19 5 11 13"/><path d="M9.5 5.5H7A2 2 0 0 0 5 7.5v9.5a2 2 0 0 0 2 2h9.5a2 2 0 0 0 2-2V15"/>',
  ),
  update: svg(
    '<path d="M12 16V5.5"/><path d="m7.5 9.5 4.5-4.5 4.5 4.5"/><path d="M5 19.5h14"/>',
  ),
  updateSmall: svg(
    '<path d="M12 15.5V6.5"/><path d="m8.3 10 3.7-3.7 3.7 3.7"/>',
  ),
  trash: svg(
    '<path d="M4.5 7h15"/><path d="M9.5 7V5.3c0-.7.6-1.3 1.3-1.3h2.4c.7 0 1.3.6 1.3 1.3V7"/><path d="M6.5 7l.8 11.1c.1 1 .9 1.9 2 1.9h5.4c1.1 0 1.9-.9 2-1.9L17.5 7"/><path d="M10 11v5.5"/><path d="M14 11v5.5"/>',
  ),
  folder: svg(
    '<path d="M3.5 7.5a2 2 0 0 1 2-2h4l2 2.2h7a2 2 0 0 1 2 2v7.8a2 2 0 0 1-2 2h-13a2 2 0 0 1-2-2V7.5Z"/>',
  ),
  arrowUpRight: svg('<path d="M7 17 17 7"/><path d="M8.5 7H17v8.5"/>'),
  disk: svg(
    '<ellipse cx="12" cy="6.5" rx="7.5" ry="3"/><path d="M4.5 6.5v5c0 1.7 3.4 3 7.5 3s7.5-1.3 7.5-3v-5"/><path d="M4.5 11.5v5c0 1.7 3.4 3 7.5 3s7.5-1.3 7.5-3v-5"/>',
  ),
  clock: svg('<circle cx="12" cy="12" r="8.5"/><path d="M12 7.5V12l3 1.8"/>'),
  checkCircle: svg(
    '<circle cx="12" cy="12" r="8.5"/><path d="m8.3 12.2 2.5 2.5 4.9-5.2"/>',
  ),
  alertCircle: svg(
    '<circle cx="12" cy="12" r="8.5"/><path d="M12 7.8v4.8"/><path d="M12 16.1h.01"/>',
  ),
  alertTriangle: svg(
    '<path d="M10.3 4.6 2.9 17.3A2 2 0 0 0 4.6 20h14.8a2 2 0 0 0 1.7-2.7L13.7 4.6a2 2 0 0 0-3.4 0Z"/><path d="M12 9.5v4.2"/><path d="M12 16.8h.01"/>',
  ),
  info: svg(
    '<circle cx="12" cy="12" r="8.5"/><path d="M12 11v5"/><path d="M12 7.8h.01"/>',
  ),
  power: svg(
    '<path d="M12 4v8"/><path d="M7.2 6.8a7.5 7.5 0 1 0 9.6 0"/>',
  ),
  hub: svg(
    '<rect x="4" y="4" width="6.5" height="6.5" rx="2"/><rect x="13.5" y="4" width="6.5" height="6.5" rx="2"/><rect x="4" y="13.5" width="6.5" height="6.5" rx="2"/><rect x="13.5" y="13.5" width="6.5" height="6.5" rx="2"/>',
  ),
};

const MODULE_ICONS: Record<string, string> = {
  "bento-cleaner": svg(
    '<path d="M10.5 4.5c.5 3 1.8 4.3 4.8 4.8-3 .5-4.3 1.8-4.8 4.8-.5-3-1.8-4.3-4.8-4.8 3-.5 4.3-1.8 4.8-4.8Z" fill="currentColor" fill-opacity=".16"/><path d="M10.5 4.5c.5 3 1.8 4.3 4.8 4.8-3 .5-4.3 1.8-4.8 4.8-.5-3-1.8-4.3-4.8-4.8 3-.5 4.3-1.8 4.8-4.8Z"/><path d="M17.8 14.2c.25 1.5.9 2.15 2.4 2.4-1.5.25-2.15.9-2.4 2.4-.25-1.5-.9-2.15-2.4-2.4 1.5-.25 2.15-.9 2.4-2.4Z"/>',
  ),
  "bento-drop": svg(
    '<path d="M5 8.5h12"/><path d="m14 5.5 3 3-3 3"/><path d="M19 15.5H7"/><path d="m10 12.5-3 3 3 3"/>',
  ),
  "bento-decode": svg(
    '<path d="m8 8-4 4 4 4"/><path d="m16 8 4 4-4 4"/><path d="m13.5 6-3 12"/>',
  ),
  "bento-shell": svg(
    '<rect x="3.5" y="4.5" width="17" height="15" rx="4"/><path d="m7.5 9.5 3 2.5-3 2.5"/><path d="M12.5 14.5h4"/>',
  ),
};

export function moduleIcon(id: string): string {
  return MODULE_ICONS[id] ?? icons.hub;
}
