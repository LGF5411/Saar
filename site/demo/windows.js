/* Островок на странице — настоящие файлы Saar из src/, а вместо Windows — этот файл: он отвечает на вопросы островка
   выдуманными данными. Ничего не сохраняет и никуда не ходит: сеть и хранилище тоже подставные. */
const DEMO_EN = document.documentElement.lang === 'en';

// Сам Saar всегда в WebView2, а страницу откроют и в Safari, и в Firefox — им островок дорисован здесь.
// «Жидкий» слой — SVG-фильтр, область которого идёт за формами: Safari её не пересчитывает, и от островка остаются куски.
// Без фильтра те же формы и тени, только не сливаются. Дорожку и ручку ползунков Firefox знает под своими именами.
if (!/Chrome\//.test(navigator.userAgent)) {
  document.head.append(Object.assign(document.createElement('style'), { textContent: `
    #goo, #goo[data-mode] { filter: none !important; transition: none !important; }
    #goo i { box-shadow: 0 5px 24px rgba(0, 0, 0, 0.2); }
    #goo[data-mode="open"] i { box-shadow: 0 5px 16px rgba(0, 0, 0, 0.32); }
    input[type="range"]::-moz-range-track { height: 5px; border-radius: 3px; background: var(--fill-hover); }
    input[type="range"]::-moz-range-thumb { width: 18px; height: 18px; border: 0; border-radius: 50%; background: #fff; box-shadow: 0 1px 4px rgba(0, 0, 0, 0.5); }` }));
}

// Часы истории: на странице идёт свой день, и островок живёт по нему.
const Clock = (() => {
  const Real = Date; let shift = 0;
  window.Date = class extends Real {
    constructor(...a) { if (a.length) super(...a); else super(Real.now() + shift); }
    static now() { return Real.now() + shift; }
  };
  return {
    // «10:15» сегодня; без времени — настоящие часы посетителя
    set(at) {
      shift = 0;
      if (!at) return;
      const [h, m] = at.split(':').map(Number), d = new Real(); d.setHours(h, m, 0, 0);
      shift = d.getTime() - Real.now();
    },
  };
})();

const Windows = (() => {
  const EN = DEMO_EN, say = (ru, en) => (EN ? en : ru), handlers = {};
  const emit = (name, payload) => (handlers[name] || []).forEach((fn) => fn({ payload }));
  const tell = (what, more) => window.parent.postMessage({ saar: what, ...more }, '*');
  const month = new Date().getMonth(), cold = [11, 0, 1].includes(month), warm = [-3, -2, 3, 9, 15, 19, 22, 21, 16, 9, 4, -1][month];

  /* ---------- хранилище: чистый островок с парой вещей внутри ---------- */
  const app = (name, exe) => ({ name, exe: `C:\\Program Files\\${exe}`, id: '', open: '', title: name, args: '' });
  const at = (x, y, w, h) => ({ screen: 'one', work: { w: 1920, h: 1040 }, at: { x, y, w, h }, max: false, min: false, full: false });
  const screens = [{ name: 'one', main: true, work: { x: 0, y: 0, w: 1920, h: 1040 } }];
  const saved = {
    intro: { done: true }, helloOn: false, eveOn: false, hintsOn: false, breakOn: false, freeOn: false, ny: false, scenes: { evening: false }, updSeen: '0.40.0', ver: '99.0.0',
    city: { name: say('Рига', 'Riga'), lat: 56.95, lon: 24.1 },
    clips: [], ai: 'claude',
    notes: [{ id: 'n1', kind: 'list', title: say('Сегодня', 'Today'), items: [
      { id: 'a', text: say('Ответить на письмо', 'Answer the email'), done: true }, { id: 'b', text: say('Купить билеты на паром', 'Buy ferry tickets'), done: false }, { id: 'c', text: say('Позвонить маме', 'Call mum'), done: false }] }],
    places: [
      { id: 'p1', name: say('учёба', 'study'), clear: true, screens, spots: [
        { ...app(say('Браузер', 'Browser'), 'Browser\\browser.exe'), ...at(0, 0, 1120, 1040) }, { ...app(say('Заметки', 'Notes'), 'Notes\\notes.exe'), ...at(1120, 0, 800, 560) },
        { ...app(say('Словарь', 'Dictionary'), 'Dictionary\\dictionary.exe'), ...at(1120, 560, 400, 480) }, { ...app(say('Музыка', 'Music'), 'Music\\music.exe'), ...at(1520, 560, 400, 480) }] },
      { id: 'p2', name: say('вечер', 'evening'), clear: true, screens, spots: [
        { ...app(say('Музыка', 'Music'), 'Music\\music.exe'), ...at(0, 0, 700, 1040) }, { ...app(say('Чаты', 'Chats'), 'Chats\\chats.exe'), ...at(700, 0, 1220, 1040) }] }],
  };
  const box = new Map(Object.entries(saved).map(([k, v]) => ['saar.' + k, JSON.stringify(v)]));
  const store = { getItem: (k) => (box.has(k) ? box.get(k) : null), setItem: (k, v) => { box.set(k, String(v)); }, removeItem: (k) => { box.delete(k); }, clear: () => box.clear(), key: (i) => [...box.keys()][i] ?? null, get length() { return box.size; } };
  Object.defineProperty(window, 'localStorage', { value: store, configurable: true });

  /* ---------- интернет: погода по времени года, курсы, слова песни, перевод ---------- */
  const TR = {
    'The ferry leaves at half past six. Bring a warm jacket.': 'Паром отходит в половине седьмого. Возьми тёплую куртку.',
    'El ferry sale a las seis y media. Trae una chaqueta abrigada.': 'The ferry leaves at half past six. Bring a warm jacket.',
  };
  const SONG = {
    title: say('Тихая вода', 'Quiet water'), artist: say('Сосны', 'The Pines'),
    lines: EN ? ['Morning takes the fog away', 'Quiet water, quiet day', 'One small island, one small light', 'Keeps the window warm at night', 'And the tide will find its way', 'Quiet water, quiet day']
      : ['Утро снимает с воды туман', 'Тихо качается океан', 'Маленький остров, один огонёк', 'Светит в окно, чтобы вечер был лёгок', 'Волны вернутся к своим берегам', 'Тихо качается океан'],
  };
  const lrc = Array.from({ length: 60 }, (_, i) => `[${String(Math.floor(i * 3.7 / 60)).padStart(2, '0')}:${(i * 3.7 % 60).toFixed(2).padStart(5, '0')}]${SONG.lines[i % 6]}`).join('\n');
  const hour = (i) => new Date(Date.now() + i * 3600e3), code = (i) => (cold ? [71, 71, 3, 3, 2, 2, 71, 3] : [1, 1, 0, 0, 2, 3, 61, 3])[i % 8];
  const forecast = () => {
    const wave = (h) => Math.round(warm + 3 * Math.sin((h - 9) / 24 * Math.PI * 2)), day = (h) => (h >= (cold ? 9 : 6) && h < (cold ? 16 : 21) ? 1 : 0), now = new Date().getHours(), d0 = new Date(); d0.setHours(12, 0, 0, 0);
    const days = Array.from({ length: 7 }, (_, i) => new Date(d0.getTime() + i * 864e5)), iso = (d, t) => `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}T${t}`;
    return {
      current: { temperature_2m: wave(now), apparent_temperature: wave(now) - 2, weather_code: code(0), is_day: day(now), wind_speed_10m: 4, relative_humidity_2m: 78, surface_pressure: 1014 },
      hourly: { time: Array.from({ length: 8 }, (_, i) => hour(i).toISOString()), temperature_2m: Array.from({ length: 8 }, (_, i) => wave((now + i) % 24)), weather_code: Array.from({ length: 8 }, (_, i) => code(i)), precipitation_probability: Array.from({ length: 8 }, (_, i) => (code(i) > 50 ? 70 : 15)), is_day: Array.from({ length: 8 }, (_, i) => day((now + i) % 24)) },
      daily: { time: days.map((d) => d.toISOString()), weather_code: days.map((_, i) => code(i)), temperature_2m_max: days.map((_, i) => warm + 3 + Math.round(2 * Math.sin(i))), temperature_2m_min: days.map((_, i) => warm - 3 + Math.round(2 * Math.cos(i))),
        sunrise: days.map((d) => iso(d, cold ? '09:02' : '05:41')), sunset: days.map((d) => iso(d, cold ? '15:44' : '21:18')), uv_index_max: days.map(() => (cold ? 0.4 : 4.6)), precipitation_sum: days.map(() => 1.2) },
      minutely_15: { time: [], precipitation: [] },
    };
  };
  const answer = (body) => Promise.resolve(new Response(JSON.stringify(body), { headers: { 'content-type': 'application/json' } }));
  window.fetch = (url) => {
    const u = String(url);
    if (u.includes('geocoding-api')) return answer({ results: [{ name: new URL(u).searchParams.get('name'), latitude: 56.95, longitude: 24.1 }] });
    if (u.includes('api.open-meteo.com')) return answer(forecast());
    if (u.includes('er-api.com')) return answer({ result: 'success', rates: { USD: 1, EUR: 0.86, UAH: 42, GBP: 0.75, PLN: 3.65, RUB: 80 } });
    if (u.includes('lrclib.net')) return answer([{ duration: 214, syncedLyrics: lrc }]);
    if (u.includes('mymemory')) { const q = new URL(u).searchParams.get('q'); return answer({ responseStatus: TR[q] ? 200 : 403, responseData: { translatedText: TR[q] || '' }, responseDetails: say('Здесь переводится только фраза со страницы', 'Only the phrase on the page is translated here') }); }
    return Promise.reject(new TypeError('demo'));
  };

  /* ---------- ответы программы ---------- */
  const pic = (bg, d) => 'data:image/svg+xml,' + encodeURIComponent(`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32"><rect width="32" height="32" rx="7" fill="${bg}"/>${d}</svg>`);
  const PIC = {
    'C:\\Music\\music.exe': pic('#1f7f9f', '<path d="M13 22V10l9-2v11" fill="none" stroke="#fff" stroke-width="2.4"/><circle cx="10.6" cy="22" r="3" fill="#fff"/><circle cx="19.6" cy="19" r="3" fill="#fff"/>'),
    'C:\\Chats\\chats.exe': pic('#6f63d9', '<path d="M7 9h18v12H15l-5 4v-4H7z" fill="#fff"/>'),
    'C:\\Browser\\browser.exe': pic('#e9a23b', '<g fill="none" stroke="#fff" stroke-width="2.2"><circle cx="16" cy="16" r="8.4"/><path d="M7.6 16h16.8M16 7.6c5 5 5 11.800 0 16.800M16 7.6c-5 5-5 11.800 0 16.800"/></g>'),
  };
  const scene = () => (typeof Story === 'undefined' ? '' : Story.now);      // какая сцена идёт (story.js)
  const H = 3600, day = (i) => { const d = new Date(Date.now() - i * 864e5); return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`; };
  const apps = say(['Браузер', 'Редактор кода', 'Чаты', 'Заметки'], ['Browser', 'Code editor', 'Chats', 'Notes']);
  const week = () => ({ today: day(0), off: false, days: [[6, 5.2, 1.1, 1.4], [5, 7.4, 0.5, 2.2], [4, 3.1, 0, 0.6], [3, 6.8, 2.2, 1], [2, 6, 1.8, 2.5], [1, 5.4, 1.5, 1.2], [0, 6.3, 1.4, 2.1]].map(([i, pc, game, music]) => ({
    date: day(i), pc: pc * H, game: game * H, music: music * H, first: '08:31', last: '23:38', games: game ? { [say('Маяк', 'Lighthouse')]: game * H } : {},
    apps: { [apps[0]]: 2.2 * H, [apps[1]]: 1.4 * H, [apps[2]]: 0.6 * H, [apps[3]]: 0.4 * H }, tracks: { [`${SONG.artist} — ${SONG.title}`]: 0.9 * H }, done: { timer: 2, todo: 4, shot: 1 } })) });
  const sound = (key, name, volume, playing) => ({ key, name, volume, muted: false, playing, level: playing ? 0.3 : 0 });
  const sounds = { list: [sound('C:\\Music\\music.exe', say('Музыка', 'Music'), 70, true), sound('C:\\Chats\\chats.exe', say('Чаты', 'Chats'), 85, false), sound('C:\\Browser\\browser.exe', say('Браузер', 'Browser'), 100, false)], player: 'C:\\Music\\music.exe' };
  const audio = { device: say('Наушники (USB)', 'Headphones (USB)'), volume: 62, muted: false };
  const answers = {
    boot: () => ({ version: '0.42.0', region: { country: '', inches: false, hours12: false }, firstRun: false }),
    note: () => {}, copy_text: () => true,
    day_get: week, app_sounds: () => JSON.parse(JSON.stringify(sounds)),
    set_app_sound: (a) => { const s = sounds.list.find((x) => x.key === a.key); if (s) Object.assign(s, a.percent != null ? { volume: a.percent } : {}, a.muted != null ? { muted: a.muted } : {}); return true; },
    set_volume: (a) => { audio.volume = a.percent; emit('audio', { value: { ...audio }, initial: true }); return true; },
    audio_outputs: () => [{ id: 'a', name: audio.device, default: true }, { id: 'b', name: say('Динамики (Realtek Audio)', 'Speakers (Realtek Audio)'), default: false }],
    radios: () => ({ wifi: true, bluetooth: true, net: { kind: 'wifi', name: 'Home' }, devices: [] }),
    screens_get: () => [{ index: 0, name: 'Generic PnP Monitor', percent: scene() === 'night' ? 40 : 75 }], screen_set: () => true, shelf_thumb: (a) => PIC[a.path] || null, perf_access: () => ({ access: 'ok', tool: true }), is_game: () => false, tr_hotkeys: (a) => [a.on, a.on],
    top_apps: () => [[apps[0], 7, 1890, 24], [apps[1], 3, 940, 11], [apps[2], 1, 420, 6]].map(([name, cpu, ram_mb, count]) => ({ name, cpu, ram_mb, count, keep: false })),
    start_apps: () => apps.concat(say(['Калькулятор', 'Музыка', 'Почта'], ['Calculator', 'Music', 'Mail'])).map((name, i) => ({ name, id: 'demo' + i })),
    running_apps: () => [], files_find: () => ({ done: true, hits: [] }), words_state: () => ({ ready: true, busy: false, size: 31117736 }),
    own_size: () => ({ now: null, idle: null, game: null }), quick_hotkey: () => true, media_control: (a) => { if (a.action === 'toggle') song.playing = !song.playing; else song.position_ms = 0; emit('media', { ...song }); return true; },
    media_seek: (a) => { song.position_ms = a.ms; return true; },
    set_hit_rect: (a) => tell('rect', { rect: [a.x, a.y, a.w, a.h] }), set_bar_rect: (a) => tell('bar', { rect: [a.x, a.y, a.w, a.h] }),
    places_look: () => ({ spots: saved.places[0].spots, screens }),
    places_go: (a) => { a.spots.forEach((_, i) => setTimeout(() => { emit('places', { name: a.name, ready: i + 1, total: a.spots.length, done: i + 1 === a.spots.length, lost: [] }); tell('place', { name: a.name, ready: i + 1 }); }, 420 * (i + 1))); return true; },
    places_back: () => { setTimeout(() => { emit('places', { back: true }); tell('place', { name: '', ready: 0 }); }, 300); return true; },
    words_ask: () => null,
  };
  // Чего на странице не бывает: окна, снимки, питание. Островок говорит об этом сам.
  const REAL = /^(mini_(open|toggle)|launch_app|snip_start|rec_start|power_action|quit|focus_app|mark_open|phone_|pin_|set_radio|close_app|clean$|toasts_enable|update_|perf_grant|set_lang|toast_open|shelf_(paste|reveal|drag))/;
  async function invoke(cmd, a = {}) {
    if (REAL.test(cmd)) { if (scene()) Story.only(); return null; }
    const said = answers[cmd] ? await answers[cmd](a) : null;
    return said === undefined ? null : said;
  }
  window.__TAURI__ = { core: { invoke }, event: {
    listen: async (name, fn) => { (handlers[name] = handlers[name] || []).push(fn); return () => {}; },
    emit: (name, p) => { emit(name, p); if (name === 'words-ask') setTimeout(() => emit('words-said', { id: p.id, out: p.lines.map((l) => TR[l.trim()] || l) }), 60); },
  } };

  /* ---------- музыка: своя песня, своя обложка, свой ритм ---------- */
  const song = { title: SONG.title, artist: SONG.artist, app: 'Music.exe', playing: true, position_ms: 41000, duration_ms: 214000, can_seek: true };
  const cover = 'data:image/svg+xml,' + encodeURIComponent('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 96 96"><rect width="96" height="96" fill="#8fd3e8"/><circle cx="62" cy="38" r="15" fill="#fff3c4"/><rect y="54" width="96" height="42" fill="#1f7f9f"/><path d="M8 58c10-9 20-14 30-14s16 6 24 14z" fill="#174a57"/><path d="M52 62h26M56 70h18M60 78h10" stroke="#fff3c4" stroke-width="3" stroke-linecap="round" opacity=".8"/></svg>');
  setInterval(() => { if (song.playing) { song.position_ms = (song.position_ms + 1000) % song.duration_ms; emit('media', { ...song }); } }, 1000);
  setInterval(() => {      // ~96 ударов в минуту с тихими местами: кромка островка танцует под него
    if (!song.playing || document.hidden) return;
    const t = performance.now() / 1000, beat = (t * 1.6) % 1, half = (t * 0.8 + 0.5) % 1;
    emit('level', Math.min(1, 0.1 + 0.34 * Math.exp(-beat * 6) + 0.16 * Math.exp(-half * 7) + 0.07 * Math.sin(t * 5.1) ** 2));
  }, 40);
  setInterval(() => {
    if (document.hidden) return;
    const wave = (base, k, a = 9) => Math.round(base + a * Math.sin(performance.now() / k) + 3 * Math.random());
    const game = scene() === 'game';
    emit('stats', { cpu: wave(game ? 46 : 14, 4000), ram: game ? 58 : 47, ram_used_gb: game ? 9.3 : 7.5, ram_total_gb: 16, gpu: { name: 'GeForce RTX 3060', load: wave(game ? 82 : 9, 2600, 6), temp: game ? 64 : 41, vram: game ? 61 : 14 }, down: 2.4e6, up: 1.2e5 });
    if (game) { emit('fps', { state: 'ok', frames: 140, fps: wave(142, 1700, 4), low: wave(112, 2300, 3), frame_ms: 7, latency_ms: 13.4, mode: 'full' }); emit('ping', { ms: wave(21, 3100, 2) }); }
  }, 1500);

  return { emit, tell, song, cover, sounds, audio, week, say, PHRASE: Object.keys(TR)[EN ? 1 : 0] };
})();
