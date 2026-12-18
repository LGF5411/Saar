// Saar — логика островка.
// Правила: клик по свёрнутому островку только раскрывает карточку («заглянуть»),
// программа открывается отдельной кнопкой; задачи лежат стопкой, срочное всплывает само.

const T = window.__TAURI__;
const invoke = T ? T.core.invoke : async () => {};
const listen = T ? T.event.listen : async () => {};
const $ = (s, r = document) => r.querySelector(s);
const island = $('#island'), compact = $('#compact'), card = $('#card'), line = $('#line i');

const WIN_W = 480;                 // ширина окна из tauri.conf.json
const SIZE = { compact: [338, 36], hidden: [140, 10], open: [404, 0] };
const PRESETS = [5, 10, 15, 25, 45, 60];

const S = {
  mode: 'compact',   // hidden · compact · open
  timers: loadTimers(),
  media: null, art: null,
  current: null,     // id задачи сверху стопки: id таймера или 'media'
  panel: null,       // 'new' — панель нового таймера
  newMin: 15,
  toast: null,       // короткое системное событие в свёрнутом виде
  audio: null, power: null,
};

/* ---------- мелочи ---------- */
const esc = (s) => String(s ?? '').replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
const pad = (n) => String(n).padStart(2, '0');
function fmt(ms) {
  const s = Math.max(0, Math.ceil(ms / 1000));
  const h = Math.floor(s / 3600), m = Math.floor((s % 3600) / 60);
  return h ? `${h}:${pad(m)}:${pad(s % 60)}` : `${m}:${pad(s % 60)}`;
}
const clock = (d) => `${pad(d.getHours())}:${pad(d.getMinutes())}`;
function today() {
  const s = new Date().toLocaleDateString('ru-RU', { weekday: 'short', day: 'numeric', month: 'long' });
  return s.charAt(0).toUpperCase() + s.slice(1);
}
function loadTimers() {
  try { return JSON.parse(localStorage.getItem('saar.timers') || '[]'); } catch { return []; }
}
function saveTimers() {
  try { localStorage.setItem('saar.timers', JSON.stringify(S.timers)); } catch {}
}
const leftOf = (t) => (t.done ? 0 : t.end ? t.end - Date.now() : t.left);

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
    [0, 0.22, 0.44].forEach((at, i) => {
      const o = audioCtx.createOscillator(), g = audioCtx.createGain();
      o.type = 'sine'; o.frequency.value = i === 2 ? 880 : 660;
      const t0 = audioCtx.currentTime + at;
      g.gain.setValueAtTime(0.0001, t0);
      g.gain.exponentialRampToValueAtTime(0.18, t0 + 0.02);
      g.gain.exponentialRampToValueAtTime(0.0001, t0 + 0.18);
      o.connect(g).connect(audioCtx.destination); o.start(t0); o.stop(t0 + 0.2);
    });
  } catch {}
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
    list.map((a) => a.id + a.kind), cur && cur.id, S.panel, S.newMin,
    S.media && [S.media.title, S.media.artist, S.media.playing, S.media.duration_ms > 0], !!S.art,
    S.timers.map((t) => [t.id, !!t.end, t.done]), S.toast && [S.toast.label, S.toast.value, S.toast.icon],
    today(),
  ]);
}

function render() {
  const list = stack(), cur = topOf(list);
  const sig = signature(list, cur);
  if (sig !== lastSig) {
    lastSig = sig;
    compact.innerHTML = compactHTML(list, cur);
    card.innerHTML = cardHTML(list, cur);
    const showNew = S.panel === 'new' || !cur;
    island.dataset.kind = S.toast && S.mode === 'compact' ? 'system' : showNew && S.mode === 'open' ? 'timer' : cur ? cur.kind : 'idle';
    update(cur);               // сначала цифры, потом замер высоты
    if (S.mode === 'open') fit();
  }
  update(cur);
}

function compactHTML(list, cur) {
  let ic, label, val;
  if (S.toast) {
    ic = icon(S.toast.icon); label = esc(S.toast.label); val = `<b>${esc(S.toast.value)}</b>`;
  } else if (!cur) {
    ic = icon('calendar'); label = esc(today()); val = `${icon('clock', 14)}<b data-b="now"></b>`;
  } else if (cur.kind === 'alarm') {
    ic = icon('timer'); label = esc(cur.t.name) + ' закончился'; val = `${icon('check', 14)}<b>Готово</b>`;
  } else if (cur.kind === 'timer') {
    ic = icon('timer'); label = esc(cur.t.name);
    val = `${cur.t.end ? '' : icon('pause', 14)}<b data-b="left"></b>`;
  } else {
    const m = S.media;
    ic = S.art ? `<img class="c-art" src="${S.art}" alt="">` : icon('note');
    label = esc(m.title) + (m.artist ? ` <span style="color:var(--muted)">— ${esc(m.artist)}</span>` : '');
    val = (m.playing ? '' : icon('pause', 14)) + (m.duration_ms ? '<b data-b="mleft"></b>' : m.playing ? icon('play', 14) : '');
  }
  const dots = list.length > 1 && !S.toast
    ? `<button class="c-next" data-a="next" aria-label="Следующая задача, всего ${list.length}">${list.slice(0, 5).map((a) => `<i class="${cur && a.id === cur.id ? 'on' : ''}"></i>`).join('')}</button>`
    : '<span style="width:8px"></span>';
  return `<button class="c-main" data-a="open" aria-label="Раскрыть островок"><span class="c-ic">${ic}</span><span class="c-label">${label}</span><span class="c-val">${val}</span></button>${dots}`;
}

function cardHTML(list, cur) {
  let body;
  if (S.panel === 'new' || !cur) {
    body = `
      <div class="head">
        <div class="stepper">
          <button class="btn icon" data-a="minus" aria-label="Меньше на минуту">${icon('minus')}</button>
          <div><div class="big">${S.newMin}</div></div>
          <button class="btn icon" data-a="plus" aria-label="Больше на минуту">${icon('plus')}</button>
          <span class="unit">мин</span>
        </div>
        <span class="grow"></span>
        <button class="btn main" data-a="start">${icon('play', 16)}Запустить</button>
      </div>
      <div class="presets">${PRESETS.map((n) => `<button class="btn ${n === S.newMin ? 'on' : ''}" data-a="preset" data-v="${n}" aria-label="${n} минут">${n}</button>`).join('')}</div>`;
  } else if (cur.kind === 'alarm') {
    body = `
      <div class="head">
        <div class="art">${icon('timer', 26)}</div>
        <div class="titles"><div class="title">Время вышло</div><div class="sub">${icon('check', 14)}${esc(cur.t.name)}</div></div>
      </div>
      <div class="actions">
        <button class="btn main grow" data-a="remove" data-v="${cur.id}">${icon('check', 16)}Готово</button>
        <button class="btn" data-a="again" data-v="${cur.id}">${icon('plus', 16)}Ещё 5 мин</button>
      </div>`;
  } else if (cur.kind === 'timer') {
    const t = cur.t;
    body = `
      <div class="head">
        <div class="art">${icon('timer', 26)}</div>
        <div class="titles"><div class="title">${esc(t.name)}</div><div class="sub">${icon(t.end ? 'clock' : 'pause', 14)}<span data-b="until"></span></div></div>
        <div class="big" data-b="left"></div>
      </div>
      <div class="bar"><div class="track"><i data-b="tbar"></i></div></div>
      <div class="actions">
        <button class="btn" data-a="pause" data-v="${t.id}">${icon(t.end ? 'pause' : 'play', 16)}${t.end ? 'Пауза' : 'Продолжить'}</button>
        <button class="btn" data-a="more" data-v="${t.id}">${icon('plus', 16)}1 мин</button>
        <span class="grow"></span>
        <button class="btn" data-a="remove" data-v="${t.id}">${icon('x', 16)}Убрать</button>
      </div>`;
  } else {
    const m = S.media;
    body = `
      <div class="head">
        ${S.art ? `<img class="art" src="${S.art}" alt="">` : `<div class="art">${icon('note', 26)}</div>`}
        <div class="titles"><div class="title">${esc(m.title)}</div><div class="sub">${icon('note', 14)}${esc(m.artist || 'Без исполнителя')}</div></div>
      </div>
      ${m.duration_ms ? '<div class="bar"><span data-b="mpos"></span><div class="track"><i data-b="mbar"></i></div><span data-b="mdur"></span></div>' : ''}
      <div class="actions">
        <button class="btn icon" data-a="m-prev" aria-label="Предыдущий трек">${icon('prev')}</button>
        <button class="btn icon main" data-a="m-toggle" aria-label="${m.playing ? 'Пауза' : 'Играть'}">${icon(m.playing ? 'pause' : 'play')}</button>
        <button class="btn icon" data-a="m-next" aria-label="Следующий трек">${icon('next')}</button>
        <span class="grow"></span>
        <button class="btn" data-a="m-open">${icon('open', 16)}Открыть плеер</button>
      </div>`;
  }
  const tabs = list.map((a) => {
    const on = S.panel !== 'new' && cur && a.id === cur.id;
    const color = a.kind === 'media' ? 'var(--media)' : a.kind === 'alarm' ? 'var(--alarm)' : 'var(--timer)';
    const pic = a.kind === 'media' ? (S.art ? `<img src="${S.art}" alt="">` : icon('note')) : icon('timer');
    const name = a.kind === 'media' ? 'Музыка' : a.t.name;
    return `<button class="tab ${on ? 'on' : ''}" style="--tab:${color}" data-a="tab" data-v="${a.id}" aria-label="${esc(name)}">${pic}</button>`;
  }).join('');
  const plus = list.length ? `<button class="tab ${S.panel === 'new' ? 'on' : ''}" style="--tab:var(--timer)" data-a="new" aria-label="Новый таймер">${icon('plus')}</button>` : '';
  return `${body}<div class="foot">${tabs}${plus}<span class="grow"></span><button class="link" data-a="hide">${icon('up', 14)}Спрятать</button></div>`;
}

// Меняющиеся цифры и полоски — без пересборки разметки, чтобы не терять нажатия.
function update(cur = topOf()) {
  const set = (key, text) => document.querySelectorAll(`[data-b="${key}"]`).forEach((el) => { if (el.textContent !== text) el.textContent = text; });
  const width = (key, p) => document.querySelectorAll(`[data-b="${key}"]`).forEach((el) => { el.style.width = `${Math.max(0, Math.min(1, p)) * 100}%`; });
  let progress = 0;
  set('now', clock(new Date()));
  if (cur && cur.kind === 'timer') {
    const t = cur.t, left = leftOf(t);
    set('left', fmt(left));
    set('until', t.end ? `до ${clock(new Date(t.end))}` : 'на паузе');
    progress = 1 - left / t.total;
    width('tbar', progress);
  } else if (cur && cur.kind === 'alarm') {
    progress = 1;
  } else if (cur && cur.kind === 'media' && S.media && S.media.duration_ms) {
    const m = S.media;
    set('mleft', '−' + fmt(m.duration_ms - m.position_ms));
    set('mpos', fmt(m.position_ms)); set('mdur', fmt(m.duration_ms));
    progress = m.position_ms / m.duration_ms;
    width('mbar', progress);
  }
  if (S.toast) progress = S.toast.level ?? 0;
  line.style.width = `${Math.max(0, Math.min(1, progress)) * 100}%`;
}

/* ---------- состояния и область нажатий ---------- */
let rectTimer;
function report(mode, delay) {
  clearTimeout(rectTimer);
  const [w, h] = mode === 'open' ? [SIZE.open[0], card.offsetHeight] : SIZE[mode];
  const send = () => invoke('set_hit_rect', { x: (WIN_W - w) / 2, y: 0, w, h });
  delay ? (rectTimer = setTimeout(send, delay)) : send();
}
function fit() {
  island.style.height = card.offsetHeight + 'px';
  report('open');
}
function setMode(mode) {
  if (mode === S.mode && mode !== 'open') return;
  const shrinking = S.mode === 'open' || (S.mode === 'compact' && mode === 'hidden');
  S.mode = mode;
  if (mode !== 'compact') S.toast = null;
  if (mode !== 'open') S.panel = null;
  island.dataset.mode = mode;
  lastSig = ''; render();
  if (mode === 'open') fit();
  else { island.style.height = ''; report(mode, shrinking ? 420 : 0); }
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
    t.done = false; t.total = 300000; t.end = Date.now() + 300000; saveTimers(); render(); setMode('compact');
  },
  remove: (v) => {
    S.timers = S.timers.filter((x) => x.id !== v); saveTimers();
    if (S.current === v) S.current = null;
    render();
    if (!stack().length) setMode('compact');
  },
  'm-prev': () => invoke('media_control', { action: 'prev' }),
  'm-next': () => invoke('media_control', { action: 'next' }),
  'm-toggle': () => { if (S.media) { S.media.playing = !S.media.playing; render(); } invoke('media_control', { action: 'toggle' }); },
  'm-open': () => { invoke('focus_app', { app: S.media ? S.media.app : '' }); setMode('compact'); },
};

island.addEventListener('click', (e) => {
  if (S.mode === 'hidden') return setMode('compact');
  const el = e.target.closest('[data-a]');
  if (el && actions[el.dataset.a]) actions[el.dataset.a](el.dataset.v);
});

// Колесо: вверх — свернуть и спрятать, вниз — показать и раскрыть, вбок — листать стопку.
let wheelAt = 0;
island.addEventListener('wheel', (e) => {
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
let leaveTimer;
island.addEventListener('mouseleave', () => {
  clearTimeout(leaveTimer);
  if (S.mode !== 'open') return;
  leaveTimer = setTimeout(() => {
    const cur = topOf();
    if (S.mode === 'open' && !(cur && cur.kind === 'alarm')) setMode('compact');
  }, 900);
});
island.addEventListener('mouseenter', () => clearTimeout(leaveTimer));

/* ---------- события системы ---------- */
listen('media', (e) => {
  S.media = e.payload || null;
  if (!S.media) { S.art = null; if (S.current === 'media') S.current = null; }
  render();
});
listen('media-art', (e) => { S.art = e.payload || null; render(); });
listen('audio', (e) => {
  const { value, initial } = e.payload, prev = S.audio;
  S.audio = value;
  if (initial || !value || !prev) return;
  if (value.device !== prev.device) toast('headphones', value.device || 'Новое устройство звука', 'подключено', value.volume / 100);
  else if (value.muted) toast('mute', 'Звук выключен', '0%', 0);
  else toast('volume', 'Громкость', value.volume + '%', value.volume / 100);
});
listen('power', (e) => {
  const { value, initial } = e.payload, prev = S.power;
  S.power = value;
  if (initial || !value || !prev || !value.has_battery || value.plugged === prev.plugged) return;
  toast(value.plugged ? 'bolt' : 'battery', value.plugged ? 'Зарядка подключена' : 'Работа от батареи', value.percent + '%', value.percent / 100);
});
listen('toggle-hide', () => setMode(S.mode === 'hidden' ? 'compact' : 'hidden'));

/* ---------- запуск ---------- */
setInterval(() => {
  tickTimers();
  if (S.toast && Date.now() > S.toast.until) S.toast = null;
  render();
}, 500);

if (!T) {
  // Просмотр в браузере без программы: показать пример данных.
  document.documentElement.classList.add('demo');
  S.media = { title: 'Midnight City', artist: 'M83', app: 'Spotify.exe', playing: true, position_ms: 84000, duration_ms: 243000 };
  if (!S.timers.length) addTimer(25);
  setInterval(() => { if (S.media && S.media.playing) S.media.position_ms = Math.min(S.media.duration_ms, S.media.position_ms + 500); }, 500);
}

render();
report('compact');
invoke('ready');
