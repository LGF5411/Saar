// Saar — логика островка.
// Правила: клик по свёрнутому островку только раскрывает карточку («заглянуть»),
// программа открывается отдельной кнопкой; задачи лежат стопкой, срочное всплывает само.

const T = window.__TAURI__;
const invoke = T ? T.core.invoke : async () => null;
const listen = T ? T.event.listen : async () => {};
const $ = (s, r = document) => r.querySelector(s);
const island = $('#island'), compact = $('#compact'), card = $('#card');
const ring = $('#ring rect'), bubble = $('#bubble'), buddy = $('#buddy');

const WIN_W = 480;      // ширина окна из tauri.conf.json — менять вместе
const TOP = 8;          // отступ капсулы от края экрана (--top в style.css)
const CARD_W = 384;
const WIDTH = { idle: 178, timer: 272, alarm: 304, media: 316, system: 292, claude: 262 };
const PRESETS = [5, 10, 15, 25, 45, 60];

const S = {
  mode: 'compact',   // hidden · compact · open
  kind: 'idle',      // что сейчас показано: idle · timer · alarm · media · system
  timers: loadTimers(),
  media: null, art: null,
  current: null,     // id задачи сверху стопки: id таймера или 'media'
  panel: null,       // 'new' — панель нового таймера
  newMin: 15,
  toast: null,       // короткое системное событие в свёрнутом виде
  audio: null, power: null,
  claude: { open: false, full: false },   // мини-окно Claude
};

/* ---------- мелочи ---------- */
const esc = (s) => String(s ?? '').replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
const pad = (n) => String(n).padStart(2, '0');
const clamp = (p) => Math.max(0, Math.min(1, p || 0));
function fmt(ms) {
  const s = Math.max(0, Math.ceil(ms / 1000));
  const h = Math.floor(s / 3600), m = Math.floor((s % 3600) / 60);
  return h ? `${h}:${pad(m)}:${pad(s % 60)}` : `${m}:${pad(s % 60)}`;
}
const clock = (d) => `${pad(d.getHours())}:${pad(d.getMinutes())}`;
function today() {
  const s = new Date().toLocaleDateString('ru-RU', { weekday: 'short', day: 'numeric', month: 'short' }).replace('.', '');
  return s.charAt(0).toUpperCase() + s.slice(1);
}
function loadTimers() {
  try { return JSON.parse(localStorage.getItem('saar.timers') || '[]'); } catch { return []; }
}
let persist = true;
function saveTimers() {
  if (!persist) return;
  try { localStorage.setItem('saar.timers', JSON.stringify(S.timers)); } catch {}
}
const leftOf = (t) => (t.done ? 0 : t.end ? t.end - Date.now() : t.left);
const eq = (on, big) => `<span class="eq ${on ? '' : 'off'} ${big ? 'big' : ''}"><i></i><i></i><i></i><i></i><i></i></span>`;

/* ---------- стопка задач ---------- */
function stack() {
  const timers = [...S.timers].sort((a, b) => (b.done - a.done) || (leftOf(a) - leftOf(b)));
  const list = timers.map((t) => ({ id: t.id, kind: t.done ? 'alarm' : 'timer', t }));
  if (S.media) list.push({ id: 'media', kind: 'media' });
  return list;
}
function topOf(list = stack()) {
  return list.find((a) => a.id === S.current) || list[0] || null;
}
function nextOf(list, cur) {
  if (list.length < 2 || !cur) return null;
  return list[(list.findIndex((a) => a.id === cur.id) + 1) % list.length];
}
function progressOf(a) {
  if (!a) return 0;
  if (a.kind === 'alarm') return 1;
  if (a.kind === 'timer') return 1 - leftOf(a.t) / a.t.total;
  return S.media && S.media.duration_ms ? S.media.position_ms / S.media.duration_ms : 0;
}

/* ---------- таймеры ---------- */
function addTimer(min) {
  const total = min * 60000;
  const t = { id: 't' + Date.now(), name: `Таймер на ${min} мин`, total, end: Date.now() + total, left: null, done: false };
  S.timers.push(t); S.current = t.id; S.panel = null; saveTimers();
}
function tickTimers() {
  let changed = false;
  for (const t of S.timers) {
    if (t.done || !t.end) continue;
    const left = t.end - Date.now();
    if (left <= 0) {
      // Закончился: пробивается наверх, даже если островок спрятан.
      t.done = true; t.end = null; S.current = t.id; S.panel = null; changed = true;
      beep(); render(); setMode('open');
    } else if (left <= 10000 && S.current !== t.id && S.mode !== 'open') {
      S.current = t.id; changed = true;
    }
  }
  if (changed) saveTimers();
}
let audioCtx;
function beep() {
  try {
    audioCtx = audioCtx || new AudioContext();
    audioCtx.resume();
    [0, 0.24, 0.48, 1.1, 1.34, 1.58].forEach((at, i) => {
      const o = audioCtx.createOscillator(), g = audioCtx.createGain();
      o.type = 'sine'; o.frequency.value = i % 3 === 2 ? 1046 : 784;
      const t0 = audioCtx.currentTime + at;
      g.gain.setValueAtTime(0.0001, t0);
      g.gain.exponentialRampToValueAtTime(0.2, t0 + 0.02);
      g.gain.exponentialRampToValueAtTime(0.0001, t0 + 0.2);
      o.connect(g).connect(audioCtx.destination); o.start(t0); o.stop(t0 + 0.22);
    });
  } catch {}
}

/* ---------- цвет музыки — из обложки ---------- */
function tintFromArt(src) {
  if (!src) return island.style.removeProperty('--media');
  const img = new Image();
  img.onload = () => {
    try {
      const c = document.createElement('canvas'); c.width = c.height = 24;
      const g = c.getContext('2d'); g.drawImage(img, 0, 0, 24, 24);
      const d = g.getImageData(0, 0, 24, 24).data;
      let R = 0, G = 0, B = 0, W = 0;
      for (let i = 0; i < d.length; i += 4) {
        const mx = Math.max(d[i], d[i + 1], d[i + 2]), mn = Math.min(d[i], d[i + 1], d[i + 2]);
        const w = (mx - mn) / 255 + 0.02;      // насыщенные точки весят больше
        R += d[i] * w; G += d[i + 1] * w; B += d[i + 2] * w; W += w;
      }
      R /= W; G /= W; B /= W;
      // В HSL: держим цвет светлым и не блёклым, чтобы читался на чёрном.
      const r = R / 255, gg = G / 255, b = B / 255, mx = Math.max(r, gg, b), mn = Math.min(r, gg, b), dd = mx - mn;
      let h = 0;
      if (dd > 0.001) h = mx === r ? ((gg - b) / dd) % 6 : mx === gg ? (b - r) / dd + 2 : (r - gg) / dd + 4;
      h = Math.round((h * 60 + 360) % 360);
      const color = dd < 0.06 ? '#d6d6dc' : `hsl(${h} 62% 72%)`;
      island.style.setProperty('--media', color);
      bubble.style.setProperty('--media', color);
    } catch {}
  };
  img.src = src;
}

/* ---------- системные события ---------- */
function toast(icon, label, value, level) {
  if (S.mode !== 'compact') return;
  S.toast = { icon, label, value, level, until: Date.now() + 2400 };
  render();
}

/* ---------- отрисовка ---------- */
let lastSig = '';
function signature(list, cur) {
  return JSON.stringify([
    list.map((a) => a.id + a.kind), cur && cur.id, S.panel, S.newMin, S.mode,
    S.media && [S.media.title, S.media.artist, S.media.playing, S.media.duration_ms > 0], S.art && S.art.length,
    S.timers.map((t) => [t.id, !!t.end, t.done]), S.toast && [S.toast.label, S.toast.value, S.toast.icon, S.toast.level],
    today(), S.claude,
  ]);
}

function render() {
  const list = stack(), cur = topOf(list);
  const sig = signature(list, cur);
  if (sig !== lastSig) {
    lastSig = sig;
    const showNew = S.panel === 'new' || !cur;
    // Пока открыто окно Claude, капсула служит ему шапкой: развернуть и закрыть.
    const claudeBar = S.claude.open && S.mode === 'compact' && !S.toast;
    S.kind = S.toast && S.mode === 'compact' ? 'system' : claudeBar ? 'claude' : S.mode === 'open' && showNew ? 'timer' : cur ? cur.kind : 'idle';
    S.side = claudeBar ? cur : nextOf(list, cur);    // кто сидит в кружке справа
    island.dataset.kind = S.kind;
    compact.innerHTML = compactHTML(cur);
    card.innerHTML = cardHTML(list, cur);
    bubble.innerHTML = bubbleHTML(S.side);
    bubble.dataset.a = S.kind === 'claude' ? 'open' : 'next';
    buddy.classList.toggle('lit', S.claude.open);
    update(list, cur);        // сначала цифры, потом замер размеров
    layout(list);
  }
  update(list, cur);
}

function compactHTML(cur) {
  let ic, label, val;
  if (S.kind === 'claude') {
    return `<div class="c-main bar"><span class="c-ic">${icon('spark')}</span><span class="c-label">Claude <span>· ${S.claude.full ? 'весь экран' : 'мини-окно'}</span></span>
      <button class="c-btn" data-a="c-full" aria-label="${S.claude.full ? 'Вернуть мини-окно' : 'На весь экран'}">${icon(S.claude.full ? 'shrink' : 'expand', 16)}</button>
      <button class="c-btn" data-a="c-toggle" aria-label="Закрыть Claude">${icon('x', 16)}</button></div>`;
  }
  if (S.toast) {
    ic = icon(S.toast.icon); label = esc(S.toast.label);
    val = (S.toast.level == null ? '' : `<span class="lvl"><i style="width:${clamp(S.toast.level) * 100}%"></i></span>`) + esc(S.toast.value);
  } else if (!cur) {
    ic = icon('calendar'); label = esc(today()); val = '<span data-b="now"></span>';
  } else if (cur.kind === 'alarm') {
    ic = icon('bell'); label = 'Время вышло <span>· ' + esc(cur.t.name) + '</span>'; val = icon('check', 16);
  } else if (cur.kind === 'timer') {
    ic = icon(cur.t.end ? 'timer' : 'pause'); label = esc(cur.t.name); val = '<span data-b="left"></span>';
  } else {
    const m = S.media;
    ic = S.art ? `<img class="c-art" src="${S.art}" alt="">` : icon('note');
    label = esc(m.title) + (m.artist ? ` <span>— ${esc(m.artist)}</span>` : '');
    val = eq(m.playing);
  }
  return `<button class="c-main" data-a="open" aria-label="Раскрыть островок"><span class="c-ic">${ic}</span><span class="c-label">${label}</span><span class="c-val">${val}</span></button>`;
}

function bubbleHTML(next) {
  if (!next) return '';
  const pic = next.kind === 'media' ? (S.art ? `<img src="${S.art}" alt="">` : icon('note', 16)) : icon(next.kind === 'alarm' ? 'bell' : 'timer', 16);
  bubble.style.color = next.kind === 'media' ? 'var(--media)' : next.kind === 'alarm' ? 'var(--alarm)' : 'var(--timer)';
  bubble.setAttribute('aria-label', 'Показать: ' + (next.kind === 'media' ? 'музыка' : next.t.name));
  return `${pic}<svg class="r" width="36" height="36" viewBox="0 0 36 36" aria-hidden="true"><circle cx="18" cy="18" r="17.1" pathLength="100" data-b="bring"/></svg>`;
}

function cardHTML(list, cur) {
  let body;
  if (S.panel === 'new' || !cur) {
    body = `
      <div class="stepper">
        <button class="round" data-a="minus" aria-label="Меньше на минуту">${icon('minus')}</button>
        <div class="num"><div class="digits">${S.newMin}</div><small>минут</small></div>
        <button class="round" data-a="plus" aria-label="Больше на минуту">${icon('plus')}</button>
      </div>
      <div class="presets">${PRESETS.map((n) => `<button class="cap ${n === S.newMin ? 'on' : ''}" data-a="preset" data-v="${n}" aria-label="${n} минут">${n}</button>`).join('')}</div>
      <div class="buttons"><button class="cap fill grow" data-a="start">${solid('play', 16)}Запустить таймер</button></div>`;
  } else if (cur.kind === 'alarm') {
    body = `
      <div class="row">
        <div class="art">${icon('bell', 26)}</div>
        <div class="grow"><div class="title">Время вышло</div><div class="sub">${icon('timer', 14)}${esc(cur.t.name)}</div></div>
      </div>
      <div class="buttons">
        <button class="cap fill grow" data-a="remove" data-v="${cur.id}">${icon('check', 16)}Готово</button>
        <button class="cap" data-a="again" data-v="${cur.id}">${icon('plus', 16)}Ещё 5 мин</button>
      </div>`;
  } else if (cur.kind === 'timer') {
    const t = cur.t;
    body = `
      <div class="row">
        <button class="round tint" data-a="pause" data-v="${t.id}" aria-label="${t.end ? 'Пауза' : 'Продолжить'}">${solid(t.end ? 'pause' : 'play', 20)}</button>
        <button class="round" data-a="more" data-v="${t.id}" aria-label="Добавить минуту">+1</button>
        <button class="round" data-a="remove" data-v="${t.id}" aria-label="Убрать таймер">${icon('x')}</button>
        <div class="grow right">
          <div class="sub">${icon(t.end ? 'timer' : 'pause', 14)}<span data-b="until"></span></div>
          <div class="digits" data-b="left"></div>
        </div>
      </div>
      <div class="track thin"><i data-b="tbar"></i></div>`;
  } else {
    const m = S.media;
    body = `
      <div class="row">
        ${S.art ? `<img class="art" src="${S.art}" alt="">` : `<div class="art">${icon('note', 26)}</div>`}
        <div class="grow"><div class="title">${esc(m.title)}</div><div class="sub">${esc(m.artist || 'Без исполнителя')}</div></div>
        ${eq(m.playing, true)}
      </div>
      ${m.duration_ms ? '<div class="scrub"><span data-b="mpos"></span><div class="track"><i data-b="mbar"></i></div><span data-b="mleft"></span></div>' : ''}
      <div class="transport">
        <button class="glyph" data-a="m-prev" aria-label="Предыдущий трек">${solid('prev', 24)}</button>
        <button class="glyph" data-a="m-toggle" aria-label="${m.playing ? 'Пауза' : 'Играть'}">${solid(m.playing ? 'pause' : 'play', 30)}</button>
        <button class="glyph" data-a="m-next" aria-label="Следующий трек">${solid('next', 24)}</button>
      </div>`;
  }
  const tabs = list.map((a) => {
    const on = S.panel !== 'new' && cur && a.id === cur.id;
    const color = a.kind === 'media' ? 'var(--media)' : a.kind === 'alarm' ? 'var(--alarm)' : 'var(--timer)';
    const pic = a.kind === 'media' ? (S.art ? `<img src="${S.art}" alt="">` : icon('note')) : icon(a.kind === 'alarm' ? 'bell' : 'timer');
    const name = a.kind === 'media' ? 'Музыка' : a.t.name;
    return `<button class="tab ${on ? 'on' : ''}" style="--tab:${color}" data-a="tab" data-v="${a.id}" aria-label="${esc(name)}">${pic}</button>`;
  }).join('');
  const plus = list.length ? `<button class="tab ${S.panel === 'new' ? 'on' : ''}" style="--tab:var(--timer)" data-a="new" aria-label="Новый таймер">${icon('plus')}</button>` : '';
  const player = S.panel !== 'new' && cur && cur.kind === 'media' ? `<button class="cap small" data-a="m-open">${icon('open', 14)}Плеер</button>` : '';
  const claude = `<button class="tab ${S.claude.open ? 'on' : ''}" style="--tab:var(--claude)" data-a="c-toggle" aria-label="Claude">${icon('spark')}</button>`;
  return `${body}<div class="foot">${tabs}${plus}${claude}<span class="grow"></span>${player}<button class="cap small" data-a="hide">${icon('up', 14)}Спрятать</button></div>`;
}

// Меняющиеся цифры и полоски — без пересборки разметки, чтобы не терять нажатия.
function update(list = stack(), cur = topOf(list)) {
  const set = (key, text) => document.querySelectorAll(`[data-b="${key}"]`).forEach((el) => { if (el.textContent !== text) el.textContent = text; });
  const width = (key, p) => document.querySelectorAll(`[data-b="${key}"]`).forEach((el) => { el.style.width = `${clamp(p) * 100}%`; });
  set('now', clock(new Date()));
  if (cur && cur.kind === 'timer') {
    const t = cur.t;
    set('left', fmt(leftOf(t)));
    set('until', t.end ? `до ${clock(new Date(t.end))}` : 'на паузе');
    width('tbar', progressOf(cur));
  } else if (cur && cur.kind === 'media' && S.media && S.media.duration_ms) {
    const m = S.media;
    set('mpos', fmt(m.position_ms)); set('mleft', '−' + fmt(m.duration_ms - m.position_ms));
    width('mbar', progressOf(cur));
  }
  const p = S.toast || S.kind === 'claude' ? 0 : clamp(progressOf(cur));
  ring.style.strokeDasharray = `${p * 100} 100`;
  ring.style.opacity = p > 0.012 ? 1 : 0;
  const b = $('[data-b="bring"]');
  if (b) b.style.strokeDasharray = `${clamp(progressOf(S.side)) * 100} 100`;
}

/* ---------- размеры и область нажатий ---------- */
let rectTimer, lastArea = 0;
function layout(list = stack()) {
  let w, h, rect;
  const hasBubble = S.mode === 'compact' && !!S.side && !S.toast;
  const hasBuddy = S.mode === 'compact';
  if (S.mode === 'open') {
    w = CARD_W; h = card.offsetHeight;
    island.style.width = w + 'px'; island.style.height = h + 'px';
    rect = [(WIN_W - w) / 2, 0, w, TOP + h];
  } else if (S.mode === 'hidden') {
    island.style.width = ''; island.style.height = '';
    rect = [(WIN_W - 120) / 2, 0, 120, 16];
  } else {
    w = WIDTH[S.kind] || WIDTH.idle;
    island.style.width = w + 'px'; island.style.height = '';
    // Кружок стоит справа от капсулы; вся группа остаётся по центру.
    // Слева — значок Claude, справа — кружок задачи; вся группа остаётся по центру.
    const shift = 21 - (hasBubble ? 21 : 0);
    island.style.marginLeft = shift + 'px';
    bubble.style.transform = `translateX(${w / 2 + 6 + shift}px)`;
    buddy.style.transform = `translateX(${shift - w / 2 - 42}px)`;
    rect = [(WIN_W - w) / 2 + shift - 48, 0, w + 54 + (hasBubble ? 42 : 0), TOP + 36 + 6];
  }
  if (S.mode !== 'compact') island.style.marginLeft = '';
  bubble.classList.toggle('on', hasBubble);
  buddy.classList.toggle('on', hasBuddy);
  // Область нажатий: растёт сразу, сжимается после анимации.
  const area = rect[2] * rect[3];
  clearTimeout(rectTimer);
  const send = () => invoke('set_hit_rect', { x: rect[0], y: rect[1], w: rect[2], h: rect[3] });
  if (area < lastArea) rectTimer = setTimeout(send, 450); else send();
  lastArea = area;
}
function setMode(mode) {
  if (mode === S.mode) return;
  S.mode = mode;
  if (mode !== 'compact') S.toast = null;
  if (mode !== 'open') S.panel = null;
  island.dataset.mode = mode;
  render();
  invoke('note', { text: `mode=${mode} kind=${S.kind}` });
}

/* ---------- действия ---------- */
function cycle(step) {
  const list = stack();
  if (list.length < 2) return;
  const i = Math.max(0, list.findIndex((a) => a.id === (topOf(list) || {}).id));
  S.current = list[(i + step + list.length) % list.length].id; S.panel = null;
  render();
}
const actions = {
  open: () => setMode('open'),
  hide: () => setMode('hidden'),
  next: () => cycle(1),
  tab: (v) => { S.current = v; S.panel = null; render(); },
  new: () => { S.panel = 'new'; render(); },
  minus: () => { S.newMin = Math.max(1, S.newMin - 1); render(); },
  plus: () => { S.newMin = Math.min(180, S.newMin + 1); render(); },
  preset: (v) => { S.newMin = Number(v); render(); },
  start: () => { addTimer(S.newMin); render(); },
  pause: (v) => {
    const t = S.timers.find((x) => x.id === v); if (!t) return;
    if (t.end) { t.left = t.end - Date.now(); t.end = null; } else { t.end = Date.now() + t.left; t.left = null; }
    saveTimers(); render();
  },
  more: (v) => {
    const t = S.timers.find((x) => x.id === v); if (!t) return;
    if (t.end) t.end += 60000; else t.left += 60000;
    t.total += 60000; saveTimers(); render();
  },
  again: (v) => {
    const t = S.timers.find((x) => x.id === v); if (!t) return;
    t.done = false; t.total = 300000; t.end = Date.now() + 300000; saveTimers(); setMode('compact'); render();
  },
  remove: (v) => {
    S.timers = S.timers.filter((x) => x.id !== v); saveTimers();
    if (S.current === v) S.current = null;
    if (!stack().length) setMode('compact');
    render();
  },
  'c-toggle': () => {
    if (!T) { S.claude = { open: !S.claude.open, full: false }; }   // просмотр в браузере
    invoke('claude_toggle'); if (S.mode === 'open') setMode('compact'); render();
  },
  'c-full': () => { if (!T) S.claude.full = !S.claude.full; invoke('claude_full'); render(); },
  'm-prev': () => invoke('media_control', { action: 'prev' }),
  'm-next': () => invoke('media_control', { action: 'next' }),
  'm-toggle': () => { if (S.media) { S.media.playing = !S.media.playing; render(); } invoke('media_control', { action: 'toggle' }); },
  'm-open': () => { invoke('focus_app', { app: S.media ? S.media.app : '' }); setMode('compact'); },
};

document.addEventListener('click', (e) => {
  if (S.mode === 'hidden') { if (e.target.closest('#island')) setMode('compact'); return; }
  const el = e.target.closest('[data-a]');
  // После нажатия карточка может стать ниже и «уйти» из-под курсора — не сворачиваем сразу.
  graceUntil = Date.now() + 4000;
  if (el && actions[el.dataset.a]) actions[el.dataset.a](el.dataset.v);
});

// Колесо: вверх — свернуть и спрятать, вниз — показать и раскрыть, вбок — листать стопку.
let wheelAt = 0;
document.addEventListener('wheel', (e) => {
  e.preventDefault();
  if (Date.now() - wheelAt < 320) return;
  const dx = e.deltaX, dy = e.deltaY;
  if (Math.abs(dx) > Math.abs(dy) && Math.abs(dx) > 8) { wheelAt = Date.now(); return cycle(dx > 0 ? 1 : -1); }
  if (Math.abs(dy) < 4) return;
  wheelAt = Date.now();
  if (dy < 0) setMode(S.mode === 'open' ? 'compact' : 'hidden');
  else setMode(S.mode === 'hidden' ? 'compact' : 'open');
}, { passive: false });

// Ушёл с карточки — она сама сворачивается (кроме сработавшего таймера).
let leaveTimer, graceUntil = 0;
island.addEventListener('mouseleave', () => {
  clearTimeout(leaveTimer);
  if (S.mode !== 'open') return;
  leaveTimer = setTimeout(() => {
    const cur = topOf();
    if (S.mode === 'open' && !(cur && cur.kind === 'alarm')) setMode('compact');
  }, Math.max(900, graceUntil - Date.now()));
});
island.addEventListener('mouseenter', () => clearTimeout(leaveTimer));

/* ---------- события системы ---------- */
listen('media', (e) => {
  if (isDemo) return;        // в примере музыка ненастоящая
  S.media = e.payload || null;
  if (!S.media) { S.art = null; tintFromArt(null); if (S.current === 'media') S.current = null; }
  render();
});
listen('media-art', (e) => { if (isDemo) return; S.art = e.payload || null; tintFromArt(S.art); render(); });
listen('audio', (e) => {
  const { value, initial } = e.payload, prev = S.audio;
  S.audio = value;
  if (initial || !value || !prev) return;
  if (value.device !== prev.device) toast('headphones', value.device || 'Новое устройство звука', 'подключено', null);
  else if (value.muted) toast('mute', 'Звук выключен', '0%', 0);
  else toast('volume', 'Громкость', value.volume + '%', value.volume / 100);
});
listen('power', (e) => {
  const { value, initial } = e.payload, prev = S.power;
  S.power = value;
  if (initial || !value || !prev || !value.has_battery || value.plugged === prev.plugged) return;
  toast(value.plugged ? 'bolt' : 'battery', value.plugged ? 'Зарядка подключена' : 'Работа от батареи', value.percent + '%', value.percent / 100);
});
listen('claude', (e) => { S.claude = e.payload || { open: false, full: false }; render(); });
listen('toggle-hide', () => setMode(S.mode === 'hidden' ? 'compact' : 'hidden'));
listen('show', () => { if (S.mode === 'hidden') setMode('compact'); });

/* ---------- запуск ---------- */
let isDemo = false;
function demo() {
  isDemo = true;
  // Пример данных: просмотр в браузере и проверочный запуск. Ничего не сохраняет.
  persist = false; S.timers = [];
  S.media = { title: 'Midnight City', artist: 'M83', app: 'Spotify.exe', playing: true, position_ms: 84000, duration_ms: 243000 };
  addTimer(25);
  setInterval(() => { if (S.media && S.media.playing) S.media.position_ms = Math.min(S.media.duration_ms, S.media.position_ms + 500); }, 500);
}

setInterval(() => {
  tickTimers();
  if (S.toast && Date.now() > S.toast.until) S.toast = null;
  render();
}, 500);

buddy.innerHTML = icon('spark', 18);

(async () => {
  let boot = null;
  try { boot = await invoke('boot'); } catch {}
  if (!T) document.documentElement.classList.add('demo');
  if (!T || (boot && boot.demo)) demo();
  render();
  layout();
  invoke('ready');
  invoke('claude_state');
  invoke('note', { text: `started kind=${S.kind} stack=${stack().length}` });
})();
