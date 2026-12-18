// Иконки: один стиль — линия 1.7, скруглённые концы.
const P = {
  clock: '<circle cx="12" cy="12" r="8.5"/><path d="M12 7.5V12l3 2"/>',
  timer: '<circle cx="12" cy="13.5" r="7.5"/><path d="M12 9.5v4M9.5 3h5M12 3v3"/>',
  note: '<path d="M9 18V5.5l10-2V16"/><circle cx="6.5" cy="18" r="2.5"/><circle cx="16.5" cy="16" r="2.5"/>',
  play: '<path d="M8 5.5v13l10.5-6.5z"/>',
  spark: '<path d="M12 3.5c.6 4.6 3.4 7.4 8.5 8.5-5.1 1.1-7.9 3.9-8.5 8.5-.6-4.6-3.4-7.4-8.5-8.5 5.1-1.1 7.9-3.9 8.5-8.5z"/>',
  expand: '<path d="M14 5h5v5M10 19H5v-5M19 5l-6 6M5 19l6-6"/>',
  shrink: '<path d="M19 10h-5V5M5 14h5v5M14 10l6-6M10 14l-6 6"/>',
  bell: '<path d="M6.5 16.5v-5.5a5.5 5.5 0 0 1 11 0v5.5l1.5 2H5zM10 20.5a2.2 2.2 0 0 0 4 0"/>',
  pause: '<path d="M8.5 5.5v13M15.5 5.5v13"/>',
  next: '<path d="M6 6v12l9-6zM18 6v12"/>',
  prev: '<path d="M18 6v12l-9-6zM6 6v12"/>',
  plus: '<path d="M12 5.5v13M5.5 12h13"/>',
  up: '<path d="M6 14.5l6-6 6 6"/>',
  open: '<path d="M10 5H6.5A1.5 1.5 0 0 0 5 6.5v11A1.5 1.5 0 0 0 6.5 19h11a1.5 1.5 0 0 0 1.5-1.5V14M13.5 5H19v5.5M19 5l-8 8"/>',
  check: '<path d="M5 12.5l4.5 4.5L19 7.5"/>',
  x: '<path d="M6.5 6.5l11 11M17.5 6.5l-11 11"/>',
  volume: '<path d="M4.5 9.5v5h3.5l4.5 4v-13l-4.5 4zM16 9a4.2 4.2 0 0 1 0 6M18.5 6.5a7.8 7.8 0 0 1 0 11"/>',
  mute: '<path d="M4.5 9.5v5h3.5l4.5 4v-13l-4.5 4zM16 9.5l4.5 5M20.5 9.5l-4.5 5"/>',
  bolt: '<path d="M13 3.5L5.5 13.5H11l-1 7 7.5-10H12z"/>',
  battery: '<rect x="3.5" y="8" width="15" height="8" rx="2"/><path d="M21 10.5v3"/>',
  headphones: '<path d="M4.5 14.5V12a7.5 7.5 0 0 1 15 0v2.5"/><rect x="3.5" y="14" width="4" height="6" rx="1.5"/><rect x="16.5" y="14" width="4" height="6" rx="1.5"/>',
  left: '<path d="M6.5 12h11M12 6.5V4"/>',
  minus: '<path d="M5.5 12h13"/>',
  calendar: '<rect x="4" y="5.5" width="16" height="14" rx="2"/><path d="M4 10h16M8.5 3.5v4M15.5 3.5v4"/>',
};
const SOLID = {
  play: '<path d="M8 5.2v13.6a.8.8 0 0 0 1.2.7l11-6.8a.8.8 0 0 0 0-1.4l-11-6.8A.8.8 0 0 0 8 5.2z"/>',
  pause: '<rect x="6.5" y="5" width="4" height="14" rx="1.3"/><rect x="13.5" y="5" width="4" height="14" rx="1.3"/>',
  next: '<path d="M4 6.6v10.8a.7.7 0 0 0 1.1.6l7.9-5.4v4.8a.7.7 0 0 0 1.1.6l7.6-5.4a.7.7 0 0 0 0-1.2l-7.6-5.4a.7.7 0 0 0-1.1.6v4.8L5.1 6a.7.7 0 0 0-1.1.6z"/>',
  prev: '<path d="M20 6.6v10.8a.7.7 0 0 1-1.1.6L11 12.6v4.8a.7.7 0 0 1-1.1.6l-7.6-5.4a.7.7 0 0 1 0-1.2l7.6-5.4a.7.7 0 0 1 1.1.6v4.8L18.9 6a.7.7 0 0 1 1.1.6z"/>',
};
function solid(name, size = 22) {
  return `<svg width="${size}" height="${size}" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">${SOLID[name] || ''}</svg>`;
}
function icon(name, size = 18) {
  return `<svg width="${size}" height="${size}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${P[name] || ''}</svg>`;
}
