// Иконки: один стиль — линия 1.7, скруглённые концы.
const P = {
  clock: '<circle cx="12" cy="12" r="8.5"/><path d="M12 7.5V12l3 2"/>',
  timer: '<circle cx="12" cy="13.5" r="7.5"/><path d="M12 9.5v4M9.5 3h5M12 3v3"/>',
  note: '<path d="M9 18V5.5l10-2V16"/><circle cx="6.5" cy="18" r="2.5"/><circle cx="16.5" cy="16" r="2.5"/>',
  play: '<path d="M8 5.5v13l10.5-6.5z"/>',
  spark: '<path d="M12 3.5c.6 4.6 3.4 7.4 8.5 8.5-5.1 1.1-7.9 3.9-8.5 8.5-.6-4.6-3.4-7.4-8.5-8.5 5.1-1.1 7.9-3.9 8.5-8.5z"/>',
  expand: '<path d="M14 5h5v5M10 19H5v-5M19 5l-6 6M5 19l6-6"/>',
  shrink: '<path d="M19 10h-5V5M5 14h5v5M14 10l6-6M10 14l-6 6"/>',
  sun: '<circle cx="12" cy="12" r="4"/><path d="M12 3v2M12 19v2M3 12h2M19 12h2M5.6 5.6l1.4 1.4M17 17l1.4 1.4M18.4 5.6L17 7M7 17l-1.4 1.4"/>',
  moon: '<path d="M19.5 14.5A8 8 0 0 1 9.5 4.5a8 8 0 1 0 10 10z"/>',
  cloud: '<path d="M7 18.5h10a4 4 0 0 0 .6-7.95A5.5 5.5 0 0 0 7 9.6 4.5 4.5 0 0 0 7 18.5z"/>',
  cloudsun: '<path d="M8 4.5v1.2M3.8 6.3l.9.9M2.5 10.5h1.2M12.2 6.3l-.9.9"/><path d="M5.6 11.2a3 3 0 0 1 5.2-2.6"/><path d="M9.5 19.5h8a3.5 3.5 0 0 0 .5-6.96A4.8 4.8 0 0 0 9 11.8a3.9 3.9 0 0 0 .5 7.7z"/>',
  fog: '<path d="M7 14.5h10a4 4 0 0 0 .6-7.95A5.5 5.5 0 0 0 7 5.6a4.5 4.5 0 0 0-1.6 8.6M5 18h14M8 21h8"/>',
  rain: '<path d="M7 15.5h10a4 4 0 0 0 .6-7.95A5.5 5.5 0 0 0 7 6.6a4.5 4.5 0 0 0 0 8.9zM8.5 18.5l-1 2.5M12.5 18.5l-1 2.5M16.5 18.5l-1 2.5"/>',
  snow: '<path d="M7 15.5h10a4 4 0 0 0 .6-7.95A5.5 5.5 0 0 0 7 6.6a4.5 4.5 0 0 0 0 8.9zM8 19.5h.01M12 19.5h.01M16 19.5h.01M10 22h.01M14 22h.01"/>',
  storm: '<path d="M7 15.5h1.5M15.5 15.5H17a4 4 0 0 0 .6-7.95A5.5 5.5 0 0 0 7 6.6a4.5 4.5 0 0 0 0 8.9M12.5 12l-2.5 4.5h4L11.5 21"/>',
  wind: '<path d="M3.5 9h9a2.5 2.5 0 1 0-2.4-3.2M3.5 13h14a2.5 2.5 0 1 1-2.4 3.2M3.5 17h6"/>',
  drop: '<path d="M12 3.5c3.5 4 5.5 6.8 5.5 9.8a5.5 5.5 0 0 1-11 0c0-3 2-5.8 5.5-9.800z"/>',
  cpu: '<rect x="6.5" y="6.5" width="11" height="11" rx="2"/><path d="M10 10h4v4h-4zM9.5 3.500v3M14.5 3.500v3M9.5 17.500v3M14.5 17.500v3M3.5 9.500h3M3.5 14.500h3M17.5 9.500h3M17.5 14.500h3"/>',
  ram: '<rect x="3" y="7.5" width="18" height="8" rx="1.5"/><path d="M7 10.500v2M10.330 10.500v2M13.670 10.500v2M17 10.500v2M6 15.500v2.500M12 15.500v2.500M18 15.500v2.5"/>',
  gpu: '<rect x="3" y="6.5" width="18" height="10" rx="2"/><circle cx="9" cy="11.5" r="2.5"/><path d="M15 9.500h3M15 13.500h3M7 16.500v3M12 16.500v3"/>',
  temp: '<path d="M12 4a2 2 0 0 0-2 2v8.300a3.5 3.5 0 1 0 4 0V6a2 2 0 0 0-2-2z"/><path d="M12 10v6"/>',
  down: '<path d="M12 5v13M6.5 12.500L12 18l5.5-5.5"/>',
  upload: '<path d="M12 19V6M6.5 11.500L12 6l5.5 5.5"/>',
  grid: '<rect x="4.5" y="4.5" width="6" height="6" rx="1.5"/><rect x="13.5" y="4.5" width="6" height="6" rx="1.5"/><rect x="4.5" y="13.5" width="6" height="6" rx="1.5"/><rect x="13.5" y="13.5" width="6" height="6" rx="1.5"/>',
  globe: '<circle cx="12" cy="12" r="8.5"/><path d="M3.5 12h17M12 3.500c2.5 2.5 3.8 5.3 3.8 8.500s-1.3 6-3.8 8.500c-2.5-2.5-3.8-5.3-3.8-8.500s1.3-6 3.8-8.500z"/>',
  pin: '<path d="M12 20.500s6.5-5.2 6.5-10.300a6.5 6.5 0 0 0-13 0c0 5.1 6.5 10.3 6.5 10.300z"/><circle cx="12" cy="10" r="2.3"/>',
  edit: '<path d="M4.5 19.500l1-4L16 5a2.1 2.1 0 0 1 3 3L8.5 18.500z"/>',
  info: '<circle cx="12" cy="12" r="8.5"/><path d="M12 11v5M12 8h.010"/>',
  mic: '<rect x="9" y="3.5" width="6" height="10.5" rx="3"/><path d="M5.5 11.500a6.5 6.5 0 0 0 13 0M12 18v2.5"/>',
  micoff: '<path d="M9 9V6.500a3 3 0 0 1 5.7-1.300M15 10.500v.500a3 3 0 0 1-4.6 2.500M5.5 11.500a6.5 6.5 0 0 0 10.6 5M18.5 11.500a6.5 6.5 0 0 1-.400 2.200M12 18v2.500M4.5 4.500l15 15"/>',
  clip: '<rect x="6" y="5" width="12" height="15.5" rx="2"/><path d="M9.5 5V4.500A1 1 0 0 1 10.5 3.500h3a1 1 0 0 1 1 1V5M9.5 10.500h5M9.5 14.500h5"/>',
  trash: '<path d="M5 7h14M10 7V5h4v2M7 7l.8 12h8.400L17 7"/>',
  gear: '<circle cx="12" cy="12" r="3"/><path d="M12 3.500l1.2 2.3 2.6-.300 1 2.4 2.4 1-.300 2.6 2.3 1.2-2.3 1.2.3 2.6-2.4 1-1 2.4-2.6-.300L12 21.300l-1.2-2.3-2.6.3-1-2.4-2.4-1 .300-2.600L2.7 12l2.4-1.2-.300-2.6 2.4-1 1-2.4 2.6.300z"/>',
  power: '<path d="M12 3.500v8M7 6.300a7.5 7.5 0 1 0 10 0"/>',
  keyboard: '<rect x="3" y="6.5" width="18" height="11" rx="2"/><path d="M7 10h.010M10.3 10h.010M13.7 10h.010M17 10h.010M8 14h8"/>',
  text: '<path d="M5 6.5V5h14v1.5M12 5v14M9 19h6"/>',
  sliders: '<path d="M4 7h9M17 7h3M4 12h3M11 12h9M4 17h11M19 17h1"/><circle cx="15" cy="7" r="2"/><circle cx="9" cy="12" r="2"/><circle cx="17" cy="17" r="2"/>',
  lock: '<rect x="5.5" y="10.5" width="13" height="9" rx="2"/><path d="M8.5 10.5V8a3.5 3.5 0 0 1 7 0v2.5"/>',
  restart: '<path d="M19 12a7 7 0 1 1-2.1-5M19 4.5V8h-3.5"/>',
  gauge: '<path d="M4.5 16a7.5 7.5 0 1 1 15 0M12 16l3.5-5"/>',
  sunrise: '<path d="M4 18h16M7.5 18a4.5 4.5 0 0 1 9 0M12 9V4.5M9.5 7 12 4.5 14.5 7M5 12.500l1.2 1M19 12.500l-1.2 1"/>',
  sunset: '<path d="M4 18h16M7.5 18a4.5 4.5 0 0 1 9 0M12 4.5V9M9.5 6.5 12 9l2.5-2.500M5 12.500l1.2 1M19 12.500l-1.2 1"/>',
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

// Жучок — значок Claude в островке (свой рисунок, не логотип).
function bugIcon(size = 18) {
  return `<svg width="${size}" height="${size}" viewBox="0 0 24 24" aria-hidden="true"><path d="M8 7 6 3.500M16 7l2-3.5" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" fill="none"/><circle cx="5.8" cy="3.2" r="1.3" fill="currentColor"/><circle cx="18.2" cy="3.2" r="1.3" fill="currentColor"/><path d="M3.5 18.500a8.5 8.5 0 0 1 17 0v.500a1.5 1.5 0 0 1-1.5 1.500H5a1.5 1.5 0 0 1-1.5-1.500z" fill="currentColor"/><circle cx="8.8" cy="14.8" r="2.3" fill="#fff"/><circle cx="15.2" cy="14.8" r="2.3" fill="#fff"/><circle cx="8.8" cy="15.5" r="1.1" fill="#17120f"/><circle cx="15.2" cy="15.5" r="1.1" fill="#17120f"/></svg>`;
}
