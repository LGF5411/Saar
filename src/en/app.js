// Сделано из src/app.js (lang/build.js) — править там.
// Saar — логика островка.
// Правила: клик по свёрнутому островку только раскрывает карточку («заглянуть»),
// программа открывается отдельной кнопкой; задачи лежат стопкой, срочное всплывает само.

const T = window.__TAURI__;
const invoke = T ? T.core.invoke : async () => null;
// В браузере (просмотр без Tauri) события можно прислать руками: emitDemo('kbd', {...}).
const demoHandlers = {};
const listen = T ? T.event.listen : async (name, fn) => { (demoHandlers[name] = demoHandlers[name] || []).push(fn); };
const emitDemo = (name, payload) => (demoHandlers[name] || []).forEach((fn) => fn({ payload }));
const $ = (s, r = document) => r.querySelector(s);
const island = $('#island'), compact = $('#compact'), card = $('#card');
const ring = $('#ring rect'), bubble = $('#bubble'), buddy = $('#buddy'), droplet = $('#drop');
const goo = $('#goo'), twins = [[island, $('#g-island')], [bubble, $('#g-bubble')], [buddy, $('#g-buddy')], [droplet, $('#g-drop')]];

const WIN_W = 760;      // ширина окна из tauri.conf.json — менять вместе
const WIN_H = 740;      // высота окна оттуда же
const TOP = 8;          // отступ капсулы от края экрана (--top в style.css)
const CARD_W = 680;
// Карточка не ниже окна: снизу остаётся 32 px под тень (иначе край окна режет её прямоугольником),
// а длинная страница прокручивается внутри — вкладки и низ с «Свернуть» всегда видны (fitCard).
const CARD_MAX = WIN_H - TOP - 32;
// Пять вкладок по делам, а не двенадцать по функциям (его «меню перегружено», 21.12); «Настройки» — шестерёнка.
// Внутри вкладки — подвкладки, страницы прежние. Вкладка открывает свою первую страницу.
const GROUPS = [
  ['home', 'home', 'Home', [['home', 'grid', 'Overview'], ['weather', 'cloud', 'Weather'], ['day', 'chart', 'Today'], ['ai', 'spark', 'AI']]],
  ['screen', 'crop', 'Screen', [['screen', 'crop', 'Capture'], ['subs', 'subs', 'Subtitles'], ['text', 'text', 'Text'], ['places', 'windows', 'Workspaces']]],
  ['pocket', 'pocket', 'Pocket', [['clip', 'clip', 'Clipboard'], ['shelf', 'tray', 'Shelf'], ['phone', 'phone', 'Phone']]],
  ['note', 'edit', 'Notes', [['note', 'edit', 'Notes'], ['talk', 'mic', 'Dictation'], ['gist', 'gist', 'Video notes']]],
  ['sys', 'cpu', 'System', [['pc', 'cpu', 'PC'], ['control', 'sliders', 'Controls'], ['game', 'gamepad', 'Game'], ['scenes', 'wand', 'Scenes']]],
];
// Страницы без своей подвкладки подсвечивают ту, из которой в них попадают.
const PAGE_AS = { city: 'weather', add: 'home', qr: 'clip', fresh: 'clip', free: 'game', ny: 'home', checkup: 'game', play: 'game', cs: 'game', report: 'settings', news: 'settings' };
const groupOf = (page) => GROUPS.find((g) => g[3].some((x) => x[0] === (PAGE_AS[page] || page))) || null;
const WIDTH = { idle: 178, idleWeather: 226, idleNy: 276, timer: 272, alarm: 304, media: 316, system: 292, mini: 262, notice: 316, rec: 252, dl: 316, tel: 316, call: 132, live: 236, claude: 416, talk: 320, talking: 416, asking: 344, cs: 316, gist: 316 };
const PRESETS = [5, 10, 15, 25, 45, 60];
const CLAUDE = { id: 'claude', url: 'https://claude.ai/new', name: 'Claude' };
// Сервисы, которые удобно держать в мини-окне (предлагаются при добавлении в док).
const WEB_PRESETS = [
  { id: 'telegram', name: 'Telegram', url: 'https://web.telegram.org/a/' },
  { id: 'ytmusic', name: 'YouTube Music', url: 'https://music.youtube.com/' },
  { id: 'spotify', name: 'Spotify', url: 'https://open.spotify.com/' },
  { id: 'gcal', name: 'Calendar', url: 'https://calendar.google.com/' },
  { id: 'gmail', name: 'Gmail', url: 'https://mail.google.com/' },
  { id: 'github', name: 'GitHub', url: 'https://github.com/' },
];

const store = {
  get(key, fallback) { try { const v = localStorage.getItem('saar.' + key); return v ? JSON.parse(v) : fallback; } catch { return fallback; } },
  set(key, value) { if (persist) { try { localStorage.setItem('saar.' + key, JSON.stringify(value)); } catch {} } },
};
let persist = true;

const S = {
  outs: null, periph: null, periphLast: {}, periphPrev: {},
  shelf: store.get('shelf', []).filter((f) => f && f.path),   // полка: только пути, сами файлы лежат на своих местах
  thumbs: {}, shelfSel: [], dropping: 0, dropOpened: false, dragOut: 0, shelfMsg: null,
  clipImgs: [], clipLast: 'text', cimgMsg: null, pins: 0,   // картинки из буфера: только уменьшенные копии, сами — в памяти программы
  radios: null, radiosAt: 0, radioDenied: false,
  notes: loadNotes(), noteCur: store.get('noteCur', null), noteRename: null,   // заметки и списки дел — вкладками
  clean: null, cleanMsg: '',
  rec: null, recAudio: store.get('recAudio', true), recLast: null, recBusy: false,   // запись экрана
  mode: 'compact',   // hidden · compact · open
  kind: 'idle',      // что показано в капсуле: idle · timer · alarm · media · system · mini · notice
  page: null,        // страница карточки: null (текущая задача или «дом») · home · new · weather · pc · add · city
  timers: store.get('timers', []),
  notices: [],       // важные сообщения (дождь, перегрев): висят, пока не закроешь или не истекут
  media: null, art: null,
  current: null,     // id задачи сверху стопки
  newMin: 15,
  toast: null,       // короткое системное событие в свёрнутом виде
  drop: null, dropHover: null,   // капля с действиями рядом с капсулой: скопировал, снял экран, скачал
  qr: null, qrCopied: false,     // QR-код ссылки из капли (страница «qr»)
  audio: null, power: null,
  mini: { id: null, title: null, full: false },   // открытое мини-окно (Claude или сервис из дока)
  dock: store.get('dock', []),                    // закреплённые: {type:'app',path,name,icon} | {type:'web',id,url,name}
  running: null,     // открытые сейчас программы (для страницы «Закрепить»)
  city: store.get('city', null),                  // {name, lat, lon}
  weather: null,     // {stamp, t, feels, code, day, wind, hours[], days[], rainIn}
  cityError: '',
  stats: null, cpuHist: [], gpuHist: [],
  clips: [],         // история буфера обмена: только в памяти, после перезапуска пусто
  copied: -1,        // какой элемент истории только что скопирован
  mic: { app: null, apps: [], muted: null },      // кто держит микрофон: главная программа и все
  note: store.get('note', ''), rates: store.get('rates', null), ratesAt: store.get('ratesAt', 0), calc: null, ai: store.get('ai', 'duck'), aiq: store.get('aiq', ''), aiOut: store.get('aiOut', 'mini'),
  reminders: store.get('reminders', []), remError: false,
  gameOn: store.get('game', true), game: false, perf: false, perfFail: false, procs: null,
  // Строка в игре: где (своё место для игры важнее общего), сколько показывать, счётчик кадров и его разрешение.
  barSide: store.get('barSide', 'right'), barSides: store.get('barSides', {}), barMode: store.get('barMode', 'standard'),
  gameExe: store.get('lastGame', ''), fps: null, ping: null, fpsOn: store.get('fpsOn', true), pmAccess: null, pmTool: true, pmBusy: false, pmMsg: '',
  auto: null, version: '', intro: null, langMsg: '',      // знакомство и язык — intro.js
  upd: { state: 'idle' }, updSeen: store.get('updSeen', ''), updLater: false,   // обновление: состояние проверки и скачивания
  clipQuery: '', text: store.get('text', ''), textDone: '', confirm: null,
  apps: null, appsAt: 0, appUse: store.get('appUse', {}), quick: null, quickTr: null, quickHot: null,   // быстрая строка
  tips: store.get('tips', true), tip: null, tipCopied: null, homeCur: store.get('homeCur', null),     // умный буфер
  filesOn: store.get('filesOn', true), files: null,      // файлы в строке: искать ли их и что нашлось { q, list, done, sel }
  places: store.get('places', []).filter((p) => p && p.id && Array.isArray(p.spots)),      // рабочие места (0.39)
  pl: { look: null, off: null, edit: null, msg: null, busy: null, back: false, fresh: null, name: '', site: '' },      // что открыто сейчас; отмеченное «не брать»; какое место правят; набранное в полях
  trKey: store.get('trKey', true), trHot: null, liveHot: null,     // перевод по Ctrl+Alt+T и живой по Ctrl+Alt+Shift+T: включены ли и свободны ли клавиши
  // Утро, вечер и «День в цифрах»: сегодня (от Saar раз в 30 с), последние дни, включено ли и во сколько итоги.
  day: null, days: null, dayOff: false, helloShown: '', eveShown: '',
  helloOn: store.get('helloOn', true), eveOn: store.get('eveOn', true), eveAt: store.get('eveAt', 21),
  // Индикаторы: язык ввода, идущие загрузки браузера, мониторы с яркостью по кабелю (DDC/CI).
  kbd: null, dls: [], screens: null,
  // Сообщения мессенджеров (уведомления Windows): включено ли, что ответил Windows, последние — только в памяти.
  msgOn: store.get('msgOn', false), msgAccess: '', msgs: [], msgMute: store.get('msgMute', []),
  callsOn: store.get('callsOn', false), calls: [], callsHeld: 0,      // Claude зовёт сам (calls.js): включено ли, непрочитанные зовы, сколько пришло за игру или созвон
  // Перерывы: жучок мягко зовёт размяться после стольких минут за компьютером без перерыва.
  breakOn: store.get('breakOn', true), breakEvery: store.get('breakEvery', 60),
  // Сценарии (0.31): что Saar делает сам — игра, вечер, фокус, созвон; включено каждое отдельно.
  sc: { game: true, evening: true, focus: true, call: true, ...store.get('scenes', {}) },
  gameClose: store.get('gameClose', {}),   // что закрывать при запуске игры: { 'cs2.exe': ['chrome.exe', …] }
  gamePower: store.get('gamePower', false), gameSess: store.get('gameSess', null), gameBack: null,   // высокая производительность на время игры; идущая игра (переживает перезапуск Saar); что вернуть
  eveBri: store.get('eveBri', 40), eveFrom: store.get('eveFrom', 'sun'), eve: store.get('eve', null),   // вечер: до какой яркости, с какого часа; что было днём
  callApp: '', micAt: 0, callAt: 0, callSkip: store.get('callSkip', []),         // созвон: чья программа и с какого времени (от 4 с)
  quietErr: '',                             // «Не беспокоить» в Windows на время фокуса: почему не включилось
  mix: null, duckTo: store.get('duckTo', 35), duck: store.get('duck', null), duckAsked: store.get('duckAsked', false), winDuck: null, winDuckWas: store.get('winDuckWas', null), duckHelp: null,   // звук по программам и музыка тише на созвоне — mix.js
  hold: '', held: 0,                        // почему сообщения сейчас ждут и сколько пришло
  hintsOn: store.get('hintsOn', true), hint: null, used: store.get('used', {}), hintsSeen: store.get('hintsSeen', []),   // подсказки жучка
  fresh: null,                              // только что скопировал или снял экран — карточка откроется на этом
  // Раздачи игр (free.js): последний ответ магазинов, о чём уже сказал, что открывал или не нужно, на что смотрел.
  // Матчи CS2 (cs.js): что рассказала игра, какой матч открыт, звать ли к раунду и со звуком ли.
  cs: CS_NONE, csCallOn: store.get('csCall', true), csSound: store.get('csSound', false), csCur: 0, csFroze: 0, csFoot: null, csPeek: false, csHid: false, csErr: '', csBusy: false,
  // Диктовка (talk.js): что слушаю сейчас, последние фразы (только в памяти), скачан ли слух, какая клавиша и свободна ли она.
  talk: null, said: [], ears: null, talkKey: store.get('talkKey', 'ctrl+alt+d'), talkHot: null, talkBad: null, talkCopied: 0, talkHid: false, talkBar: null,
  // Ответ по-английски (reply.js): переводчик на английский, что из нужного скачивается, свободна ли клавиша; talkWant — зачем открыли «Диктовку» ('ask', 'reply').
  wordsEn: null, replyGet: null, replyHot: null, talkWant: '',
  // Конспект видео (gist.js): что пишется, что уже есть (null — список ещё не читали), какой открыт; о каком уже сказано.
  gist: null, gists: null, gistView: null, gistThen: '', gistTold: 0, gistBad: '', gistDone: '',
  live: null, liveCopied: 0,      // живой перевод — src/live.js, реплики только в памяти
  // Субтитры на слух (hear.js): так ли включали в прошлый раз, вверху ли показывать, что из нужного скачивается, почему выключились.
  hearLast: store.get('hearLast', false), hearTop: store.get('hearTop', false), hearGet: null, hearBad: '',
  tel: { state: '', link: '', why: '' }, telNear: [], telMore: false, telBusy: false, telMsg: '', telGot: [], telIn: null, telTexts: [], telTook: {},      // телефон — src/phone.js, всё только в памяти
  freeOn: store.get('freeOn', true), free: store.get('free', { at: 0, list: [], errors: {} }), freeSeen: store.get('freeSeen', []), freeGot: store.get('freeGot', {}), freeLook: store.get('freeLook', []),
  // Советы для игр (coach.js): что нашла проверка ПК, что поменяно отсюда, разборы последних игр и о чём уже сказал.
  coachOn: store.get('coachOn', true), ck: null, ckTrial: null, ckMsg: '', ckDone: store.get('ckDone', {}), ckSaid: store.get('ckSaid', []),
  plays: store.get('plays', []), play: 0, playSaid: store.get('playSaid', {}), report: null, reportDone: false, ownMb: 0, idle: store.get('idle', {}),
  // Режимы (modes.js): какой сейчас, узнаёт ли Saar занятие сам, что видно сейчас { kind, name, at }, ответы про программы, какие занятия уже включает
  // без вопроса, когда спрашивал и слышал «Нет», что включается вместе с «Работой»; минуты фокуса на плитке.
  md: mdLoad(), mdOn: store.get('mdOn', true), doing: null, mdApps: store.get('mdApps', {}), mdAuto: store.get('mdAuto', {}), mdAsked: store.get('mdAsked', {}), mdNo: store.get('mdNo', {}), mdSeen: store.get('mdSeen', {}),
  mdWith: { place: '', focus: false, ...store.get('mdWith', {}) }, focusMin: store.get('focusMin', 25),
  nyMet: store.get('nyMet', 0), nySaw: store.get('nySaw', false),      // Новый год (ny.js): какой уже встретили, смотрел ли салют сам
};

/* ---------- заметки и списки дел ---------- */
// Каждая вкладка — заметка (текст) или список дел. Старая единственная заметка становится первой вкладкой.
function loadNotes() {
  const list = store.get('notes', null);
  if (Array.isArray(list) && list.length) return list;
  return [{ id: 'n1', kind: 'text', title: '', text: store.get('note', ''), items: [] }];
}

/* ---------- мелочи ---------- */
const esc = (s) => String(s ?? '').replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
const pad = (n) => String(n).padStart(2, '0');
const clamp = (p) => Math.max(0, Math.min(1, p || 0));
function fmt(ms) {
  const s = Math.max(0, Math.ceil(ms / 1000));
  const h = Math.floor(s / 3600), m = Math.floor((s % 3600) / 60);
  return h ? `${h}:${pad(m)}:${pad(s % 60)}` : `${m}:${pad(s % 60)}`;
}
// Привычные единицы английского Saar — из «Региона» Windows (region в boot): градусы, ветер, часы на 12.
const UNITS = { f: false, mph: false, h12: false };
const hhmm = (h, m) => (UNITS.h12 ? `${h % 12 || 12}:${pad(m)} ${h % 24 < 12 ? 'AM' : 'PM'}` : `${pad(h)}:${pad(m)}`);
const clock = (d) => hhmm(d.getHours(), d.getMinutes());
const hourText = (h) => (UNITS.h12 ? hhmm(h, 0).replace(':00', '') : `${pad(h)}:00`);
const clockOf = (t) => (UNITS.h12 && /^\d+:\d+$/.test(t) ? hhmm(...t.split(':').map(Number)) : t);      // «09:42» из «Дня в цифрах»
function today() {
  const s = new Date().toLocaleDateString('en-US', { weekday: 'short', day: 'numeric', month: 'short' }).replace('.', '');
  return s.charAt(0).toUpperCase() + s.slice(1);
}
const deg = (c) => { const t = Math.round(UNITS.f ? c * 1.8 + 32 : c); return `${t > 0 && !UNITS.f ? '+' : t < 0 ? '−' : ''}${Math.abs(t)}°`; };
const speed = (b) => (b >= 1048576 ? `${(b / 1048576).toFixed(1)} MB/s` : `${Math.round(b / 1024)} KB/s`);
const saveTimers = () => store.set('timers', S.timers);
const leftOf = (t) => (t.done ? 0 : t.end ? t.end - Date.now() : t.left);
const eq = (on, big) => `<span class="eq ${on ? '' : 'off'} ${big ? 'big' : ''}"><i></i><i></i><i></i><i></i><i></i></span>`;
const favicon = (url) => { try { return `https://www.google.com/s2/favicons?domain=${new URL(url).hostname}&sz=64`; } catch { return ''; } };

/* ---------- погода ---------- */
// Коды погоды WMO → значок и слова.
function sky(code, day = 1) {
  if (code === 0) return [day ? 'sun' : 'moon', 'clear'];
  if (code <= 2) return [day ? 'cloudsun' : 'moon', 'partly cloudy'];
  if (code === 3) return ['cloud', 'overcast'];
  if (code <= 48) return ['fog', 'fog'];
  if (code <= 57) return ['rain', 'drizzle'];
  if (code <= 67) return ['rain', 'rain'];
  if (code <= 77) return ['snow', 'snow'];
  if (code <= 82) return ['rain', 'heavy rain'];
  if (code <= 86) return ['snow', 'heavy snow'];
  return ['storm', 'thunderstorm'];
}
async function findCity(name) {
  const r = await fetch(`https://geocoding-api.open-meteo.com/v1/search?name=${encodeURIComponent(name)}&count=1&language=${EN ? 'en' : 'ru'}`);
  const hit = ((await r.json()).results || [])[0];
  return hit ? { name: hit.name, lat: hit.latitude, lon: hit.longitude } : null;
}
let weatherBusy = false, weatherMiss = 0, weatherNext = 0, rainTold = 0;
async function loadWeather() {
  if (weatherBusy) return;
  weatherBusy = true; clearTimeout(weatherNext);
  let asked = S.city;
  try {
    if (!T) {            // просмотр в браузере: пример
      S.city = asked = S.city || { name: 'Riga' };
      S.weather = { stamp: Date.now(), t: -2, feels: -6, code: 71, day: 0, wind: 5, hum: 86, press: 1012, rise: '2026-12-18T09:15', set: '2026-12-18T15:20', uv: 0.4, rain: 2.6,
        hours: [-2, -2, -3, -3, -4, -4, -3, -2].map((t, i) => ({ h: (new Date().getHours() + i) % 24, t, code: i < 3 ? 71 : 3, pp: i < 3 ? 70 : 20, day: 0 })),
        days: [[71, -5, -1], [3, -6, -2], [0, -9, -4], [73, -4, 0], [3, -2, 1], [61, 0, 3], [2, -3, 1]].map(([code, min, max], i) => ({ d: Date.now() + i * 864e5, code, min, max })), rainIn: null };
      return;
    }
    if (!S.city) {
      // Город по умолчанию — из часового пояса Windows (Europe/Riga → Riga); меняется на странице погоды.
      const guess = (Intl.DateTimeFormat().resolvedOptions().timeZone || '').split('/').pop().replace(/_/g, ' ');
      S.city = (guess && await findCity(guess)) || null;
      if (S.city) store.set('city', S.city);
      asked = S.city;
    }
    if (!S.city) return;
    const q = `latitude=${S.city.lat}&longitude=${S.city.lon}&current=temperature_2m,apparent_temperature,weather_code,is_day,wind_speed_10m,relative_humidity_2m,surface_pressure`
      + '&hourly=temperature_2m,weather_code,precipitation_probability,is_day&daily=weather_code,temperature_2m_max,temperature_2m_min,sunrise,sunset,uv_index_max,precipitation_sum'
      + '&minutely_15=precipitation&timezone=auto&forecast_days=7&forecast_hours=8&forecast_minutely_15=6&wind_speed_unit=ms';
    const j = await (await fetch('https://api.open-meteo.com/v1/forecast?' + q)).json();
    if (!j.current) throw new Error(j.reason || 'no data');
    if (S.city !== asked) return;      // город сменили, пока шёл ответ, — это погода прежнего
    const H = j.hourly || { time: [] }, D = j.daily || { time: [] }, M = j.minutely_15 || { time: [] };
    let rainIn = null;
    const wet = (M.precipitation || []).findIndex((p) => p >= 0.1);
    if (wet > 0) rainIn = Math.max(5, Math.round((new Date(M.time[wet]) - Date.now()) / 60000));
    S.weather = {
      stamp: Date.now(), t: j.current.temperature_2m, feels: j.current.apparent_temperature, code: j.current.weather_code,
      day: j.current.is_day, wind: j.current.wind_speed_10m, rainIn,
      hum: j.current.relative_humidity_2m, press: j.current.surface_pressure,
      rise: (D.sunrise || [])[0], set: (D.sunset || [])[0], uv: (D.uv_index_max || [])[0], rain: (D.precipitation_sum || [])[0],
      hours: H.time.map((t, i) => ({ h: new Date(t).getHours(), t: H.temperature_2m[i], code: H.weather_code[i], pp: (H.precipitation_probability || [])[i] || 0, day: (H.is_day || [])[i] ?? 1 })),
      days: D.time.map((t, i) => ({ d: new Date(t).getTime(), code: D.weather_code[i], min: D.temperature_2m_min[i], max: D.temperature_2m_max[i] })),
    };
    invoke('note', { text: `weather ok city=${S.city.name} t=${S.weather.t} code=${S.weather.code} hours=${S.weather.hours.length} days=${S.weather.days.length} rainIn=${rainIn}` });
    // Осадки начнутся в ближайшие полчаса — предупредить (не чаще раза в два часа).
    if (rainIn != null && rainIn <= 30 && Date.now() - rainTold > 2 * 3600e3) {
      rainTold = Date.now();
      notify('rain', S.weather.t <= 0 ? 'snow' : 'rain', `${S.weather.t <= 0 ? 'Snow' : 'Rain'} in ~${rainIn} min`, S.city.name, 20 * 60e3);
    }
    weatherMiss = 0;
  } catch (e) {
    invoke('note', { text: 'weather error ' + e });
    // Saar запускается вместе с Windows и бывает раньше Wi-Fi: спросить снова через 4 секунды, потом всё реже.
    weatherNext = setTimeout(loadWeather, Math.min(15 * 60e3, 4000 * 2 ** weatherMiss++));
  } finally {
    weatherBusy = false;
    if (S.city !== asked) loadWeather();
    render();
  }
}
window.addEventListener('online', () => loadWeather());

/* ---------- устройства: куда идёт звук, заряд мыши Logitech ---------- */
const outIcon = (name) => (/науш|headphone|headset|airpods|buds|гарнитур/i.test(name) ? 'headphones'
  : /hdmi|monitor|монитор|display|nvidia|amd high|tv\b|телевиз/i.test(name) ? 'monitor' : 'speaker');
// «Динамики (Realtek(R) Audio)» → крупно «Динамики», мелко «Realtek(R) Audio».
const outName = (name) => { const m = String(name || '').match(/^(.*?)\s*\((.+)\)\s*$/); return m && m[1] ? [m[1], m[2]] : [name || 'Device', '']; };
function loadOuts() {
  if (isDemo || !T) { S.outs = S.outs || [{ id: 'a', name: 'Speakers (Realtek(R) Audio)', default: true }, { id: 'b', name: 'Headphones (PRO X Wireless)', default: false }, { id: 'c', name: 'VG27AQ (NVIDIA High Definition Audio)', default: false }]; render(); return; }
  invoke('audio_outputs').then((list) => { S.outs = list || []; render(); });
}
const kindIcon = (k) => ({ mouse: 'mouse', keyboard: 'keyboard', headset: 'headphones' }[k] || 'bolt');
const periphPct = (d) => (d.percent != null ? d.percent : ({ full: 100, good: 60, low: 20, critical: 5 }[d.level] ?? null));
const periphTone = (d) => (d.charging || d.full ? 'charge' : periphPct(d) != null && periphPct(d) <= 15 ? 'low' : '');
// Батарейка рисуется по проценту: видно уровень, даже не читая цифру.
function battGlyph(p) {
  const w = Math.max(2, Math.round(15 * clamp((p ?? 0) / 100)));
  return `<svg class="batt" width="26" height="14" viewBox="0 0 26 14" aria-hidden="true"><rect x="1" y="1.5" width="20.5" height="11" rx="3.4" fill="none" stroke="currentColor" stroke-width="1.4" opacity=".45"/><rect x="22.6" y="5" width="2" height="4" rx="1" fill="currentColor" opacity=".45"/><rect x="3.2" y="3.7" width="${w}" height="6.6" rx="1.8" fill="currentColor"/></svg>`;
}
function periphStatus(d) {
  if (d.stale) return `${icon('moon', 13)}asleep · charge as of ${Math.max(1, Math.round((Date.now() - d.at) / 60e3))} min ago`;
  if (d.full) return `${icon('check', 13)}fully charged`;
  if (d.charging) return `${icon('bolt', 13)}charging`;
  return `${icon('battery', 13)}${periphPct(d) != null && periphPct(d) <= 15 ? 'time to charge' : 'on battery'}`;
}
function devCard(d) {
  const p = periphPct(d);
  return `<div class="dev ${periphTone(d)} ${d.stale ? 'stale' : ''}">
      <div class="dev-top">${icon(kindIcon(d.kind), 18)}<span class="grow">${esc(d.name)}</span></div>
      <div class="dev-big"><b>${p != null ? p : '—'}</b><i>%</i>${battGlyph(p)}</div>
      <div class="dev-bar"><i style="width:${p ?? 0}%"></i></div>
      <div class="dev-sub">${periphStatus(d)}</div>
    </div>`;
}
// Строка на «Главной»: мышь и её заряд, нажатие — подробно в «Управлении».
function devRow() {
  const d = S.periph && S.periph.devices[0];
  if (!d) return '';
  const p = periphPct(d);
  return `<button class="devrow ${periphTone(d)} ${d.stale ? 'stale' : ''}" data-a="page" data-v="control">${icon(kindIcon(d.kind), 16)}<span class="grow">${esc(d.name)}</span>${d.charging ? icon('bolt', 14) : ''}${battGlyph(p)}<b>${p != null ? p + '%' : '—'}</b></button>`;
}
listen('peripherals', (e) => {
  const scan = e.payload || { receivers: 0, devices: [], note: '' };
  invoke('note', { text: `ui peripherals ${scan.devices.length} ${scan.note}` });
  if (isDemo) return;
  const now = Date.now(), seen = {};
  scan.devices.forEach((d) => { seen[d.name] = true; S.periphLast[d.name] = { ...d, at: now }; });
  // Мышь уснула и не ответила: показываем последнее значение с пометкой «спит», а не пустоту.
  const asleep = scan.receivers ? Object.values(S.periphLast).filter((d) => !seen[d.name] && now - d.at < 12 * 3600e3).map((d) => ({ ...d, stale: true })) : [];
  S.periph = { ...scan, devices: [...scan.devices, ...asleep] };
  watchPeriph(scan.devices);
  render();
});
function watchPeriph(list) {
  list.forEach((d) => {
    const p = periphPct(d), prev = S.periphPrev[d.name];
    d.warned = prev ? prev.warned : false;
    if (p != null && p <= 15 && !d.charging && !d.warned) { notify('periph-low', kindIcon(d.kind), d.name, `${p}% — time to charge`, 30 * 60e3); d.warned = true; }
    if (d.charging || (p != null && p > 20)) d.warned = false;
    if (prev && !prev.charging && d.charging) toast('bolt', d.name, 'charging', (p ?? 0) / 100);
    if (prev && !prev.full && d.full) toast('check', d.name, 'charged', 1);
    S.periphPrev[d.name] = d;
  });
}

/* ---------- диски и очистка ---------- */
function loadClean() {
  if (isDemo || !T) { S.clean = S.clean || { disks: [{ mount: 'C:', name: '', total: 511e9, free: 61e9, removable: false }, { mount: 'D:', name: 'Games', total: 1000e9, free: 402e9, removable: false }], temp_bytes: 1.32e9, temp_files: 4210, bin: [3.4e8, 27] }; render(); return; }
  invoke('clean_scan').then((r) => { S.clean = r; render(); }).catch(() => {});
}
function cleanHTML() {
  const c = S.clean;
  const head = `<div class="sect">${icon('drive', 13)}Drives and space<span class="grow"></span><button class="cap small" data-a="open-uri" data-v="ms-settings:storagesense">${icon('gear', 14)}Windows cleanup</button><button class="tab" data-a="clean-scan" aria-label="Recalculate" title="Recalculate">${icon('restart')}</button></div>`;
  if (!c) return `${head}<div class="hint pad">${icon('drive', 13)}measuring…</div>`;
  const disks = c.disks.map((d) => {
    const used = d.total ? 1 - d.free / d.total : 0, hot = used >= 0.9;
    return `<div class="disk ${hot ? 'hot' : ''}">${icon(d.removable ? 'upload' : 'drive', 18)}<div class="p-main"><div class="p-head"><span>${esc(d.mount)}${d.name ? ` <small>${esc(d.name)}</small>` : ''}</span><b>${bytes(d.free)} free</b></div><div class="track"><i class="${hot ? 'hot' : ''}" style="width:${Math.round(used * 100)}%"></i></div><small>${Math.round(used * 100)}% of ${bytes(d.total)} used</small></div></div>`;
  }).join('');
  const ask = S.confirm;
  const row = (id, ic, title, sub, size) => `<div class="cl-row">${icon(ic, 18)}<span class="grow"><b>${title}</b><small>${sub}</small></span><button class="cap small ${ask === 'clean:' + id ? 'ask' : ''}" data-a="clean" data-v="${id}" ${size ? '' : 'disabled'}>${ask === 'clean:' + id ? 'Delete for good?' : 'Clear'}</button></div>`;
  const bin = c.bin ? row('bin', 'trash', 'Recycle Bin', c.bin[1] ? `${bytes(c.bin[0])} · ${c.bin[1]} items` : 'empty', c.bin[1] ? Math.max(1, c.bin[0]) : 0) : '';
  return `${head}
    <div class="ctl-grid half">
      <div class="disks">${disks || `<div class="hint pad">${icon('info', 13)}no drives found</div>`}</div>
      <div class="cleans">
        ${row('temp', 'clock', 'Temporary files', c.temp_files ? `${bytes(c.temp_bytes)} · ${c.temp_files} older than a day` : 'nothing old', c.temp_bytes)}
        ${bin}
        ${S.cleanMsg ? `<div class="hint">${icon('check', 13)}${esc(S.cleanMsg)}</div>` : ''}
      </div>
    </div>`;
}

/* ---------- связь: Wi-Fi и Bluetooth ---------- */
function loadRadios() {
  S.radiosAt = Date.now();
  if (isDemo || !T) { S.radios = S.radios || { access: true, wifi: true, bluetooth: true, network: 'Telia-5G-2F', wlan: true, bars: 4, online: true, devices: ['WH-1000XM5', 'MX Keys Mini'] }; render(); return; }
  invoke('radios').then((r) => { S.radios = r; render(); }).catch(() => {});
}
// Деления сигнала: видно силу Wi-Fi, даже не читая подпись.
function barsGlyph(n) {
  const level = Math.round(clamp((n ?? 0) / 5) * 4);
  return `<svg class="bars" width="18" height="14" viewBox="0 0 18 14" aria-hidden="true">${[0, 1, 2, 3].map((i) => `<rect x="${i * 4.6}" y="${10 - i * 3}" width="3" height="${4 + i * 3}" rx="1.2" fill="currentColor" opacity="${i < level ? 1 : 0.25}"/>`).join('')}</svg>`;
}
const btIcon = (name) => (/bud|pod|head|наушн|wh-|wf-|jbl|beats|sony|airdots|tws/i.test(name) ? 'headphones' : /mouse|мыш|mx master|mx anywhere/i.test(name) ? 'mouse' : /key|клав/i.test(name) ? 'keyboard' : /speaker|колонк|boom|charge|flip/i.test(name) ? 'speaker' : 'bluetooth');
function linkCard(kind) {
  const r = S.radios, wifi = kind === 'wifi', on = r && (wifi ? r.wifi : r.bluetooth);
  const absent = r && on == null;
  const sw = r && !absent ? `<button class="switch ${on ? 'on' : ''}" data-a="radio" data-v="${kind}" role="switch" aria-checked="${!!on}" aria-label="${wifi ? 'Wi-Fi' : 'Bluetooth'}"><i></i></button>` : '';
  let status, extra = '';
  if (!r) status = 'checking…';
  else if (absent) status = wifi ? 'no Wi-Fi adapter' : 'no Bluetooth adapter';
  else if (!on) status = wifi && r.online && !r.wlan ? 'off · wired internet' : 'off';
  else if (wifi) status = r.wlan && r.network ? esc(r.network) : r.online ? 'wired internet' : 'not connected';
  else status = r.devices.length ? `connected: ${r.devices.length}` : 'nothing connected';
  if (r && on && wifi && r.wlan) extra = barsGlyph(r.bars);
  const s = S.stats;
  const devs = !wifi && r && on && r.devices.length ? `<div class="l-devs">${r.devices.map((d) => `<span>${icon(btIcon(d), 14)}${esc(d)}</span>`).join('')}</div>`
    : wifi && r && r.online && s ? `<div class="l-devs"><span>${icon('down', 14)}<b data-b="netdown">${speed(s.down)}</b></span><span>${icon('upload', 14)}<b data-b="netup">${speed(s.up)}</b></span></div>` : '';
  const ic = wifi ? (on ? 'wifi' : 'wifioff') : 'bluetooth';
  // Нажатие на название открывает окно Windows (сети рядом, устройства), переключатель — включает и выключает.
  return `<div class="link ${on ? 'on' : ''}">
      <div class="l-top">${icon(ic, 20)}<button class="l-main" data-a="open-uri" data-v="${wifi ? 'ms-availablenetworks:' : 'ms-settings:bluetooth'}" title="${wifi ? 'Networks nearby' : 'Bluetooth devices'}"><span class="grow"><b>${wifi ? 'Wi-Fi' : 'Bluetooth'}</b><small>${status}</small></span>${icon('chev', 15)}</button>${extra}${sw}</div>
      ${devs}
    </div>`;
}
function linksHTML() {
  const denied = S.radioDenied || (S.radios && !S.radios.access && (S.radios.wifi != null || S.radios.bluetooth != null));
  return `<div class="sect">${icon('wifi', 13)}Connections</div>
    <div class="links">${linkCard('wifi')}${linkCard('bluetooth')}</div>
    ${denied ? `<div class="buttons"><span class="hint grow">${icon('lock', 13)}Windows doesn't let apps switch radios</span><button class="cap small" data-a="open-uri" data-v="ms-settings:privacy-radios">${icon('gear', 14)}Allow</button></div>` : ''}`;
}

/* ---------- картинки в истории буфера ---------- */
// Скопировал картинку (скриншот, фото из браузера) — она в истории: клик возвращает её в буфер,
// можно сохранить файлом или положить на полку и тянуть в чат. Хранится только в памяти, до выключения Saar.
function cimgSay(id, text) {
  const until = Date.now() + 2200;
  S.cimgMsg = { id, text, until };
  render();
  setTimeout(() => { if (S.cimgMsg && S.cimgMsg.until === until) { S.cimgMsg = null; render(); } }, 2300);
}
function clipImgsHTML() {
  if (!S.clipImgs.length) return '';
  const msg = S.cimgMsg && Date.now() < S.cimgMsg.until ? S.cimgMsg : null;
  return `<div class="cimgs">${S.clipImgs.map((m, i) => {
    const done = msg && msg.id === m.id;
    const width = Math.round(Math.min(220, Math.max(112, (112 * m.w) / Math.max(1, m.h))));
    return `<div class="cimg ${done ? 'done' : ''}" style="--i:${i};width:${width}px" data-a="cimg-copy" data-v="${m.id}" title="Click to copy it again">
      <img src="${m.url}" alt="">
      <span class="cimg-tag">${done ? `${icon('check', 12)}${esc(msg.text)}` : `${icon('image', 12)}${m.w}×${m.h}`}</span>
      <span class="sf-acts"><button data-a="cimg-mark" data-v="${m.id}" title="Mark up: arrow, box, text, blur" aria-label="Mark up">${icon('marker', 16)}</button><button data-a="cimg-save" data-v="${m.id}" title="Save to Pictures → Saar" aria-label="Save as a file">${icon('down', 16)}</button><button data-a="cimg-shelf" data-v="${m.id}" title="To the Shelf — then drag it into any chat or folder" aria-label="Put on the Shelf">${icon('tray', 16)}</button></span>
    </div>`;
  }).join('')}</div>`;
}
listen('clip-image', (e) => {
  const img = e.payload;
  if (!img || !img.id) return;
  img.seen = Date.now();
  S.clipImgs = [img, ...S.clipImgs.filter((x) => x.id !== img.id)].slice(0, 6);
  S.clipLast = 'image';
  invoke('note', { text: `ui clip-image ${img.w}x${img.h}${img.own ? ' own' : ''}` });
  render();
  // Свёрнутый островок — капля, раскрытая карточка — тихая подсказка. Свой снимок Saar узнаёт сам (ownShotOffer).
  if (!img.own) imageOffer(img); else ownShotOffer();
});

/* ---------- полка файлов ---------- */
// Полка хранит только пути: сами файлы остаются там, где лежали. С полки файл тянут в папку, Telegram или письмо —
// Windows его копирует. Положить на полку: перетащить на островок или «Из буфера» после Ctrl+C в Проводнике.
const SHELF_MAX = 60;
const KINDS = [
  ['image', 'Picture', /^(jpe?g|png|gif|webp|bmp|heic|heif|avif|tiff?|svg|ico|psd|raw|cr2|nef|dng)$/],
  ['film', 'Video', /^(mp4|mov|mkv|avi|webm|m4v|wmv|flv)$/],
  ['note', 'Audio', /^(mp3|wav|flac|ogg|m4a|aac|opus|wma)$/],
  ['archive', 'Archive', /^(zip|rar|7z|tar|gz|bz2|xz|cab|iso)$/],
  ['doc', 'Document', /^(pdf|docx?|txt|rtf|md|odt|xlsx?|csv|pptx?|key|pages|numbers|epub|fig)$/],
  ['gear', 'App', /^(exe|msi|bat|cmd|ps1|lnk)$/],
];
const baseName = (p) => String(p).replace(/[\\/]+$/, '').split(/[\\/]/).pop() || String(p);
const extOf = (f) => (f.dir ? '' : ((/\.([^.\\/]+)$/.exec(f.name || f.path) || [])[1] || '').toLowerCase());
function kindOfFile(f) {
  if (f.dir) return ['folder', 'Folder'];
  const ext = extOf(f), k = KINDS.find(([, , re]) => re.test(ext));
  return k ? [k[0], k[1]] : ['file', ext ? ext.toUpperCase() : 'File'];
}
function bytes(n) {
  if (!n) return '0 B';
  const u = ['B', 'KB', 'MB', 'GB', 'TB'], i = Math.min(4, Math.floor(Math.log(n) / Math.log(1024))), v = n / 1024 ** i;
  return `${String(i === 0 || v >= 100 ? Math.round(v) : v.toFixed(1))} ${u[i]}`;
}
const plural = (n, [one, few, many]) => { const a = Math.abs(n) % 100, b = a % 10; if (EN) return Math.abs(n) === 1 ? one : many; return a > 10 && a < 20 ? many : b === 1 ? one : b >= 2 && b <= 4 ? few : many; };
const files = (n) => `${n} ${plural(n, ['file', 'files', 'files'])}`;
const liveShelf = () => S.shelf.filter((f) => !f.missing);
const shelfSize = () => liveShelf().reduce((sum, f) => sum + (f.size || 0), 0);
function saveShelf() { store.set('shelf', S.shelf.map(({ path, added }) => ({ path, added }))); telSync(); }
// Короткий ответ полки: в раскрытой карточке — строкой под заголовком, в свёрнутой — всплывашкой.
function shelfSay(text, ic = 'check') {
  const until = Date.now() + 3200;
  S.shelfMsg = { text, icon: ic, until };
  toast(ic, 'Shelf', text, null);
  render();
  setTimeout(() => { if (S.shelfMsg && S.shelfMsg.until === until) { S.shelfMsg = null; render(); } }, 3300);
}
async function shelfAdd(paths, from) {
  const all = (paths || []).map(String).filter(Boolean);
  const fresh = [...new Set(all)].filter((p) => !S.shelf.some((f) => f.path.toLowerCase() === p.toLowerCase()));
  invoke('note', { text: `shelf add ${fresh.length}/${all.length} from=${from}` });
  if (!fresh.length) { shelfSay(all.length ? 'these files are already on the Shelf' : 'no files on the clipboard — copy them in File Explorer (Ctrl+C)', 'info'); return; }
  S.shelf = [...fresh.map((path) => ({ path, added: Date.now(), name: baseName(path) })), ...S.shelf].slice(0, SHELF_MAX);
  saveShelf(); used('shelf');
  shelfSay(`added ${files(fresh.length)}`, 'tray');
  await shelfRefresh(fresh);
}
async function shelfRefresh(only) {
  const list = only || S.shelf.map((f) => f.path);
  if (list.length && T && !isDemo) {
    const info = await invoke('shelf_info', { paths: list }).catch(() => []);
    (info || []).forEach((i) => { const f = S.shelf.find((x) => x.path === i.path); if (f) Object.assign(f, { name: i.name, size: i.size, dir: i.dir, missing: !i.exists }); });
  }
  render();
  list.forEach(shelfThumb);
}
// Миниатюры по три за раз; готовая сразу встаёт на место, без перерисовки всей карточки.
const thumbQueue = [], thumbMiss = {};
let thumbBusy = 0;
function shelfThumb(path) {
  if (!T || isDemo || path in S.thumbs) return;
  S.thumbs[path] = '';
  thumbQueue.push(path);
  pumpThumbs();
}
function pumpThumbs() {
  while (thumbBusy < 3 && thumbQueue.length) {
    const path = thumbQueue.shift();
    thumbBusy++;
    invoke('shelf_thumb', { path }).then((url) => {
      if (!url) { if ((thumbMiss[path] = (thumbMiss[path] || 0) + 1) < 4) delete S.thumbs[path]; return; }      // не вышло — спросить ещё, когда файл снова понадобится
      S.thumbs[path] = url;
      document.querySelectorAll('[data-thumb]').forEach((el) => { if (el.dataset.thumb === path) el.innerHTML = `<img src="${url}" alt="">`; });
    }).catch(() => {}).finally(() => { thumbBusy--; pumpThumbs(); });
  }
}
// Что тянуть или копировать: выбранные, если среди них этот файл; иначе один файл; «all» — выбранные или все.
function shelfPaths(v) {
  const live = liveShelf(), picked = live.filter((f) => S.shelfSel.includes(f.path));
  if (v === 'every') return live.map((f) => f.path);
  if (v === 'all') return (picked.length ? picked : live).map((f) => f.path);
  if (v[0] === 'f') { const f = S.files && S.files.list[+v.slice(1)]; return f ? [f.path] : []; }      // найденный файл в строке
  const f = S.shelf[+v];
  if (!f || f.missing) return [];
  return S.shelfSel.includes(f.path) ? picked.map((x) => x.path) : [f.path];
}
const thumbHTML = (f, size) => (S.thumbs[f.path] ? `<img src="${S.thumbs[f.path]}" alt="">` : icon(kindOfFile(f)[0], size));
function shelfTile(f, i) {
  const [ic, kind] = kindOfFile(f), on = S.shelfSel.includes(f.path);
  const lifted = S.dragOut && (on || String(S.dragOutV) === String(i) || S.dragOutV === 'all' || S.dragOutV === 'every');
  const acts = f.missing ? '' : `<button data-a="shelf-open" data-v="${i}" title="Open" aria-label="Open">${icon('open', 16)}</button><button data-a="shelf-reveal" data-v="${i}" title="Show in folder" aria-label="Show in folder">${icon('folder', 16)}</button>`;
  const fresh = f.added && Date.now() - f.added < 1500;
  return `<div class="sf ${on ? 'on' : ''} ${f.missing ? 'gone' : ''} ${lifted ? 'lifted' : ''} ${fresh ? 'fresh' : ''}" style="--i:${i}" data-a="shelf-item" data-v="${i}" ${f.missing ? '' : `data-drag="${i}"`} title="${esc(f.path)}">
      <div class="sf-thumb ${ic === 'image' || ic === 'film' ? 'photo' : ''}" data-thumb="${esc(f.path)}">${thumbHTML(f, 30)}</div>
      <span class="sf-check">${icon('check', 13)}</span>
      <div class="sf-acts">${acts}<button data-a="shelf-remove" data-v="${i}" title="Take off the Shelf — the file itself stays where it is" aria-label="Take off the Shelf">${icon('x', 16)}</button></div>
      <div class="sf-name">${esc(f.name || baseName(f.path))}</div>
      <div class="sf-meta">${f.missing ? `${icon('info', 12)}the file is gone` : `${icon(ic, 12)}${esc(kind)}${f.dir ? '' : ' · ' + bytes(f.size || 0)}`}</div>
    </div>`;
}
function pageShelf() {
  const n = S.shelf.length, sel = S.shelfSel.length, drop = S.dropping;
  const msg = S.shelfMsg && Date.now() < S.shelfMsg.until ? S.shelfMsg : null;
  if (!n) return `<div class="shelf-drop ${drop ? 'on' : ''}">
      <div class="sd-icon">${icon(drop ? 'plus' : 'tray', 30)}</div>
      <div class="title">${drop ? `Drop it — I'll add ${files(drop)}` : 'Drag files here'}</div>
      <div class="sub wrap">${drop ? 'The files themselves stay where they are' : 'or right onto the island — it opens the Shelf by itself. Then drag them from here into any folder, chat or email'}</div>
    </div>
    <div class="buttons"><span class="hint grow">${icon(msg ? msg.icon : 'info', 13)}${msg ? esc(msg.text) : 'Copied files in File Explorer (Ctrl+C)? Bring them to the Shelf'}</span><button class="cap small" data-a="shelf-paste">${icon('clip', 14)}From clipboard</button></div>`;
  const head = `<div class="shelf-head">
      <div class="grow"><div class="title">${sel ? `${sel} of ${n} selected` : files(n)}</div>
        <div class="sub">${msg ? `${icon(msg.icon, 13)}${esc(msg.text)}` : sel ? `${icon('grip', 13)}${bytes(liveShelf().filter((f) => S.shelfSel.includes(f.path)).reduce((sum, f) => sum + (f.size || 0), 0))} · selected ones move together` : `${icon('tray', 13)}${bytes(shelfSize())} · drag into a folder or chat`}</div></div>
      <button class="cap small grab" data-a="shelf-grab" data-drag="all" title="Drag this button to move ${sel ? 'the selected files' : 'all files'} at once">${icon('grip', 15)}${sel ? `Drag ${sel}` : 'Drag all'}</button>
      <button class="cap small" data-a="shelf-copy" data-v="all" title="Then Ctrl+V in a folder, chat or email">${icon('copy', 14)}Copy</button>
      ${sel ? `<button class="cap small" data-a="shelf-unsel">${icon('x', 14)}Clear selection</button>` : `<button class="cap small" data-a="shelf-paste" title="Files copied in File Explorer (Ctrl+C)">${icon('clip', 14)}From clipboard</button>`}
    </div>`;
  const ask = S.confirm === 'shelf-clear';
  return `${head}
    <div class="shelf-grid scroll ${drop ? 'dropping' : ''}">${drop ? `<div class="sf sf-new"><div class="sf-thumb">${icon('plus', 28)}</div><div class="sf-name">Drop it — ${files(drop)} more</div></div>` : ''}${S.shelf.map(shelfTile).join('')}</div>
    <div class="buttons"><span class="hint grow">${icon('info', 13)}Click to select several · double-click to open · files stay where they are</span>
      <button class="cap small ${ask ? 'ask' : ''}" data-a="shelf-clear">${icon('trash', 14)}${ask ? 'Really clear the Shelf?' : 'Clear'}</button></div>`;
}
// Строка на «Главной»: нажал — полка, потянул — все файлы разом.
function shelfRow() {
  if (!S.shelf.length) return '';
  const strip = S.shelf.slice(0, 5).map((f) => `<span class="sr-th" data-thumb="${esc(f.path)}">${thumbHTML(f, 14)}</span>`).join('');
  return `<button class="devrow shelfrow" data-a="page" data-v="shelf" data-drag="every" title="Click to open the Shelf · drag to move all files">${icon('tray', 16)}<span class="grow">On the Shelf: ${files(S.shelf.length)}${liveShelf().length ? ' · ' + bytes(shelfSize()) : ''}</span><span class="sr-strip">${strip}</span></button>`;
}
// Тянем с полки наружу: после сдвига на 7 px отдаём перетаскивание Windows — дальше всё как в Проводнике.
// Браузер сам умеет тянуть картинки — миниатюру он успевал утащить раньше, и файл с полки не переносился.
document.addEventListener('dragstart', (e) => { if (!/^(INPUT|TEXTAREA)$/.test(e.target.nodeName)) e.preventDefault(); });
let shelfPress = null, shelfDragEnd = 0;
document.addEventListener('pointerdown', (e) => {
  const el = e.button === 0 && e.target.closest('[data-drag]');
  shelfPress = el && !e.target.closest('.sf-acts, .qf-acts') ? { x: e.screenX, y: e.screenY, v: el.dataset.drag } : null;
});
document.addEventListener('pointermove', (e) => {
  if (!shelfPress) return;
  if (!(e.buttons & 1)) { shelfPress = null; return; }
  if (Math.hypot(e.screenX - shelfPress.x, e.screenY - shelfPress.y) < 7) return;
  const v = shelfPress.v, paths = shelfPaths(v);
  shelfPress = null;
  if (!paths.length) return;
  S.dragOut = paths.length; S.dragOutV = v; render();
  invoke('note', { text: `shelf drag-out ${paths.length}` });
  if (T) invoke('shelf_drag', { paths });
  else setTimeout(() => { S.dragOut = 0; render(); }, 900);
});
document.addEventListener('pointerup', () => { shelfPress = null; });
document.addEventListener('dblclick', (e) => {
  const el = e.target.closest('[data-a="shelf-item"]');
  const f = el && !e.target.closest('.sf-acts') && S.shelf[+el.dataset.v];
  if (f && !f.missing) { invoke('launch_app', { path: f.path }); setMode('compact'); }
});
listen('shelf-dragged', (e) => {
  const r = e.payload || {};
  S.dragOut = 0; shelfDragEnd = Date.now();
  invoke('note', { text: `shelf dragged started=${r.started} effect=${r.effect}` });
  if (r.effect & 1) shelfSay(`${files(r.count)} ${plural(r.count, ['copied', 'copied', 'copied'])}`, 'check');
  else if (r.effect & 4) shelfSay('shortcut created', 'check');
  else render();
});
// Файлы, которые тянут из Проводника: над островком он раскрывается на полке, отпустил — файлы на полке.
// Событие приходит от своего приёмника (file-drag); встроенное tauri://drag-* — запасной путь, дубли отсекаются.
let dropSeen = { key: '', at: 0 };
function fileDrag(kind, paths, from) {
  if (kind === 'enter') {
    invoke('note', { text: `shelf drag-enter ${paths.length} via=${from}` });
    if (S.dragOut || S.mode === 'hidden' || S.game) return;
    S.dropping = paths.length || 1;
    S.dropOpened = S.dropOpened || S.mode !== 'open';
    if (S.mode !== 'open') setMode('open');
    if (S.page !== 'shelf') go('shelf'); else render();
  } else if (kind === 'leave') {
    if (!S.dropping) return;
    S.dropping = 0; render();
    // Пронёс файлы мимо — возвращаем капсулу, если карточку раскрыло само перетаскивание.
    setTimeout(() => {
      if (!S.dropping && S.dropOpened && S.mode === 'open' && S.page === 'shelf' && !island.matches(':hover')) { S.dropOpened = false; setMode('compact'); }
    }, 1400);
  } else if (kind === 'drop') {
    const key = paths.join('|');
    if (key && dropSeen.key === key && Date.now() - dropSeen.at < 2500) return;
    dropSeen.key = key; dropSeen.at = Date.now();
    invoke('note', { text: `shelf drop ${paths.length} via=${from}` });
    S.dropping = 0; S.dropOpened = false;
    if (S.dragOut || !paths.length) return render();
    if (S.mode !== 'open') setMode('open');
    if (S.page !== 'shelf') go('shelf');
    shelfAdd(paths, 'drop');
  }
}
listen('file-drag', (e) => fileDrag(e.payload.kind, e.payload.paths || [], 'own'));
listen('tauri://drag-enter', (e) => fileDrag('enter', (e.payload && e.payload.paths) || [], 'tauri'));
listen('tauri://drag-leave', () => fileDrag('leave', [], 'tauri'));
listen('tauri://drag-drop', (e) => fileDrag('drop', (e.payload && e.payload.paths) || [], 'tauri'));

/* ---------- быстрый расчёт в строке поиска ---------- */
// «2400*0.15», «15% от 2400», «1200 + 20%», «100 usd в eur» — ответ появляется под строкой, Enter копирует его.
const CUR = { usd: 'USD', '$': 'USD', доллар: 'USD', eur: 'EUR', '€': 'EUR', евро: 'EUR', uah: 'UAH', грн: 'UAH', гривн: 'UAH', pln: 'PLN', злот: 'PLN', gbp: 'GBP', фунт: 'GBP', rub: 'RUB', руб: 'RUB', kzt: 'KZT', тенге: 'KZT', chf: 'CHF', dollar: 'USD', pound: 'GBP', hryvn: 'UAH', zlot: 'PLN', yen: 'JPY', yuan: 'CNY', lira: 'TRY', franc: 'CHF', sek: 'SEK', nok: 'NOK', czk: 'CZK', try: 'TRY', лир: 'TRY', jpy: 'JPY', иен: 'JPY', cny: 'CNY', юан: 'CNY' };
const curOf = (w) => { const k = w.toLowerCase(); return CUR[k] || CUR[Object.keys(CUR).find((c) => c.length > 2 && k.startsWith(c))] || (/^[a-z]{3}$/.test(k) && S.rates && S.rates[k.toUpperCase()] ? k.toUpperCase() : null); };
const nice = (n) => { if (!isFinite(n) || Math.abs(n) >= 1e15) return null; const [i, f] = String(Math.round(n * 1e6) / 1e6).split('.'); return i.replace(/\B(?=(\d{3})+$)/g, EN ? ',' : ' ') + (f ? (EN ? '.' : ',') + f : ''); };
function loadRates() {
  if (S.rates && Date.now() - (S.ratesAt || 0) < 12 * 3600e3) return;
  fetch('https://open.er-api.com/v6/latest/USD').then((r) => r.json()).then((j) => {
    if (j && j.rates) {
      S.rates = j.rates; S.ratesAt = Date.now(); store.set('rates', S.rates); store.set('ratesAt', S.ratesAt); invoke('note', { text: 'rates ok ' + Object.keys(j.rates).length }); calcShow();
      if (S.tipWait) { const t = S.tipWait; S.tipWait = null; if (S.clips[0] === t) clipTip(t); }
    }
  }).catch((e) => invoke('note', { text: 'rates error ' + e }));
}
function calcTry(raw) {
  const t = (EN ? raw.replace(/(\d),(?=\d{3}(?!\d))/g, '$1') : raw).trim().toLowerCase().replace(/,/g, '.').replace(/[×x]/g, '*').replace(/÷|:/g, '/');
  if (!t || !/\d/.test(t) || /^\d+\s*-\s*\d+$/.test(t)) return null;      // «2024-2025» — это поиск, а не вычитание
  // Валюты: «100 usd в eur», «50 евро в грн»
  let m = t.match(/^([\d.\s]+)\s*([a-zа-яё$€]+)\s+(?:в|to|in|=)\s+([a-zа-яё$€]+)$/);
  if (m) {
    const a = curOf(m[2]), b = curOf(m[3]), n = Number(m[1].replace(/\s/g, ''));
    if (!a || !b || !isFinite(n)) return null;
    if (!S.rates) { loadRates(); return { text: 'loading rates…', value: '' }; }
    const v = (n / S.rates[a]) * S.rates[b];
    return isFinite(v) ? { text: `${nice(n)} ${a} = ${nice(Math.round(v * 100) / 100)} ${b}`, value: String(Math.round(v * 100) / 100) } : null;
  }
  // «15% от 2400»
  let e = t.replace(/([\d.]+)\s*%\s*(?:от|of)\s*([\d.]+)/g, '($2*$1/100)');
  // «1200 + 20%» — процент от левой части
  e = e.replace(/([\d.]+)\s*([+\-])\s*([\d.]+)\s*%/g, '($1*(1$2$3/100))').replace(/([\d.]+)\s*%/g, '($1/100)').replace(/\^/g, '**').replace(/\s+/g, '');
  if (!/^[\d.+\-*/()]+$/.test(e) || !/[+\-*/]/.test(e.slice(1))) return null;      // только цифры и знаки — и это не просто число
  try { const v = Function(`"use strict";return (${e})`)(); const out = typeof v === 'number' ? nice(v) : null; return out ? { text: `= ${out}`, value: String(Math.round(v * 1e6) / 1e6) } : null; } catch { return null; }
}
function calcShow() { askShow(); }
function calcCopy() {
  if (!S.calc || !S.calc.value) return false;
  ownCopy = S.calc.value; invoke('copy_text', { text: S.calc.value });
  const box = $('[data-b="calc"]'); if (box) box.querySelector(':scope > span').textContent = 'copied';
  return true;
}

/* ---------- быстрая строка и умный буфер ---------- */
// Alt+Пробел открывает «Главную» с курсором в строке. Строка понимает таймер, напоминание, расчёт и валюты,
// перевод, программы из «Пуска» и «claude …» (вопрос в чат Claude); остальное — поиск Google (Enter) или ИИ (Ctrl+Enter).
// Умный буфер: скопировал сумму, цвет, пример или текст на чужом языке — островок тихо предлагает действие.
// Сам текст никуда не уходит, пока не нажмёшь «Перевести».
const HOME_CUR = { Kiev: 'UAH', Kyiv: 'UAH', Tallinn: 'EUR', Riga: 'EUR', Vilnius: 'EUR', Helsinki: 'EUR', Berlin: 'EUR', Paris: 'EUR', Madrid: 'EUR', Rome: 'EUR', Vienna: 'EUR', Warsaw: 'PLN', Prague: 'CZK', London: 'GBP', Moscow: 'RUB', Almaty: 'KZT', Chisinau: 'MDL', Tbilisi: 'GEL' };
const CUR_SIGN = { UAH: '₴', EUR: '€', USD: '$', PLN: 'zł', GBP: '£', RUB: '₽', CZK: 'Kč', KZT: '₸', JPY: '¥', MDL: 'L', GEL: '₾' };
const MY_CURS = ['UAH', 'EUR', 'USD', 'PLN', 'GBP', 'CZK', 'KZT', 'RUB'];
const homeCur = () => S.homeCur || HOME_CUR[(Intl.DateTimeFormat().resolvedOptions().timeZone || '').split('/').pop()] || 'USD';
const durText = (min) => (min < 1 ? `${Math.round(min * 60)} sec` : min < 60 ? `${nice(min)} min` : `${Math.floor(min / 60)} h${min % 60 ? ' ' + Math.round(min % 60) + ' min' : ''}`);
const appPath = (a) => 'shell:AppsFolder\\' + a.id;

// Программы из «Пуска»: список приходит из Windows, обновляется раз в 15 минут — когда открываешь строку.
function loadApps(force) {
  if (!T || (S.apps && !force && Date.now() - S.appsAt < 15 * 60e3)) return;
  S.appsAt = Date.now();
  invoke('start_apps').then((list) => { S.apps = (list || []).sort((a, b) => a.name.localeCompare(b.name)); askShow(); }).catch(() => {});
}
// Набрал «ыеуфь» в русской раскладке — это «steam»; и наоборот. Куда переводить, видно по буквам слова: в «ex`,f» запятая — это «б».
const swapLayout = (q) => q.replace(/\S+/g, (word) => {
  const ru = /[а-яёіїєґ]/i.test(word), [from, to] = ru ? [LAY_RU, LAY_EN] : [LAY_EN, LAY_RU];
  return ru || /[a-z]/i.test(word) ? [...word].map((ch) => { const i = from.indexOf(ch); return i >= 0 ? to[i] : ch; }).join('') : word;
});
function appMatches(raw, asTyped) {
  const q = raw.trim().toLowerCase();
  if (!S.apps || q.length < 2 || q.length > 40) return [];
  const qs = asTyped ? [q] : [q, swapLayout(q)];
  const score = (name) => {
    const n = name.toLowerCase(); let best = 9;
    qs.forEach((x) => {
      if (n === x) best = 0;
      else if (n.startsWith(x)) best = Math.min(best, 1);
      else if (n.split(/[\s\-_.()]+/).some((w) => w.startsWith(x))) best = Math.min(best, 2);
      else if (x.length >= 3 && n.includes(x)) best = Math.min(best, 3);
    });
    return best;
  };
  const used = (a) => S.appUse[a.id] || 0;
  return S.apps.map((a) => ({ a, s: score(a.name) })).filter((m) => m.s < 9)
    .sort((x, y) => x.s - y.s || used(y.a) - used(x.a) || x.a.name.length - y.a.name.length).slice(0, 4).map((m) => m.a);
}
function appIconHTML(a, size) {
  const path = appPath(a);
  if (T && !(path in S.thumbs)) { S.thumbs[path] = ''; thumbQueue.push(path); pumpThumbs(); }      // значок из «Пуска»
  return `<span class="qi" data-thumb="${esc(path)}" style="--s:${size}px">${S.thumbs[path] ? `<img src="${S.thumbs[path]}" alt="">` : icon('open', size)}</span>`;
}
function launchStart(a) {
  S.appUse[a.id] = (S.appUse[a.id] || 0) + 1; store.set('appUse', S.appUse);
  invoke('quick_forget');      // фокус получит запущенная программа, а не прежнее окно
  invoke('launch_app', { path: appPath(a) });
  invoke('note', { text: 'quick app ' + a.name });
  const el = $('#ask'); if (el) el.value = '';
  S.quick = null; typing(false); setMode('compact');
}

// Что сделает Enter в строке — показывается плашкой под ней.
function quickTry(raw, again) {
  const t = raw.trim();
  if (!t) return null;
  let m;
  if (/^(?:\?|？|помощь|допомога|help|commands|what can you do\??|команды|что умеешь\??)$/i.test(t)) return { kind: 'help', ic: 'info', text: 'What the bar can do: click an example and it lands here', hint: 'Esc — close' };
  if ((m = t.match(/^(?:фокус|focus)(?:\s+(?:for\s+)?(\d{1,3})\s*(?:мин\S*|хв\S*|m|min\S*)?)?$/i)) || (m = t.match(/^(?:работа|робота|work)\s+(?:for\s+)?(\d{1,3})\s*(?:мин\S*|хв\S*|m|min\S*)?$/i))) {
    const min = Math.max(1, Math.min(240, Number(m[1] || 50)));
    return { kind: 'focus', ic: 'focus', text: `Focus ${durText(min)}${S.sc.focus ? ' · messages will wait' : ''}`, hint: 'Enter — start', min };
  }
  if (/^(напомни|нагадай|remind)/i.test(t)) {
    const r = parseReminder(t.replace(/^(нагадай|remind(\s+me)?)\s*/i, 'remind me '));
    return r ? { kind: 'rem', ic: 'bell', text: `Remind me ${remWhen(r.at)}: ${r.text}`, hint: 'Enter — add', r }
      : { kind: 'rem', ic: 'bell', text: 'When? "in 20 min", "at 18:30", "tomorrow at 9"', hint: '' };
  }
  if ((m = t.match(/^(?:таймер|timer)\s+(?:for\s+)?(\d+(?:[.,]\d+)?)\s*(сек\S*|с|s|sec(?:ond)?s?|мин\S*|м|m|min(?:ute)?s?|ч|час\S*|h|hrs?|hours?)?\.?(?:\s+(.*))?$/i)) || (m = t.match(/^(\d+(?:[.,]\d+)?)\s*(сек\S*|мин\S*|ч|час\S*|sec(?:ond)?s?|min(?:ute)?s?|h|hrs?|hours?)(?:\s+(.*))?$/i))) {
    const n = Number(m[1].replace(',', '.')), u = (m[2] || 'min').toLowerCase();
    const min = /^(с|s)/.test(u) ? n / 60 : /^(ч|h)/.test(u) ? n * 60 : n;
    if (min > 0 && min <= 24 * 60) {
      const name = (m[3] || '').replace(/^for\s+/i, '').trim();
      return { kind: 'timer', ic: 'timer', text: `Timer for ${durText(min)}${name ? ' · ' + name : ''}`, hint: 'Enter — start', min, name };
    }
  }
  // «яркость 40», «громкость 30», «перерыв» / «перерыв 10».
  if ((m = t.match(/^(?:яркость|яскравість|brightness)\s*(\d{1,3})\s*%?$/i))) {
    const v = Math.min(100, Number(m[1]));
    return { kind: 'bri', ic: 'sun', text: `Monitor brightness: ${v}%`, hint: S.screens && !S.screens.length ? 'the monitor doesn\'t respond over its cable (DDC/CI)' : 'Enter — set', v };
  }
  if ((m = t.match(/^(?:громкость|гучність|звук|volume)\s*(\d{1,3})\s*%?$/i))) {
    const v = Math.min(100, Number(m[1]));
    return { kind: 'vol', ic: 'volume', text: `Volume: ${v}%`, hint: 'Enter — set', v };
  }
  const mix = mixQuick(t) || hearQuick(t) || liveQuick(t) || coachQuick(t) || placesQuick(t) || introQuick(t) || modeQuick(t) || talkQuick(t) || gistQuick(t) || replyQuick(t) || csQuick(t) || newsQuick(t);
  if (mix) return mix;
  if ((m = t.match(/^(?:перерыв|перерва|break)(?:\s+(?:for\s+)?(\d{1,2})\s*(?:мин\S*|хв\S*|m|min\S*)?)?$/i))) {
    const min = Math.max(1, Math.min(60, Number(m[1] || 5)));
    return { kind: 'rest', ic: 'clock', text: `${min} min break — your buddy will wait`, hint: 'Enter — start', min };
  }
  if (/^(?:перевод|переведи|переклад|переклади|translat(?:e|ion))(?:\s+(?:с\s+|з\s+|(?:from\s+)?(?:the\s+)?)?(?:экрана|екрана|екрану|скрина|скрин|screen))?$/i.test(t)) {
    return { kind: 'trscreen', ic: 'translate', text: 'Translate from the screen: select text with the mouse', hint: S.trKey && S.trHot ? 'Enter — start · or Ctrl+Alt+T' : 'Enter — start' };
  }
  if ((m = t.match(/^(?:перевод|переведи|переклад|переклади|translate|(?:как\s+(?:будет\s+|сказать\s+)?)?по-английски|(?:як\s+(?:буде\s+|сказати\s+)?)?англійською)\s*[:\-—]?\s+([\s\S]+)$/i))) {
    const into = EN && m[1].match(/^([\s\S]+?)\s+(?:in)?to\s+([a-z]+)$/i), to = into ? langOf(into[2]) : null, src = to ? into[1] : m[1];
    const tr = S.quickTr && S.quickTr.src === src && S.quickTr.to === to ? S.quickTr : null;
    return { kind: 'tr', ic: 'translate', text: tr ? tr.out : `Translate: “${src.slice(0, 60)}”`, hint: tr ? (tr.busy || tr.failed ? '' : tr.copied ? 'copied' : 'Enter — copy') : to ? langName(to) + ' · Enter' : 'Enter — translate', src, to };
  }
  // «claude …», «клод …», «спроси …» — вопрос сразу в чат Claude (отправляет он сам); «claude экран» — показать кусок экрана.
  if ((m = t.match(/^(?:claude|клод|клауд|ask\s+claude|спроси(?:\s+(?:у\s+)?(?:claude|клода|клауда))?)(?=[\s,:—-]|$)[\s,:—-]*([\s\S]*)$/i))) {
    const q = m[1].trim();
    if (/^(?:про\s+|about\s+)?(?:the\s+|my\s+)?(?:экран|экрана|скрин|скриншот|screen|screenshot)$/i.test(q)) return { kind: 'askscreen', bug: 1, text: 'Show Claude a piece of the screen: select it with the mouse', hint: 'Enter — start' };
    if (q) return { kind: 'claude', bug: 1, text: `Ask Claude: “${q.length > 60 ? q.slice(0, 60) + '…' : q}”`, hint: 'Enter — open the chat, you press send', q };
    if (!appMatches(t).length) return { kind: 'claude', bug: 1, text: 'Open Claude', hint: 'Enter — open', q: '' };
  }
  if (/^(?:пометк[аи]|пометить(?:\s+снимок)?|снимок с пометками|стрелк[аи]|нарисовать на (?:снимке|экране)|помітк[аи]|mark(?:\s?up)?|annotate)$/i.test(t)) return { kind: 'mark', ic: 'marker', text: 'Screenshot with markup: arrow, box, text, blur', hint: 'Enter — select an area' };
  if (/^(?:снимок|скриншот|скрин|знімок|screenshot|snip)$/i.test(t)) return { kind: 'snip', ic: 'crop', text: 'Area screenshot', hint: 'Enter — select' };
  if (/^(?:раздач[аи]|роздач[аі]|халява|что бесплатно|бесплатн\S*(?:\s+(?:игр\S*|ігр\S*))?|безкоштовн\S*(?:\s+ігр\S*)?|free(?:\s+games?)?|(?:game\s+)?giveaways?)$/i.test(t)) {
    const now = freeNow();
    return { kind: 'free', ic: 'gift', text: now.length ? `Free right now: ${cut(now.map((g) => g.title).join(', '), 60)}` : 'Free games: Epic and Steam', hint: 'Enter — open' };
  }
  if (/^(?:телефон|(?:на|с)\s+телефона?|айфон|фото\s+с\s+телефона|(?:my\s+|from\s+(?:my\s+)?)?phone|iphone)$/i.test(t)) return { kind: 'phone', ic: 'phone', text: 'Phone: photos, files and text both ways', hint: 'Enter — show the code' };
  if (NY.season() && /^(?:до\s+)?(?:нов(?:ый|ого)\s+год[а]?|нов(?:ий|ого)\s+р[іо]к[у]?|нг|салют|(?:happy\s+)?new\s+year|fireworks?)$/i.test(t)) return { kind: 'ny', ic: 'spark', text: NY.left() > 0 ? `${nyShort()} until New Year` : `Happy New Year ${NY.year()}!`, hint: 'Enter — countdown and fireworks' };
  const c = calcTry(t);
  if (c) return { kind: 'calc', ic: 'gauge', text: c.text, hint: c.value ? 'Enter — copy' : '', value: c.value };
  if (again) return filesQuick(t);
  const apps = appMatches(t), open = apps.length ? { kind: 'app', ic: 'open', text: `Open ${apps[0].name}`, hint: 'Enter — open', app: apps[0], apps } : null;
  if (open && appMatches(t, true).length) return open;      // «file explorer» — это программа, а не файл «explorer»
  const found = filesQuick(t);
  if (found) return found;
  // «дшму» — это «live» в русской раскладке, «uhjvrjcnm 30» — «громкость 30». Такая команда важнее программы, чьё имя тоже пришлось
  // читать в другой раскладке: в Windows 11 есть «Live captions». Команды со своим текстом не угадываем: он мог быть набран верно.
  const other = quickTry(swapLayout(t.toLowerCase()), true);
  return other && !other.q && !/^(?:calc|tr)$/.test(other.kind) ? other : open || plBegins(t);
}
function askShow() {
  const el = $('#ask'), box = $('[data-b="calc"]'), row = $('[data-b="apps"]');
  S.quick = el ? quickTry(el.value) : null;
  S.calc = S.quick && S.quick.kind === 'calc' ? { text: S.quick.text, value: S.quick.value } : null;
  if (!box) return;
  const q = S.quick;
  box.classList.toggle('on', !!q && !q.shown);
  if (!q) box.classList.remove('still');
  box.querySelector('i').innerHTML = q ? (q.kind === 'app' ? appIconHTML(q.app, 18) : q.bug ? bugIcon(18, 'curious') : icon(q.ic, 15)) : '';
  box.classList.toggle('claude', !!(q && q.bug));
  box.querySelector(':scope > b').textContent = q ? q.text : '';
  box.querySelector(':scope > span').textContent = q ? q.hint : '';
  row && row.classList.toggle('help', !!(q && q.kind === 'help'));
  if (row) row.innerHTML = q && q.kind === 'app' ? q.apps.slice(1).map((a) => `<button class="cap small" data-a="quick-app" data-v="${esc(a.id)}">${appIconHTML(a, 16)}${esc(a.name)}</button>`).join('')
    : q && q.kind === 'help' ? QUICK_HELP.map(([ic, ex, shown, note]) => `<button class="cap small qx" data-a="quick-ex" data-v="${esc(ex)}">${icon(ic, 14)}${esc(shown)}${note ? `<small>${esc(note)}</small>` : ''}</button>`).join('') : '';
  filesLook(el ? el.value : '');
  if (S.mode === 'open') layout();      // плашка и примеры меняют высоту карточки: длинная — прокручивается внутри
  mapSoon();      // примеры «?» и найденные файлы — новые кнопки
}
// Enter в строке: сделать то, что показано на плашке. Нечего — значит, это поиск.
function quickRun() {
  const picked = filesPicked();
  if (picked) { fileOpen(picked); return true; }
  const q = S.quick; if (!q) return false;
  const el = $('#ask');
  const done = (what) => { if (el) el.value = ''; S.quick = null; invoke('note', { text: 'quick ' + what }); typing(false); setMode('compact'); };
  if (q.kind === 'help') return true;      // Enter на «?» ничего не ищет
  if (q.kind === 'calc') { used('calc'); return calcCopy(); }
  if (q.kind === 'focus') { done('focus ' + q.min); startFocus(q.min); return true; }
  if (q.kind === 'mode') { done('mode ' + q.id); actions.mode(q.id); if (!S.toast) toast(q.ic, q.text, '', null); return true; }
  if (q.kind === 'timer') { addTimer(q.min, q.name || `Timer for ${durText(q.min)}`); done('timer ' + q.min); return true; }
  if (q.kind === 'rem') {
    if (!q.r) return true;
    used('remind');
    S.reminders.push(q.r); store.set('reminders', S.reminders);
    done('reminder'); toast('bell', 'I\'ll remind you', remWhen(q.r.at), null); return true;
  }
  if (q.kind === 'tr') { quickTranslate(q.src, q.to); return true; }
  if (q.kind === 'files') { if (!S.files || !S.files.done || !q.find) return true; if (el) el.value = q.find; return false; }      // нет такого — Google
  if (q.kind === 'bri') { done('bri ' + q.v); brightnessAll(q.v); return true; }
  if (q.kind === 'place') { done('place'); placeGo(q.id); return true; }
  if (q.kind === 'places') { if (el) el.value = ''; S.quick = null; go('places', true); return true; }
  if (q.kind === 'placenew') { if (!q.name) return true; done('place new'); placeFromLine(q.name); return true; }
  if (q.kind === 'placeback') { if (!S.pl.back) return true; done('place back'); placeBack(); return true; }
  if (q.kind === 'mix') { if (q.key == null) return true; done(`mix ${q.name} ${q.v == null ? 'mute=' + q.mute : q.v}`); used('mix'); mixRun(q); return true; }
  if (q.kind === 'vol') { done('vol ' + q.v); volSetAt = 0; invoke('set_volume', { percent: q.v }); if (!T) toast('volume', 'Volume', q.v + '%', q.v / 100); return true; }
  if (q.kind === 'rest') { done('rest ' + q.min); startBreak(q.min); return true; }
  if (q.kind === 'trscreen') { done('trscreen'); setTimeout(() => invoke('snip_start', { mode: 'tr' }), 150); return true; }
  if (q.kind === 'live') { done(S.live ? 'live off' : 'live'); if (S.live) invoke('live_stop'); else setTimeout(() => invoke('snip_start', { mode: 'live' }), 150); return true; }
  if (q.kind === 'hear') { done(S.live ? 'live off' : 'hear'); if (S.live) invoke('live_stop'); else hearGo(); return true; }
  if (q.kind === 'talk' && talkReady()) { done('talk'); talkGo(); return true; }
  if (q.kind === 'gist') {
    if (talkReady() && !S.gist) { done('gist'); gistGo(); return true; }
    if (el) el.value = ''; S.quick = null; S.gistView = null; go('gist', true); return true;
  }
  if (q.kind === 'reply') {
    if (replyReady()) { done('reply'); replyGo(); return true; }
    if (el) el.value = ''; S.quick = null; S.talkWant = 'reply'; go('talk', true); return true;
  }
  if (q.kind === 'mark') { done('mark'); markArea(); return true; }
  if (q.kind === 'snip') { done('snip'); setTimeout(() => invoke('snip_start', { mode: 'area' }), 150); return true; }
  if (q.kind === 'askscreen') { done('askscreen'); setTimeout(() => invoke('snip_start', { mode: 'ask' }), 150); return true; }
  if (q.kind === 'claude') { if (el) el.value = ''; S.quick = null; tellClaude(q.q, 'quick'); return true; }
  // Открыла страницу — она остаётся, пока он не нажмёт Esc или другое окно (как сама строка).
  if (q.kind === 'intro') { if (el) el.value = ''; S.quick = null; quickSession = false; typing(false); actions['intro-start'](); return true; }
  if (q.kind === 'lang') { if (el) el.value = ''; S.quick = null; go('settings', true); return true; }
  if (q.kind === 'news') { if (el) el.value = ''; S.quick = null; go('news'); return true; }
  if (['free', 'ny', 'phone', 'checkup', 'play', 'report', 'talk', 'cs'].includes(q.kind)) { if (el) el.value = ''; S.quick = null; go(q.kind, true); return true; }
  if (q.kind === 'app') { launchStart(q.app); return true; }
  return false;
}
async function quickTranslate(src, to) {
  const tr = S.quickTr && S.quickTr.src === src && S.quickTr.to === to ? S.quickTr : null;
  if (tr && tr.busy) return;
  if (tr && tr.out && !tr.failed) { ownCopy = tr.out; invoke('copy_text', { text: tr.out }); tr.copied = true; askShow(); return; }
  S.quickTr = { src, to, out: 'Translating…', busy: true }; askShow();
  if (to && to !== HOME) store.set('trTo', { ...store.get('trTo', {}), said: to });      // второй язык: дальше английское — на него
  try { const [out] = await translate(src, false, to); S.quickTr = { src, to, out }; markDone('tr'); } catch (e) { S.quickTr = { src, to, out: 'Translation failed: ' + trWhy(e), failed: true }; }
  invoke('note', { text: 'quick translated ' + !S.quickTr.failed });
  askShow();
}

// Умный буфер: сумма — в своей валюте, цвет — в других записях, пример — ответ, чужой язык — предложить перевод.
const MONEY_SIGN = { '$': 'USD', 'us$': 'USD', '€': 'EUR', '£': 'GBP', '₴': 'UAH', '₽': 'RUB', 'zł': 'PLN', '¥': 'JPY', '₸': 'KZT' };
function amountOf(s) {
  s = s.replace(/[\s\u00a0\u202f']/g, '');
  if (!/^\d[\d.,]*$/.test(s)) return NaN;
  const dot = s.lastIndexOf('.'), com = s.lastIndexOf(',');
  if (dot >= 0 && com >= 0) { const dec = dot > com ? '.' : ','; return Number(s.split(dec === '.' ? ',' : '.').join('').replace(dec, '.')); }
  const sep = dot >= 0 ? '.' : com >= 0 ? ',' : null;
  if (!sep) return Number(s);
  const parts = s.split(sep);
  // «1,299» и «1.299» — тысячи (три цифры после знака), «49,99» и «49.99» — копейки
  return parts.length > 2 || parts[1].length === 3 ? Number(parts.join('')) : Number(parts.join('.'));
}
function moneyOf(t) {
  let m = t.match(/^(us\$|\$|€|£|₴|₽|¥|₸)\s?([\d\s.,']+)$/i), cur, num;
  if (m) { cur = MONEY_SIGN[m[1].toLowerCase()]; num = m[2]; }
  else if ((m = t.match(/^([\d\s.,']+?)\s?(\$|€|£|₴|₽|zł|¥|₸|[a-zа-яё]{2,8}\.?)$/i))) { cur = MONEY_SIGN[m[2].toLowerCase()] || curOf(m[2].replace(/\.$/, '')); num = m[1]; }
  if (!cur || !num) return null;
  const n = amountOf(num);
  return n > 0 && isFinite(n) ? { n, cur } : null;
}
function hexColor(t) {
  let m = t.match(/^#?([0-9a-f]{6})$/i), hex;
  if (m && (t[0] === '#' || /[a-f]/i.test(m[1]))) hex = m[1];
  else if ((m = t.match(/^#([0-9a-f]{3})$/i))) hex = [...m[1]].map((c) => c + c).join('');
  let r, g, b;
  if (hex) [r, g, b] = [0, 2, 4].map((i) => parseInt(hex.slice(i, i + 2), 16));
  else if ((m = t.match(/^rgba?\(\s*(\d{1,3})[\s,]+(\d{1,3})[\s,]+(\d{1,3})/i))) [r, g, b] = m.slice(1, 4).map(Number);
  else return null;
  if ([r, g, b].some((v) => v > 255)) return null;
  const [R, G, B] = [r, g, b].map((v) => v / 255), max = Math.max(R, G, B), min = Math.min(R, G, B), l = (max + min) / 2, d = max - min;
  const s = d ? d / (1 - Math.abs(2 * l - 1)) : 0;
  const h = !d ? 0 : max === R ? ((G - B) / d + 6) % 6 : max === G ? (B - R) / d + 2 : (R - G) / d + 4;
  return { r, g, b, hex: '#' + [r, g, b].map((v) => v.toString(16).padStart(2, '0')).join('').toUpperCase(), rgb: `rgb(${r}, ${g}, ${b})`, hsl: `hsl(${Math.round(h * 60)}, ${Math.round(s * 100)}%, ${Math.round(l * 100)}%)` };
}
function foreignText(t) {
  const letters = (t.match(/\p{L}/gu) || []).length, latin = (t.match(/[a-z]/gi) || []).length;
  return t.length >= 12 && letters >= 8 && (EN ? !isEnglish(t) : latin / letters > 0.85) && (t.match(/\s+/g) || []).length >= 2
    && !/(https?:\/\/|www\.|@\w+\.\w|[{}<>=;$`|\\_]|--|\s-\w\b|^[a-z]:|^\/|\.(exe|dll|js|py|json|txt|png|jpg)\b)/i.test(t);
}
// Что подсказать по скопированному тексту: сумма в своей валюте, цвет, ответ примера, перевод.
// 'wait' — сумма есть, а курсов ещё нет: они придут, и подсказка появится сама (S.tipWait).
function tipOf(t, text) {
  let m, c;
  if (t.length <= 40 && (m = moneyOf(t))) {
    const home = homeCur(), to = m.cur === home ? (home === 'USD' ? 'EUR' : 'USD') : home;
    if (!S.rates) { S.tipWait = text; loadRates(); return 'wait'; }
    if (!S.rates[m.cur] || !S.rates[to]) return null;
    const raw = (m.n / S.rates[m.cur]) * S.rates[to], v = raw >= 100 ? Math.round(raw) : Math.round(raw * 100) / 100;
    return { kind: 'money', ic: 'gauge', title: `≈ ${nice(v)} ${CUR_SIGN[to] || to} · ${nice(m.n)} ${m.cur}`, sub: `at today's rate, ${m.cur} → ${to}`, value: String(v), valueText: `${nice(v)} ${CUR_SIGN[to] || to}` };
  }
  if (t.length <= 40 && (m = hexColor(t))) return { kind: 'color', ic: 'pipette', title: `${m.hex} · ${m.rgb}`, sub: m.hsl, ...m };
  if (t.length <= 60 && /[+*/×÷^%]|\s-\s|\s(?:в|to|in)\s/i.test(t) && !/^\+?\d[\d\s()-]{6,}$/.test(t) && !/^\d{4}-\d{2}-\d{2}/.test(t) && (c = calcTry(t)) && c.value) {
    return { kind: 'math', ic: 'gauge', title: c.text, sub: t, value: c.value, valueText: c.value };
  }
  if (foreignText(t)) {
    const one = t.replace(/\s+/g, ' ');
    return { kind: 'tr', ic: 'translate', title: 'Translate? ' + (one.length > 34 ? one.slice(0, 34) + '…' : one), sub: 'to English · the text goes to the translation service only if you click', src: t };
  }
  return null;
}
function clipTip(text) {
  if (S.game || S.mode === 'hidden') return;
  const t = text.trim();
  if (!t) return;
  const tip = t.length <= 2000 ? tipOf(t, text) : null;
  if (tip === 'wait') return;
  const a = clipActs(t, tip);
  freshSet(a.kind, { src: text, ...a });                     // раскроешь островок в ближайшие минуты — карточка откроется на этом
  if (!S.tips) return;
  if (S.mode === 'compact' && offer('clip', a.acts, a.say)) return;      // свёрнутый островок: «Скопировано» и капля с действиями
  if (!tip) return;                                          // раскрытая карточка: тихая подсказка, как раньше
  S.tip = tip; S.tipCopied = null;
  notify('clip-tip', tip.ic, tip.title, tip.sub, 7000, true);
  invoke('note', { text: 'tip ' + tip.kind });
}
// Скриншот (Win+Shift+S) или картинка с текстом на другом языке → тихая подсказка «Перевести скриншот?».
// Текст распознаётся на этом ПК; в сервис перевода уходит, только если нажать «Перевести».
const shotSeen = new Set();
// Распознанный текст снимка: сколько в нём букв и не на чужом ли он языке (тогда tr — готовая подсказка перевода).
function shotText(text) {
  const t = String(text || '').replace(/[ \t]+/g, ' ').trim();
  const letters = (t.match(/\p{L}/gu) || []).length, latin = (t.match(/[a-z]/gi) || []).length, words = (t.match(/[a-z]{2,}/gi) || []).length;
  const one = t.replace(/\s+/g, ' ');
  const tr = letters >= 16 && (EN ? !isEnglish(t) : words >= 4 && latin / letters >= 0.7)
    ? { kind: 'tr', ic: 'translate', shot: true, title: 'Translate the screenshot? ' + (one.length > 30 ? one.slice(0, 30) + '…' : one), sub: 'the text was read on this PC · it goes to the translation service only if you click', src: t.slice(0, 1500), cut: t.length > 1500 }
    : null;
  return { t, letters, tr };
}
const shotFresh = (img) => S.clipLast === 'image' && S.clipImgs[0] && S.clipImgs[0].id === img.id;      // пока распознавали, не скопировали ли другое
function shotTipFrom(img, text) {
  const { t, tr } = shotText(text);
  if (!shotFresh(img) || !tr || !S.tips || S.game) return;
  S.tip = tr; S.tipCopied = null;
  notify('clip-tip', tr.ic, tr.title, tr.sub, 9000, true);
  invoke('note', { text: `tip tr-shot chars=${t.length}` });
}
function pageTip(cur) {
  const t = S.tip;
  cur.n.until = Math.max(cur.n.until, Date.now() + 60e3);      // пока карточка открыта, подсказка не исчезает
  const art = t.kind === 'color' ? `<div class="art tipcolor" style="background:${t.hex}"></div>` : `<div class="art">${icon(cur.n.ic, 26)}</div>`;
  const ok = (k) => icon(S.tipCopied === k ? 'check' : 'copy', 15);
  let body = '', buttons;
  if (t.kind === 'tr') {
    body = t.out ? `<div class="tipout scroll">${esc(t.out)}</div>` : '';
    buttons = t.out && !t.failed
      ? `<button class="cap fill grow" data-a="tip-copy" data-v="out">${ok('out')}${S.tipCopied === 'out' ? 'Copied' : 'Copy translation'}</button>`
      : `<button class="cap fill grow" data-a="tip-tr" ${t.busy ? 'disabled' : ''}>${icon('translate', 16)}${t.busy ? 'Translating…' : t.failed ? 'Try again' : 'Translate'}</button>`;
    if (t.failed) buttons += `<button class="cap" data-a="tip-gt">${icon('globe', 16)}Google Translate</button>`;
    else if (t.out && !EN && replyReady() && isEnglish(t.src)) buttons += `<button class="cap" data-a="reply-go" title="Speak Russian and I'll type English where your cursor is">${icon('mic', 16)}Reply</button>`;
  } else if (t.kind === 'color') {
    buttons = ['hex', 'rgb', 'hsl'].map((k) => `<button class="cap ${k === 'hex' ? 'fill grow' : ''}" data-a="tip-copy" data-v="${k}">${ok(k)}${esc(t[k])}</button>`).join('');
  } else {
    buttons = `<button class="cap fill grow" data-a="tip-copy" data-v="value">${ok('value')}${S.tipCopied === 'value' ? 'Copied' : 'Copy ' + esc(t.valueText)}</button>`;
  }
  const title = t.kind === 'tr' ? (t.shot ? 'Translate the text from the screenshot?' : 'Translate to English?') : cur.n.title;
  const line = t.kind === 'tr' ? t.src.replace(/\s+/g, ' ') : '';
  const sub = t.kind === 'tr' ? (t.out ? (t.failed ? '' : 'translation ready') : (line.length > 90 ? line.slice(0, 90) + '…' : line) + (t.cut ? ' · I\'ll translate the first 1500 characters' : '')) : cur.n.text;
  return `
    <div class="row">${art}<div class="grow"><div class="title">${esc(title)}</div><div class="sub wrap">${esc(sub || '')}</div></div></div>
    ${body}
    <div class="buttons">${buttons}<button class="cap" data-a="dismiss" data-v="${cur.id}">Got it</button></div>`;
}

/* ---------- быстрый поиск и вопрос к ИИ ---------- */
// Строка на «Главной»: Enter — Google, Ctrl+Enter — выбранный ИИ. Всё открывается в мини-окне.
// Каждый ИИ: id, имя, адрес, адрес с готовым вопросом (если сайт так умеет), пояснение.
const AIS = [
  ['chatgpt', 'ChatGPT', 'https://chatgpt.com/', (q) => `https://chatgpt.com/?q=${q}`, 'own account · images'],
  ['gemini', 'Gemini', 'https://gemini.google.com/app', null, 'Google sign-in · images'],
  ['claude', 'Claude', 'https://claude.ai/new', (q) => `https://claude.ai/new?q=${q}`, 'your subscription'],
  ['duck', 'Duck.ai', 'https://duck.ai/', (q) => `https://duckduckgo.com/?q=${q}&ia=chat&bang=1`, 'free, no sign-in'],
  ['pplx', 'Perplexity', 'https://www.perplexity.ai/', (q) => `https://www.perplexity.ai/search/new?q=${q}`, 'free, with sources'],
  ['copilot', 'Copilot', 'https://copilot.microsoft.com/', null, 'free · images'],
];
const aiNow = () => AIS.find((a) => a[0] === S.ai) || AIS[3];
// Открыть ИИ с вопросом: где сайт принимает вопрос в адресе — подставить, иначе положить в буфер (вставить Ctrl+V).
// clip — длинный текст к вопросу ждёт в буфере обмена (конспект): сказать, что его нужно вставить.
function aiOpen(ai, raw, clip) {
  const pasted = !!(raw && !ai[3]);
  const url = raw && ai[3] ? ai[3](encodeURIComponent(raw)) : ai[2];
  if (pasted) { ownCopy = raw; invoke('copy_text', { text: raw }); }
  typing(false);
  if (S.aiOut === 'browser') invoke('launch_app', { path: url });
  else {
    const id = ai[0] === 'claude' ? 'claude' : 'ai-' + ai[0];
    if (!T) S.mini = { id, title: ai[1], full: false };
    invoke('mini_open', { id, url, title: ai[1], ...(clip && { gist: true }) });
  }
  setMode('compact');
  if (pasted) toast('clip', 'Your question is on the clipboard', 'paste it with Ctrl+V');
  else if (clip && S.aiOut === 'browser') talkSay('clip', 'Transcript copied, press Ctrl+V', 8000);
}
function ask(where) {
  const el = $('#ask'), raw = el ? el.value.trim() : '';
  if (el) el.value = '';
  if (where !== 'google') return aiOpen(aiNow(), raw);
  typing(false);
  if (!T) S.mini = { id: 'google', title: 'Google', full: false };
  invoke('mini_open', { id: 'google', url: raw ? `https://www.google.com/search?q=${encodeURIComponent(raw)}` : 'https://www.google.com/', title: 'Google' });
  setMode('compact');
}
function pageAi() {
  const tiles = AIS.map((ai) => `<button class="tile ai" data-a="ai-open" data-v="${ai[0]}" aria-label="Open ${ai[1]}"><div class="t-top"><img src="${favicon(ai[2])}" alt=""><b>${ai[1]}</b></div><div class="t-sub">${icon(ai[3] ? 'check' : 'clip', 13)}${ai[4]}</div></button>`).join('');
  return `<textarea class="field area short" id="aiq" placeholder="A question or a picture description — goes to whichever AI you pick below" spellcheck="false" aria-label="Question for the AI">${esc(S.aiq)}</textarea>
    <div class="buttons"><span class="hint grow">${icon('info', 13)}${icon('check', 13)} — the question is filled in for you · ${icon('clip', 13)} — it's on the clipboard, paste with Ctrl+V</span><button class="cap small" data-a="aiq-paste">${icon('clip', 14)}From clipboard</button></div>
    <div class="tiles three" style="margin-top:10px">${tiles}</div>
    <div class="set" style="margin-top:8px">${icon('globe', 18)}<span class="grow">Open in your regular browser<small>turn on if a site won't let you sign in in the mini window (Google sign-in often does this)</small></span><button class="switch ${S.aiOut === 'browser' ? 'on' : ''}" data-a="ai-out" role="switch" aria-checked="${S.aiOut === 'browser'}" aria-label="Open in your regular browser"><i></i></button></div>`;
}

/* ---------- игра: игровой режим, строка в игре, «перед игрой» ---------- */
// В полноэкранной игре капсула не мешает: остаётся строка с FPS и нагрузкой, клики проходят сквозь неё.
// Стоит она справа сверху — у большинства игр там пусто; у игры может быть своё место (запоминается).
const gamebar = document.getElementById('gamebar');
let barText = '';
const BAR_SIDES = [['left', 'Left'], ['center', 'Center'], ['right', 'Right']];
const BAR_MODES = [
  ['modest', 'Minimal', 'FPS and time; the rest only when something\'s off (overheating, ping, battery)'],
  ['standard', 'Standard', 'FPS, graphics card, processor, memory, ping, mouse and time'],
  ['info', 'Detailed', 'two lines: plus 1% low, frame time, input lag, video memory and network'],
];
// Свои места по умолчанию для игр, где справа сверху свой интерфейс (совет Андрия: в Terraria — слева).
const GAME_SIDES = { 'terraria.exe': 'left' };
const gameName = (exe) => { const n = (exe || '').replace(/\.exe$/i, ''); return n ? n.charAt(0).toUpperCase() + n.slice(1) : ''; };
const ownSide = (exe) => (exe && (S.barSides[exe] || GAME_SIDES[exe])) || null;
const barSide = (exe = S.gameExe) => ownSide(exe) || S.barSide;
const ms1 = (v) => (v < 10 ? v.toFixed(1) : String(Math.round(v)));
const LAT_LABEL = { input: 'input', pc: 'latency', display: 'to screen' };
// Строка из данных: d = { stats, fps, ping, periph, power }. Одна функция и для игры, и для образца на вкладке.
function barHTML(mode, d) {
  const s = d.stats, g = s && s.gpu, f = d.fps && d.fps.state === 'ok' && d.fps.frames ? d.fps : null;
  const ping = d.ping && d.ping.ms != null ? d.ping.ms : null;
  const m = d.periph && d.periph.devices.find((x) => !x.stale && periphPct(x) != null);
  const mPct = m ? periphPct(m) : null, mLow = m && mPct <= 15 && !m.charging;
  const bat = d.power && d.power.has_battery ? d.power : null, batLow = bat && bat.percent <= 15 && !bat.plugged;
  const gpuHot = !!(g && g.temp >= 85), pingHot = ping != null && ping >= 100;
  const sp = (hot, html) => `<span${hot ? ' class="hot"' : ''}>${html}</span>`;
  const info = mode === 'info';
  const fps = f ? sp(f.fps < 30, `<b>${Math.round(f.fps)}</b><small>FPS</small>`) : '';
  const low = f && f.low ? sp(f.low < 30, `<small>1%</small>${Math.round(f.low)}`) : '';
  const frame = f && f.frame_ms ? `<span><small>frame</small>${ms1(f.frame_ms)}<small>ms</small></span>` : '';
  const lat = f && f.latency_ms ? sp(f.latency_ms >= 60, `<small>${LAT_LABEL[f.latency] || 'latency'}</small>${Math.round(f.latency_ms)}<small>ms</small>`) : '';
  const gpu = g ? sp(gpuHot, `${icon('gpu', 12)}${g.temp}° · ${g.load}%${info && g.vram ? ` · <small>VRAM</small>${g.vram}%` : ''}`) : '';
  const cpu = s ? sp(s.cpu >= 95, `${icon('cpu', 12)}${s.cpu}%`) : '';
  const ram = s ? sp(s.ram >= 92, info && s.ram_total_gb ? `${icon('ram', 12)}${(s.ram_used_gb || 0).toFixed(1)}<small>/ ${Math.round(s.ram_total_gb)} GB</small>` : `${icon('ram', 12)}${s.ram}%`) : '';
  const net = info && s && s.down != null ? `<span>${icon('down', 12)}${speed(s.down)}</span>` : '';
  const pingH = ping != null ? sp(pingHot, `${icon('globe', 12)}${info ? '<small>ping</small>' : ''}${ping}<small>ms</small>`) : '';
  const mouse = m ? sp(mLow, `${icon(kindIcon(m.kind), 12)}${mPct}%`) : '';
  const battery = bat ? sp(batLow, `${icon('battery', 12)}${bat.percent}%`) : '';
  const time = `<span>${icon('clock', 12)}${clock(new Date())}</span>`;
  let rows;
  if (mode === 'modest') {
    const first = fps || (g ? sp(gpuHot, `${icon('gpu', 12)}${g.temp}°`) : cpu);
    rows = [[first, f && gpuHot ? gpu : '', pingHot ? pingH : '', mLow ? mouse : '', batLow ? battery : '', time]];
  } else if (info) {
    rows = [[fps, low, frame, lat, pingH], [gpu, cpu, ram, net, mouse, battery, time]];
  } else {
    rows = [[fps, gpu, cpu, ram, pingH, mouse, battery, time]];
  }
  if (d.talk) rows[0].unshift(d.talk);
  return rows.map((r) => r.filter(Boolean).join('')).filter(Boolean).map((r) => `<div class="gb-row">${r}</div>`).join('');
}
// Строка в игре меняется два-три раза в секунду, и почти всегда — только цифры: тогда они меняются на месте, а сама строка со
// значками не собирается заново. Слова и цифры — это куски между тегами, их узлы лежат в barWords в том же порядке.
const BAR_WORDS = />[^<]+</g;
let barWords = [], barTalk = '', fpsAt = 0;
// wait — ради пинга, нагрузки и часов строку отдельно не рисуем: их покажут следующие цифры счётчика, через полсекунды.
function gameBar(wait) {
  if (!S.game) return;
  const talk = talkBar();
  if (wait && talk === barTalk && Date.now() - fpsAt < 900) return;
  barTalk = talk;
  const html = barHTML(S.barMode, { stats: S.stats, fps: S.fps, ping: S.ping, periph: S.periph, power: S.power, talk });
  if (html === barText) return;
  if (barText && !html.includes('&') && html.replace(BAR_WORDS, '><') === barText.replace(BAR_WORDS, '><')) {
    const was = barText.match(BAR_WORDS);
    html.match(BAR_WORDS).forEach((word, i) => { if (word !== was[i]) barWords[i].data = word.slice(1, -1); });
  } else {
    gamebar.innerHTML = html; barWords = [];
    for (const walk = document.createTreeWalker(gamebar, NodeFilter.SHOW_TEXT); walk.nextNode();) barWords.push(walk.currentNode);
  }
  barText = html; syncBar();
}
// Где строка стоит в окне: перевод с экрана и живой перевод свою же строку не читают (island_shapes в lib.rs).
let boxSent = '0,0,0,0';
function barBox() {
  const r = gamebar.getBoundingClientRect(), box = [r.x, r.y, r.width, r.height].map(Math.round);      // спрятана — нули
  if (String(box) !== boxSent) { boxSent = String(box); invoke('set_bar_rect', { x: box[0], y: box[1], w: box[2], h: box[3] }); }
}
window.addEventListener('resize', () => { barBox(); flow(); });
// Окно в игре — в углу монитора с игрой и размером с саму строку (place в lib.rs); показал островок — оно снова прежнее.
// Место берётся с запасом: из-за каждой лишней цифры окно не дёргаем.
let barSent = '', barRoom = [0, 0];
function syncBar() {
  const on = !!(S.game && S.mode === 'hidden'), side = barSide();
  gamebar.dataset.side = side; gamebar.dataset.mode = S.barMode;
  const w = gamebar.offsetWidth + 16, h = gamebar.offsetHeight + 8;
  if (on && gamebar.offsetWidth && (w > barRoom[0] || w < barRoom[0] - 120 || h !== barRoom[1])) barRoom = [Math.ceil(w / 20) * 20 + 20, h];
  const key = `${on}:${side}:${barRoom}`;
  if (key !== barSent) { barSent = key; invoke('game_bar', { on, side, w: barRoom[0], h: barRoom[1] }); }
  barBox();
}
// Место для игры (exe) или общее. Совпало с тем, что и так было бы, — своё место не хранится.
function setBarSide(side, exe = S.gameExe) {
  if (exe) {
    if (side === (GAME_SIDES[exe] || S.barSide)) delete S.barSides[exe]; else S.barSides[exe] = side;
    store.set('barSides', S.barSides);
  } else { S.barSide = side; store.set('barSide', side); }
  invoke('note', { text: `bar side=${side} exe=${exe || '-'} now=${barSide()}` });
  syncBar(); render();
}
function setBarMode(mode) {
  S.barMode = mode; store.set('barMode', mode);
  invoke('note', { text: 'bar mode=' + mode });
  barText = ''; syncBar(); gameBar(); render();
}
listen('game', (e) => {
  const p = e.payload, on = p && typeof p === 'object' ? !!p.on : !!p;
  S.game = on;
  if (on) { S.gameExe = (p && p.exe) || ''; S.fps = null; S.ping = null; } else S.gameExe = store.get('lastGame', '');
  if (on) gameStart(S.gameExe, (p && p.pid) || 0); else gameAt = 0;
  invoke('note', { text: 'game=' + S.game + (on ? ` exe=${S.gameExe} side=${barSide()} mode=${S.barMode}` : '') });
  if (S.game) setMode('hidden'); else if (S.mode === 'hidden') setMode('compact');
  barText = ''; gameBar(); layout();
});
// Пробыла на весь экран минуту — точно игра: её имя остаётся и после неё, для настроек на вкладке «Игра».
listen('doing', (e) => mdEvent(e.payload || {}));
listen('game-sure', (e) => { if (e.payload) store.set('lastGame', e.payload); });
// До 0.37 «последней игрой» мог стать и сам Saar, и рамка снимка: сохранённое имя перепроверяется при запуске.
function gameRecall() {
  if (!S.gameExe || !T) return;
  invoke('is_game', { exe: S.gameExe }).then((ok) => { if (ok === false && !S.game) { S.gameExe = ''; store.set('lastGame', ''); render(); } }).catch(() => {});
}
// Ctrl+Shift+стрелки в игре: ← → двигают строку (место запоминается для этой игры), ↑ ↓ — больше или меньше данных.
listen('bar-key', (e) => {
  const k = e.payload;
  if (k === 'left' || k === 'right') {
    const order = BAR_SIDES.map((x) => x[0]), i = order.indexOf(barSide());
    const next = order[Math.max(0, Math.min(order.length - 1, i + (k === 'left' ? -1 : 1)))];
    if (next !== barSide()) setBarSide(next);
  } else if (k === 'up' || k === 'down') {
    const order = BAR_MODES.map((x) => x[0]), i = order.indexOf(S.barMode);
    const next = order[Math.max(0, Math.min(order.length - 1, i + (k === 'up' ? 1 : -1)))];
    if (next !== S.barMode) setBarMode(next);
  }
});
let fpsNoted = 0;
listen('fps', (e) => {
  S.fps = e.payload;
  fpsAt = S.fps && S.fps.state === 'ok' ? Date.now() : 0;
  if (S.fps && S.fps.state === 'ok' && Date.now() - fpsNoted > 5000) { fpsNoted = Date.now(); invoke('note', { text: `fps shown ${Math.round(S.fps.fps)} mode=${S.barMode}` }); }
  if (S.fps && /^(denied|relogin)$/.test(S.fps.state) && S.pmAccess === 'ok') loadPm();
  gameBar();
  if (S.mode === 'open' && S.page === 'game') render();
});
listen('ping', (e) => { S.ping = e.payload; gameBar(true); });
listen('played', (e) => playGot(e.payload));
listen('rate-back', () => ckRateBack());
// Разрешение Windows на счётчик кадров и сам счётчик (PresentMon рядом с программой).
function loadPm() {
  invoke('perf_access').then((r) => { if (r) { S.pmAccess = r.access; S.pmTool = !!r.tool; render(); } }).catch(() => {});
}
function pmGrant() {
  if (S.pmBusy) return;
  S.pmBusy = true; S.pmMsg = ''; render();
  invoke('perf_grant').then((r) => {
    S.pmBusy = false;
    if (!r) { S.pmMsg = ''; }
    else if (r.ok) { S.pmAccess = r.access || 'relogin'; S.pmMsg = ''; }
    else S.pmMsg = r.cancelled ? 'Permission wasn\'t given: the Windows prompt was closed. You can click again.' : `Didn't work: ${r.error || 'Windows error'}.`;
    invoke('note', { text: `perf grant ok=${!!(r && r.ok)} access=${S.pmAccess}` });
    render();
  }).catch(() => { S.pmBusy = false; S.pmMsg = 'Couldn\'t open the permission window.'; render(); });
}
// Как кадры попадают на экран — подсказка для тех, кто гонится за задержкой.
function presentNote(mode) {
  if (!mode) return '';
  if (/Independent Flip|Legacy Flip/i.test(mode)) return 'frames go straight to the screen';
  if (/Composed/i.test(mode)) return 'frames go through the Windows desktop (one extra frame of lag) — Fullscreen mode is better in the game';
  return '';
}
function loadProcs() {
  S.procs = null; render();
  invoke('top_apps').then((list) => {
    S.procs = list || [{ name: 'chrome.exe', cpu: 12, ram_mb: 2380, count: 24 }, { name: 'Telegram.exe', cpu: 1, ram_mb: 410, count: 1 }, { name: 'Figma.exe', cpu: 3, ram_mb: 1260, count: 6 }, { name: 'steamwebhelper.exe', cpu: 0, ram_mb: 520, count: 7, keep: true }];
    render();
  });
}
function barSettings() {
  const exe = S.gameExe, name = gameName(exe), side = barSide(exe), own = exe && ownSide(exe);
  const seg = (a, list, cur) => `<div class="seg" role="radiogroup">${list.map(([v, label]) => `<button class="cap small ${cur === v ? 'on' : ''}" data-a="${a}" data-v="${v}" role="radio" aria-checked="${cur === v}">${label}</button>`).join('')}</div>`;
  const mode = BAR_MODES.find((m) => m[0] === S.barMode) || BAR_MODES[1];
  // Образец: настоящие показатели компьютера; FPS и пинг — из игры, а без игры — пример.
  const sample = S.fps && S.fps.state === 'ok' ? S.fps : { state: 'ok', fps: 144, low: 97, frame_ms: 6.9, latency_ms: 18, latency: 'input', frames: 144 };
  const demoStats = S.stats || { cpu: 21, ram: 58, ram_used_gb: 9.3, ram_total_gb: 16, gpu: { temp: 67, load: 52, vram: 61 }, down: 2.1 * 1048576 };
  const demo = barHTML(S.barMode, { stats: demoStats, fps: sample, ping: S.ping && S.ping.ms != null ? S.ping : { ms: 24 }, periph: S.periph, power: S.power });
  const where = exe ? `in ${esc(name)}${S.game ? '' : ' (last game)'}` : 'in all games';
  const whereSub = own ? (S.barSides[exe] ? 'this game has its own spot — remembered' : 'it\'s better this way for this game: its own interface sits at the top right') : exe ? 'your choice will be remembered for this game' : 'the top right corner is empty in most games; each game can have its own spot';
  const sideName = (v) => (BAR_SIDES.find((x) => x[0] === v) || ['', v])[1].toLowerCase();
  const owns = Object.entries(S.barSides);
  const chips = owns.length ? `<div class="chips">${owns.map(([e, v]) => `<button class="cap small" data-a="bar-reset" data-v="${esc(e)}" aria-label="Forget the separate spot for ${esc(gameName(e))}">${esc(gameName(e))} — ${sideName(v)}${icon('x', 13)}</button>`).join('')}</div>` : '';
  const f = S.fps;
  const live = S.game && f && f.state === 'ok' ? `<div class="gb-live"><span>${Math.round(f.fps)}<small>FPS</small></span>${f.low ? `<span>${Math.round(f.low)}<small>1 % low</small></span>` : ''}<span>${ms1(f.frame_ms)}<small>ms frame</small></span>${f.latency_ms ? `<span>${Math.round(f.latency_ms)}<small>ms ${LAT_LABEL[f.latency] || 'latency'}</small></span>` : ''}${presentNote(f.mode) ? `<span>${presentNote(f.mode)}</span>` : ''}</div>` : '';
  let fpsRow;
  if (!S.pmTool) fpsRow = `<span class="grow">Frame counter<small>counter file not found — reinstall Saar from the latest release</small></span>`;
  else if (S.pmAccess === 'ok') fpsRow = `<span class="grow">Frame and latency counter<small>${S.game && f && f.state === 'wait' ? 'waiting for the game\'s frames…' : S.game && f && f.state === 'stopped' ? 'the counter stopped — restarting it' : 'FPS, 1% low, frame time and input lag — data from Windows, nothing is injected into the game'}</small>${live}</span><button class="switch ${S.fpsOn ? 'on' : ''}" data-a="fps-toggle" role="switch" aria-checked="${S.fpsOn}" aria-label="Frame counter"><i></i></button>`;
  else if (S.pmAccess === 'relogin') fpsRow = `<span class="grow">Frame counter: almost ready<small>sign out of Windows and back in (or restart the PC) — then FPS appears in the line</small></span>${icon('check', 18)}`;
  else if (S.pmAccess === 'none') fpsRow = `<span class="grow">Frame and latency counter<small>${S.pmMsg || 'Windows shows game frames only with permission. Click once and confirm in the Windows prompt — same as for FPS in Xbox Game Bar'}</small></span><button class="cap small fill" data-a="perf-grant" ${S.pmBusy ? 'disabled' : ''}>${S.pmBusy ? 'Waiting for the Windows prompt…' : 'Allow'}</button>`;
  else fpsRow = `<span class="grow">Frame counter<small>checking permission…</small></span>`;
  return `
    <div class="sect">${icon('monitor', 13)}In-game line</div>
    <div class="gb-demo" data-side="${side}" data-mode="${S.barMode}"><div class="gbar" data-mode="${S.barMode}" data-side="${side}">${demo}</div><small class="gb-note">this is how the line looks in a game</small></div>
    <div class="set">${icon('expand', 18)}<span class="grow">Where ${where}<small>${whereSub}</small></span>${seg('bar-side', BAR_SIDES, side)}</div>
    ${chips}
    <div class="set">${icon('sliders', 18)}<span class="grow">How much to show<small>${mode[2]}</small></span>${seg('bar-mode', BAR_MODES.map((m) => [m[0], m[1]]), S.barMode)}</div>
    <div class="set">${icon('gauge', 18)}${fpsRow}</div>
    <div class="hint pad">${icon('keyboard', 13)}In a game: Ctrl+Shift+← → moves the line (remembered for that game), Ctrl+Shift+↑ ↓ shows more or less. Ping is to the nearest internet server (1.1.1.1); the game itself shows ping to its own server.</div>`;
}
function pageGame() {
  const sw = (a, on, label) => `<button class="switch ${on ? 'on' : ''}" data-a="${a}" role="switch" aria-checked="${!!on}" aria-label="${label}"><i></i></button>`;
  const mem = (mb) => (mb >= 1024 ? (mb / 1024).toFixed(1) + ' GB' : mb + ' MB');
  const share = (v) => (v >= 10 || v === 0 ? Math.round(v) : String(v));      // на 24 потоках и занятая программа берёт доли процента
  const rows = S.procs == null ? `<div class="hint pad">${icon('gauge', 13)}measuring load…</div>`
    : !S.procs.length ? `<div class="hint pad">${icon('check', 13)}Nothing heavy in the background</div>`
    : S.procs.map((p) => {
      const ask = S.confirm === 'close:' + p.name;
      // Сценарий «Игра»: отметить, что закрывать при запуске этой игры (саму игру — нельзя).
      const mine = S.sc.game && S.gameExe && p.name.toLowerCase() !== S.gameExe.toLowerCase(), can = mine && !p.keep, picked = can && (S.gameClose[S.gameExe] || []).includes(p.name);
      const pick = mine && p.keep ? '<span class="p-keep" title="A game store or anti-cheat: closing it would close the game too">needed by the game</span>' : can ? `<button class="cap small ${picked ? 'on' : ''}" data-a="game-pick" data-v="${esc(p.name)}" title="${picked ? 'Don\'t close' : 'Close it'} when ${esc(gameName(S.gameExe))} starts">${icon(picked ? 'check' : 'gamepad', 14)}For games</button>` : '';
      return `<div class="proc"><span class="p-name">${esc(p.name.replace(/\.exe$/i, ''))}${p.count > 1 ? `<small>×${p.count}</small>` : ''}</span><span class="p-val">${icon('cpu', 13)}${share(p.cpu)}%</span><span class="p-val">${icon('ram', 13)}${mem(p.ram_mb)}</span>${pick}<button class="cap small ${ask ? 'ask' : ''}" data-a="proc-close" data-v="${esc(p.name)}">${icon('x', 14)}${ask ? 'Really close?' : 'Close'}</button></div>`;
    }).join('');
  return `
    ${freeTop()}
    ${coachTop()}
    <div class="set">${icon('gamepad', 18)}<span class="grow">Game mode<small>in games the island becomes a line with FPS and load, and messages stay quiet; Ctrl+Shift+Space brings the island back</small></span>${sw('game-toggle', S.gameOn, 'Game mode')}</div>
    ${S.gameOn ? barSettings() : ''}
    <div class="set">${icon('bolt', 18)}<span class="grow">Ultimate Performance<small>${S.perfFail ? 'this Windows doesn\'t have that power plan — couldn\'t turn it on' : S.sc.game ? 'Windows power plan — turn it on by hand now' : 'Windows power plan for the game; turn it off afterwards for less noise and heat'}</small></span>${sw('perf-toggle', S.perf, 'Ultimate Performance')}</div>
    ${S.sc.game ? `<div class="set">${icon('wand', 18)}<span class="grow">Turn it on by itself for games<small>“Game” scene: when the game closes, your previous plan comes back</small></span>${sw('game-power', S.gamePower, 'Ultimate Performance while gaming')}</div>` : ''}
    ${gameSceneHTML()}
    <div class="sect">${icon('gauge', 13)}What's loading the computer now<span class="grow"></span><button class="cap small" data-a="proc-refresh">${icon('restart', 14)}Refresh</button></div>
    <div class="scroll">${rows}</div>
    <div class="hint pad">${icon('info', 13)}“Close” ends the app right away: anything unsaved in it is lost. System processes aren't listed.</div>`;
}

/* ---------- напоминания ---------- */
// «в 18:00 позвонить маме», «через 20 мин выключить плиту», «завтра в 9 отправить письмо».
function parseReminder(raw) {
  let text = raw.trim().replace(/^(?:напомни(ть)?( мне)?|remind(?:\s+me)?)[,:]?\s*/i, ''), at = null;
  const now = new Date();
  let m = text.match(/через\s+(\d+)\s*(сек|мин|час|ч)\S*/i) || (EN && text.match(/\bin\s+(\d+|an?)\s*(s|m|h)(?:ec\w*|in\w*|rs?|ours?)?\b/i));
  if (m) at = now.getTime() + (Number(m[1]) || 1) * (/^[сs]/i.test(m[2]) ? 1e3 : /^[мm]/i.test(m[2]) ? 60e3 : 3600e3);
  else if (EN && (m = text.match(/(tomorrow\s+)?\bat\s+(\d{1,2})(?:[:.](\d{2}))?\s*([ap])?\.?(?:m\b\.?)?(\s+tomorrow)?/i))) {
    const d = new Date(now), half = (m[4] || '').toLowerCase(), hour = Number(m[2]) % (half ? 12 : 24) + (half === 'p' ? 12 : 0);
    d.setHours(hour, Number(m[3] || 0), 0, 0);
    if (m[1] || m[5] || d <= now) d.setDate(d.getDate() + 1);
    if (Number(m[2]) < 24 && Number(m[3] || 0) < 60) at = d.getTime();
  }
  else if ((m = text.match(/(завтра\s+)?в\s+(\d{1,2})(?:[:.](\d{2}))?(?:\s*(?:часов|часа|час|ч)(?![а-яё]))?/i))) {
    const d = new Date(now); d.setHours(Number(m[2]), Number(m[3] || 0), 0, 0);
    if (m[1] || d <= now) d.setDate(d.getDate() + 1);
    if (Number(m[2]) < 24 && Number(m[3] || 0) < 60) at = d.getTime();
  }
  if (!at) return null;
  text = text.replace(m[0], ' ').replace(/\s+/g, ' ').trim();
  if (EN) text = text.replace(/^to\s+/i, '');
  return { id: 'r' + Date.now(), at, text: text ? text.charAt(0).toUpperCase() + text.slice(1) : 'Reminder' };
}
const remWhen = (at) => { const d = new Date(at), t = new Date(); const day = d.toDateString() === t.toDateString() ? 'today' : d.toLocaleDateString('en-US', { day: 'numeric', month: 'short' }); return `${day}, ${clock(d)}`; };
function tickReminders() {
  const now = Date.now(), due = S.reminders.filter((r) => r.at <= now);
  if (!due.length) return;
  S.reminders = S.reminders.filter((r) => r.at > now); store.set('reminders', S.reminders);
  due.forEach((r) => notify(r.id, 'bell', r.text, 'Reminder · ' + clock(new Date(r.at)), 30 * 60e3));
  beep();
}
const saveNotes = () => { store.set('notes', S.notes); store.set('noteCur', S.noteCur); };
const curNote = () => S.notes.find((n) => n.id === S.noteCur) || S.notes[0];
function noteTitle(n) {
  if (n.title) return n.title;
  if (n.kind === 'list') return 'List';
  const first = (n.text || '').split('\n').find((l) => l.trim()) || '';
  return first.trim().slice(0, 20) || 'Note';
}
function listHTML(n) {
  const items = [...n.items.filter((i) => !i.done), ...n.items.filter((i) => i.done)];
  const rows = items.map((i) => `<div class="todo ${i.done ? 'done' : ''}" data-a="todo-tick" data-v="${i.id}" role="checkbox" aria-checked="${!!i.done}"><span class="tick">${icon('check', 13)}</span><span class="grow">${esc(i.text)}</span><button class="x" data-a="todo-del" data-v="${i.id}" aria-label="Delete item">${icon('x', 15)}</button></div>`).join('');
  const done = n.items.filter((i) => i.done).length;
  return `<div class="row gap"><input class="field grow" id="todo" type="text" placeholder="New item — Enter" autocomplete="off" spellcheck="false" aria-label="New item"><button class="cap" data-a="todo-add">${icon('plus', 16)}Add</button></div>
    <div class="todos scroll">${rows || `<div class="hint pad">${icon('info', 13)}Empty so far — type the first item and press Enter</div>`}</div>
    ${done ? `<div class="buttons tight"><span class="hint grow">${icon('check', 13)}${done} of ${n.items.length} done</span><button class="cap small" data-a="todo-clear">${icon('trash', 14)}Remove done items</button></div>` : ''}`;
}
function pageNote() {
  const cur = curNote();
  const tabs = S.notes.map((n) => {
    const count = n.kind === 'list' && n.items.length ? `<small>${n.items.filter((i) => i.done).length}/${n.items.length}</small>` : '';
    if (S.noteRename === n.id) return `<input class="field ntitle" id="ntitle" type="text" value="${esc(noteTitle(n))}" maxlength="24" autocomplete="off" spellcheck="false" aria-label="Name">`;
    return `<button class="ntab ${n === cur ? 'on' : ''}" data-a="note-tab" data-v="${n.id}" title="${n === cur ? 'Click again to rename' : ''}">${icon(n.kind === 'list' ? 'todo' : 'edit', 15)}<span>${esc(noteTitle(n))}</span>${count}</button>`;
  }).join('');
  const roomy = S.notes.length <= 3;
  const add = S.notes.length < 8 ? `<button class="ntab add" data-a="note-new" data-v="text" title="New note">${icon('plus', 14)}${roomy ? 'Note' : icon('edit', 15)}</button><button class="ntab add" data-a="note-new" data-v="list" title="New to-do list">${icon('plus', 14)}${roomy ? 'List' : icon('todo', 15)}</button>` : '';
  const ask = S.confirm === 'note-del';
  const empty = cur.kind === 'list' ? !cur.items.length : !cur.text;
  const del = S.notes.length > 1 || !empty ? `<button class="tab ${ask ? 'ask' : ''}" data-a="note-del" aria-label="Delete tab" title="${ask ? 'Click again to delete' : 'Delete tab'}">${icon('trash', 16)}</button>` : '';
  const body = cur.kind === 'list' ? listHTML(cur) : `<textarea class="field area" id="note" placeholder="Quick note — saves itself" spellcheck="false" aria-label="Note">${esc(cur.text)}</textarea>`;
  const list = S.reminders.slice().sort((a, b) => a.at - b.at).map((r) => `<div class="proc"><span class="p-name">${esc(r.text)}</span><span class="p-val">${icon('bell', 13)}${remWhen(r.at)}</span><button class="cap small" data-a="rem-del" data-v="${r.id}" aria-label="Delete reminder">${icon('trash', 14)}</button></div>`).join('');
  return `<div class="ntabs">${tabs}${add}<span class="grow"></span>${ask ? `<span class="hint bad">${icon('info', 13)}${empty ? 'delete the empty tab?' : 'delete it with the text?'}</span>` : ''}${del}</div>
    ${body}
    <div class="sect">${icon('bell', 13)}Reminders</div>
    <div class="row gap"><input class="field grow" id="remind" type="text" placeholder="at 18:00 call mom · in 20 min turn off the stove" autocomplete="off" spellcheck="false" aria-label="New reminder"><button class="cap" data-a="rem-add">${icon('plus', 16)}Add</button></div>
    ${S.remError ? `<div class="hint pad bad">${icon('info', 13)}Didn't get the time. Type “at 18:00 …”, “tomorrow at 9 …” or “in 20 min …”.</div>` : ''}
    ${list ? `<div class="scroll short">${list}</div>` : ''}`;
}

/* ---------- экран: снимки, текст с экрана, QR-код, пипетка ---------- */
const SNIPS = [['area', 'crop', 'Area'], ['full', 'monitor', 'Whole screen'], ['text', 'text', 'Text from screen'], ['tr', 'translate', 'Translate'], ['qr', 'qr', 'QR code'], ['color', 'pipette', 'Color picker']];
const isLink = (t) => /^https?:\/\/\S+$/i.test(String(t).trim());
// Буфер обмена целую секунду держала другая программа: снимок сохранён, но в буфер не лёг — так и говорим.
const notCopied = (r) => r.copied === false;
function pageScreen() {
  const r = S.snip;
  const btn = (a, ic, label) => `<button class="cap small" data-a="${a}">${icon(ic, 14)}${label}</button>`;
  const again = r && notCopied(r) ? btn('snip-again', 'copy', 'Copy') : '';
  let res = `<div class="hint pad">${icon('info', 13)}A screenshot goes straight to the clipboard and to Pictures → Saar, with “Mark up” next to the island. Text, QR codes and colors go to the clipboard. The translation appears right by the selected text${S.trKey && S.trHot ? ' · Ctrl+Alt+T' : ''}.</div>`;
  if (r && !r.ok) {
    const why = r.black ? 'This spot came out black: the app doesn\'t allow screenshots. In a game, “Borderless window” helps.'
      : r.kind === 'text' || r.kind === 'tr' ? 'No text found. Select a larger area; recognition languages come from your Windows languages.'
      : r.kind === 'qr' ? 'No QR code in the selected area.' : r.kind === 'color' ? 'Couldn\'t read the color.' : 'Couldn\'t save the screenshot.';
    res = `<div class="res"><div class="res-head bad">${icon('info', 16)}<b>${why}</b></div></div>`;
  } else if (r && isShot(r)) {
    const img = shotImg(r), act = (a, ic, label) => `<button class="cap small" data-a="${a}" data-v="${img.id}">${icon(ic, 14)}${label}</button>`;
    res = `<div class="res"><div class="res-head">${icon('check', 16)}<b>${r.kind === 'mark' ? 'Marked-up screenshot saved' : 'Screenshot saved'}${notCopied(r) ? ', but another app is holding the clipboard' : ' and copied'}</b><span>${r.w} × ${r.h}</span></div>
      <div class="res-sub">${icon('folder', 13)}${esc(r.path.split(/[\\/]/).slice(-2).join(' → '))}</div>
      <div class="buttons wrap">${img ? act('cimg-mark', 'marker', r.kind === 'mark' ? 'Mark up more' : 'Mark up') + act('cimg-pin', 'pinned', 'Pin') : ''}${btn('snip-open', 'open', 'Open')}${btn('snip-folder', 'folder', 'Folder')}</div></div>`;
  } else if (r && r.kind === 'tr') {
    const done = r.out && !r.failed;
    res = `<div class="res"><div class="res-head">${icon(r.failed ? 'info' : 'translate', 16)}<b>${done ? 'Screen translation' : r.failed ? 'Translation failed' : 'Translating…'}</b><span>${done ? 'to ' + langName(r.to || HOME) : ''}</span></div>
      ${done ? `<div class="res-text">${esc(r.out)}</div>` : ''}
      <div class="res-sub">${icon('text', 13)}${esc(r.text.replace(/\s+/g, ' ').slice(0, 160))}</div>
      <div class="buttons">${done ? btn('snip-tr-copy', 'copy', 'Copy translation') : ''}${btn('snip-gt', 'globe', 'Google Translate')}${btn('snip-to-text', 'text', 'Original in Text')}</div></div>`;
  } else if (r && r.kind === 'color') {
    const n = parseInt(r.text.slice(1), 16);
    res = `<div class="res"><div class="res-head"><i class="swatch" style="background:${esc(r.text)}"></i><b>${esc(r.text)}</b><span>rgb(${n >> 16}, ${(n >> 8) & 255}, ${n & 255})</span></div>
      ${again ? `<div class="buttons">${again}</div>` : `<div class="res-sub">${icon('check', 13)}the color code is copied</div>`}</div>`;
  } else if (r) {
    res = `<div class="res"><div class="res-head">${icon('check', 16)}<b>${r.kind === 'qr' ? 'QR code read' : 'Text from screen'}</b><span>${again ? 'the clipboard was busy' : 'already copied'}</span></div>
      <div class="res-text">${esc(r.text)}</div>
      <div class="buttons">${again}${r.kind === 'qr' && isLink(r.text) ? btn('snip-link', 'globe', 'Open link') : ''}${btn('snip-translate', 'translate', 'Translate')}${btn('snip-to-text', 'text', 'Edit in Text')}</div></div>`;
  }
  // Спросить Claude про то, что на экране: снимок куска — в буфер, окно Claude открывается само, вставить — Ctrl+V.
  const askRow = `<div class="recrow askrow"><span class="rr-ic">${bugIcon(26, 'curious')}</span>
      <span class="grow"><b>Ask Claude about the screen</b><small>select a piece, a chat with me opens, paste the picture: Ctrl+V</small></span>
      <button class="cap claude" data-a="claude-shot">${icon('crop', 16)}Select</button></div>`;
  const pins = S.pins ? `<div class="recrow"><span class="rr-ic calm">${icon('pinned', 20)}</span>
      <span class="grow"><b>On top of windows: ${S.pins} ${plural(S.pins, ['shot', 'shots', 'shots'])}</b><small>drag to move · wheel to resize · Ctrl+wheel for transparency</small></span>
      <button class="cap" data-a="pins-close">${icon('x', 16)}Remove all</button></div>` : '';
  return `<div class="tiles six">${SNIPS.map(([v, ic, label]) => `<button class="tile small" data-a="snip" data-v="${v}">${icon(ic, 22)}<span>${label}</span></button>`).join('')}</div>${pins}${askRow}${recHTML()}${res}`;
}
/* Пометки (0.34): рисуют в отдельном окне поверх экрана (mark.html), готовая картинка приходит событием snip, kind: mark.
   Закреплённые поверх окон снимки — свои маленькие окна (pin.html); островок знает только их число. */
const isShot = (r) => r.kind === 'area' || r.kind === 'full' || r.kind === 'mark';
const shotImg = (r) => S.clipImgs.find((m) => m.w === r.w && m.h === r.h);
let ownShot = null;      // свой снимок, который ждёт свою картинку из буфера
let markNext = '';       // «пометки» в строке: 'ask' — попросили снять и сразу рисовать, 'on' — идёт это выделение
function markArea() { markNext = 'ask'; setTimeout(() => invoke('snip_start', { mode: 'area' }), 150); }
function markOpen(id) {
  used('mark'); dropOff(); setMode('compact');
  if (!T) { toast('marker', 'Markup', 'only inside Saar itself'); return; }
  invoke('mark_open', { id }).then((ok) => { if (!ok) toast('info', 'The screenshot is no longer in memory', 'take it again'); });
}
function pinClip(id) {
  used('mark'); dropOff();
  if (!T) { S.pins++; toast('pinned', 'Pinned', 'on top of windows'); return; }
  invoke('pin_clip', { id }).then((ok) => { setMode('compact'); toast(ok ? 'pinned' : 'info', ok ? 'Pinned' : 'Couldn\'t pin', ok ? 'on top of windows' : S.pins >= 8 ? 'there are already eight screenshots' : 'take it again'); });
}
listen('pins', (e) => { S.pins = +e.payload || 0; render(); });
// Снимок сделал сам Saar: картинка приходит из буфера отдельно, раньше или позже результата. Встретились — капля.
// Готовая с пометками того же размера, что исходная: уже занятую картинку второй раз не берём.
function ownShotOffer() {
  const own = ownShot, img = own && S.clipImgs[0];
  if (!own || Date.now() - own.at > 10e3 || !img || !img.own || img.taken || img.w !== own.w || img.h !== own.h || Date.now() - img.seen > 10e3) return;
  ownShot = null; img.taken = true;
  if (own.kind !== 'mark' && markNext === 'on') { markNext = ''; markOpen(img.id); return; }
  imageOffer(img, own);
}
// Запись экрана: строка с кнопкой, звук системы — переключателем; после записи — что получилось и куда.
// Записали без звука — почему; 0x80070490 — Windows не нашла ни колонок, ни наушников.
const recNote = (why) => (/0x80070490/.test(why) ? 'no sound: no speakers or headphones' : `no sound: ${why}`);
function recHTML() {
  const L = S.recLast;
  const last = L && L.ok ? `<div class="res"><div class="res-head">${icon('check', 16)}<b>Recording saved</b><span>${fmt(L.secs * 1000)} · ${bytes(L.size)}${L.audio ? ' · with sound' : ''}</span></div>
      <div class="res-sub">${icon('folder', 13)}${esc(L.path.split(/[\\/]/).slice(-2).join(' → '))}${L.note ? ` · ${esc(recNote(L.note))}` : ''}</div>
      <div class="buttons"><button class="cap small" data-a="rec-open">${icon('open', 14)}Open</button><button class="cap small" data-a="rec-folder">${icon('folder', 14)}Folder</button><button class="cap small" data-a="rec-shelf">${icon('tray', 14)}To Shelf</button></div></div>`
    : L && !L.ok ? `<div class="res"><div class="res-head bad">${icon('info', 16)}<b>Recording failed</b><span>${esc(L.error || '')}</span></div></div>` : '';
  const on = !!S.rec;
  return `<div class="recrow ${on ? 'on' : ''}">
      <span class="rr-ic">${on ? '<i class="recdot"></i>' : icon('rec', 20)}</span>
      <span class="grow"><b>${on ? 'Recording' : 'Screen recording'}</b><small>${on ? '<span data-b="recft"></span> · the island isn\'t in the recording' : 'the whole screen with the cursor · MP4 in Videos → Saar'}</small></span>
      ${on ? '' : `<span class="rr-audio">${icon(S.recAudio ? 'volume' : 'mute', 15)}Sound<button class="switch ${S.recAudio ? 'on' : ''}" data-a="rec-audio" role="switch" aria-checked="${S.recAudio}" aria-label="Record system sound"><i></i></button></span>`}
      <button class="cap ${on ? '' : 'fill'}" data-a="${on ? 'rec-stop' : 'rec-start'}" ${S.recBusy ? 'disabled' : ''}>${icon(on ? 'stop' : 'rec', 16)}${S.recBusy ? 'One moment…' : on ? 'Stop' : 'Record'}</button>
    </div>${last}`;
}
listen('rec', (e) => {
  const p = e.payload || {};
  S.recBusy = false;
  if (p.on) { S.rec = { at: Date.now(), audio: !!p.audio }; S.recLast = null; S.current = 'rec'; used('rec'); }
  else {
    S.rec = null; S.recLast = p.result || null;
    if (S.current === 'rec') S.current = null;
    if (S.recLast && S.recLast.ok) markDone('rec', true);
    // Раскрытая карточка сразу показывает, что сохранилось и куда; свёрнутая — короткой всплывашкой.
    if (S.mode === 'open') { go('screen'); return; }
    if (S.recLast && S.recLast.ok) toast('check', 'Recording saved', fmt(S.recLast.secs * 1000), null);
  }
  invoke('note', { text: `ui rec on=${!!p.on}` });
  render();
});
// Началось выделение на экране (кнопкой или Ctrl+Alt+T): раскрытая карточка сворачивается, чтобы не закрывать то, что выделяют.
// Передумал и потом снял обычный снимок — рисовать уже не просит.
listen('snip-on', () => { markNext = markNext === 'ask' ? 'on' : ''; if (S.mode === 'open') setMode('compact'); });
listen('snip', (e) => {
  const sk = e.payload && e.payload.kind;
  used(sk === 'tr' ? 'trscreen' : sk === 'ask' ? 'askscreen' : sk === 'color' ? 'color' : '');
  if (e.payload && e.payload.kind === 'ask') {      // «Спросить Claude»: снимок в буфере, окно Claude открывает сам Saar
    invoke('note', { text: `ui ask ok=${e.payload.ok}` });
    if (!e.payload.ok) toast('info', 'Screenshot failed', 'try again');
    return;
  }
  if (e.payload && e.payload.kind === 'tr') {      // перевод показывается у самого текста — островок не раскрывается
    S.snip = { ...e.payload, out: '', failed: false };
    if (S.mode === 'open' && S.page === 'screen') render();
    return;
  }
  S.snip = e.payload; S.page = 'screen'; lastSig = '';
  const r = S.snip, image = isShot(r);
  if (image && r.ok) {
    if (S.mode !== 'compact') setMode('compact');
    const what = r.kind === 'mark' ? 'Marked-up screenshot' : 'Screenshot';
    if (r.kind !== 'mark') markDone('shot');
    if (notCopied(r)) { toast('info', what + ' saved', 'clipboard busy'); return; }
    toast('check', what, 'copied');
    ownShot = { at: Date.now(), w: r.w, h: r.h, kind: r.kind, path: r.path };
    ownShotOffer();
  }
  else if (S.mode !== 'open') setMode('open'); else render();
});

// Перевод с экрана готов (его показывает окно выделения) — запомнить для «Экрана».
listen('snip-tr', (e) => {
  const p = e.payload || {};
  if (!S.snip || S.snip.kind !== 'tr' || (S.snip.text || '').trim() !== p.src) return;
  S.snip = { ...S.snip, out: p.out || '', failed: !!p.failed, to: p.to || HOME };
  if (p.out && !p.failed) markDone('tr');
  render();
});
// Скопировать из окна выделения: копирует островок — свой же текст он не примет за новое копирование.
listen('snip-copy', (e) => {
  const text = e.payload; if (!text) return;
  ownCopy = text;
  invoke('copy_text', { text }).then((ok) => invoke('note', { text: `snip copy ok=${ok} len=${text.length}` }));
  toast('check', 'Copied', 'translation copied');
});

/* ---------- перевод ---------- */
// Сам перевод (MyMemory, без ключа) и запасной Google Переводчик — в translate.js: им пользуется и окно выделения.
async function translateText() {
  const text = S.text.trim(); if (!text || S.translating) return;
  S.translating = true; S.textDone = 'Translating…'; render();
  try {
    const [done, to] = await translate(text);
    S.text = done; store.set('text', S.text); S.textDone = `Translated to ${langName(to)}`; markDone('tr');
  } catch (e) {
    S.textDone = 'Translation failed: ' + trWhy(e);
    invoke('note', { text: 'translate error ' + e });
  }
  S.translating = false;
  const el = $('#text'); if (el) el.value = S.text;
  render();
}

/* ---------- текст песни ---------- */
// Текст с отметками времени берётся из открытой базы LRCLIB (без ключа): строка подсвечивается в такт.
// Нет текста или нет интернета — блок просто не показывается.
let lyrKey = '', lyrIdx = -2, lyrPos = -1, lyrAt = 0;
const cleanTitle = (s) => s.replace(/\s*[\(\[][^\)\]]*(official|video|audio|lyric|remaster|hd|hq|4k|visualizer|клип|премьера)[^\)\]]*[\)\]]/gi, '').replace(/\s+/g, ' ').trim();
function parseLrc(text) {
  const out = [];
  String(text || '').split('\n').forEach((row) => {
    const stamps = [...row.matchAll(/\[(\d+):(\d+(?:\.\d+)?)\]/g)];
    const line = row.replace(/\[[^\]]*\]/g, '').trim();
    stamps.forEach((m) => out.push({ t: (Number(m[1]) * 60 + Number(m[2])) * 1000, text: line }));
  });
  return out.sort((a, b) => a.t - b.t);
}
async function findLyrics(title, artist, duration) {
  const ask = async (params) => {
    const r = await fetch('https://lrclib.net/api/search?' + new URLSearchParams(params));
    return r.ok ? r.json() : [];
  };
  let list = await ask(artist ? { track_name: title, artist_name: artist } : { track_name: title });
  if (!list.some((x) => x.syncedLyrics)) list = await ask({ q: (title + ' ' + (title.includes(' - ') ? '' : artist)).trim() });
  const synced = list.filter((x) => x.syncedLyrics);
  if (!synced.length) return null;
  // Из нескольких записей — та, что ближе по длительности: иначе строки уедут.
  const near = (x) => (duration ? Math.abs((x.duration || 0) * 1000 - duration) : 0);
  synced.sort((a, b) => near(a) - near(b));
  return duration && near(synced[0]) > 12000 ? null : parseLrc(synced[0].syncedLyrics);
}
function loadLyrics() {
  const m = S.media, key = m && m.title ? m.title + '|' + (m.artist || '') : '';
  if (key === lyrKey || isDemo) return;
  lyrKey = key; lyrIdx = -2; S.lyrics = null;
  if (!key) return;
  S.lyrics = { state: 'load', lines: [] };
  findLyrics(cleanTitle(m.title), m.artist || '', m.duration_ms).then((lines) => {
    if (key !== lyrKey) return;
    S.lyrics = lines && lines.length ? { state: 'ok', lines } : null;
    invoke('note', { text: `lyrics ${lines ? lines.length : 0} lines` });
    render();
  }).catch((e) => { if (key === lyrKey) { S.lyrics = null; invoke('note', { text: 'lyrics error ' + e }); render(); } });
}
// Позиция трека приходит раз в секунду — между сообщениями досчитываем сами, чтобы строка менялась вовремя.
function lyricTick() {
  const m = S.media, L = S.lyrics;
  if (!m || !L || L.state !== 'ok' || S.mode !== 'open') return;
  const box = document.querySelector('[data-b="lyr"]'); if (!box) return;
  const now = performance.now();
  if (m.position_ms !== lyrPos) { lyrPos = m.position_ms; lyrAt = now; }
  const pos = m.position_ms + (m.playing ? now - lyrAt : 0) + 250;
  let i = -1;
  while (i + 1 < L.lines.length && L.lines[i + 1].t <= pos) i++;
  if (i === lyrIdx && box.dataset.i === String(i)) return;
  lyrIdx = i; box.dataset.i = i;
  const at = (k) => (L.lines[k] && L.lines[k].text) || '';
  const [prev, cur, next] = box.children;
  prev.textContent = i > 0 ? at(i - 1) : '';
  cur.textContent = i >= 0 ? at(i) || '♪' : '♪';
  next.textContent = at(i + 1);
  cur.classList.remove('in'); void cur.offsetWidth; cur.classList.add('in');
}
// Часы у текста идут, только пока карточка раскрыта (setMode).
let lyrTimer = 0;
function lyricRun() {
  clearTimeout(lyrTimer);
  if (S.mode !== 'open') return;
  lyricTick();
  lyrTimer = setTimeout(lyricRun, 200);
}

/* ---------- перемотка трека ---------- */
// Полоску времени можно нажать или потянуть: плеер переходит на это место (если умеет).
let seekZone = null, seekHold = 0;
function seekMove(e) {
  const r = seekZone.getBoundingClientRect(), k = clamp((e.clientX - r.left) / r.width);
  S.media.position_ms = Math.round(S.media.duration_ms * k);
  seekHold = Date.now() + 1500;
  update();
}
document.addEventListener('pointerdown', (e) => {
  const zone = e.target.closest && e.target.closest('.seekzone');
  if (!zone || !S.media || !S.media.duration_ms) return;
  seekZone = zone; zone.classList.add('drag');
  try { zone.setPointerCapture(e.pointerId); } catch {}
  seekMove(e);
});
document.addEventListener('pointermove', (e) => { if (seekZone && S.media) seekMove(e); });
document.addEventListener('pointerup', () => {
  if (!seekZone) return;
  seekZone.classList.remove('drag'); seekZone = null;
  if (S.media) { seekHold = Date.now() + 1500; lyrIdx = -2; invoke('media_seek', { ms: S.media.position_ms }); }
});

/* ---------- утро, вечер и «День в цифрах» ---------- */
// Утром (при первом включении за день) островок тихо здоровается: погода, напоминания, заряд мыши, вчера.
// Вечером — «День в цифрах»: сколько за компьютером, в играх и с музыкой. Считает сам Saar (sys/src/day.rs),
// только на этом ПК. Никаких упрёков: только цифры и то, что было хорошего.
let dayTest = false;    // проверка на GitHub (SAAR_DAY_TEST): утро сразу, вечер через 30 секунд
// Проверка сценариев (SAAR_SCENE_TEST, в браузере ?scene): вечер наступает, когда его включили, и проходит за минуту;
// подсказка жучка — после фокуса; для «игры» проверки (powershell.exe) заранее выбран Блокнот.
let sceneTest = false, eveTestNight = false;
// День начинается в 5:00, как в подсчёте у Saar: ночная игра — ещё вчерашний вечер.
function dayKey(d = new Date()) { const x = new Date(d.getTime() - 5 * 3600e3); return `${x.getFullYear()}-${pad(x.getMonth() + 1)}-${pad(x.getDate())}`; }
const hm = (secs) => { const m = Math.round((secs || 0) / 60); return m < 1 ? 'under a minute' : m < 60 ? `${m} min` : `${Math.floor(m / 60)} h${m % 60 ? ' ' + (m % 60) + ' min' : ''}`; };
const hmShort = (secs) => { const m = Math.round((secs || 0) / 60); return m < 60 ? `${m} min` : `${Math.floor(m / 60)} h${m % 60 ? ' ' + (m % 60) + ' m' : ''}`; };
const greet = (h = new Date().getHours()) => (h >= 5 && h < 12 ? 'Good morning' : h >= 12 && h < 17 ? 'Good afternoon' : h >= 17 && h < 23 ? 'Good evening' : 'Good night');
const eveNow = (h = new Date().getHours()) => h >= 17 && h < 23;      // первый раз за день сел за ПК вечером — и планы на вечер
const topOfMap = (map, n = 3) => Object.entries(map || {}).sort((a, b) => b[1] - a[1]).slice(0, n);
function todayReminders() {
  const end = new Date(); end.setHours(23, 59, 59, 999);
  return S.reminders.filter((r) => r.at <= end.getTime()).sort((a, b) => a.at - b.at);
}
function loadDays(then) {
  if (!T) { if (then) then(); return; }
  invoke('day_get', { n: 7 }).then((r) => {
    if (!r) return;
    S.days = r.days || []; S.dayOff = !!r.off;
    // Сразу после запуска сводки от Saar ещё нет — взять сегодняшний день из списка.
    const t = S.days.find((d) => d.date === r.today) || {};
    if (!S.day) S.day = { date: r.today, pc: t.pc || 0, game: t.game || 0, music: t.music || 0, first: t.first || '', last: t.last || '', idle: 0, off: !!r.off };
  }).catch(() => {}).finally(() => { render(); if (then) then(); });
}
// Один день из списка; сегодняшний — свежий, из последней сводки.
function dayOf(key) {
  const d = (S.days || []).find((x) => x.date === key);
  if (S.day && S.day.date === key) return { games: {}, apps: {}, tracks: {}, done: {}, ...(d || {}), ...S.day };
  return d || null;
}
function helloCheck(why) {
  if (!S.helloOn || S.intro || (isDemo && !dayTest)) return;      // знакомство уже поздоровалось
  const now = new Date(), h = now.getHours(), key = dayKey(now);
  if (!dayTest && (h < 5 || h >= 23)) return;                     // ночью не здороваемся
  if (S.helloShown === key || (!dayTest && store.get('helloDay', '') === key)) return;
  S.helloShown = key; store.set('helloDay', key);
  invoke('note', { text: `hello why=${why} key=${key}` });
  // Погода приходит через пару секунд после запуска — подождать её, но не дольше 12 секунд (города нет — не ждать).
  const t0 = Date.now();
  const wait = setInterval(() => {
    if (!S.weather && S.city && Date.now() - t0 < 12000) return;
    clearInterval(wait);
    loadDays(() => {
      notify('hello', 'sun', nyGreet() || greet(), '', 40 * 60e3, true);
      petMood = 'hello'; petUntil = Date.now() + 8000; showMood();
      invoke('note', { text: `hello shown weather=${!!S.weather} reminders=${todayReminders().length} mouse=${!!(S.periph && S.periph.devices[0])} days=${(S.days || []).length}` });
    });
  }, 500);
}
function eveningCheck(timed) {
  if (!S.eveOn || !S.day || S.dayOff || (isDemo && !dayTest) || (dayTest && !timed)) return;     // в проверке — только по своему таймеру, после привета
  const h = new Date().getHours(), key = S.day.date;
  if (!dayTest && !(h >= S.eveAt || h < 3)) return;
  if (S.eveShown === key || (!dayTest && store.get('eveDay', '') === key)) return;
  if (S.game || S.rec || nyHush()) return;                                        // в игре, на записи и в новогоднюю полночь не отвлекаем
  if (!dayTest && (S.day.idle > 120 || S.day.pc < 20 * 60)) return;              // отошёл — подождём; почти не был — нечего подводить
  S.eveShown = key; store.set('eveDay', key);
  loadDays(() => {
    notify('day', 'chart', 'Your day in numbers', '', 45 * 60e3, true);
    petMood = 'proud'; petUntil = Date.now() + 6000; showMood();
    invoke('note', { text: `evening shown pc=${S.day.pc} game=${S.day.game} music=${S.day.music} days=${(S.days || []).length}` });
  });
}
listen('day', (e) => {
  const p = e.payload || {}, before = S.day && S.day.date;
  S.day = p; S.dayOff = !!p.off;
  if (before && before !== p.date) helloCheck('day');     // новый день начался, пока Saar работал
  eveningCheck();
  breakCheck();
  hintCheck();
  const cur = topOf(), k = cur && cur.kind === 'notice' && cur.n.key;
  if (S.mode === 'open' && (S.page === 'day' || (!S.page && (k === 'day' || k === 'hello')))) loadDays();
  render();
});
listen('hello', () => helloCheck('back'));
// Сделанное за день: таймеры, вычеркнутые пункты, снимки, переводы, записи экрана.
function markDone(what, proud) {
  invoke('day_mark', { what });
  if (proud) { petMood = 'proud'; petUntil = Date.now() + 2400; showMood(); }
}

// Неделя столбиками: высота — время за компьютером, тёплая часть снизу — игры.
function weekChart(key) {
  const days = [];
  for (let i = 6; i >= 0; i--) {
    const k = dayKey(new Date(Date.now() - i * 864e5));
    days.push([k, dayOf(k)]);
  }
  const max = Math.max(3600, ...days.map(([, d]) => (d ? d.pc : 0)));
  return `<div class="dw-wrap"><div class="dw" role="img" aria-label="Computer time this week">${days.map(([k, d]) => {
    const pc = d ? d.pc : 0, game = d ? Math.min(d.game, pc) : 0, wd = new Date(k + 'T12:00').toLocaleDateString('en-US', { weekday: 'short' });
    return `<div class="dw-d ${k === key ? 'now' : ''}" title="${esc(wd)}: ${hm(pc)}${game ? ' · games ' + hm(game) : ''}"><div class="dw-bar"><i style="height:${(pc / max * 100).toFixed(1)}%"><u style="height:${pc ? (game / pc * 100).toFixed(1) : 0}%"></u></i></div><span>${esc(wd)}</span></div>`;
  }).join('')}</div><div class="dw-key"><i></i>at the PC<i class="g"></i>games</div></div>`;
}
const doneText = (done) => {
  const parts = [['timer', ['timer', 'timers', 'timers']], ['todo', ['task', 'tasks', 'tasks']], ['shot', ['shot', 'shots', 'shots']], ['tr', ['translate', 'translations', 'translations']], ['rec', ['recording', 'recordings', 'recordings']], ['rest', ['break', 'breaks', 'breaks']], ['focus', ['focus session', 'focus sessions', 'focus sessions']]]
    .filter(([k]) => done && done[k]).map(([k, w]) => `${done[k]}\u00a0${plural(done[k], w)}`);      // число и слово не разрываются
  return parts;
};
// Claude рядом: день словами — те же цифры, что на карточке. Текст встаёт в поле чата, отправляет он сам
// (и может стереть строки, которыми делиться не хочет). Сам Saar ничего никуда не отправляет.
const TELL_TITLE = 'A chat with Claude opens with the story of your day in the box. Edit it and send it yourself';
function dayStory(key) {
  const d = dayOf(key);
  if (!d || d.pc < 60) return '';
  const date = new Date(key + 'T12:00').toLocaleDateString('en-US', { weekday: 'long', day: 'numeric', month: 'long' });
  const named = (map, n) => topOfMap(map, n).filter(([, s]) => s >= 60).map(([name, s]) => `${name} (${hm(s)})`).join(', ');
  const games = named(d.games, 3), apps = named(d.apps, 4), song = topOfMap(d.tracks, 1)[0], done = doneText(d.done).map((x) => x.replace(/\u00a0/g, ' '));
  const lines = [`at the computer ${hm(d.pc)}${d.first ? `, from ${clockOf(d.first)} to ${clockOf(d.last)}` : ''}`];
  if (d.game >= 60) lines.push(`games ${hm(d.game)}${games ? ': ' + games : ''}`);
  if (d.music >= 60) lines.push(`music ${hm(d.music)}${song ? `, mostly “${song[0]}”` : ''}`);
  if (apps) lines.push(`most of the time: ${apps}`);
  if (done.length) lines.push(`done: ${done.join(', ')}`);
  return `Hi! Here's how my day went, ${date} (counted by my island, Saar):\n${lines.map((l) => '— ' + l).join('\n')}\nWhat do you think of my day? Let's chat.`;
}
// Утро вместе с Claude: погода, напоминания на сегодня и вчерашний день; дальше он спросит, что главное.
function morningStory() {
  const w = S.weather, t = w && w.days[0], now = new Date();
  const date = now.toLocaleDateString('en-US', { weekday: 'long', day: 'numeric', month: 'long' });
  const lines = [];
  if (w) {
    const rain = rainSoon(w), what = sky(w.code, w.day)[1];
    lines.push(`weather${S.city ? ` (${S.city.name})` : ''}: now ${deg(w.t)}, ${what.charAt(0).toLowerCase() + what.slice(1)}${t ? `, up to ${deg(t.max)} today` : ''}${rain ? ', ' + rain : ', no rain in the next hours'}`);
  }
  const rems = todayReminders();
  if (rems.length) lines.push(`reminders: ${rems.map((r) => `${clock(new Date(r.at))} ${r.text}`).join('; ')}`);
  const y = dayOf(dayKey(new Date(Date.now() - 864e5)));
  if (y && y.pc >= 60) lines.push(`yesterday at the computer ${hm(y.pc)}${y.game >= 60 ? `, of it games ${hm(y.game)}` : ''}`);
  return `${greet()}! Help me plan my ${eveNow() ? 'evening' : 'day'}. Today is ${date}.${lines.length ? '\n' + lines.map((l) => '— ' + l).join('\n') : ''}\nAsk me what matters most today, and let's make a simple plan together.`;
}
// Открыть Claude с готовым текстом (адрес claude.ai/new?q= только подставляет его в поле).
function tellClaude(text, why, clip) {
  const ai = AIS.find((a) => a[0] === 'claude');
  invoke('quick_forget');      // фокус остаётся у окна Claude, а не у прежнего окна
  invoke('note', { text: `claude ${why} len=${text.length}` });
  petMood = 'love'; petUntil = Date.now() + 2400; showMood();
  aiOpen(ai, text, clip);
}
function pageDay(evening) {
  if (S.dayOff) {
    return `<div class="row"><div class="art">${icon('chart', 26)}</div><div class="grow"><div class="title">“Your day in numbers” is off</div><div class="sub wrap">Saar isn't counting anything now. Turn it on and it will notice time at the computer, in games and with music. Only on this PC.</div></div></div>
      <div class="buttons"><button class="cap fill grow" data-a="day-track">${icon('check', 16)}Turn on</button></div>`;
  }
  const key = (S.day && S.day.date) || dayKey(), d = dayOf(key);
  if (!d || d.pc < 60) {
    return `<div class="row"><div class="art">${icon('chart', 26)}</div><div class="grow"><div class="title">Nothing to count yet today</div><div class="sub wrap">Saar notices time at the computer, in games and with music by itself. In the evening it sums up your day. Everything stays on this PC.</div></div></div>
      ${weekChart(key)}`;
  }
  const date = new Date(key + 'T12:00').toLocaleDateString('en-US', { weekday: 'long', day: 'numeric', month: 'long' });
  const game = topOfMap(d.games, 1)[0], song = topOfMap(d.tracks, 1)[0], apps = topOfMap(d.apps, 4), done = doneText(d.done);
  const appMax = apps.length ? apps[0][1] : 1;
  const tile = (ic, name, big, sub, two) => `<div class="tile still"><div class="t-top">${icon(ic, 22)}<span class="t-mid">${big}</span></div><div class="t-name">${name}</div><div class="t-sub${two ? ' two' : ''}">${sub}</div></div>`;
  const mins = (secs) => (secs >= 60 ? hmShort(secs) : secs > 0 ? '<1 min' : '—');
  return `
    <div class="day-hero">
      <div class="grow">
        <div class="day-cap">${icon('calendar', 13)}${esc(date.charAt(0).toUpperCase() + date.slice(1))}</div>
        <div class="day-big">${hm(d.pc)}</div>
        <div class="sub">${icon('monitor', 14)}at the computer${d.first ? ` · from ${esc(clockOf(d.first))} to ${esc(clockOf(d.last))}` : ''}</div>
      </div>
      ${weekChart(key)}
    </div>
    <div class="tiles three">
      ${tile('gamepad', 'Games', mins(d.game), game ? esc(game[0]) : 'no games today')}
      ${tile('note', 'Music', mins(d.music), song ? `<span class="ell">${esc(song[0])}</span>` : 'quiet today')}
      ${tile('check', 'Done', done.length ? String(Object.values(d.done).reduce((a, b) => a + b, 0)) : '—', done.length ? esc(done.join(' · ')) : 'timers, tasks, screenshots', done.length > 3)}
    </div>
    ${apps.length ? `<div class="day-apps"><div class="sect">${icon('grid', 13)}Most time</div>${apps.map(([name, secs]) => `<div class="da"><span class="da-n">${esc(name)}</span><span class="da-bar"><i style="width:${(secs / appMax * 100).toFixed(1)}%"></i></span><b>${hm(secs)}</b></div>`).join('')}</div>` : ''}
`;
}
// Осадки скоро: «дождь через ~20 мин» или «Снег около 15:00»; сухо — пусто.
function rainSoon(w) {
  if (!w) return '';
  if (w.rainIn != null) return `${w.t <= 0 ? 'snow' : 'rain'} in ~${w.rainIn} min`;
  const wet = w.hours.find((x, i) => i > 0 && x.pp >= 60);
  return wet ? `${sky(wet.code)[1]} around ${hourText(wet.h)}` : '';
}
function pageHello(cur) {
  const w = S.weather, now = new Date(), t = w && w.days[0];
  const date = now.toLocaleDateString('en-US', { weekday: 'long', day: 'numeric', month: 'long' });
  const rain = rainSoon(w);
  const weather = w
    ? `<button class="hl-wx" data-a="page" data-v="weather" aria-label="Weather details">${icon(sky(w.code, w.day)[0], 30)}<b>${deg(w.t)}</b><small>${t ? `${icon('up', 12)}${deg(t.max)} ${icon('down', 12)}${deg(t.min)}` : sky(w.code, w.day)[1]}</small></button>` : '';
  const rems = todayReminders();
  const remTile = rems.length
    ? `<button class="tile" data-a="page" data-v="note"><div class="t-top">${icon('bell', 22)}<span class="t-mid">${clock(new Date(rems[0].at))}</span></div><div class="t-name ell">${esc(rems[0].text)}</div><div class="t-sub">${rems.length > 1 ? `${rems.length - 1} more today` : 'reminder for today'}</div></button>`
    : `<button class="tile" data-a="page" data-v="note"><div class="t-top">${icon('bell', 22)}</div><div class="t-name">No reminders</div><div class="t-sub">${icon('plus', 12)}add one in Notes</div></button>`;
  const dev = S.periph && S.periph.devices[0], p = dev && periphPct(dev);
  const devTile = dev
    ? `<button class="tile ${periphTone(dev)}" data-a="page" data-v="control"><div class="t-top">${icon(kindIcon(dev.kind), 22)}<span class="t-mid">${p != null ? p + '%' : '—'}</span></div><div class="t-name ell">${esc(dev.name)}</div><div class="t-sub">${dev.charging ? 'charging' : p != null && p <= 20 ? 'charge today' : dev.stale ? 'asleep' : 'enough charge'}</div></button>`
    : S.upd.target ? `<button class="tile" data-a="page" data-v="settings"><div class="t-top">${icon('download', 22)}</div><div class="t-name">${esc(S.upd.target)} is out</div><div class="t-sub">“Update” in Settings</div></button>` : '';
  const y = dayOf(dayKey(new Date(Date.now() - 864e5)));
  const yTile = y && y.pc >= 60
    ? `<button class="tile" data-a="page" data-v="day"><div class="t-top">${icon('chart', 22)}<span class="t-mid">${hmShort(y.pc)}</span></div><div class="t-name">At the PC yesterday</div><div class="t-sub">${y.game >= 60 ? `games ${hm(y.game)}` : y.music >= 60 ? `music ${hm(y.music)}` : 'details are in Today'}</div></button>`
    : `<button class="tile" data-a="page" data-v="day"><div class="t-top">${icon('chart', 22)}</div><div class="t-name">Your day in numbers</div><div class="t-sub">I'll sum up your day in the evening</div></button>`;
  const tiles = [remTile, devTile, yTile].filter(Boolean);
  return `
    <div class="hl-top">
      <div class="hl-bug">${bugIcon(44, 'hello')}</div>
      <div class="grow"><div class="title">${esc(nyGreet() || greet())}</div><div class="sub">${icon('calendar', 14)}${esc(date.charAt(0).toUpperCase() + date.slice(1))}${S.city && w ? ` · ${esc(S.city.name)}` : ''}${nyDate()}</div>
        ${rain ? `<div class="wx-soon wet">${icon(/снег|snow/i.test(rain) ? 'snow' : 'rain', 14)}${esc(rain)}</div>` : w ? `<div class="wx-soon">${icon('check', 14)}${sky(w.code, w.day)[1]}, no rain in the next hours</div>` : ''}</div>
      ${weather}
    </div>
    <div class="tiles ${tiles.length === 3 ? 'three' : 'two'}">${tiles.join('')}</div>
    ${freeRow()}
    <div class="buttons"><button class="cap claude grow" data-a="claude-plan" data-v="${cur.id}" title="A chat with Claude opens: weather and reminders are already in the box. Edit it and send it yourself">${bugIcon(22, 'hello')}Plan your ${eveNow() ? 'evening' : 'day'} with Claude</button>
      <button class="cap" data-a="dismiss" data-v="${cur.id}">${icon('check', 16)}Have a good ${eveNow() ? 'evening' : 'day'}</button></div>`;
}
function dayFoot() {
  if (S.dayOff) return '';
  const ask = S.confirm === 'day-clear', d = dayOf((S.day && S.day.date) || dayKey());
  return `<div class="buttons tight"><span class="hint grow" title="Saar never sends these numbers anywhere. Claude sees your day only if you click “Tell Claude” and send it yourself">${icon('lock', 13)}Only on this PC</span>
    ${d && d.pc >= 60 ? `<button class="cap small claude" data-a="claude-day" title="${TELL_TITLE}">${bugIcon(18, 'happy')}Tell Claude</button>` : ''}
    <button class="cap small" data-a="day-track">${icon('pause', 14)}Stop counting</button>
    <button class="cap small ${ask ? 'ask' : ''}" data-a="day-clear">${icon('trash', 14)}${ask ? 'Erase everything?' : 'Erase'}</button></div>`;
}

/* ---------- перерывы ---------- */
// Долго за компьютером без перерыва (перерыв — 5 минут без мыши и клавиатуры) — жучок потягивается и мягко зовёт размяться.
// В игре, на записи экрана, в звонке и в кино на весь экран молчит. Никогда не упрекает: только предложение и совет.
const REST_TIPS = [
  'Stand up and stretch: arms up, then out to the sides',
  'Look out of the window for twenty seconds — the best rest for your eyes',
  'Have some water — a glass nearby never hurts',
  'Loosen your neck and shoulders: slow circles both ways',
  'Walk around the room for a couple of minutes',
  'Close your eyes for half a minute and just breathe',
];
const BREAK_EVERY = [30, 45, 60, 90];
let restAt = 0, restTip = 0, breakTest = false;      // раньше этого времени снова не звать; проверка на GitHub — через 2,5 минуты
function breakCheck() {
  const d = S.day;
  if (!S.breakOn || !mdSays('break') || !d || d.streak == null || (isDemo && !breakTest)) return;
  if (S.game || S.rec || S.callApp || d.film || focusNow() || nyHush()) return;      // игра, запись, звонок, кино, фокус, новогодняя полночь — не время
  if (S.timers.some((t) => t.rest && !t.done) || S.notices.some((n) => n.key === 'rest')) return;
  if (store.get('restSkip', '') === dayKey()) return;                         // «Не сегодня»
  const every = breakTest ? 150 : S.breakEvery * 60;
  if (d.streak < every || Date.now() < restAt) return;
  restAt = Date.now() + every * 1000;                                         // не ответил — следующий раз через столько же
  restTip = (restTip + 1 + Math.floor(Math.random() * 3)) % REST_TIPS.length;
  notify('rest', 'clock', 'Time to stretch', '', 20 * 60e3, true);
  petMood = 'stretch'; petUntil = Date.now() + 9000; showMood();
  invoke('note', { text: `rest shown streak=${d.streak} every=${every}` });
}
function pageRest(cur) {
  const d = S.day || {};
  return `
    <div class="row">
      <div class="art bug-art">${bugIcon(40, 'stretch')}</div>
      <div class="grow"><div class="title">${hm(d.streak)} at the computer already</div><div class="sub wrap">${icon('info', 14)}${esc(REST_TIPS[restTip])}</div></div>
    </div>
    <div class="buttons">
      <button class="cap fill grow" data-a="rest-go" data-v="${cur.id}">${icon('timer', 16)}5 minute break</button>
      <button class="cap" data-a="rest-later" data-v="${cur.id}">${icon('clock', 16)}In 15 minutes</button>
      <button class="cap" data-a="rest-skip" data-v="${cur.id}">Not today</button>
      <button class="tab" data-a="page" data-v="settings" aria-label="Set up breaks" title="Set up breaks">${icon('gear')}</button>
    </div>`;
}
function startBreak(min) {
  addTimer(min, 'Break');
  const t = S.timers[S.timers.length - 1]; if (t) { t.rest = true; saveTimers(); }
  S.notices = S.notices.filter((n) => n.key !== 'rest');
  markDone('rest', true);
  petMood = 'stretch'; petUntil = Date.now() + 6000;
  setMode('compact'); render();
}

/* ---------- сообщения из мессенджеров ---------- */
// То, что Windows показал уведомлением (Telegram, WhatsApp, Discord, почта, браузер), — коротко в капсуле:
// 12 секунд впереди, потом ждёт кружком рядом. Текст живёт только в памяти Saar и никуда не уходит.
// В игре и на записи экрана — молча в список.
function msgAgo(at) { const m = Math.round((Date.now() - at) / 60e3); return m < 1 ? 'now' : m < 60 ? `${m} min` : clock(new Date(at)); }
function pageMsgs(cur) {
  const list = S.msgs.slice(0, 5);
  if (!list.length) return `<div class="row"><div class="art">${icon('bell', 26)}</div><div class="grow"><div class="title">No messages</div><div class="sub">What you read in Windows notifications disappears here too</div></div></div>
    <div class="buttons"><button class="cap fill grow" data-a="dismiss" data-v="${cur.id}">${icon('check', 16)}Got it</button></div>`;
  const rows = list.map((m) => `<button class="msg" data-a="msg-open" data-v="${m.id}">
      ${m.logo ? `<img src="${m.logo}" alt="">` : `<span class="mono">${esc((m.app || '?').slice(0, 1))}</span>`}
      <span class="grow"><b>${esc(m.title || m.app)}</b><small>${esc(m.app)} · ${msgAgo(m.at)}</small>${m.body ? `<span class="msg-text">${esc(m.body)}</span>` : ''}</span>
      ${icon('chev', 14)}</button>`).join('');
  const top = list[0];
  return `<div class="msgs">${rows}</div>
    ${S.msgs.length > list.length ? `<div class="hint pad">${icon('info', 13)}and ${S.msgs.length - list.length} more — all of them are in Windows notifications</div>` : ''}
    <div class="buttons">
      <button class="cap fill grow" data-a="msg-read" data-v="${cur.id}">${icon('check', 16)}Read</button>
      <button class="cap" data-a="msg-mute" data-v="${esc(top.aumid)}" title="Don't show this app's messages in the island anymore">${icon('eyeoff', 16)}Hide ${esc(top.app.length > 18 ? top.app.slice(0, 18) + '…' : top.app)}</button>
      <button class="tab" data-a="page" data-v="settings" aria-label="Set up messages" title="Set up messages">${icon('gear')}</button>
    </div>`;
}
function msgSub() {
  if (!S.msgOn) return 'Telegram, WhatsApp, Discord, mail — anything Windows shows as a notification · the text stays in memory only';
  const a = S.msgAccess || '';
  if (a === 'allowed') return 'on · quiet in games and while recording · the text stays in memory and goes nowhere';
  if (a === 'denied') return 'Windows denies access · click “Settings” and turn on “Notification access” for apps';
  if (a === 'unspecified') return 'Windows is asking for permission — answer in its window';
  if (a.startsWith('error')) return 'this Windows doesn\'t let Saar read notifications (' + a.replace('error ', '') + ')';
  return 'turning on…';
}
function msgEnable(on) {
  S.msgOn = on; store.set('msgOn', on);
  if (!on) { S.msgs = []; S.notices = S.notices.filter((n) => n.key !== 'msg'); }
  toastsEnable(); render();
}
listen('toast', (e) => {
  const m = e.payload; if (!m) return;
  if (m.claude && S.callsOn) return callIn({ id: m.id, from: 'app', aumid: m.aumid, title: m.title || '', body: m.body || '', at: m.at });
  if (S.msgMute.includes(m.aumid)) return;
  S.msgs = [m, ...S.msgs.filter((x) => x.id !== m.id)].slice(0, 30);
  const why = holdWhy();      // игра, запись, фокус, созвон — молча в список; потом одной строкой
  if (why) { S.held++; invoke('note', { text: `msg held why=${why} n=${S.held} app=${m.app}` }); render(); return; }
  notify('msg', 'bell', m.title || m.app, m.body || '', 30 * 60e3, true);
  invoke('note', { text: `msg shown app=${m.app} count=${S.msgs.length}` });
});
listen('toast-gone', (e) => {
  const gone = e.payload || [];
  callsSeen((c) => gone.includes(c.id));
  S.msgs = S.msgs.filter((m) => !gone.includes(m.id));
  if (!S.msgs.length) S.notices = S.notices.filter((n) => n.key !== 'msg');
  render();
});
listen('toasts-access', (e) => { S.msgAccess = e.payload || ''; invoke('note', { text: 'msg access ' + S.msgAccess }); render(); });

/* ---------- сценарии (0.31) ---------- */
// Что Saar делает сам, без похода в меню (его просьба 21.12 «автоматизировать некоторые функции»):
// игра — закрыть выбранное для этой игры и вернуть после; вечер — яркость мониторов после заката, утром как было;
// фокус — таймер, при котором сообщения ждут до конца и молчит сам Windows; созвон — микрофон занят: островок маленький.
const saveScenes = () => store.set('scenes', S.sc);
const appLabel = (name) => String(name || '').replace(/\.exe$/i, '');
const closedNames = (list) => (list || []).map((c) => c.title || appLabel(c.name)).join(', ');      // «Google Chrome, Discord»
const msgsWord = (n) => `${n} ${plural(n, ['message', 'messages', 'messages'])}`;
const waitMsgs = (n) => `${plural(n, ['waiting', 'waiting', 'waiting'])} ${msgsWord(n)}`;
const focusNow = () => S.timers.find((t) => t.focus && !t.done && t.end);
// Держит микрофон, но это не созвон: сам Windows (службы, голосовой ввод, страница «Звук»), видеокарта (повтор игры, шумоподавление),
// программы мыши, клавиатуры и звука, изменение голоса, запись и монтаж. Ещё — голосовой чат самой игры и то, что он отметил сам.
const MIC_TOOLS = new RegExp(`^(${[
  'svchost|rundll32|dllhost|explorer|bcastdvr|igfx|speech|voiceaccess|immersivecontrolpanel|cbs$|core$',
  'nv|rtx|amd|radeon',
  'lghub|lcore|logi|razer|steelseries|icue|corsair|ngenuity|hyperx|armoury|asus|elgato|wavelink|stream ?deck|nahimic|sonic|realtek|rtk|dolby|waves',
  'voicemod|voicemeeter|clownfish|krisp|audiorelay',
  'obs(32|64)?$|streamlabs|xsplit|medal|overwolf|outplayed|bandicam|sharex|audacity|adobe|afterfx|resolve|capcut|windowssoundrecorder|windowscamera|screensketch|snippingtool',
].join('|')})`, 'i');
const callOk = (a) => !S.callSkip.includes(a) && !MIC_TOOLS.test(a) && a.toLowerCase() !== appLabel(S.gameExe).toLowerCase();
const callNow = () => !!(S.sc.call && !S.game && S.callApp && S.micAt && Date.now() - S.micAt >= 4000);
// Почему сообщения сейчас ждут (в капсулу не выходят, копятся в список): игра, запись экрана, фокус, созвон.
function holdWhy() {
  if (S.intro) return 'intro';
  if (S.game) return 'game';
  if (S.rec) return 'rec';
  if (S.sc.focus && focusNow()) return 'focus';
  if (callNow()) return 'call';
  return '';
}
const HOLD_TEXT = { intro: 'during the tour', game: 'during the game', rec: 'during the recording', focus: 'during focus', call: 'during the call' };
// Ждать кончилось — пришедшее за это время одной тихой строкой (после игры и записи — при сценарии «Игра»).
function holdEnd(why) {
  const n = Math.min(S.held, S.msgs.length);
  S.held = 0;
  if (!n || ((why === 'game' || why === 'rec') && !S.sc.game)) return;
  notify('msg', 'bell', `${msgsWord(n)} ${HOLD_TEXT[why] || ''}`.trim(), '', 30 * 60e3, true, { held: why });
  invoke('note', { text: `msg summary why=${why} n=${n}` });
}

// Созвон: программа держит микрофон 4 секунды — островок сжимается до значка и времени; закончился — коротко, сколько длился.
// Играет музыка — впереди она, а созвон ждёт кружком рядом; замолчала — снова маленький созвон.
let callWas = false, musicWas = false, silentAt = 0;
function callTick() {
  const apps = S.mic.apps || [];
  const app = S.callApp && apps.includes(S.callApp) && callOk(S.callApp) ? S.callApp : apps.find(callOk) || '';      // пока держит — другие её не сменяют
  if (app !== S.callApp) { S.callApp = app; S.micAt = app ? Date.now() : 0; S.mic.app = app || apps[0] || null; }
  const playing = !!(S.media && S.media.playing);
  if (playing) silentAt = 0; else if (!silentAt) silentAt = Date.now();
  const music = playing || Date.now() - silentAt < 3000;      // между песнями плеер на миг молчит
  const on = callNow();
  if (on && callWas && music !== musicWas && S.mode !== 'open' && S.current === (music ? 'call' : 'media')) {
    S.current = music ? 'media' : 'call';
    flow(1200);
  }
  musicWas = music;
  if (on === callWas) return;
  callWas = on;
  if (on) {
    S.callAt = S.micAt;
    const cur = topOf();
    if (S.mode === 'open') { /* смотрит в карточку — не подменять её */ }
    else if (playing) { if (!cur || cur.kind === 'call' || cur.kind === 'live') S.current = 'media'; }
    else if (!cur || !['alarm', 'rec'].includes(cur.kind)) S.current = 'call';
    invoke('note', { text: `scene call start app=${app} music=${playing}` });
    flow(1200);
  } else {
    const min = (Date.now() - (S.callAt || Date.now())) / 60e3;
    if (S.current === 'call') S.current = null;
    invoke('note', { text: `scene call end min=${min.toFixed(1)} held=${S.held}` });
    if (min >= 0.5 && !S.held) toast('mic', 'Call ended', durText(Math.max(1, Math.round(min))), null);
    flow(1200);
  }
}

// Игра: при запуске закрыть выбранное для этой игры (и включить высокую производительность, если выбрано).
// Закрываю по-хорошему, как крестиком: спросила про сохранение — остаётся открытой. Игра закрылась совсем
// (а не Alt+Tab) — схема питания возвращается сама, программы — одной кнопкой, браузер — с теми же вкладками.
const gameSave = () => store.set('gameSess', S.gameSess);
function gameStart(exe, pid) {
  if (!S.sc.game || !exe) return;
  if (S.gameSess && S.gameSess.exe === exe) { if (pid) { S.gameSess.pid = pid; gameSave(); } return; }      // та же игра после Alt+Tab
  const carry = S.gameSess ? gameEnd('next') : [];      // сразу другая игра: закрытое перед прошлой вернётся после этой
  const names = (S.gameClose[exe] || []).slice();
  if (!names.length && !S.gamePower && !carry.length) { invoke('note', { text: `scene game start exe=${exe} nothing to do` }); return; }
  const g = S.gameSess = { exe, pid: pid || 0, at: Date.now(), closed: carry, left: [], plan: null };
  gameSave();
  invoke('note', { text: `scene game start exe=${exe} pid=${g.pid} close=${names.join(',') || '-'} power=${S.gamePower}` });
  if (names.length) {
    invoke('close_apps', { names }).then((list) => {
      const got = list || (T ? [] : names.map((name) => ({ name, path: name, closed: true })));
      const to = S.gameSess || g;      // пока закрывались, игру могли закрыть или запустить другую
      to.closed = [...to.closed, ...got.filter((c) => c.closed && !to.closed.some((x) => x.name === c.name))];
      to.left = got.filter((c) => !c.closed);
      invoke('note', { text: `scene game closed ${to.closed.map((c) => c.name).join(',') || '-'} left=${to.left.map((c) => c.name).join(',') || '-'}` });
      if (S.gameSess) gameSave(); else gameOffer(g);
      render();
    }).catch(() => {});
  }
  if (S.gamePower) {
    invoke('power_get').then((guid) => { g.plan = guid || ''; if (S.gameSess === g) gameSave(); return invoke('power_plan', { high: true }); })
      .then((ok) => { if (ok) S.perf = true; }).catch(() => {});
  }
}
let gameAsk = false;
function gameWatch() {
  const g = S.gameSess;
  if (!g || S.game || gameAsk || !T) return;
  gameAsk = true;
  invoke('game_alive', { pid: g.pid, exe: g.exe }).then((alive) => {
    gameAsk = false;
    if (alive === false && S.gameSess === g) gameEnd('exit');
  }).catch(() => { gameAsk = false; });
}
function gameEnd(why) {
  const g = S.gameSess;
  if (!g) return [];
  S.gameSess = null; gameSave();
  if (g.plan != null) {
    (g.plan ? invoke('power_set', { guid: g.plan }) : invoke('power_plan', { high: false })).catch(() => {});
    S.perf = false;
  }
  invoke('note', { text: `scene game end why=${why} exe=${g.exe} min=${Math.round((Date.now() - g.at) / 60e3)} back=${g.closed.map((c) => c.name).join(',') || '-'} plan=${g.plan == null ? '-' : g.plan || 'balanced'}` });
  if (why === 'next') return g.closed;
  gameOffer(g);
  return [];
}
// Предложить вернуть закрытое перед игрой (если прошлое предложение ещё висит — вместе с ним).
function gameOffer(g) {
  const old = S.notices.some((n) => n.key === 'game-over') ? S.gameBack || [] : [];
  const back = [...g.closed.filter((c) => c.path), ...old.filter((c) => !g.closed.some((x) => x.name === c.name))];
  if (!back.length) return;
  S.gameBack = back;
  if (S.mode !== 'open') S.notices = S.notices.filter((n) => n.key !== 'play');      // разбор этой игры — строкой в этой же карточке
  const names = closedNames(back);
  notify('game-over', 'gamepad', `Game closed · ${gameName(g.exe)}`, `Bring back ${names}?`, 30 * 60e3, true,
    { plan: g.plan != null, left: closedNames(g.left) });
  // Рядом — капля «Вернуть»: одно нажатие, не раскрывая карточку. Только что из игры — подождёт подольше обычной.
  const n = S.notices.find((x) => x.key === 'game-over');
  if (n && S.current === n.id) offer('game', [{ id: 'back', text: 'Bring back', label: `Bring back ${names}`, run: () => actions['game-back'](n.id) }], null, 12e3);
}
function pageGameOver(cur) {
  const back = S.gameBack || [], left = cur.n.left;
  return `
    <div class="row">
      <div class="art">${icon('gamepad', 26)}</div>
      <div class="grow"><div class="title">${esc(cur.n.title)}</div><div class="sub wrap">closed before the game: ${esc(closedNames(back))}${left ? ` · still open: ${esc(left)} — probably asking about saving` : ''}${cur.n.plan ? ' · power plan is back to how it was' : ''}</div></div>
    </div>
    ${playLine()}
    <div class="buttons">
      <button class="cap fill grow" data-a="game-back" data-v="${cur.id}">${icon('restart', 16)}Bring back ${back.length === 1 ? esc(closedNames(back)) : 'apps'}</button>
      <button class="cap" data-a="dismiss" data-v="${cur.id}">No need</button>
    </div>`;
}

// Вечер: после заката, но не раньше 18:00 (или в выбранный час), яркость мониторов за 20 минут плавно уходит к выбранной;
// утром (на рассвете, но не позже 8:00) — как было днём. Двигал яркость сам — до утра Saar её не трогает.
// Идёт игра или он отошёл — подождать: команда монитору может дёрнуть кадр или разбудить погасший экран.
// Мониторы без DDC/CI яркость по кабелю не меняют — тогда вечер молчит.
const EVE_BRI = [30, 40, 50, 60, 70];
const EVE_FROM = ['sun', 19, 20, 21, 22];
let EVE_RAMP = 20 * 60e3;
// Восход и закат по широте и долготе (приближение NOAA, точность пара минут) — если погоды нет.
function sunCalc(lat, lon, d) {
  const rad = Math.PI / 180, y = d.getFullYear(), base = Date.UTC(y, d.getMonth(), d.getDate());
  const day = Math.round((base - Date.UTC(y, 0, 1)) / 864e5) + 1;
  const g = (2 * Math.PI / 365) * (day - 1 + 0.5);
  const eq = 229.18 * (0.000075 + 0.001868 * Math.cos(g) - 0.032077 * Math.sin(g) - 0.014615 * Math.cos(2 * g) - 0.040849 * Math.sin(2 * g));
  const decl = 0.006918 - 0.399912 * Math.cos(g) + 0.070257 * Math.sin(g) - 0.006758 * Math.cos(2 * g) + 0.000907 * Math.sin(2 * g) - 0.002697 * Math.cos(3 * g) + 0.00148 * Math.sin(3 * g);
  const cosH = Math.cos(90.833 * rad) / (Math.cos(lat * rad) * Math.cos(decl)) - Math.tan(lat * rad) * Math.tan(decl);
  if (cosH > 1 || cosH < -1) return null;          // полярная ночь или полярный день
  const ha = Math.acos(cosH) / rad, noon = 720 - 4 * lon - eq;
  return { rise: new Date(base + (noon - 4 * ha) * 60e3), set: new Date(base + (noon + 4 * ha) * 60e3) };
}
function sunToday(d = new Date()) {
  const w = S.weather;
  if (w && w.rise && w.set && new Date(w.set).toDateString() === d.toDateString()) return { rise: new Date(w.rise), set: new Date(w.set) };
  const s = S.city && S.city.lat != null ? sunCalc(S.city.lat, S.city.lon, d) : null;
  if (s) return s;
  const at = (h) => { const x = new Date(d); x.setHours(h, 0, 0, 0); return x; };
  return { rise: at(7), set: at(19) };
}
// Когда сегодня начинается вечер и когда утром вернуть дневную яркость. Зимой темнеет к трём часам дня — это ещё не вечер.
function eveWindow(d = new Date()) {
  const sun = sunToday(d), start = new Date(d), morning = new Date(d), bySun = S.eveFrom === 'sun';
  start.setHours(bySun ? 18 : S.eveFrom, 0, 0, 0);
  const sunset = bySun && sun.set > start;
  if (sunset) start.setTime(sun.set.getTime());
  morning.setHours(8, 0, 0, 0);
  if (sun.rise < morning) morning.setTime(Math.max(sun.rise.getTime(), new Date(d).setHours(5, 0, 0, 0)));
  return { start, morning, sunset };
}
const eveNight = (d = new Date()) => { const w = eveWindow(d); return d >= w.start || d < w.morning; };
// Какой это вечер: ночью после полуночи — всё ещё вчерашний.
const eveKey = (d = new Date()) => { const x = new Date(d); if (d < eveWindow(d).morning) x.setDate(x.getDate() - 1); return x.toDateString(); };
const eveSave = () => store.set('eve', S.eve);
const eveTol = (m) => Math.max(3, Math.ceil(100 / (m.levels || 100)));      // у некоторых мониторов всего десяток ступеней
let eveAt = 0, eveBusy = false, eveTries = 0, eveNext = 0;
function eveningTick(force) {
  if (!force && Date.now() - eveAt < 30e3) return;
  eveAt = Date.now();
  if (eveBusy || (isDemo && !sceneTest)) return;
  const e = S.eve, night = sceneTest ? eveTestNight : eveNight();
  if (!S.sc.evening) { if (e && e.on) eveRestore('off', force); return; }
  if (!force && (S.game || (S.day && S.day.idle > 300 && !S.day.film))) return;
  if (night && !(e && e.on && e.key === eveKey())) eveBegin(0);
  else if (!night && e && e.on) eveRestore(new Date().getHours() < 12 ? 'morning' : 'day', force);
  else if (night && e && e.on && e.none) { if (e.tries < 3 && Date.now() - e.at > 10 * 60e3) eveBegin(e.tries + 1); }      // монитор мог спать — спросить ещё
  else if (night && e && e.on && !e.manual && !e.done) eveStep();
}
function eveBegin(tries) {
  eveBusy = true;
  loadScreens(() => {
    eveBusy = false; eveTries = 0; eveNext = 0;
    const list = S.screens || [], prev = S.eve, day = {}, from = {};
    list.forEach((m) => {
      // Прошлый вечер так и не вернули (утром компьютер был выключен) — дневная яркость та, что запомнили тогда.
      day[m.index] = prev && prev.on && prev.last && prev.last[m.index] != null && prev.day[m.index] != null ? prev.day[m.index] : m.percent;
      from[m.index] = m.percent;
    });
    S.eve = { on: true, key: eveKey(), at: Date.now(), step: Date.now(), day, from, last: {}, manual: false, none: !list.length, tries, done: false, to: S.eveBri };
    // Вчерашнее не вернули — утром вернуть всё равно, даже если сегодня убавлять нечего.
    list.forEach((m) => { if (day[m.index] !== m.percent) S.eve.last[m.index] = m.percent; });
    eveSave();
    invoke('note', { text: `scene evening start screens=${list.length} from=${JSON.stringify(from)} to=${S.eveBri}` });
    if (!list.length) { render(); return; }
    if (!list.some((m) => m.percent > S.eveBri)) { S.eve.done = true; eveSave(); render(); return; }
    if (!store.get('eveTold', false)) {
      store.set('eveTold', true);
      notify('eve-first', 'moon', 'Evening: dimming the screen', `smoothly to ${S.eveBri}% over 20 minutes, daytime brightness returns in the morning`, 20 * 60e3, true);
    } else toast('moon', 'Evening', `brightness smoothly to ${S.eveBri}%`, null);
    eveStep();
  });
}
function eveStep() {
  const e = S.eve;
  if (!e || eveBusy) return;
  eveBusy = true;
  // Сначала — что мониторы показывают сейчас: яркость поменяли руками (кнопки на мониторе) — до утра не трогаем.
  loadScreens(() => {
    eveBusy = false;
    if (S.eve !== e || !e.on || !S.screens || !S.screens.length) return;      // монитор погас — продолжим, когда ответит
    // Пока играл, отошёл или компьютер спал, убавлять было нельзя: продолжить с того же места, а не скачком.
    const now = Date.now(), gap = now - (e.step || e.at);
    if (gap > 90e3) e.at += gap - 30e3;
    e.step = now;
    const p = Math.min(1, (now - e.at) / EVE_RAMP);
    for (const m of S.screens) {
      const was = e.last[m.index];
      if (was != null && Math.abs(m.percent - was) > eveTol(m)) {
        e.manual = true; eveSave();
        invoke('note', { text: `scene evening manual screen=${m.index} now=${m.percent} set=${was}` });
        render(); return;
      }
      const from = e.from[m.index];
      if (from == null) continue;
      const want = Math.round(from + (Math.min(from, e.to) - from) * p);
      if (want !== (was == null ? from : was)) { invoke('screen_set', { index: m.index, percent: want }); e.last[m.index] = want; m.percent = want; }
    }
    if (p >= 1) { e.done = true; invoke('note', { text: `scene evening done to=${e.to}` }); }
    eveSave(); render();
  });
}
// Вернуть дневную яркость и проверить, что монитор послушался: сразу после включения он может ещё не отвечать.
// Не вышло — пробуем снова (первые 10 минут часто, потом редко): иначе вечерняя яркость осталась бы «дневной».
function eveRestore(why, force) {
  const e = S.eve;
  if (!e || eveBusy || (!force && Date.now() < eveNext)) return;
  const last = e.last || {}, back = Object.keys(last).filter((i) => e.day && e.day[i] != null), was = Object.fromEntries(back.map((i) => [i, e.day[i]]));
  const done = (text) => {
    S.eve = { on: false, key: e.key }; eveTries = 0; eveNext = 0;
    eveSave();
    invoke('note', { text: `scene evening end why=${why} back=${JSON.stringify(was)}${text}` });
    if (back.length) toast('sun', why === 'morning' ? 'Morning' : 'Brightness', 'back to daytime', null);
    render();
  };
  if (!back.length) return done('');
  eveBusy = true;
  back.forEach((i) => invoke('screen_set', { index: Number(i), percent: e.day[i] }));
  (S.screens || []).forEach((m) => { if (back.includes(String(m.index))) m.percent = e.day[m.index]; });
  setTimeout(() => loadScreens(() => {
    eveBusy = false;
    if (S.eve !== e) return;
    eveTries++;
    back.forEach((i) => {
      const m = (S.screens || []).find((x) => x.index === Number(i));
      if (m && (Math.abs(m.percent - e.day[i]) <= eveTol(m) || eveTries >= 3)) delete last[i];
    });
    if (!Object.keys(last).length) return done(` tries=${eveTries}`);
    eveNext = Date.now() + (eveTries < 20 ? 25e3 : 10 * 60e3);
    invoke('note', { text: `scene evening back wait=${Object.keys(last).join(',')} tries=${eveTries}` });
    eveSave(); render();
  }), T ? 2500 : 300);
}
// Яркость двигают руками (ползунок, «яркость N» в строке) — вечер до утра не вмешивается.
function eveManual() { if (S.eve && S.eve.on && !S.eve.manual) { S.eve.manual = true; eveSave(); invoke('note', { text: 'scene evening manual ui' }); } }

// Фокус — тихо и в самом Windows: на время таймера Saar включает «Не беспокоить» (сообщения не выскакивают в углу экрана,
// а копятся в «Центре уведомлений»), потом возвращает как было. Включил его сам — не трогаю.
let quietWas = null, quietBusy = false, quietTries = 0;
function quietTick() {
  if (!T || isDemo || quietBusy) return;
  const want = !!(S.sc.focus && focusNow());
  if (want === quietWas) return;
  const ours = !!store.get('quietOn', false);      // включали ещё до перезапуска Saar
  if (!want && !ours) { quietWas = want; return; }
  quietBusy = true;
  invoke(want ? 'quiet_on' : 'quiet_off', { ours }).then((mine) => {
    store.set('quietOn', want && !!mine);
    S.quietErr = ''; quietTries = 0; quietWas = want; quietBusy = false;
    invoke('note', { text: `scene focus quiet=${want ? (mine ? 'on' : 'already') : 'off'}` });
    render();
  }).catch((e) => {
    // Недокументированная часть Windows: не вышло включить — фокус работает и так; выключить — пробуем ещё.
    S.quietErr = want ? String(e || 'error') : '';
    invoke('note', { text: `scene focus quiet want=${want} error=${e}` });
    if (want || ++quietTries >= 5) { quietWas = want; quietTries = 0; quietBusy = false; } else setTimeout(() => { quietBusy = false; }, 10e3);
    render();
  });
}
// Фокус: обычный таймер, но пока он идёт, сообщения ждут; кончился — жучок зовёт размяться, пришедшее — одной строкой.
function startFocus(min) {
  min = Math.max(1, Math.min(240, Math.round(Number(min) || 50)));
  addTimer(min, 'Focus');
  const t = S.timers[S.timers.length - 1];
  if (t) { t.focus = true; saveTimers(); }
  used('focus');
  invoke('note', { text: `scene focus start min=${min} hold=${S.sc.focus}` });
  if (S.mode === 'open') setMode('compact');
  toast('focus', `Focus ${min} min`, S.sc.focus ? 'messages will wait' : '', null);
  render();
}
function pageFocusEnd(cur) {
  const t = cur.t, n = Math.min(t.got || 0, S.msgs.length);
  return `
    <div class="row">
      <div class="art bug-art">${bugIcon(40, 'stretch')}</div>
      <div class="grow"><div class="title">Focus over · ${durText(Math.round(t.total / 60000))}</div><div class="sub">${icon('bell', 14)}${n ? `${msgsWord(n)} came in the meantime` : 'no messages'} · time to stretch</div></div>
    </div>
    <div class="buttons">
      <button class="cap fill grow" data-a="focus-rest" data-v="${cur.id}">${icon('timer', 16)}5 minute break</button>
      <button class="cap" data-a="focus-more" data-v="${cur.id}">${icon('focus', 16)}25 more min</button>
      ${n ? `<button class="cap" data-a="focus-msgs" data-v="${cur.id}">${icon('bell', 16)}Messages</button>` : ''}
      <button class="cap" data-a="remove" data-v="${cur.id}">Done</button>
    </div>`;
}
function pageCall() {
  return `
    <div class="row">
      <div class="art">${icon(S.mic.muted ? 'micoff' : 'mic', 26)}</div>
      <div class="grow"><div class="title">Call${S.callApp ? ' · ' + esc(S.callApp) : ''}</div><div class="sub">${icon('bell', 14)}${S.held ? `${waitMsgs(S.held)} — I'll show them later` : 'messages will wait until the end'}</div></div>
      <div class="big" data-b="callt"></div>
    </div>
    <div class="buttons">
      <button class="cap fill grow" data-a="mic-toggle">${icon(S.mic.muted ? 'mic' : 'micoff', 16)}${S.mic.muted ? 'Turn the microphone on' : 'Mute the microphone'}</button>
      <button class="cap" data-a="call-skip" title="${esc(S.callApp)} always holds the microphone — stop treating it as a call">Not a call</button>
      <button class="cap" data-a="page" data-v="scenes">${icon('wand', 16)}Scenes</button>
    </div>`;
}

// Раз в 0,5 с: начался или кончился созвон, ждут ли сообщения, не закрылась ли игра (раз в 3 с), вечер (раз в 30 с).
let holdWas = '', gameAt = 0;
function sceneTick() {
  callTick();
  duckTick();
  mixTick();
  quietTick();
  const why = holdWhy();
  if (why !== holdWas) {
    const was = holdWas;
    holdWas = why; S.hold = why;
    if (was) { holdEnd(was); callsHoldEnd(was); }
    if (why) invoke('note', { text: `msg hold why=${why}` });
  }
  if (Date.now() - gameAt >= 3000) { gameAt = Date.now(); gameWatch(); }
  eveningTick();
}

// Страница «Сценарии» (Система → Сценарии): четыре карточки — что происходит само и как это настроить.
function pageScenes() {
  const sw = (id, name) => `<button class="switch ${S.sc[id] ? 'on' : ''}" data-a="scene" data-v="${id}" role="switch" aria-checked="${!!S.sc[id]}" aria-label="“${name}” scene"><i></i></button>`;
  const card = (id, ic, name, text, state, acts) => `<div class="scene ${S.sc[id] ? 'on' : ''}">
      <div class="sc-top"><span class="sc-ic">${icon(ic, 19)}</span><b>${name}</b><span class="grow"></span>${sw(id, name)}</div>
      <div class="sc-text">${text}</div>
      <div class="sc-state">${esc(state)}</div>
      ${acts ? `<div class="sc-acts">${acts}</div>` : ''}
    </div>`;
  const g = S.gameSess, exe = S.gameExe, picked = exe ? S.gameClose[exe] || [] : [];
  const gameState = !S.gameOn ? 'game mode is off — turn it on in Game'
    : g ? `${gameName(g.exe)}${g.closed.length ? ' · closed: ' + closedNames(g.closed) : ''}${g.left.length ? ' · still open: ' + closedNames(g.left) : ''} is running`
    : S.game ? `${gameName(exe)} is running`
    : exe ? (picked.length ? `${gameName(exe)}: close ${picked.map(appLabel).join(', ')}` : `${gameName(exe)}: choose what to close in Game`)
    : 'start the game once and Saar will remember it';
  const e = S.eve, w = eveWindow(), night = sceneTest ? eveTestNight : eveNight();
  const eveState = S.screens && !S.screens.length ? 'the monitor doesn\'t respond over its cable (DDC/CI) — brightness can\'t be changed from here'
    : night && e && e.on && !e.none ? (e.manual ? 'you set the brightness yourself today — I won\'t touch it until morning'
      : `it's evening · brightness ${!e.done ? (S.game ? 'I\'ll dim after the game' : 'dimming') : Object.keys(e.last || {}).length ? e.to + '%' : `already no brighter than ${e.to}%`} · back to daytime at ${clock(w.morning)}`)
    : `today from ${clock(w.start)}${w.sunset ? ' (sunset)' : ''} · back to daytime at ${clock(w.morning)}`;
  const f = focusNow();
  const focusState = (f ? `running · ${durText(Math.max(1, Math.round(leftOf(f) / 60000)))}${S.hold === 'focus' && S.held ? ' · ' + waitMsgs(S.held) : ''} left`
    : 'use the button below, or type “focus 50” in the Alt+Space bar') + (S.quietErr ? ' · couldn\'t silence Windows\' own notifications' : '');
  const skip = S.callSkip.length ? ` · not calls: ${S.callSkip.join(', ')}` : '';
  const callState = (callNow() ? `now · ${S.callApp}${S.held ? ' · ' + waitMsgs(S.held) : ''}` : S.mic.app ? `microphone in use: ${S.mic.app}` : 'starts by itself when an app turns the microphone on') + skip;
  const eveFrom = S.eveFrom === 'sun' ? 'after sunset' : `from ${hourText(S.eveFrom)}`;
  return `
    <div class="scenes">
      ${card('game', 'gamepad', 'Game', 'Closes the apps you pick, holds messages; one button brings everything back afterwards', gameState,
        `<button class="cap small" data-a="page" data-v="game">${icon('sliders', 14)}What to close</button>`)}
      ${card('evening', 'moon', 'Evening', `Monitor brightness ${eveFrom} smoothly to ${S.eveBri}%, back to daytime in the morning`, eveState,
        `<button class="cap small" data-a="eve-bri" aria-label="How far to dim">${icon('sun', 14)}${S.eveBri}%</button><button class="cap small" data-a="eve-from" aria-label="When to start">${icon('sunset', 14)}${S.eveFrom === 'sun' ? 'After sunset' : `From ${hourText(S.eveFrom)}`}</button>`)}
      ${card('focus', 'focus', 'Focus', 'While the timer runs, messages wait and Windows stays quiet too; then your buddy calls you to stretch', focusState,
        f ? `<button class="cap small" data-a="tab" data-v="${f.id}">${icon('timer', 14)}Open timer</button>` : [25, 50, 90].map((m) => `<button class="cap small" data-a="focus-start" data-v="${m}">${icon('focus', 14)}${m} min</button>`).join(''))}
      ${card('call', 'mic', 'Call', 'The microphone is on — the island shrinks to an icon, messages wait inside until the end, music gets quieter', callState + duckState(), duckActs() + (S.callSkip.length ? `<button class="cap small" data-a="call-unskip">${icon('restart', 14)}Count all apps again</button>` : ''))}
    </div>
    <div class="hint pad">${icon('info', 13)}Scenes work by themselves. Whatever arrives during a game, focus or a call shows up later in one line.</div>`;
}

// Игра: что закрывать перед этой игрой (отмечается в списке «Кто нагружает компьютер») и схема питания на время игры.
function gameSceneHTML() {
  if (!S.sc.game) return '';
  const exe = S.gameExe, name = gameName(exe), picked = exe ? S.gameClose[exe] || [] : [];
  const chips = picked.map((n) => `<button class="cap small" data-a="game-pick" data-v="${esc(n)}" aria-label="Don't close ${esc(appLabel(n))}">${esc(appLabel(n))}${icon('x', 13)}</button>`).join('');
  return `
    <div class="sect">${icon('wand', 13)}“Game” scene${exe ? ' · ' + esc(name) : ''}</div>
    ${exe ? `<div class="set">${icon('x', 18)}<span class="grow">${picked.length ? `Closed when you start ${esc(name)}` : `What to close when you start ${esc(name)}`}<small>${picked.length ? 'like clicking the X: if an app asks about saving, it stays open; one button brings them all back after the game' : 'mark them in the list below with “For games”'}</small></span></div>${chips ? `<div class="chips">${chips}</div>` : ''}`
      : `<div class="hint pad">${icon('info', 13)}Start the game once — Saar will remember it, and here you can choose what to close before it</div>`}`;
}

/* ---------- подсказки жучка (0.31) ---------- */
// Не чаще раза в день жучок показывает одну функцию, которой ты ещё не пользовался. Знакомое не повторяет, выключается.
function used(key) {
  if (!key || S.used[key]) return;
  S.used[key] = Date.now(); store.set('used', S.used);
}
// md — в каком режиме о ней говорить; без md — в любом.
const HINTS = [
  { id: 'calls', used: 'calls', md: 'work', when: () => !S.callsOn && claudeHere(), ic: 'chat', title: 'Claude can call you', text: 'When Claude replies or needs you, your buddy waves, with the first words and “Open” beside it. No need to keep checking the chat', try: 'Turn on', run: () => callsEnable(true) },
  { id: 'modes', used: 'modes', ic: 'sofa', title: 'Home fits what you\'re doing', text: 'Work, Game and Relax: each has its own five tiles. Saar switches by itself, and asks quietly when it isn\'t sure', try: 'Take a look', run: () => { go('home'); setMode('open'); } },
  { id: 'quick', used: 'quick', ic: 'search', title: 'Alt + Space — the quick bar', text: 'Timers, math, translation, apps and “claude …” right from the keyboard. Type “?” to see everything it can do', try: 'Open the bar', run: () => quickFill('?') },
  { id: 'files', used: 'files', md: 'work', ic: 'folder', title: 'Any file in a couple of letters', text: 'Alt+Space and part of the name: arrow down and Enter open it, or drag the file with the mouse right into a chat' },
  { id: 'talk', used: 'talk', md: 'work', when: () => !talkReady() && !!S.ears && S.ears.able !== false, ic: 'mic', title: 'You talk, I\'ll type', text: 'Hold a key and talk: the text appears where your cursor is. Only this PC listens, no internet', try: 'Take a look', run: () => { go('talk'); setMode('open'); } },
  { id: 'ask', used: 'ask', when: () => talkReady(), ic: 'mic', title: 'Ask me out loud', text: 'Press and hold me and talk. Let go, and your question is in the chat, ready to send. From the keyboard: hold Ctrl+Alt+Space' },
  { id: 'reply', used: 'reply', when: () => !EN && !(S.ears && S.ears.able === false), ic: 'translate', title: 'Reply in English by voice', text: 'Hold the keys and speak Russian, and English is typed into the chat. This PC translates on its own, the way people talk in chats', try: 'Take a look', run: () => replyFirst() },
  { id: 'gist', used: 'gist', when: () => !(S.ears && S.ears.able === false), ic: 'gist', title: 'Watch the lecture, I\'ll take notes', text: 'I listen to the video and write it down with timestamps, then you ask me for the main points. Only this PC hears it', try: 'Take a look', run: () => { go('gist'); setMode('open'); } },
  { id: 'places', used: 'places', md: 'work', ic: 'windows', title: 'Windows go to their places by themselves', text: 'Arrange them once and name the place: “study”, “work”, “game”. After that one word in the bar is enough', try: 'Try it', run: () => { go('places'); setMode('open'); } },
  { id: 'cs', used: 'cs', md: 'game', when: () => S.cs.found && !S.cs.on && S.plays.some((p) => /^cs2\.exe$/i.test(p.exe)), ic: 'target', title: 'I can call you back for the next CS2 round', text: 'Alt-Tab out, and I\'ll say when the next buy time starts and remember the score. It\'s Valve\'s own way, I don\'t touch the game', try: 'Take a look', run: () => { go('cs'); setMode('open'); } },
  { id: 'scenes', used: 'scenes', ic: 'wand', title: 'Scenes: Saar adapts by itself', text: 'Game, evening, focus and call — what Saar does without you. See them and turn them off in System', try: 'Take a look', run: () => { go('scenes'); setMode('open'); } },
  { id: 'focus', used: 'focus', md: 'work', ic: 'focus', title: 'Focus: messages will wait', text: 'Type “focus 50” in the bar — the island won\'t distract you until the timer ends, then I\'ll call you to stretch', try: 'Focus for 25 minutes', run: () => startFocus(25) },
  { id: 'trscreen', used: 'trscreen', ic: 'translate', title: 'Ctrl + Alt + T — translation right on the screen', text: 'Select text in any language with the mouse — the translation appears next to it, Enter copies it', try: 'Try it', run: () => invoke('snip_start', { mode: 'tr' }) },
  { id: 'hear', used: 'hear', md: 'rest', ic: 'subs', title: 'Subtitles for any video', text: 'I hear the English on YouTube, in a stream or a film and write it at the bottom of the screen. Only this PC listens', try: 'Take a look', run: () => { go('subs'); setMode('open'); } },
  { id: 'live', used: 'live', md: 'rest', ic: 'translate', title: 'Subtitles and dialogue in your language', text: 'Type “live” in the bar and select where the subtitles are: Saar translates each new line by itself', try: 'Try it', run: () => invoke('snip_start', { mode: 'live' }) },
  { id: 'askscreen', used: 'askscreen', md: 'work', ic: 'spark', title: 'Ask me about a piece of the screen', text: 'Type “claude screen” in the bar: select with the mouse, and the picture goes into the chat with Ctrl+V', try: 'Try it', run: () => invoke('snip_start', { mode: 'ask' }) },
  { id: 'wheel', used: 'wheel', ic: 'up', title: 'Mouse wheel over the island', text: 'Down to expand, up to collapse and hide, sideways to flip through tasks' },
  { id: 'color', used: 'color', md: 'work', ic: 'pipette', title: 'Color picker: any color on the screen', text: 'In Screen, “Color picker”: point at any pixel, and its HEX is copied', try: 'Try it', run: () => invoke('snip_start', { mode: 'color' }) },
  { id: 'mark', used: 'mark', md: 'work', ic: 'marker', title: 'An arrow on a screenshot, a password blurred', text: 'Capture an area: “Mark up” appears next to the island. Draw, caption, blur — or pin the picture on top of windows', try: 'Try it', run: () => markArea() },
  { id: 'checkup', used: 'checkup', md: 'game', ic: 'gauge', title: 'PC check for games', text: 'Monitor at full refresh rate? Memory at its rated speed? Saar looks in a second and fixes what it can with one click', try: 'Check', run: () => { go('checkup'); setMode('open'); } },
  { id: 'phone', used: 'phone', ic: 'phone', title: 'Photos from your phone — no cables', text: 'Point your phone\'s camera at the code: photos, files and text go both ways over your home Wi-Fi', try: 'Show the code', run: () => { go('phone'); setMode('open'); } },
  { id: 'qr', used: 'qr', ic: 'qr', title: 'Send a link to your phone', text: 'Copy a link — the drop next to the island has a QR code: point your phone\'s camera at it' },
  { id: 'remind', used: 'remind', ic: 'bell', title: 'Reminders in plain words', text: '“remind me at 18:00 to call” or “in 20 min turn off the stove” — in the Alt+Space bar', try: 'Write one', run: () => quickFill('remind me ') },
  { id: 'shelf', used: 'shelf', md: 'work', ic: 'tray', title: 'Shelf: files at hand', text: 'Drag a file onto the island, then drag it from the shelf into any chat or folder', try: 'Open the Shelf', run: () => { go('shelf'); setMode('open'); } },
  { id: 'rec', used: 'rec', ic: 'rec', title: 'Screen recording with sound', text: 'In Screen, “Record”: MP4 in Videos → Saar, and the island itself isn\'t in the recording', try: 'Open Screen', run: () => { go('screen'); setMode('open'); } },
  { id: 'money', used: 'calc', ic: 'gauge', title: 'Math and currencies in the bar', text: '“15% of 2400”, “100 usd”, “2*(3+4)” — the answer is instant, Enter copies it', try: 'Try it', run: () => quickFill('100 usd') },
];
// Чем уже пользовался раньше (до подсказок): переводы и записи из «Дня в цифрах», полка, напоминания, строка.
function usedBefore() {
  const done = {};
  (S.days || []).forEach((d) => Object.entries(d.done || {}).forEach(([k, v]) => { done[k] = (done[k] || 0) + v; }));
  if (done.tr) used('trscreen');
  if (done.rec) used('rec');
  if (S.shelf.length) used('shelf');
  if (S.reminders.length) used('remind');
  if (Object.keys(S.appUse || {}).length) used('quick');
}
function hintCheck() {
  if (!S.hintsOn || ((isDemo || selftest) && !sceneTest)) return;
  const d = S.day, h = new Date().getHours(), key = dayKey();
  // Проверка: одна подсказка сразу после первого фокуса. Обычно — раз в день, с 10 до 22, после 15 минут за компьютером и пока он здесь.
  if (sceneTest ? !S.used.focus || S.hintsSeen.length : store.get('hintDay', '') === key || h < 10 || h >= 22 || !d || d.pc < 15 * 60 || d.idle > 60) return;
  // Не перебивать: игра, запись, ждущие сообщения, сработавший таймер, капля, сообщение в капсуле.
  if (S.game || S.rec || S.mode !== 'compact' || holdWhy() || S.notices.some((n) => !n.quiet || S.current === n.id) || S.timers.some((t) => t.done) || S.drop || S.toast) return;
  if (!sceneTest) usedBefore();
  const hint = HINTS.find((x) => !S.used[x.used] && !S.hintsSeen.includes(x.id) && (!x.md || x.md === S.md.id) && (!x.when || x.when()));
  if (!hint) return;
  store.set('hintDay', key);
  S.hintsSeen = [...S.hintsSeen, hint.id]; store.set('hintsSeen', S.hintsSeen);
  S.hint = hint;
  notify('hint', 'spark', hint.title, hint.text, 3 * 60e3, true);
  petMood = 'curious'; petUntil = Date.now() + 6000; showMood();
  invoke('note', { text: `hint shown ${hint.id}` });
}
function pageHint(cur) {
  const h = S.hint && S.hint.title === cur.n.title ? S.hint : HINTS.find((x) => x.title === cur.n.title) || {};
  return `
    <div class="row">
      <div class="art bug-art">${bugIcon(40, 'curious')}</div>
      <div class="grow"><div class="title">${esc(cur.n.title)}</div><div class="sub wrap">${esc(cur.n.text || '')}</div></div>
    </div>
    <div class="buttons">
      ${h.try ? `<button class="cap fill grow" data-a="hint-try" data-v="${cur.id}">${icon(h.ic || 'spark', 16)}${esc(h.try)}</button>` : ''}
      <button class="cap ${h.try ? '' : 'fill grow'}" data-a="dismiss" data-v="${cur.id}">${icon('check', 16)}Got it</button>
      <button class="cap" data-a="hints-off" data-v="${cur.id}">No more tips</button>
    </div>`;
}

/* ---------- карточка по ситуации (0.31) ---------- */
// Раскрыл островок — он уже на нужном: срочное и выбранное — своя страница, как раньше; только что скопировал
// или снял экран — действия с этим; идёт игра — «Игра»; первый раз за вечер — итоги дня; иначе «Главная».
// «Только что» — у снимка полторы минуты, у ссылки, цвета, суммы и чужого языка — 45 с, у простого текста — 20 с:
// его копируют весь день, и островок не должен каждый раз открываться на нём.
const FRESH_FOR = { image: 90e3, text: 20e3 };
const freshHot = (f) => !!f && Date.now() - f.at < (FRESH_FOR[f.kind] || 45e3);
function freshSet(kind, data) { S.fresh = { kind, at: Date.now(), ...data }; }
function freshNow() {
  const f = S.fresh;
  if (!f || Date.now() - f.at > 3 * 60e3) return null;
  const same = f.kind === 'image' ? S.clipLast === 'image' && S.clipImgs[0] && S.clipImgs[0].id === f.id : S.clipLast === 'text' && S.clips[0] === f.src;
  return same ? f : null;      // уже скопировал другое — это не свежее
}
function situation() {
  const list = stack(), cur = topOf(list), fresh = freshNow();
  if (S.talk) return ['talk', 'talk'];
  const picked = cur && (cur.kind === 'alarm' || cur.kind === 'rec' || cur.kind === 'call' || cur.kind === 'live' || (cur.kind === 'notice' && (!cur.n.quiet || S.current === cur.id)));
  if (picked) return [null, cur.kind];
  if (cur && cur.kind === 'gist') return ['gist', 'gist'];
  if (freshHot(fresh)) return ['fresh', fresh.kind];
  if (cur && (cur.kind === 'timer' || cur.kind === 'dl' || (cur.kind === 'media' && S.media && S.media.playing))) return [null, cur.kind];
  if (S.game) return ['game', 'game'];
  const h = new Date().getHours();
  if (S.eveOn && !S.dayOff && S.day && S.day.pc >= 20 * 60 && (h >= S.eveAt || h < 3) && store.get('dayOpen', '') !== S.day.date && (!isDemo || dayTest)) return ['day', 'evening'];
  return [null, cur ? cur.kind : 'home'];
}
function openCard(how) {
  if (S.mode === 'open') return;
  const [page, why] = situation();
  if (page) go(page);
  setMode('open');
  invoke('note', { text: `open how=${how} page=${page || pageOf(topOf())} why=${why}` });
}
function pageFresh() {
  const f = freshNow();
  if (!f) return pageClip();      // свежее устарело или скопировал другое — просто буфер
  const img = f.kind === 'image' && S.clipImgs[0];
  const one = String(f.src || '').replace(/\s+/g, ' ').trim();
  const ago = Math.round((Date.now() - f.at) / 60e3);
  const art = img ? `<img class="art fresh-img" src="${img.url}" alt="">` : f.hex ? `<div class="art tipcolor" style="background:${f.hex}"></div>` : `<div class="art">${icon(f.ic || 'clip', 26)}</div>`;
  const title = img ? 'Screenshot copied' : f.title || (f.kind === 'link' ? 'Link copied' : 'Copied');
  const sub = img ? `${img.w}×${img.h}${f.text ? ' · there\'s text in the picture' : ''}` : cut(one, 150);
  const acts = f.acts.map((a, i) => `<button class="cap ${i ? '' : 'fill grow'}" data-a="fresh" data-v="${esc(a.id)}">${a.text ? `<b>${esc(a.text)}</b>` : icon(a.ic, 16)}${esc(a.text ? a.label.replace(/^(?:Скопировать|Copy)\s*/, '') : a.short || a.label)}</button>`).join('');
  return `
    <div class="row">${art}<div class="grow"><div class="title">${esc(title)}</div><div class="sub wrap">${esc(sub)}</div></div></div>
    <div class="buttons wrap">${acts}</div>
    <div class="hint pad">${icon('clock', 13)}${ago < 1 ? 'just now' : `${ago} min ago`} · the card opened here because ${img ? 'the screenshot' : 'what you copied'} is the freshest thing · Home is the tab at the top</div>`;
}

// Быстрая строка с готовым текстом (из подсказки жучка, из «?»).
function quickFill(text) {
  loadApps();
  if (S.mode !== 'open') setMode('open');
  go('home');
  typingOn = false; typing(true);
  setTimeout(() => {
    const el = $('#ask'); if (!el) return;
    el.focus();
    if (text != null) { el.value = text; el.setSelectionRange(text.length, text.length); } else el.select();
    askShow();
  }, 60);
}
// «?» в строке: что она умеет — примеры кнопками, нажал — пример в строке.
const QUICK_HELP = [
  ['folder', 'file contract', 'file contract'], ['timer', 'timer 25', 'timer 25'], ['focus', 'focus 50', 'focus 50', 'messages wait'], ['bell', 'remind me at 18:00 to call', 'remind me at 18:00 …'],
  ['gauge', '15% of 2400', '15% of 2400'], ['gauge', '100 usd to eur', '100 usd to eur'], ['translate', 'translate hello to french', 'translate hello to french'],
  ['crop', 'translate', 'translate', 'from the screen'], ['subs', 'captions', 'captions', 'for a video'], ['translate', 'live translation', 'live translation', 'from the screen'], ['mic', 'dictation', 'dictation', 'by voice'], ['translate', 'in English', 'in English', 'reply by voice'], ['gist', 'video notes', 'video notes', 'video as text'], ['spark', 'claude ', 'claude …', 'question for Claude'], ['crop', 'claude screen', 'claude screen'], ['marker', 'markup', 'markup', 'arrow, blur'],
  ['sun', 'brightness 40', 'brightness 40'], ['volume', 'volume 30', 'volume 30'], ['volume', 'volume chrome 30', 'volume chrome 30', 'for one app'], ['windows', 'places', 'places', 'windows in place'], ['sofa', 'relax mode', 'relax mode', 'or game, work'], ['clock', 'break', 'break', '5 minutes'], ['gift', 'giveaways', 'giveaways', 'what\'s free'], ['gauge', 'pc check', 'pc check', 'for games'], ['phone', 'phone', 'phone', 'photos to the PC'], ['open', 'telegram', 'telegram', 'open an app'],
];

/* ---------- загрузки из браузера ---------- */
// Пока браузер качает в «Загрузки» — имя, размер и скорость в капсуле; готово — «Открыть», «Показать в папке», «На полку».
listen('downloads', (e) => {
  const list = e.payload || [];
  const fresh = list.filter((d) => !S.dls.some((x) => x.id === d.id));
  S.dls = list;
  if (fresh.length && !S.game) {
    const cur = topOf();
    if (!cur || cur.kind === 'media' || cur.kind === 'dl') S.current = 'dl' + fresh[0].id;      // музыку можно подвинуть, таймер и запись — нет
    invoke('note', { text: `dl shown ${fresh.map((d) => d.name || '?').join(', ')}` });
  }
  render();
});
listen('download-done', (e) => {
  const f = e.payload || {};
  S.dls = S.dls.filter((d) => d.id !== f.id);
  if (S.current === 'dl' + f.id) S.current = null;
  notify('dl' + f.id, 'download', 'Downloaded', f.name, 15 * 60e3, true, { file: f });
  shelfThumb(f.path);
  invoke('note', { text: `dl done ui name=${f.name}` });
  // Рядом с «Загружено» — капля: открыть, показать в папке, на полку (те же кнопки есть и в карточке).
  const n = S.notices.find((x) => x.key === 'dl' + f.id);
  if (n && S.current === n.id) {
    offer('dl' + f.id, [
      { id: 'open', ic: 'open', label: 'Open', run: () => actions['dl-open'](n.id) },
      { id: 'folder', ic: 'folder', label: 'Show in folder', run: () => actions['dl-folder'](f.path) },
      { id: 'shelf', ic: telOn() ? 'phone' : 'tray', label: telOn() ? telTo() : 'To Shelf', run: () => actions['dl-shelf'](n.id) },
    ]);
  }
  render();
});
listen('phone', (e) => telEvent(e.payload || {}));
listen('words-ask', (e) => wordsAnswer(e.payload));
listen('words', (e) => wordsEvent(e.payload));
listen('read', (e) => { S.read = { ...e.payload, added: e.payload.en }; render(); });
invoke('words_state').then((w) => { S.words = w || {}; }).catch(() => {});
listen('words-en', (e) => replyEvent(e.payload || {}));
invoke('words_state', { to: 'en' }).then((w) => { S.wordsEn = w || {}; replyHot(); }).catch(() => {});
listen('talk-en', (e) => replySay(e.payload));
listen('talk', (e) => talkEvent(e.payload || {}));
listen('gist', (e) => gistEvent(e.payload || {}));
listen('ears', (e) => earsEvent(e.payload || {}));
listen('hear-over', (e) => hearOver(e.payload || {}));
listen('cs', (e) => csEvent(e.payload || {}));
hearSet();
['on', 'off', 'paused', 'wait', 'black', 'said'].forEach((name) => listen('live-' + name, (e) => liveEvent(name, e.payload == null ? {} : e.payload)));
listen('download-gone', (e) => { S.dls = S.dls.filter((d) => d.id !== e.payload); if (S.current === 'dl' + e.payload) S.current = null; render(); });

/* ---------- язык ввода и Caps Lock ---------- */
listen('kbd', (e) => {
  const k = e.payload || {};
  S.kbd = k;
  if (!k.show || S.game) return;
  if (k.show === 'caps') toast('keyboard', k.caps ? 'Caps Lock is on' : 'Caps Lock is off', k.caps ? 'ABC' : 'abc', null, true);
  else toast('keyboard', k.name || 'Input language', k.short, null, true);
});

/* ---------- настроение жучка ---------- */
// Жучок не меняет лицо случайно: настроение — это то, что сейчас происходит.
let lastMood = '', lastLook = 0, lastUp = 0, petUntil = 0, petMood = 'love', lastTouch = Date.now(), lookX = 0, lookAt = 0, earsUp = 0;
function bugMood() {
  const now = Date.now();
  if (S.talk && S.talk.ask) return S.talk.state === 'write' ? 'think' : 'listen';      // его держат и спрашивают
  if (now < petUntil) return petMood;                                                  // нажали, погладили, сделал дело, утро
  if (S.timers.some((t) => t.done) || (S.drop && S.drop.key === 'cs') || S.notices.some((n) => now - (n.at || 0) < 9000 && n.key !== 'hello' && n.key !== 'day')) return 'surprised';
  if (S.media && S.media.playing) return 'happy';                                      // играет музыка
  if (S.mini.id === 'claude') return 'curious';                                        // открыт Claude — наблюдает
  if (S.timers.length) return 'think';                                                 // считает таймер
  const h = new Date().getHours();
  if (h >= 1 && h < 5) return Math.floor(now / 1000) % 40 < 3 ? 'yawn' : 'sleepy';     // после часа ночи зевает — и никогда не ворчит
  if (now - lastTouch > 5 * 60e3) return 'sleepy';                                     // давно не трогали
  return 'calm';
}
function showMood() {
  const mood = bugMood();
  if (lookX && Date.now() - lookAt > 3000) lookX = 0;                                  // курсор ушёл — снова смотрит прямо
  if (mood === lastMood && lookX === lastLook && (earsUp === lastUp || mood !== 'listen')) return;
  const changed = mood !== lastMood, sleepy = (m) => m === 'yawn' || m === 'sleepy';
  const quiet = sleepy(mood) && sleepy(lastMood);
  lastMood = mood; lastLook = lookX; lastUp = earsUp;
  buddy.innerHTML = bugIcon(22, mood, [1, 0], lookX, earsUp);
  if (!changed && mood !== 'listen') return;
  try { if (T && T.event.emit) T.event.emit('mood', mood === 'listen' ? mood + earsUp : mood); } catch {}
  if (!changed) return;
  if (!quiet) invoke('note', { text: 'mood=' + mood });
}
// Усики слушающего жучка: три позы, а между ними не рисуется ничего.
function bugEars(level) {
  const up = level > 0.55 ? 2 : level > 0.15 ? 1 : 0;
  if (up !== earsUp) { earsUp = up; showMood(); }
}
['click', 'wheel', 'mousemove'].forEach((ev) => document.addEventListener(ev, () => {
  // Вернулся после перерыва — жучок машет: рад видеть.
  if (Date.now() - lastTouch > 5 * 60e3 && Date.now() > petUntil) { petMood = 'hello'; petUntil = Date.now() + 2400; }
  lastTouch = Date.now();
  Snow.wake();
}, true));
// Жучок следит глазами за курсором над островком.
document.addEventListener('mousemove', (e) => {
  const r = buddy.getBoundingClientRect();
  if (!r.width) return;
  const cx = r.left + r.width / 2, dx = e.clientX > cx + 30 ? 1 : e.clientX < cx - 30 ? -1 : 0;
  lookAt = Date.now();
  if (dx !== lookX) { lookX = dx; showMood(); }
}, true);
// Погладить: подержать курсор на жучке — он влюблённо жмурится.
let petTimer;
buddy.addEventListener('mouseenter', () => { clearTimeout(petTimer); petTimer = setTimeout(() => { petMood = 'love'; petUntil = Date.now() + 2400; showMood(); }, 1200); });
buddy.addEventListener('mouseleave', () => clearTimeout(petTimer));

/* ---------- обновление в одно нажатие ---------- */
// Saar сам раз в 6 часов спрашивает GitHub о новой версии. Найденную показывает один раз сообщением,
// дальше она ждёт в «Настройках». Скачивается и ставится только по нажатию «Обновить».
const firstLine = (text) => String(text || '').split('\n').map((l) => l.trim()).find(Boolean) || '';
const whatsNew = (notes) => firstLine(notes).replace(/^Saar\s+v?[\d.]+\s*:\s*/i, '');
let updLogged = '';
listen('update', (e) => {
  const p = e.payload || {};
  S.upd = { ...S.upd, ...p };
  if (p.state !== 'error') S.upd.error = '';
  if (p.state === 'available') S.upd.target = p.version;   // есть что ставить
  if (p.state === 'latest') S.upd.target = '';
  if (p.state === 'available' && p.version !== S.updSeen) {
    S.updSeen = p.version; store.set('updSeen', p.version);
    if (S.game) S.updLater = true;    // в игре не отвлекать — покажу, когда игра закончится
    else updNotice();
  }
  const line = `${p.state} ${p.version || ''}${p.error ? ' ' + p.error : ''}`;
  if (p.state !== 'download' && line !== updLogged) { updLogged = line; invoke('note', { text: 'update ' + line }); }
  render();
});
function updNotice() {
  S.updLater = false;
  const news = whatsNew(S.upd.notes);
  notify('update', 'download', `Version ${S.upd.version} is out`, news ? news.charAt(0).toUpperCase() + news.slice(1) : 'Saar update', 3600e3, true);
}
function updStatus() {
  const u = S.upd, news = whatsNew(u.notes);
  if (u.state === 'checking') return 'Checking for a new version…';
  if (u.state === 'latest') return 'You have the latest version';
  if (u.state === 'available') return `Version ${u.version} is out` + (news ? ` · ${news}` : '');
  if (u.state === 'download') return `Downloading ${u.version}… ${u.pct || 0}%`;
  if (u.state === 'install') return 'Installing — Saar will restart by itself in a few seconds';
  if (u.state === 'error') return u.error === 'rec' ? 'Stop the screen recording first' : u.error === 'none' ? 'New version not found — check again' : `Didn't work: ${u.error}`;
  return 'Saar checks for updates by itself every 6 hours';
}
// Кнопка: «Обновить», когда есть что ставить; «Проверить» — в остальное время.
function updButton(big) {
  const u = S.upd, going = u.state === 'download' || u.state === 'install';
  const ready = u.state === 'available' || (u.state === 'error' && u.target && u.error !== 'none');
  if (going || ready) {
    const label = u.state === 'install' ? 'Installing…' : going ? `Downloading ${u.pct || 0}%` : 'Update';
    return `<button class="cap ${big ? 'fill grow' : 'small fill'} upd-go" data-a="update-install" ${going ? 'disabled' : ''}>${icon('download', big ? 16 : 14)}${label}</button>`;
  }
  return `<button class="cap small" data-a="update-check" ${u.state === 'checking' ? 'disabled' : ''}>${icon('restart', 14)}${u.state === 'checking' ? 'Checking…' : 'Check'}</button>`;
}
const updBar = () => (S.upd.state === 'download' || S.upd.state === 'install' ? `<div class="upd-bar"><i style="width:${S.upd.state === 'install' ? 100 : S.upd.pct || 0}%"></i></div>` : '');

/* ---------- важные сообщения ---------- */
const told = {};
function notify(key, ic, title, text, ttl = 10 * 60e3, quiet = false, extra = null) {
  S.notices = S.notices.filter((n) => n.key !== key);
  const n = { id: 'n' + Date.now(), key, ic, title, text, at: Date.now(), until: Date.now() + ttl, quiet, prev: S.current, ...(extra || {}) };
  S.notices.push(n);
  if (!(quiet && S.mode === 'open')) { S.current = n.id; S.page = null; }   // тихое сообщение не перебивает открытую карточку
  if (!quiet && S.mode === 'hidden' && !(S.game && key !== 'gpu')) setMode('compact');      // в игре пробивается только перегрев
  if (quiet) setTimeout(() => { if (S.current === n.id) quietYield(); }, 12e3);
  render();
}
// Идёт живое: запись, таймер, играющая музыка.
const liveOf = (list = stack()) => list.find((a) => a.kind === 'rec' || a.kind === 'call' || a.kind === 'alarm' || a.kind === 'timer' || (a.kind === 'media' && S.media.playing)) || list.find((a) => a.kind === 'live' || a.kind === 'gist');
// Тихое сообщение (привет, итоги дня, обновление) показывается 12 с, потом отдаёт капсулу живому и ждёт кружком рядом.
function quietYield() {
  const list = stack(), cur = topOf(list);
  if (S.mode === 'open' || !cur || cur.kind !== 'notice' || !cur.n.quiet) return;
  const back = list.find((a) => a.id === cur.n.prev), live = back && back === liveOf([back]) ? back : liveOf();     // вернуться к тому, что было впереди
  if (!live) return;
  S.current = live.id;
  invoke('note', { text: `notice yield key=${cur.n.key} to=${live.kind}` });
  render();
}
let statsAt = 0;
function watchStats(s) {
  // Замеры приходят раз в 2 с, пока на них смотрят, и раз в 10 с, пока нет; точка графика — всегда 2 секунды.
  const now = Date.now(), steps = Math.max(1, Math.min(60, Math.round((now - statsAt) / 2000)));
  statsAt = now;
  [[S.cpuHist, s.cpu], [S.gpuHist, s.gpu ? s.gpu.load : 0]].forEach(([hist, v]) => { for (let i = 0; i < steps; i++) hist.push(v); hist.splice(0, Math.max(0, hist.length - 60)); });
  const once = (key, cond, make) => {      // условие держится 20 с → одно сообщение в 15 минут
    told[key] = told[key] || { since: 0, at: 0 };
    if (!cond) told[key].since = 0; else if (!told[key].since) told[key].since = now;
    if (cond && now - told[key].since >= 19e3 && now - told[key].at > 15 * 60e3) { told[key].at = now; make(); }
  };
  once('ram', s.ram >= 92, () => notify('ram', 'ram', `Memory is almost full · ${s.ram}%`, `${s.ram_used_gb.toFixed(1)} of ${Math.round(s.ram_total_gb)} GB used`));
  once('gpu', s.gpu && s.gpu.temp >= 87, () => notify('gpu', 'temp', `Graphics card is hot · ${s.gpu.temp}°`, s.gpu.name));
  once('cpu', s.cpu >= 97, () => notify('cpu', 'cpu', `Processor is busy · ${s.cpu}%`, 'For over 20 seconds'));
}

/* ---------- стопка задач ---------- */
function stack() {
  const notices = S.notices.map((n) => ({ id: n.id, kind: 'notice', n }));
  const timers = [...S.timers].sort((a, b) => (b.done - a.done) || (leftOf(a) - leftOf(b)));
  const list = [...(S.talk && !S.talk.page ? [{ id: 'talk', kind: 'talk' }] : []), ...notices, ...(S.rec ? [{ id: 'rec', kind: 'rec' }] : []), ...(callNow() ? [{ id: 'call', kind: 'call' }] : []), ...(S.live ? [{ id: 'live', kind: 'live' }] : []), ...(gistSeen() ? [{ id: 'gist', kind: 'gist' }] : []), ...(csAway() ? [{ id: 'cs', kind: 'cs' }] : []), ...timers.map((t) => ({ id: t.id, kind: t.done ? 'alarm' : 'timer', t }))];
  S.dls.forEach((d) => list.push({ id: 'dl' + d.id, kind: 'dl', d }));
  if (S.telIn) list.push({ id: 'tel', kind: 'tel' });
  if (S.media) list.push({ id: 'media', kind: 'media' });
  return list;
}
function topOf(list = stack()) {
  // Пока слушаю, капсула занята этим; что было впереди (S.current), вернётся само.
  if (S.mode !== 'open' && list[0] && list[0].kind === 'talk') return list[0];
  // Без явного выбора тихие сообщения уступают остальному: они ждут кружком рядом.
  return list.find((a) => a.id === S.current) || list.find((a) => !(a.kind === 'notice' && a.n.quiet)) || list[0] || null;
}
function nextOf(list, cur) {
  if (list.length < 2 || !cur) return null;
  return list[(list.findIndex((a) => a.id === cur.id) + 1) % list.length];
}
function progressOf(a) {
  if (!a) return 0;
  if (a.kind === 'alarm') return 1;
  if (a.kind === 'notice' || a.kind === 'rec' || a.kind === 'call' || a.kind === 'dl' || a.kind === 'live' || a.kind === 'talk' || a.kind === 'gist') return 0;
  if (a.kind === 'timer') return 1 - leftOf(a.t) / a.t.total;
  if (a.kind === 'cs') return csShare();
  if (a.kind === 'tel') return telShare();
  return S.media && S.media.duration_ms ? S.media.position_ms / S.media.duration_ms : 0;
}
const colorOf = (kind) => (kind === 'media' ? 'var(--media)' : kind === 'alarm' || kind === 'rec' ? 'var(--alarm)' : kind === 'notice' || kind === 'dl' || kind === 'tel' || kind === 'call' || kind === 'live' ? 'var(--system)' : 'var(--timer)');
const msgLogo = (m) => (m && m.logo ? `<img class="c-art" src="${m.logo}" alt="">` : '');
const iconOf = (a, size) => (a.kind === 'talk' ? icon('mic', size) : a.kind === 'gist' ? icon('gist', size) : a.kind === 'cs' ? icon('target', size) : a.kind === 'rec' ? icon('rec', size) : a.kind === 'call' ? icon(S.mic.muted ? 'micoff' : 'mic', size) : a.kind === 'media' ? (S.art ? `<img src="${S.art}" alt="">` : icon('note', size))
  : a.kind === 'live' ? icon(liveIcon(), size) : a.kind === 'dl' ? icon('download', size) : a.kind === 'tel' ? icon('phone', size) : a.kind === 'notice' && a.n.key === 'msg' && S.msgs[0] && S.msgs[0].logo ? `<img src="${S.msgs[0].logo}" alt="">`
  : icon(a.kind === 'alarm' ? 'bell' : a.kind === 'notice' ? a.n.ic : a.t.focus ? 'focus' : 'timer', size));
const nameOf = (a) => (a.kind === 'talk' ? (S.talk.ask ? 'Question for Claude' : S.talk.english ? 'Reply in English' : 'Dictation') : a.kind === 'gist' ? 'Video notes' : a.kind === 'cs' ? 'CS2 match' : a.kind === 'rec' ? 'Screen recording' : a.kind === 'call' ? 'Call' : a.kind === 'live' ? (S.live.ear ? 'Captions by ear' : 'Live translation') : a.kind === 'media' ? 'Music' : a.kind === 'dl' ? a.d.name || 'Download' : a.kind === 'tel' ? telFrom() : a.kind === 'notice' ? a.n.title : a.t.name);

/* ---------- таймеры ---------- */
function addTimer(min, name) {
  const total = min * 60000;
  const t = { id: 't' + Date.now(), name: name || `Timer for ${min} min`, total, end: Date.now() + total, left: null, done: false };
  S.timers.push(t); S.current = t.id; S.page = null; saveTimers();
}
function tickTimers() {
  let changed = false;
  for (const t of S.timers) {
    if (t.done || !t.end) continue;
    const left = t.end - Date.now();
    if (left <= 0) {
      // Закончился: пробивается наверх, даже если островок спрятан.
      t.done = true; t.end = null; S.current = t.id; S.page = null; changed = true;
      // Фокус: запомнить, сколько сообщений ждали; позвать размяться — следующий зов перерыва не раньше чем через 15 минут.
      if (t.focus) { t.got = S.hold === 'focus' ? S.held : 0; restAt = Math.max(restAt, Date.now() + 15 * 60e3); invoke('note', { text: `scene focus end got=${t.got}` }); }
      beep(); render(); setMode('open'); markDone(t.focus ? 'focus' : 'timer', !!t.focus);
      if (t.focus) { petMood = 'stretch'; petUntil = Date.now() + 9000; showMood(); }
    } else if (left <= 10000 && S.current !== t.id && S.mode !== 'open') {
      S.current = t.id; changed = true;
    }
  }
  if (changed) saveTimers();
  // Открытую страницу ушедшее сообщение не трогает: с 0.4 карточка в этот миг прыгала на «Главную» прямо под курсором.
  S.notices = S.notices.filter((n) => n.until > Date.now());
}
let audioCtx;
// Ноты: [через сколько секунд, частота].
function tones(notes, loud) {
  try {
    audioCtx = audioCtx || new AudioContext();
    audioCtx.resume();
    for (const [at, hz] of notes) {
      const o = audioCtx.createOscillator(), g = audioCtx.createGain(), t0 = audioCtx.currentTime + at;
      o.type = 'sine'; o.frequency.value = hz;
      g.gain.setValueAtTime(0.0001, t0);
      g.gain.exponentialRampToValueAtTime(loud, t0 + 0.02);
      g.gain.exponentialRampToValueAtTime(0.0001, t0 + 0.2);
      o.connect(g).connect(audioCtx.destination); o.start(t0); o.stop(t0 + 0.22);
    }
  } catch {}
}
const beep = () => tones([[0, 784], [0.24, 784], [0.48, 1046], [1.1, 784], [1.34, 784], [1.58, 1046]], 0.2);      // таймер закончился
const chime = () => tones([[0, 659], [0.17, 988]], 0.08);                                                         // зовут, но негромко

/* ---------- цвет музыки — из обложки ---------- */
function tintFromArt(src) {
  if (!src) { island.style.removeProperty('--media'); bubble.style.removeProperty('--media'); return; }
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
      const r = R / 255, gg = G / 255, b = B / 255, mx = Math.max(r, gg, b), mn = Math.min(r, gg, b), dd = mx - mn;
      let h = 0;
      if (dd > 0.001) h = mx === r ? ((gg - b) / dd) % 6 : mx === gg ? (b - r) / dd + 2 : (r - gg) / dd + 4;
      h = Math.round((h * 60 + 360) % 360);
      const color = dd < 0.06 ? '#d6d6dc' : `hsl(${h} 62% 72%)`;   // светлый и не блёклый — читается на чёрном
      island.style.setProperty('--media', color);
      bubble.style.setProperty('--media', color);
    } catch {}
  };
  img.src = src;
}

/* ---------- системные события ---------- */
function toast(icon, label, value, level, badge, w) {
  if (S.mode !== 'compact' || (S.talk && !S.talk.page)) return;
  S.toast = { icon, label, value, level, badge, w, until: Date.now() + 2400 };
  render();
}

/* ---------- капля с действиями ---------- */
// Скопировал текст, снял экран, скачал файл — капсула коротко говорит, что сохранилось, а справа от неё
// отделяется капля с 2–3 кнопками под это действие (его идея 21.12: «не навязчивое, но удобное уведомление»).
// Фокус не забирает; не трогал 5 с — капля втягивается обратно. Спрятанный островок, игра, запись экрана и раскрытая карточка — без капли.
const DROP_MS = 5000;
let dropMove = 0, dropShown = '';
// acts: [{ id, ic, label, text?, run }]; say — что сказать в капсуле на это время: { ic | art, html }.
function offer(key, acts, say, ms = DROP_MS) {
  // Вопрос о режиме, зов к раунду и готовый конспект — не про скопированное: их выключают или просят отдельно.
  if (!(S.tips || key === 'mode' || key === 'cs' || key === 'gist') || S.game || S.rec || S.talk || S.mode !== 'compact' || !acts.length) return false;
  const until = Date.now() + ms;
  S.drop = { key, acts: acts.slice(0, 3), until };
  S.dropHover = null;
  if (say) S.toast = { icon: say.ic || 'check', art: say.art || '', html: say.html, label: say.html, value: '', level: null, w: say.w, kind: say.kind, until, drop: key };
  invoke('note', { text: `drop ${key} acts=${S.drop.acts.map((a) => a.id).join(',')}` });
  render();
  return true;
}
// Капля уже показана, а выяснилось больше (на снимке нашёлся текст) — кнопки меняются на месте.
function dropUpdate(key, acts) {
  if (!S.drop || S.drop.key !== key) return;
  S.drop.acts = acts.slice(0, 3);
  S.drop.until = Math.max(S.drop.until, Date.now() + 4000);
  if (S.toast && S.toast.drop === key) S.toast.until = S.drop.until;
  invoke('note', { text: `drop ${key} more=${S.drop.acts.map((a) => a.id).join(',')}` });
  render();
}
function dropOff() {
  if (!S.drop) return;
  if (S.toast && S.toast.drop === S.drop.key) S.toast = null;
  S.drop = null; S.dropHover = null;
}
const dropHTML = () => S.drop.acts.map((a) => `<button class="${a.text ? 't' : ''}" data-a="drop" data-v="${a.id}" aria-label="${esc(a.label)}">${a.text ? `${a.art || ''}${esc(a.text)}` : icon(a.ic, 17)}</button>`).join('');
// Навёл на кнопку — капсула называет её действие; пока курсор на капле или капсуле, капля не уходит.
// Капля, появившаяся там, где курсор был раньше, наведённой не считается: где он сейчас, знает только программа (hit).
function dropPoint(b) {
  const i = S.drop && cursorIn && b ? S.drop.acts.findIndex((a) => a.id === b.dataset.v) : -1, h = i >= 0 ? i : null;
  if (h !== S.dropHover) { S.dropHover = h; render(); }
}
droplet.addEventListener('pointerover', (e) => { dropMove = Date.now(); dropPoint(e.target.closest && e.target.closest('button')); });
droplet.addEventListener('pointermove', () => { dropMove = Date.now(); });
droplet.addEventListener('pointerleave', () => {
  if (S.drop) S.drop.until = Math.max(S.drop.until, Date.now() + 1500);
  if (S.dropHover != null) { S.dropHover = null; render(); }
});
island.addEventListener('pointermove', () => { if (S.drop) dropMove = Date.now(); });
// Курсор над островком — по словам самой программы: вне островка окно пропускает мышь насквозь
// и не узнаёт, что она ушла (:hover залипает). В браузере (просмотр) верим :hover.
let cursorIn = !T;
listen('hit', (e) => {
  cursorIn = !!e.payload;
  document.documentElement.classList.toggle('away', !cursorIn);
  dropPoint(droplet.querySelector('button:hover'));
});
function dropTick() {
  if (!S.drop || Date.now() < S.drop.until) return;
  // Курсор на капле или капсуле (и двигался в последние 20 с): подождать.
  if (cursorIn && (droplet.matches(':hover') || island.matches(':hover')) && Date.now() - dropMove < 20e3) {
    S.drop.until = Date.now() + 1000;
    if (S.toast && S.toast.drop === S.drop.key) S.toast.until = S.drop.until;
    return;
  }
  invoke('note', { text: 'drop gone ' + S.drop.key });
  dropOff();
}

const cut = (s, n) => (s.length > n ? s.slice(0, n).trimEnd() + '…' : s);
const hostOf = (u) => { try { return new URL(u).hostname.replace(/^www\./, ''); } catch { return u; } };
function copyOwn(text, shown) {
  ownCopy = text; invoke('copy_text', { text });
  toast('check', 'Copied', shown || cut(text, 28));
}
function googleFind(q) {
  if (!T) S.mini = { id: 'google', title: 'Google', full: false };
  invoke('mini_open', { id: 'google', url: `https://www.google.com/search?q=${encodeURIComponent(q)}`, title: 'Google' });
}
// В заметку: в список дел — пунктом (короткая строка), иначе — новой строкой в текстовую заметку.
function noteAdd(text) {
  const t = text.trim(), line = !/\n/.test(t) && t.length <= 200;
  let n = curNote();
  if (n && n.kind === 'list' && line) {
    n.items.push({ id: 't' + Date.now().toString(36) + Math.random().toString(36).slice(2, 5), text: t, done: false });
  } else {
    if (!n || n.kind === 'list') n = S.notes.find((x) => x.kind === 'text');
    if (!n) { n = { id: 'n' + Date.now().toString(36), kind: 'text', title: '', text: '', items: [] }; S.notes.push(n); }
    n.text = n.text && n.text.trim() ? n.text.replace(/\s*$/, '') + '\n' + t : t;
  }
  saveNotes();
  invoke('note', { text: `drop note kind=${n.kind} len=${t.length}` });
  toast('edit', 'Added to note', n.title ? cut(n.title, 18) : n.kind === 'list' ? 'as a list item' : 'as a new line');
}
// Claude и буфер: снимок или длинный текст уже скопирован — открыть Claude (был открыт — тот же разговор)
// и подсказать Ctrl+V. Вставляет и отправляет он сам: Saar в сайт ничего не вводит.
function claudeClip(text) {
  invoke('quick_forget');
  petMood = 'love'; petUntil = Date.now() + 2400; showMood();
  invoke('note', { text: `claude clip ${text ? 'text' : 'image'}` });
  if (!T) { S.mini = { id: 'claude', title: 'Claude', full: false }; render(); return; }
  invoke('claude_with_clip', { text: !!text });
}
// Перевод из капли: та же карточка, что у подсказки, — и перевод начинается сразу.
function tipOpen(tip) {
  S.tip = tip; S.tipCopied = null;
  notify('clip-tip', tip.ic, tip.title, tip.sub, 60e3, true, { fromDrop: true });
  const n = S.notices[S.notices.length - 1]; if (n) { S.current = n.id; S.page = null; }
  setMode('open');
  actions['tip-tr']();
}
// Перевод, открытый из капли, сделан или брошен — свернул карточку, и «Перевести?» не висит в капсуле.
// Пока перевод ещё идёт, подсказка остаётся: нажал на неё — увидел готовый перевод.
function tipDone() {
  const n = S.notices.find((x) => x.key === 'clip-tip' && x.fromDrop);
  if (!n || (S.tip && S.tip.busy)) return;
  S.notices = S.notices.filter((x) => x !== n);
  if (S.current === n.id) S.current = null;
}
// Свой снимок уже лежит файлом — на полку идёт он сам, без второй копии.
function shotShelf(path, to) {
  shelfAdd([path], 'clip-image');
  toast(...(to === 'tel' ? ['phone', telTo(), 'and on the Shelf'] : ['tray', 'On the Shelf', 'drag it into a chat or folder']));
}
function cimgTo(what, id) {
  const shelf = what !== 'save', done = what === 'tel' ? ['phone', telTo(), 'and on the Shelf'] : shelf ? ['tray', 'On the Shelf', 'drag it into a chat or folder'] : ['check', 'Saved', 'Pictures → Saar'];
  if (!T) { toast(...done); return; }
  invoke('clip_image_save', { id }).then((path) => {
    if (!path) { toast('info', 'Not saved', 'try again'); return; }
    if (shelf) shelfAdd([path], 'clip-image');
    toast(...done);
  });
}
// QR-код ссылки: открыть её на телефоне, наведя камеру. Код рисует сам Saar (src/qr.js), ссылка никуда не уходит.
function qrShow(url, host) {
  used('qr');
  const q = QR.encode(url);
  S.qr = { url, host, ok: !!q }; S.qrCopied = false;
  invoke('note', { text: `drop qr len=${url.length} ver=${q ? q.ver : 0} size=${q ? q.size : 0}` });
  S.page = 'qr'; setMode('open');
}
function pageQr() {
  const q = S.qr;
  if (!q) return pageHome();
  const code = q.ok ? QR.svg(q.url, 232) : `<div class="sub wrap">The link is too long for a QR code</div>`;
  return `
    <div class="qrpage">
      <div class="qrbox">${code}</div>
      <div class="grow">
        <div class="title">Open on your phone</div>
        <div class="sub wrap">point your phone's camera at the code — ${esc(q.host)} opens</div>
        <div class="qrurl">${esc(cut(q.url, 160))}</div>
        <div class="buttons">
          <button class="cap fill grow" data-a="qr-copy">${icon(S.qrCopied ? 'check' : 'copy', 16)}${S.qrCopied ? 'Copied' : 'Copy link'}</button>
          <button class="cap" data-a="qr-open">${icon('globe', 16)}In browser</button>
        </div>
      </div>
    </div>`;
}
// Скопировал текст: что предложить — по самому тексту. Те же кнопки — в капле и на карточке «только что скопировал».
function clipActs(t, tip, fromTel) {
  const one = t.replace(/\s+/g, ' ');
  const said = (ic, what) => ({ ic, html: `${what} <span>· ${esc(cut(one, 60))}</span>` });
  const claude = { id: 'claude', ic: 'spark', label: 'Ask Claude', run: () => (t.length <= 3000 ? tellClaude(t, 'drop') : claudeClip(true)) };
  const note = { id: 'note', ic: 'edit', label: 'To note', run: () => noteAdd(t) };
  if (tip && (tip.kind === 'money' || tip.kind === 'math')) {
    const [big, from] = tip.kind === 'money' ? tip.title.split(' · ') : [tip.title, cut(one, 40)];
    return { kind: tip.kind, ic: 'gauge', title: tip.title, acts: [{ id: 'copy', ic: 'copy', label: 'Copy ' + tip.valueText, run: () => copyOwn(tip.value, tip.valueText) }], say: { ic: 'gauge', html: `<b>${esc(big)}</b> <span>· ${esc(from)}</span>` } };
  }
  if (tip && tip.kind === 'color') {
    const sw = `<i class="c-swatch" style="background:${tip.hex}"></i>`;
    return { kind: 'color', ic: 'pipette', title: `${tip.hex} · ${tip.rgb}`, hex: tip.hex, acts: ['hex', 'rgb', 'hsl'].map((k) => ({ id: k, text: k.toUpperCase(), label: 'Copy ' + tip[k], run: () => copyOwn(tip[k]) })), say: { art: sw, html: `${esc(tip.hex)} <span>· ${esc(tip.rgb)}</span>` } };
  }
  if (tip && tip.kind === 'tr') {
    return { kind: 'tr', ic: 'translate', title: 'Text in another language', acts: [{ id: 'tr', ic: 'translate', label: 'Translate to English', run: () => tipOpen(tip) }, claude, note], say: said('check', 'Copied') };
  }
  if (/^https?:\/\/\S+$/i.test(t)) {
    const host = hostOf(t);
    return { kind: 'link', ic: 'globe', title: 'Link · ' + host, acts: [
      { id: 'open', ic: 'globe', label: 'Open in browser', run: () => invoke('launch_app', { path: t }) },
      ...(fromTel ? [] : telOn() ? [{ id: 'tel', ic: 'phone', label: telTo(), run: () => telGive(t) }] : [{ id: 'qr', ic: 'qr', label: 'QR code: open on your phone', short: 'QR code', run: () => qrShow(t, host) }]),
      { id: 'mini', ic: 'expand', label: 'Open in a mini window', run: () => { if (!T) S.mini = { id: 'link', title: host, full: false }; invoke('mini_open', { id: 'link', url: t, title: host }); } },
    ], say: { ic: 'globe', html: `Link <span>· ${esc(host)}</span>` } };
  }
  const acts = [claude];
  if (one.length <= 120 && !/\n/.test(t)) acts.push({ id: 'google', ic: 'search', label: 'Search Google', run: () => googleFind(one) });
  // Телефон на связи — скопированное можно сразу отдать ему.
  if (telOn() && !fromTel) acts.push({ id: 'tel', ic: 'phone', label: telTo(), run: () => telGive(t) });
  acts.push(note);
  return { kind: 'text', ic: 'clip', title: 'Copied', acts, say: said('check', 'Copied') };
}
// Картинка в буфере (скриншот Win+Shift+S, «Копировать картинку» в браузере): «Снимок в буфере» и капля —
// Claude, полка, сохранить. Нашёлся текст (распознаёт Windows на этом ПК) — первой встаёт «Текст» или «Перевести».
// own — снимок сделал сам Saar (файл уже лежит в «Изображениях»); с пометками — предложить закрепить и отдать.
function imageOffer(img, own) {
  if (S.game || S.mode === 'hidden' || (!own && shotSeen.has(img.id))) return;
  shotSeen.add(img.id);
  const key = 'img' + img.id;
  const claude = { id: 'claude', ic: 'spark', label: 'Ask Claude about the picture', short: 'Ask Claude', run: () => claudeClip(false) };
  const mark = { id: 'mark', ic: 'marker', label: 'Mark up the picture', short: 'Mark up', run: () => markOpen(img.id) };
  const pin = { id: 'pin', ic: 'pinned', label: 'Pin on top of windows', short: 'Pin', run: () => pinClip(img.id) };
  // Телефон на связи — снимок с полки он увидит сразу.
  const [to, ic, label] = telOn() ? ['tel', 'phone', telTo()] : ['shelf', 'tray', 'To Shelf'];
  const shelf = { id: to, ic, label, run: () => (own && own.path ? shotShelf(own.path, to) : cimgTo(to, img.id)) };
  const first = own && own.kind === 'mark' ? [pin, shelf, claude] : [mark, claude, shelf];
  const art = img.url ? `<img class="c-art" src="${img.url}" alt="">` : '';
  freshSet('image', { id: img.id, ic: 'image', acts: first });
  const dropped = S.tips && S.mode === 'compact' && offer(key, first, { ic: 'image', art, html: `${own && own.kind === 'mark' ? 'Marked up, copied' : 'Screenshot copied'} <span>· ${img.w}×${img.h}</span>` });
  if (own && own.kind === 'mark') return;      // текст на нём уже не нужен: снимок готов
  const read = T ? invoke('clip_image_text', { id: img.id }) : Promise.resolve(img.demoText || '');
  read.then((text) => {
    const { t, letters, tr } = shotText(text);
    if (!shotFresh(img)) return;
    invoke('note', { text: `drop ${key} text letters=${letters} foreign=${!!tr}` });
    const copyText = { id: 'text', ic: 'text', label: 'Copy the text from the picture', short: 'Copy text', run: () => copyOwn(t, 'text from the picture') };
    const acts = tr ? [{ id: 'tr', ic: 'translate', label: 'Translate the text from the picture', short: 'Translate', run: () => tipOpen(tr) }, mark, copyText] : letters >= 12 ? [mark, copyText, claude] : null;
    if (acts && S.fresh && S.fresh.id === img.id) { S.fresh.acts = acts; S.fresh.text = true; render(); }
    if (acts && dropped) dropUpdate(key, acts);
    else if (!dropped && tr) shotTipFrom(img, text);      // раскрытая карточка: тихая подсказка «Перевести скриншот?», как раньше
  }).catch(() => {});
}

/* ---------- жидкое движение ---------- */
// Чёрные формы живут в отдельном слое с «жидким» фильтром и каждый кадр повторяют
// положение капсулы и кружков. Цикл работает только пока что-то движется.
// Раскрытие, капли и нажатия — на полной частоте монитора. Танец под музыку (dance.js) идёт часами, и на мониторе 144–240 Гц
// столько кадров ему не нужно: между ними не меньше DANCE_GAP мс, выходит 30–40 в секунду. Сами формы в танце стоят.
const DANCE_GAP = 24;
let flowUntil = 0, flowing = false, danceTimer = 0, shapeNow = null, roundNow = 0;
function flow(ms = 1500) {
  flowUntil = Math.max(flowUntil, performance.now() + ms);
  if (danceTimer) { clearTimeout(danceTimer); danceTimer = 0; flowing = false; }
  if (!flowing) { flowing = true; goo.classList.remove('still'); requestAnimationFrame(sync); }
}
function sync(now) {
  const moving = performance.now() < flowUntil || !shapeNow;
  if (moving) measure(); else if (!goo.classList.contains('still')) settle();
  danceFrame(shapeNow, roundNow, moving);
  if (moving) requestAnimationFrame(sync);
  else if (D.on) danceTimer = setTimeout(() => { danceTimer = 0; requestAnimationFrame(sync); }, Math.max(0, DANCE_GAP - (performance.now() - now)));
  else flowing = false;
}
function measure() {
  let shape = null, radius = 0, l = 1e4, t = 1e4, right = 0, b = 0;
  for (const [el, twin] of twins) {
    const r = el.getBoundingClientRect(), cs = getComputedStyle(el);
    const k = el.offsetWidth ? r.width / el.offsetWidth : 1;
    twin.style.transform = `translate(${r.left}px, ${r.top}px)`;
    twin.style.width = r.width + 'px'; twin.style.height = r.height + 'px';
    const round = (parseFloat(cs.borderTopLeftRadius) || 0) * k;
    twin.style.borderRadius = round + 'px';
    twin.style.opacity = cs.opacity;
    if (el === island) { shape = r; radius = round; }
    if (r.width && +cs.opacity) { l = Math.min(l, r.left); t = Math.min(t, r.top); right = Math.max(right, r.right); b = Math.max(b, r.bottom); }
  }
  shapeNow = shape; roundNow = radius;
  if (l < right) gooArea(l, t, right, b);
  Snow.follow(shape, radius);
}
// Всё замерло — фильтр больше не нужен, те же формы и тень рисуются без него (#goo.still). Под фильтром прямой край стоит на
// 1 px дальше самой формы, а круглые бока капсулы и кружки — вровень: чтобы ничего не дрогнуло, форма берёт этот вид на себя.
function settle() {
  if (S.mode === 'hidden') return;      // тонкая полоска спрятанного и так без фильтра (.flat)
  for (const [el, twin] of twins) {
    const r = el.getBoundingClientRect(), side = S.mode === 'open' ? 1 : 0;
    if (Math.abs(r.width - r.height) < 2) continue;
    twin.style.transform = `translate(${r.left - side}px, ${r.top - 1}px)`;
    twin.style.width = r.width + side * 2 + 'px'; twin.style.height = r.height + 2 + 'px';
    twin.style.borderRadius = (parseFloat(twin.style.borderRadius) || 0) + 1 + side + 'px';
  }
  goo.classList.add('still');
}
// «Жидкий» фильтр просчитывает каждую точку своей области. Всё окно ради капсулы в 36 px — это в 30 раз больше работы, чем
// нужно, поэтому область идёт за формами: растёт сразу, сжимается с запасом. По 40 px вокруг — на само размытие.
const gooey = document.getElementById('gooey');
let gooBox = null;
function gooArea(l, t, r, b) {
  const box = [Math.floor(l / 20 - 2) * 20, Math.max(0, Math.floor(t / 20 - 2) * 20), Math.ceil(r / 20 + 2) * 20, Math.ceil(b / 20 + 2) * 20];
  const size = (x) => (x[2] - x[0]) * (x[3] - x[1]);
  const fits = gooBox && box[0] >= gooBox[0] && box[1] >= gooBox[1] && box[2] <= gooBox[2] && box[3] <= gooBox[3];
  if (fits && size(gooBox) <= size(box) * 1.7) return;
  gooBox = box;
  Object.entries({ filterUnits: 'userSpaceOnUse', x: box[0], y: box[1], width: box[2] - box[0], height: box[3] - box[1] }).forEach(([k, v]) => gooey.setAttribute(k, v));
}
// Следить за формами нужно, только когда двигаются они сами: контур таймера, полоска трека и кнопки в карточке их не меняют.
['transitionrun', 'animationstart'].forEach((type) => document.addEventListener(type, (e) => { if (twins.some(([el]) => el === e.target)) flow(900); }, true));
window.addEventListener('resize', () => flow(300));
NY.onChange(() => { lastMood = ''; showMood(); flow(300); render(); });
Motion.onChange(() => { danceCheck(); render(); });      // движение сменили в «Настройках» или в Windows
listen('level', (e) => { D.level = Number(e.payload) || 0; D.heardAt = performance.now(); talkLevel(D.level); });

function jelly() {
  island.classList.remove('jelly'); void island.offsetWidth; island.classList.add('jelly');
}
let flatTimer;
function gooMode(mode) {
  goo.dataset.mode = mode;
  clearTimeout(flatTimer);
  // Тонкая полоска спрятанного островка под «жидким» фильтром исчезла бы — там он выключен.
  if (mode === 'hidden') flatTimer = setTimeout(() => goo.classList.add('flat'), 430); else goo.classList.remove('flat');
}

/* ---------- отрисовка ---------- */
let lastSig = '', lastFace = '', lastPageKey = '', compactShown = '', bubbleShown = '';
const glows = {};       // где стояла подсветка вкладок в прошлый раз: ряд сверху и подвкладки каждого дела
function pageOf(cur) {
  // Какая страница карточки показана: выбранная, иначе текущая задача, иначе «дом».
  if (S.page) return S.page;
  return cur ? 'act' : 'home';
}
function signature(list, cur) {
  return JSON.stringify([
    list.map((a) => a.id + a.kind), cur && cur.id, S.page, S.newMin, S.mode,
    S.media && [S.media.title, S.media.artist, S.media.playing, S.media.duration_ms > 0], S.art && S.art.length, S.lyrics && S.lyrics.state, S.snip && [S.snip.kind, S.snip.ok, S.snip.text, S.snip.path, S.snip.out, S.snip.failed],
    S.procs && S.procs.map((p) => p.name + p.cpu + p.ram_mb), S.gameOn, S.perf, S.perfFail, S.game, S.barSide, S.barMode, JSON.stringify(S.barSides), S.gameExe, S.fpsOn, S.pmAccess, S.pmTool, S.pmBusy, S.pmMsg,
    S.page === 'game' && S.fps && [S.fps.state, Math.round(S.fps.fps || 0), Math.round(S.fps.low || 0), Math.round(S.fps.latency_ms || 0), S.fps.mode], S.page === 'game' && S.ping && S.ping.ms, S.ai, S.aiOut, S.reminders.map((r) => r.id), S.remError,
    S.shelf.map((f) => [f.path, f.size, f.missing, f.dir]), S.shelfSel, S.dropping, S.dragOut, S.shelfMsg && S.shelfMsg.text,
    S.clipImgs.map((m) => m.id), S.clipLast, S.pins, S.cimgMsg && S.cimgMsg.text, S.radios && JSON.stringify(S.radios), S.radioDenied,
    S.notes.map((n) => [n.id, n.kind, n.title, n.kind === 'list' ? n.items.map((i) => i.id + i.done) : '']), S.noteCur, S.noteRename, S.clean && JSON.stringify(S.clean), S.cleanMsg,
    !!S.rec, S.rec && S.rec.audio, S.recAudio, S.recBusy, S.recLast && (S.recLast.path || S.recLast.error),
    S.outs && S.outs.map((o) => o.id + o.default), S.periph && JSON.stringify(S.periph.devices.map((d) => [d.name, periphPct(d), d.charging, d.full, !!d.stale])), S.periph && S.periph.note,
    S.timers.map((t) => [t.id, !!t.end, t.done]), S.toast && [S.toast.label, S.toast.value, S.toast.icon, S.toast.level, S.toast.art],
    S.drop && [S.drop.key, S.drop.acts.map((a) => a.id + ':' + a.label)], S.dropHover, S.qr && S.qr.url, S.qrCopied,
    today(), S.mini, S.weather && S.weather.stamp, S.city && S.city.name, S.cityError,
    S.dock.map((d) => d.path || d.id), S.running && S.running.length, !!S.stats, S.stats && !!S.stats.gpu,
    S.clips.length, S.clips[0], S.copied, S.mic, S.auto, S.power, S.clipQuery, S.textDone, S.confirm, S.audio && S.audio.device,
    S.upd.state, S.upd.pct, S.upd.version, S.upd.error,
    S.tip && [S.tip.kind, S.tip.busy, S.tip.out, S.tip.failed], S.tipCopied, S.tips, S.homeCur, S.quickHot, S.filesOn, S.trKey, S.trHot, S.liveHot,
    S.day && [S.day.date, Math.round(S.day.pc / 60), Math.round(S.day.game / 60), Math.round(S.day.music / 60), S.day.first, S.day.last],
    S.days && S.days.map((d) => [d.date, Math.round(d.pc / 60), Math.round(d.game / 60), Object.keys(d.apps || {}).length, JSON.stringify(d.done || {})]), S.dayOff, S.helloOn, S.eveOn, S.eveAt,
    Motion.on(), Motion.chosen(), Motion.windowsOff(),
    S.dls.map((d) => d.id + ':' + d.name), S.screens && S.screens.map((m) => m.index), S.msgOn, S.msgAccess, S.msgMute.length,
    S.msgs.map((m) => m.id), S.breakOn, S.breakEvery, S.notices.map((n) => n.file && S.thumbs[n.file.path] ? 1 : 0),
    JSON.stringify(S.sc), S.gameExe && (S.gameClose[S.gameExe] || []).join(), S.gamePower, S.gameSess && [S.gameSess.exe, S.gameSess.closed.length, S.gameSess.left.length], S.gameBack && S.gameBack.length,
    S.eve && [S.eve.on, S.eve.manual, S.eve.done, S.eve.none, Object.keys(S.eve.last || {}).length], S.eveBri, S.eveFrom, S.hold, S.held, S.callApp, callNow(), S.quietErr, S.hintsOn,
    S.fresh && [S.fresh.at, S.fresh.acts.map((a) => a.id).join()], S.callSkip.length, S.page === 'scenes' && focusNow() && Math.round(leftOf(focusNow()) / 60000), S.timers.map((t) => t.focus),
    mixSig(), duckSig(), liveSig(), hearSig(), talkSig(), gistSig(), csSig(), coachSig(), placesSig(), introSig(), callsSig(), mdSig(),
    S.freeOn, freeBusy, S.free.at, freeNow().map((g) => g.id + (S.freeGot[g.id] ? 1 : 0)), freeSoon().length, S.page === 'free' && Math.floor(Date.now() / 60e3), nyStage(), nyEve(),
    S.tel.state, S.tel.link, S.tel.why, S.telNear.map((n) => n.name + n.on), S.telMore, S.telBusy, S.telMsg, S.telGot.length, S.telIn && [S.telIn.id, S.telIn.n], S.telTexts, Object.keys(S.telTook).length,
  ]);
}

// Пока карточка в руках — колесо крутит длинную страницу или мышь тянет ползунок, — её не пересобираем: прокрутка
// оборвалась бы на полпути, а ползунок выскочил бы из-под пальца. Обновление ждёт, пока отпустят (колесо — четверть
// секунды); нажатие, клавиша и другая страница — сразу.
const SPIN_HOLD = 240, GRIP_MAX = 10e3;
let spunAt = 0, spunFrom = 0, spunTimer = 0, gripAt = 0;
function spun() {
  const now = Date.now();
  if (now - spunAt > SPIN_HOLD) spunFrom = now;
  spunAt = now;
}
function inHand(page) {
  const now = Date.now(), body = card.querySelector('.body');
  if (S.mode !== 'open' || !body || body.dataset.page !== page) return false;
  if (gripAt && now - gripAt < GRIP_MAX) return true;
  if (now - spunAt > SPIN_HOLD) return false;
  if (now - spunFrom > 1500) { spunFrom = now; return false; }      // крутят без остановки — всё равно обновиться
  clearTimeout(spunTimer); spunTimer = setTimeout(render, SPIN_HOLD);
  return true;
}
document.addEventListener('pointerdown', (e) => { spunAt = 0; gripAt = e.target.closest && e.target.closest('input[type="range"], .seekzone') ? Date.now() : 0; }, true);
document.addEventListener('input', () => { if (gripAt) gripAt = Date.now(); }, true);
['pointerup', 'pointercancel'].forEach((type) => document.addEventListener(type, () => { if (gripAt) { gripAt = 0; setTimeout(render, 0); } }, true));
document.addEventListener('keydown', () => { spunAt = 0; }, true);

function render() {
  const list = stack(), cur = topOf(list);
  const sig = signature(list, cur);
  if (sig !== lastSig && inHand(pageOf(cur))) return;
  if (sig !== lastSig) {
    lastSig = sig;
    const page = pageOf(cur);
    // Пока открыто мини-окно, капсула служит ему шапкой: развернуть и закрыть.
    const miniBar = false;      // у мини-окна теперь своя шапка (src/shell.html)
    S.kind = S.toast && S.mode === 'compact' ? S.toast.kind || 'system' : miniBar ? 'mini'
      : S.mode === 'open' ? (page === 'act' ? cur.kind : page === 'new' ? 'timer' : 'idle')
      : cur ? cur.kind : 'idle';
    S.side = miniBar ? cur : nextOf(list, cur);    // кто сидит в кружке справа
    island.dataset.kind = S.kind === 'notice' ? 'system' : S.kind;
    island.dataset.app = S.kind === 'mini' ? S.mini.id : S.kind === 'notice' && cur.n.key === 'claude' ? 'claude' : '';
    const keep = card.querySelector('.scroll');
    const scrollTop = keep ? keep.scrollTop : 0;
    const was = card.querySelector('.body.tall');        // длинная страница: та же — прокрутка остаётся на месте
    const bodyTop = was && was.dataset.page === page ? was.scrollTop : 0;
    // Поле, в котором сейчас печатают, переживает пересборку: текст, курсор и фокус возвращаются.
    const field = document.activeElement && /^(INPUT|TEXTAREA)$/.test(document.activeElement.tagName) ? document.activeElement : null;
    const typed = field && { id: field.id, value: field.value, at: field.selectionStart };
    // Слова в капсуле те же — разметка остаётся: пересобранные всплывали бы заново при любой перемене, хоть раз в минуту.
    const face = compactHTML(cur), side = bubbleHTML(S.side);
    if (face !== compactShown) { compact.innerHTML = face; compactShown = face; }
    // Свёрнутой карточки не видно: не собираем её заново при каждой перемене (cardRest опустошит её, когда погаснет).
    if (S.mode === 'open') card.innerHTML = cardHTML(list, cur, page);
    Beat.wake();
    motion(cur, page);
    const area = card.querySelector('.scroll'); if (area) area.scrollTop = scrollTop;
    const again = typed && typed.id && document.getElementById(typed.id);
    if (again) { again.value = typed.value; again.focus(); try { again.setSelectionRange(typed.at, typed.at); } catch {} }
    if (again && typed.id === 'ask') { askShow(); card.querySelector('.calc').classList.add('still'); card.querySelector('.qfiles').classList.remove('fresh'); }      // и плашка под строкой — на месте, без нового появления
    if (side !== bubbleShown) { bubble.innerHTML = side; bubbleShown = side; }
    bubble.dataset.a = S.kind === 'mini' ? 'open' : 'next';
    // Кнопки капли пересобираются, только когда меняются сами (иначе они каждый раз заново «выпадали» бы).
    // Ушедшая капля держит прежние кнопки, пока втягивается обратно.
    const dropNow = S.drop ? dropHTML() : null;
    if (dropNow != null && dropNow !== dropShown) { droplet.innerHTML = dropNow; dropShown = dropNow; }
    droplet.setAttribute('aria-hidden', String(!(S.drop && S.mode === 'compact')));
    buddy.classList.toggle('lit', S.mini.id === 'claude');
    buddy.dataset.calls = S.calls.length > 1 ? S.calls.length : '';
    buddy.classList.toggle('calls', S.calls.length > 0);
    buddy.setAttribute('aria-label', S.calls.length ? 'Claude is calling: open' : 'Open or close Claude');
    update(list, cur);        // сначала цифры, потом замер размеров
    layout(list);
    if (bodyTop) { const b = card.querySelector('.body.tall'); if (b) b.scrollTop = bodyTop; }
    mapSoon();
    danceCheck();
  }
  update(list, cur);
}

// Что из содержимого сменилось — то и «всплывает»; заодно капсула пружинит.
function motion(cur, page) {
  const face = [S.mode, S.kind, S.mode === 'compact' && cur && cur.id, S.toast && S.toast.label, S.mini.id].join('|');
  if (face !== lastFace) {
    if (lastFace) { compact.classList.remove('swap'); void compact.offsetWidth; compact.classList.add('swap'); jelly(); }
    lastFace = face;
  }
  const body = card.querySelector('.body');
  const pageKey = S.mode === 'open' ? page + '|' + (page === 'act' && cur ? cur.id : '') + (introHere(cur, page) ? S.intro.step : '') : '';
  if (body && pageKey && pageKey !== lastPageKey) {
    body.classList.add('swap');
    body.querySelectorAll('.dock, .hours, .presets, .row').forEach((group) => [...group.children].forEach((el, i) => el.style.setProperty('--i', i)));
  }
  lastPageKey = pageKey;
  // Подсветка вкладки и подвкладки перетекает со старого места на новое, растягиваясь по пути.
  const sub = card.querySelector('.subnav');
  glide(card.querySelector('.nav'), card.querySelector('.nt.on'), 'nav', 'nav');
  glide(sub, sub && sub.querySelector('.st.on'), 'sub', sub && sub.dataset.g);
  flow();
}
// Подвкладки другого дела — другой ряд: там подсветка не перетекает, а сразу стоит на месте.
function glide(box, on, key, row) {
  if (!box || !on) { delete glows[key]; return; }
  const glow = document.createElement('i'); glow.className = 'tabglow';
  const x = on.offsetLeft, y = on.offsetTop, w = on.offsetWidth, last = glows[key];
  glow.style.width = w + 'px'; glow.style.height = on.offsetHeight + 'px'; glow.style.transform = `translate(${x}px, ${y}px)`;
  box.prepend(glow);
  if (last && last.row === row && last.x !== x && last.y === y && S.mode === 'open' && Motion.on() && glow.animate) {
    const from = Math.min(last.x, x), to = Math.max(last.x + last.w, x + w);
    glow.animate([
      { transform: `translate(${last.x}px, ${y}px) scaleX(${last.w / w})` },
      { transform: `translate(${from}px, ${y}px) scaleX(${(to - from) / w})`, offset: 0.42 },
      { transform: `translate(${x}px, ${y}px) scaleX(1)` },
    ], { duration: 460, easing: 'cubic-bezier(0.3, 0.9, 0.3, 1)' });
  }
  glows[key] = { x, y, w, row };
}

function compactHTML(cur) {
  let ic, label, val;
  if (S.kind === 'mini') {
    const web = S.dock.find((d) => d.id === S.mini.id);
    const pic = S.mini.id === 'claude' ? icon('spark') : web ? `<img class="c-art" src="${favicon(web.url)}" alt="">` : icon('globe');
    return `<div class="c-main bar"><span class="c-ic">${pic}</span><span class="c-label">${esc(S.mini.title || '')} <span>· ${S.mini.full ? 'the whole screen' : 'mini window'}</span></span>
      <button class="c-btn" data-a="mini-full" aria-label="${S.mini.full ? 'Bring back the mini window' : 'Full screen'}">${icon(S.mini.full ? 'shrink' : 'expand', 16)}</button>
      <button class="c-btn" data-a="mini-close" aria-label="Close window">${icon('x', 16)}</button></div>`;
  }
  if (S.toast) {
    ic = S.toast.art || icon(S.toast.icon); label = S.toast.html || esc(S.toast.label);
    val = (S.toast.level == null ? '' : `<span class="lvl"><i style="width:${clamp(S.toast.level) * 100}%"></i></span>`) + (S.toast.badge ? `<kbd class="c-kbd">${esc(S.toast.value)}</kbd>` : esc(S.toast.value));
  } else if (!cur && nyEve()) {
    ic = nyTree(18); label = '<span>New Year in</span> <b data-b="nycap"></b>'; val = '<span data-b="now"></span>';
  } else if (!cur) {
    const w = S.weather;
    ic = w ? icon(sky(w.code, w.day)[0]) : icon('calendar');
    label = (w ? `<b>${deg(w.t)}</b> <span>· ` : '<span>') + esc(today()) + '</span>';
    val = '<span data-b="now"></span>';
  } else if (cur.kind === 'rec') {
    ic = '<i class="recdot"></i>'; label = 'Recording'; val = '<span data-b="recft"></span>';
  } else if (cur.kind === 'dl') {
    ic = icon('download'); label = esc(cur.d.name || 'Downloading a file'); val = `<span data-b="dl${cur.d.id}"></span>`;
  } else if (cur.kind === 'tel') {
    const p = S.telIn;
    ic = icon('phone'); label = p.of > 1 ? `${p.n} of ${p.of} <span>· ${esc(p.name)}</span>` : esc(p.name); val = '<span data-b="telpct"></span>';
  } else if (cur.kind === 'notice' && cur.n.key === 'tel') {
    ic = icon('phone'); label = `${esc(cur.n.title)} <span>· ${esc(cur.n.what)}</span>`; val = icon('check', 16);
  } else if (cur.kind === 'notice' && cur.n.file) {
    ic = icon('download'); label = 'Downloaded <span>· ' + esc(cur.n.file.name) + '</span>'; val = icon('check', 16);
  } else if (cur.kind === 'talk') {
    [ic, label, val] = talkCapsule();
  } else if (cur.kind === 'live') {
    [ic, label, val] = liveCapsule();
  } else if (cur.kind === 'gist') {
    [ic, label, val] = gistCapsule();
  } else if (cur.kind === 'notice' && cur.n.key === 'gist') {
    [ic, label, val] = [icon('gist'), gistSaid(cur.n), icon('chev', 16)];
  } else if (cur.kind === 'cs') {
    [ic, label, val] = csCapsule();
  } else if (cur.kind === 'call') {
    ic = icon(S.mic.muted ? 'micoff' : 'mic'); label = ''; val = '<span data-b="callt"></span>';
  } else if (cur.kind === 'notice' && cur.n.key === 'intro') {
    ic = bugIcon(18, 'hello'); label = esc(cur.n.title); val = icon('chev', 16);
  } else if (cur.kind === 'notice' && cur.n.key === 'news') {
    [ic, label, val] = newsCapsule(cur.n);
  } else if (cur.kind === 'notice' && cur.n.key === 'hint') {
    ic = bugIcon(18, 'curious'); label = esc(cur.n.title); val = icon('info', 16);
  } else if (cur.kind === 'notice' && cur.n.key === 'claude') {
    [ic, label, val] = callCapsule(cur.n);
  } else if (cur.kind === 'notice' && cur.n.key === 'msg' && cur.n.held && S.msgs[0]) {
    ic = msgLogo(S.msgs[0]) || icon('bell'); label = `${esc(cur.n.title)} <span>· ${esc(S.msgs[0].app)}</span>`; val = icon('info', 16);
  } else if (cur.kind === 'notice' && cur.n.key === 'msg' && S.msgs[0]) {
    const m = S.msgs[0], more = S.msgs.length - 1;
    ic = msgLogo(m) || icon('bell'); label = `${esc(m.title || m.app)}${m.body ? ` <span>· ${esc(m.body.split('\n')[0])}</span>` : ''}`;
    val = more > 0 ? `<b class="c-more">+${more}</b>` : icon('info', 16);
  } else if (cur.kind === 'notice' && cur.n.key === 'rest') {
    ic = icon('clock'); label = 'Time to stretch' + (S.day ? ` <span>· ${hmShort(S.day.streak)} at the PC</span>` : ''); val = icon('info', 16);
  } else if (cur.kind === 'notice' && cur.n.key === 'hello') {
    const w = S.weather;
    ic = icon(w ? sky(w.code, w.day)[0] : 'sun'); label = esc(cur.n.title) + (w ? ` <span>· ${sky(w.code, w.day)[1]}</span>` : '');
    val = w ? `<b>${deg(w.t)}</b>` : icon('info', 16);
  } else if (cur.kind === 'notice' && cur.n.key === 'day') {
    ic = icon('chart'); label = esc(cur.n.title); val = S.day ? `<b>${hmShort(S.day.pc)}</b>` : icon('info', 16);
  } else if (cur.kind === 'notice' && cur.n.key === 'free') {
    const g = freeById(cur.n.game) || { store: 'epic', to: 0 };
    ic = `<span class="c-gift">${icon('gift')}</span>`; label = `${cur.n.last ? 'Ending soon' : 'Free'} <span>· ${esc(cur.n.title)}</span>`; val = `<span class="c-gift">${FREE_NAME[g.store]}</span>`;
  } else if (cur.kind === 'notice' && cur.n.key === 'play') {
    const p = S.plays[0] || {};
    ic = icon('gamepad'); label = `Report <span>· ${esc(p.name || '')}</span>`; val = p.fps ? `<b>${p.fps} FPS</b>` : icon('info', 16);
  } else if (cur.kind === 'notice') {
    ic = icon(cur.n.ic); label = esc(cur.n.title); val = icon('info', 16);
  } else if (cur.kind === 'alarm') {
    ic = icon('bell'); label = 'Time\'s up <span>· ' + esc(cur.t.name) + '</span>'; val = icon('check', 16);
  } else if (cur.kind === 'timer') {
    ic = icon(cur.t.end ? (cur.t.focus ? 'focus' : 'timer') : 'pause'); label = esc(cur.t.name); val = '<span data-b="left"></span>';
  } else {
    const m = S.media;
    ic = S.art ? `<img class="c-art" src="${S.art}" alt="">` : icon('note');
    label = esc(m.title) + (m.artist ? ` <span>— ${esc(m.artist)}</span>` : '');
    val = eq(m.playing);
  }
  // Навёл на кнопку капли — капсула называет, что она сделает.
  const hover = S.drop && S.dropHover != null && S.drop.acts[S.dropHover];
  if (hover) label = `<span class="c-hint">${esc(hover.label)}</span>`;
  // Оранжевая точка — микрофоном сейчас кто-то пользуется (как на iPhone).
  const dot = S.mic.app && !S.toast && !(cur && cur.kind === 'call') ? `<i class="micdot ${S.mic.muted ? 'off' : ''}" title="Microphone: ${esc(S.mic.app)}"></i>` : '';
  const talks = !S.toast && cur && cur.kind === 'talk';      // нажал на островок — договорил
  return `<button class="c-main" data-a="${talks ? 'talk-stop' : 'open'}" aria-label="${talks ? 'Finish dictating' : 'Expand the island'}"><span class="c-ic">${ic}</span><span class="c-label">${label}</span><span class="c-val">${val}</span>${dot}</button>`;
}

function bubbleHTML(next) {
  if (!next) return '';
  bubble.style.color = colorOf(next.kind);
  bubble.setAttribute('aria-label', 'Show: ' + nameOf(next));
  return `${iconOf(next, 16)}<svg class="r" width="36" height="36" viewBox="0 0 36 36" aria-hidden="true"><circle cx="18" cy="18" r="17.1" pathLength="100" data-b="bring"/></svg>`;
}

/* --- страницы карточки --- */
function pageAct(cur) {
  if (cur.kind === 'rec') {
    return `
      <div class="row">
        <div class="art rec">${icon('rec', 26)}</div>
        <div class="grow"><div class="title">Screen recording is on</div><div class="sub">${icon(S.rec.audio ? 'volume' : 'mute', 14)}${S.rec.audio ? 'with system sound' : 'no sound'} · the island isn't in the recording</div></div>
        <div class="big" data-b="recft"></div>
      </div>
      <div class="buttons"><button class="cap fill grow rec-stop" data-a="rec-stop" ${S.recBusy ? 'disabled' : ''}>${icon('stop', 16)}${S.recBusy ? 'Saving…' : 'Stop and save'}</button></div>`;
  }
  if (cur.kind === 'dl') {
    const d = cur.d;
    return `
      <div class="row">
        <div class="art">${icon('download', 26)}</div>
        <div class="grow"><div class="title">${esc(d.name || 'Downloading a file')}</div><div class="sub">${icon('down', 14)}<span data-b="dl${d.id}"></span><span class="dot"></span>the browser is downloading to Downloads</div></div>
      </div>
      <div class="track thin dl-go"><i></i></div>
      <div class="buttons"><span class="hint grow">${icon('info', 13)}the browser doesn't say how much is left — only size and speed</span><button class="cap" data-a="dl-folder" data-v="${esc(d.path)}">${icon('folder', 16)}Folder</button></div>`;
  }
  if (cur.kind === 'tel') return telInCard();
  if (cur.kind === 'notice' && cur.n.key === 'tel') return telCard(cur);
  if (cur.kind === 'notice' && cur.n.file) {
    const f = cur.n.file, th = S.thumbs[f.path];
    return `
      <div class="row">
        ${th ? `<img class="art" src="${th}" alt="">` : `<div class="art">${icon(kindOfFile({ name: f.name })[0], 26)}</div>`}
        <div class="grow"><div class="title">${esc(f.name)}</div><div class="sub">${icon('check', 14)}Downloaded<span class="dot"></span>${bytes(f.size)}</div></div>
      </div>
      <div class="buttons">
        <button class="cap fill grow" data-a="dl-open" data-v="${cur.id}">${icon('open', 16)}Open</button>
        <button class="cap" data-a="dl-folder" data-v="${esc(f.path)}">${icon('folder', 16)}Show in folder</button>
        <button class="cap" data-a="dl-shelf" data-v="${cur.id}">${icon('tray', 16)}To Shelf</button>
      </div>`;
  }
  if (cur.kind === 'call') return pageCall();
  if (cur.kind === 'live') return pageLive();
  if (cur.kind === 'talk') return pageTalk();
  if (cur.kind === 'gist') return gistNow();
  if (cur.kind === 'notice' && cur.n.key === 'gist') return gistDone(cur);
  if (cur.kind === 'cs') return pageCs();
  if (cur.kind === 'notice' && cur.n.key === 'msg') return pageMsgs(cur);
  if (cur.kind === 'notice' && cur.n.key === 'claude') return pageCalls();
  if (cur.kind === 'notice' && cur.n.key === 'game-over') return pageGameOver(cur);
  if (cur.kind === 'notice' && cur.n.key === 'hint') return pageHint(cur);
  if (cur.kind === 'notice' && cur.n.key === 'news') return pageNews(cur);
  if (cur.kind === 'notice' && cur.n.key === 'free') return pageFree();
  if (cur.kind === 'notice' && cur.n.key === 'checkup') return pageCheckup();
  if (cur.kind === 'notice' && cur.n.key === 'play') return pagePlay();
  if (cur.kind === 'notice' && cur.n.key === 'eve-first') {
    return `
      <div class="row"><div class="art">${icon('moon', 26)}</div><div class="grow"><div class="title">${esc(cur.n.title)}</div><div class="sub wrap">${esc(cur.n.text)} · the Brightness slider is in Controls</div></div></div>
      <div class="buttons"><button class="cap fill grow" data-a="dismiss" data-v="${cur.id}">${icon('check', 16)}OK</button><button class="cap" data-a="eve-off" data-v="${cur.id}">No need</button><button class="cap" data-a="page" data-v="scenes">${icon('wand', 16)}Scenes</button></div>`;
  }
  if (cur.kind === 'notice' && cur.n.key === 'rest') return pageRest(cur);
  if (cur.kind === 'notice' && cur.n.key === 'update') {
    const going = S.upd.state === 'download' || S.upd.state === 'install' || S.upd.state === 'error';
    return `
      <div class="row">
        <div class="art">${icon('download', 26)}</div>
        <div class="grow"><div class="title">${esc(cur.n.title)}</div><div class="sub wrap">${esc(going ? updStatus() : cur.n.text || '')}</div></div>
      </div>
      ${updBar()}
      <div class="buttons">${updButton(true)}<button class="cap" data-a="dismiss" data-v="${cur.id}" ${S.upd.state === 'install' ? 'disabled' : ''}>Later</button></div>`;
  }
  if (cur.kind === 'notice' && cur.n.key === 'clip-tip' && S.tip) return pageTip(cur);
  if (cur.kind === 'notice' && cur.n.key === 'hello') return pageHello(cur);
  if (cur.kind === 'notice' && cur.n.key === 'day') {
    if (S.mode === 'open' && S.day && store.get('dayOpen', '') !== S.day.date) store.set('dayOpen', S.day.date);
    return pageDay(true) + `<div class="buttons"><button class="cap claude grow" data-a="claude-day" data-v="${cur.id}" title="${TELL_TITLE}">${bugIcon(22, 'happy')}Tell Claude</button>
      <button class="cap" data-a="dismiss" data-v="${cur.id}">${icon('check', 16)}Have a good evening</button><button class="cap" data-a="page" data-v="settings">${icon('gear', 16)}Set up</button></div>`;
  }
  if (cur.kind === 'notice') {
    return `
      <div class="row">
        <div class="art">${icon(cur.n.ic, 26)}</div>
        <div class="grow"><div class="title">${esc(cur.n.title)}</div><div class="sub">${esc(cur.n.text || '')}</div></div>
      </div>
      <div class="buttons"><button class="cap fill grow" data-a="dismiss" data-v="${cur.id}">${icon('check', 16)}Got it</button></div>`;
  }
  if (cur.kind === 'alarm' && cur.t.focus) return pageFocusEnd(cur);
  if (cur.kind === 'alarm') {
    return `
      <div class="row">
        <div class="art">${icon('bell', 26)}</div>
        <div class="grow"><div class="title">Time's up</div><div class="sub">${icon('timer', 14)}${esc(cur.t.name)}</div></div>
      </div>
      <div class="buttons">
        <button class="cap fill grow" data-a="remove" data-v="${cur.id}">${icon('check', 16)}Done</button>
        <button class="cap" data-a="again" data-v="${cur.id}">${icon('plus', 16)}5 more min</button>
      </div>`;
  }
  if (cur.kind === 'timer') {
    const t = cur.t;
    return `
      <div class="row">
        <button class="round tint" data-a="pause" data-v="${t.id}" aria-label="${t.end ? 'Pause' : 'Resume'}">${solid(t.end ? 'pause' : 'play', 20)}</button>
        <button class="round" data-a="more" data-v="${t.id}" aria-label="Add a minute">+1</button>
        <button class="round" data-a="remove" data-v="${t.id}" aria-label="Remove timer">${icon('x')}</button>
        <div class="grow right">
          <div class="sub">${icon(t.end ? 'timer' : 'pause', 14)}<span data-b="until"></span></div>
          <div class="digits" data-b="left"></div>
        </div>
      </div>
      <div class="track thin"><i data-b="tbar"></i></div>`;
  }
  const m = S.media;
  return `
    <div class="row">
      ${S.art ? `<img class="art" src="${S.art}" alt="">` : `<div class="art">${icon('note', 26)}</div>`}
      <div class="grow"><div class="title">${esc(m.title)}</div><div class="sub">${esc(m.artist || 'Unknown artist')}</div></div>
      ${gistButton(m)}${eq(m.playing, true)}
    </div>
    ${S.lyrics ? (S.lyrics.state === 'ok' ? '<div class="lyr" data-b="lyr"><div class="l-side"></div><div class="l-now"></div><div class="l-side"></div></div>' : `<div class="lyr wait"><div class="hint">${icon('text', 13)}looking for lyrics…</div></div>`) : ''}
    ${m.duration_ms ? '<div class="scrub"><span data-b="mpos"></span><div class="seekzone" role="slider" aria-label="Seek"><div class="track"><i data-b="mbar"></i></div></div><span data-b="mleft"></span></div>' : ''}
    <div class="transport">
      <button class="glyph" data-a="m-prev" aria-label="Previous track">${solid('prev', 24)}</button>
      <button class="glyph" data-a="m-toggle" aria-label="${m.playing ? 'Pause' : 'Play'}">${solid(m.playing ? 'pause' : 'play', 30)}</button>
      <button class="glyph" data-a="m-next" aria-label="Next track">${solid('next', 24)}</button>
    </div>
    <div class="vols"><div class="vol slim" title="Volume of the whole computer">${icon(S.audio && S.audio.muted ? 'mute' : 'volume', 17)}${mixPlayer() ? '<small>All</small>' : ''}<input type="range" id="vol" min="0" max="100" value="${S.audio ? S.audio.volume : 50}" aria-label="Volume" ${S.audio || !T ? '' : 'disabled'}><b data-b="vol">${S.audio ? S.audio.volume : '—'}</b></div>${mixPlayerHTML()}</div>`;
}

function pageNew() {
  return `
    <div class="stepper">
      <button class="round" data-a="minus" aria-label="One minute less">${icon('minus')}</button>
      <div class="num"><div class="digits">${S.newMin}</div><small>minutes</small></div>
      <button class="round" data-a="plus" aria-label="One minute more">${icon('plus')}</button>
    </div>
    <div class="presets">${PRESETS.map((n) => `<button class="cap ${n === S.newMin ? 'on' : ''}" data-a="preset" data-v="${n}" aria-label="${n} minutes">${n}</button>`).join('')}</div>
    <div class="buttons">
      <input class="field grow" id="tname" type="text" maxlength="24" placeholder="Name (optional)" autocomplete="off" spellcheck="false" aria-label="Timer name">
      <button class="cap" data-a="focus-start" data-v="new" title="A timer; while it runs, messages wait">${icon('focus', 16)}Focus</button>
      <button class="cap fill" data-a="start">${solid('play', 16)}Start</button>
    </div>`;
}

function dockHTML() {
  const items = S.dock.map((d, i) => {
    const pic = d.type === 'web' ? `<img src="${favicon(d.url)}" alt="">` : d.icon ? `<img src="${d.icon}" alt="">` : `<span class="mono">${esc(d.name.slice(0, 1))}</span>`;
    const on = d.type === 'web' && S.mini.id === d.id;
    return `<button class="app ${on ? 'on' : ''}" data-a="dock" data-v="${i}" aria-label="${esc(d.name)}" title="${esc(d.name)}">${pic}</button>`;
  }).join('');
  return `<div class="dock">
    <button class="app spark ${S.mini.id === 'claude' ? 'on' : ''}" data-a="claude" aria-label="Claude" title="Claude">${bugIcon(26)}</button>
    ${items}
    <button class="app add" data-a="page" data-v="add" aria-label="Pin an app" title="Pin an app">${icon('plus', 20)}</button>
  </div>`;
}

function pageHome() {
  const w = S.weather, s = S.stats;
  const weather = w
    ? `<div class="t-top">${icon(sky(w.code, w.day)[0], 26)}<span class="t-big">${deg(w.t)}</span></div>
       <div class="t-name">${esc(S.city ? S.city.name : '')} · ${sky(w.code, w.day)[1]}</div>
       <div class="t-sub">${w.rainIn != null ? `${icon('drop', 13)}rain or snow in ~${w.rainIn} min` : `${icon('temp', 13)}feels like ${deg(w.feels)}`}</div>`
    : `<div class="t-top">${icon('cloud', 26)}<span class="t-big">—</span></div><div class="t-name">Weather</div><div class="t-sub">${icon('pin', 13)}${S.city ? 'loading…' : 'choose a city'}</div>`;
  const line = (ic, name, key) => `<div class="m-row">${icon(ic, 15)}<span class="m-name">${name}</span><span class="m-bar"><i data-b="${key}bar"></i></span><span class="m-val" data-b="${key}"></span></div>`;
  const pc = s
    ? line('cpu', 'CPU', 'cpu') + line('ram', 'RAM', 'ram') + (s.gpu ? line('gpu', 'GPU', 'gpu') : line('down', 'Network', 'net'))
    : `<div class="t-name">Computer</div><div class="t-sub">${icon('cpu', 13)}gathering data…</div>`;
  const lastImg = S.clipLast === 'image' && S.clipImgs[0];
  const clip = lastImg
    ? `<div class="t-img"><img src="${lastImg.url}" alt=""></div><div class="t-sub">${icon('image', 13)}picture · ${lastImg.w}×${lastImg.h}</div>`
    : S.clips.length
    ? `<div class="t-clip">${esc(S.clips[0].slice(0, 110))}</div><div class="t-sub">${icon('clip', 13)}copied · ${S.clips.length}</div>`
    : `<div class="t-top">${icon('clip', 26)}</div><div class="t-name">Clipboard</div><div class="t-sub">${icon('info', 13)}empty so far</div>`;
  const ai = aiNow();
  return `
    <div class="ask">${icon('search', 17)}<input class="field grow" id="ask" type="text" role="combobox" aria-autocomplete="list" aria-controls="qfiles" aria-expanded="false" placeholder="${S.filesOn ? 'File, app' : 'App'}, “timer 25” · “?” — everything I can do" autocomplete="off" spellcheck="false" aria-label="Search, math, timer or app">
      <button class="cap" data-a="ask-google" title="Enter">${icon('globe', 15)}Google</button>
      <button class="cap" data-a="ask-ai" title="Ctrl+Enter">${icon('spark', 15)}${ai[1]}</button>
      <button class="tab" data-a="ask-next" aria-label="Change AI" title="Change AI: ChatGPT, Gemini, Claude, Duck.ai, Perplexity, Copilot">${icon('restart')}</button></div>
    <button class="calc" data-b="calc" data-a="calc-copy"><i></i><b></b><span></span></button>
    <div class="qapps" data-b="apps"></div>
    <div class="qfiles" id="qfiles" data-b="files" role="listbox" aria-label="Files"></div>
    ${modeHome()}
    ${dockHTML()}`;
}

function pageClip() {
  if (!S.clips.length && !S.clipImgs.length) return `<div class="row"><div class="art">${icon('clip', 26)}</div><div class="grow"><div class="title">Clipboard</div><div class="sub wrap">Copy text or a picture anywhere — it shows up here. The history lives only until Saar closes.</div></div></div>`;
  const imgs = clipImgsHTML();
  const clear = `<button class="cap small" data-a="clip-clear">${icon('trash', 14)}Clear</button>`;
  if (!S.clips.length) return `${imgs}<div class="buttons"><span class="hint grow">${icon('info', 13)}Click a picture to copy it again · the arrow saves it as a file</span>${clear}</div>`;
  const q = S.clipQuery.trim().toLowerCase();
  const items = S.clips.map((text, i) => ({ text, i })).filter((c) => !q || c.text.toLowerCase().includes(q))
    .map((c) => `<button class="clipitem" data-a="clip" data-v="${c.i}">${icon(S.copied === c.i ? 'check' : /^https?:\/\//.test(c.text) ? 'globe' : 'clip', 15)}<span>${esc(c.text.slice(0, 160))}</span></button>`).join('');
  return `${imgs}<input class="field" id="clipq" type="text" placeholder="Search history" value="${esc(S.clipQuery)}" autocomplete="off" spellcheck="false" aria-label="Search clipboard history" style="width:100%;margin-bottom:6px">
    <div class="scroll">${items || `<div class="hint pad">${icon('info', 13)}Nothing found</div>`}</div>
    <div class="buttons"><span class="hint grow">${icon('info', 13)}Click to copy again</span>${clear}</div>`;
}

// Преобразования текста: всё считается на месте, без интернета.
const LAY_EN = "`qwertyuiop[]asdfghjkl;'zxcvbnm,./~QWERTYUIOP{}ASDFGHJKL:\"ZXCVBNM<>?";
const LAY_RU = 'ёйцукенгшщзхъфывапролджэячсмитьбю.ЁЙЦУКЕНГШЩЗХЪФЫВАПРОЛДЖЭЯЧСМИТЬБЮ,';
const TRANSLIT = { а: 'a', б: 'b', в: 'v', г: 'g', д: 'd', е: 'e', ё: 'yo', ж: 'zh', з: 'z', и: 'i', й: 'y', к: 'k', л: 'l', м: 'm', н: 'n', о: 'o', п: 'p', р: 'r', с: 's', т: 't', у: 'u', ф: 'f', х: 'kh', ц: 'ts', ч: 'ch', ш: 'sh', щ: 'shch', ъ: '', ы: 'y', ь: '', э: 'e', ю: 'yu', я: 'ya', і: 'i', ї: 'yi', є: 'ye', ґ: 'g' };
const TEXT_OPS = [
  ['Layout', (t) => { const ru = (t.match(/[а-яё]/gi) || []).length, en = (t.match(/[a-z]/gi) || []).length; const [from, to] = ru >= en ? [LAY_RU, LAY_EN] : [LAY_EN, LAY_RU]; return [...t].map((c) => { const k = from.indexOf(c); return k >= 0 ? to[k] : c; }).join(''); }],
  ['UPPERCASE', (t) => t.toUpperCase()],
  ['lowercase', (t) => t.toLowerCase()],
  ['Title Case', (t) => t.toLowerCase().replace(/(^|[\s\-«"(])(\p{L})/gu, (m, a, b) => a + b.toUpperCase())],
  ['Sentence case', (t) => t.toLowerCase().replace(/(^|[.!?…]\s+|\n)(\p{L})/gu, (m, a, b) => a + b.toUpperCase())],
  ['Transliterate', (t) => [...t].map((c) => { const l = c.toLowerCase(); if (!(l in TRANSLIT)) return c; const r = TRANSLIT[l]; return c === l ? r : r.charAt(0).toUpperCase() + r.slice(1); }).join('')],
  ['Remove line breaks', (t) => t.replace(/\s*\n+\s*/g, ' ').trim()],
  ['Extra spaces', (t) => t.replace(/[ \t]+/g, ' ').replace(/ ?\n ?/g, '\n').replace(/\n{3,}/g, '\n\n').trim()],
  ['Pretty JSON', (t) => JSON.stringify(JSON.parse(t), null, 2)],
  ['Compact JSON', (t) => JSON.stringify(JSON.parse(t))],
  ['→ Base64', (t) => btoa(String.fromCharCode(...new TextEncoder().encode(t)))],
  ['Base64 →', (t) => new TextDecoder().decode(Uint8Array.from(atob(t.trim()), (c) => c.charCodeAt(0)))],
];
function textStats() {
  const t = S.text;
  return `${[...t].length} chars · ${(t.trim().match(/\S+/g) || []).length} words · ${t ? t.split('\n').length : 0} lines`;
}
function pageText() {
  return `<textarea class="field area short" id="text" placeholder="Paste or type text, then pick an action" spellcheck="false" aria-label="Text">${esc(S.text)}</textarea>
    <div class="ops">${TEXT_OPS.map((op, i) => `<button class="cap" data-a="text-op" data-v="${i}">${esc(op[0])}</button>`).join('')}</div>
    <div class="buttons"><span class="hint grow">${icon(S.textDone ? 'check' : 'text', 13)}<span data-b="textstats">${esc(S.textDone || textStats())}</span></span>
      <button class="cap small" data-a="translate">${icon('translate', 14)}Translate</button><button class="cap small" data-a="text-paste">${icon('clip', 14)}From clipboard</button><button class="cap small" data-a="text-copy">${icon('check', 14)}Copy</button></div>`;
}

// Яркость мониторов по кабелю (DDC/CI). Встроенный экран ноутбука и мониторы без DDC/CI сюда не попадают.
const GENERIC_SCREEN = /generic|pnp|универсальн|стандартн/i;
const screenName = (m, i) => (m.name && !GENERIC_SCREEN.test(m.name) ? m.name : `Monitor ${i + 1}`);
function screensHTML() {
  if (S.screens == null) return `<div class="hint pad">${icon('sun', 13)}asking the monitors…</div>`;
  if (!S.screens.length) return `<div class="hint pad wrap">${icon('info', 13)}The monitor doesn't respond over its cable (DDC/CI): use the buttons on it. DDC/CI can sometimes be turned on in the monitor's own menu</div>`;
  const many = S.screens.length > 1;
  return S.screens.map((m, i) => `<div class="vol bri-row ${many ? 'many' : ''}">${icon('sun', 18)}${many ? `<small>${esc(screenName(m, i))}</small>` : ''}<input type="range" class="bri" data-i="${i}" min="0" max="100" value="${m.percent}" aria-label="Brightness: ${esc(screenName(m, i))}"><b data-b="bri${i}">${m.percent}</b></div>`).join('');
}
function loadScreens(then) {
  if (!T || isDemo) { S.screens = isDemo ? (S.screens || [{ index: 0, name: 'Generic PnP Monitor', percent: 70 }]) : []; render(); if (then) then(); return; }
  invoke('screens_get').then((l) => { S.screens = l || []; }).catch(() => { S.screens = []; }).finally(() => { render(); if (then) then(); });
}
// Ползунок шлёт часто — монитору уходит последнее значение (Saar сам отбрасывает промежуточные).
let briTimer = 0;
function setBrightness(i, v) {
  const m = S.screens && S.screens[i]; if (!m) return;
  eveManual();
  m.percent = v;
  const b = $(`[data-b="bri${i}"]`); if (b) b.textContent = String(v);
  clearTimeout(briTimer);
  briTimer = setTimeout(() => invoke('screen_set', { index: m.index, percent: v }), 90);
}
function brightnessAll(v) {
  eveManual();
  const go = () => {
    if (!S.screens || !S.screens.length) { toast('sun', 'Brightness', 'the monitor doesn\'t respond', null); return; }
    S.screens.forEach((m) => { m.percent = v; invoke('screen_set', { index: m.index, percent: v }); });
    toast('sun', 'Brightness', v + '%', v / 100);
  };
  if (S.screens == null) loadScreens(go); else go();
}

function pageControl() {
  const a = S.audio, ask = S.confirm;
  const power = [['lock', 'lock', 'Lock'], ['sleep', 'moon', 'Sleep'], ['restart', 'restart', 'Restart'], ['shutdown', 'power', 'Shut down']]
    .map(([id, ic, name]) => `<button class="tile small ${ask === id ? 'ask' : ''}" data-a="power" data-v="${id}">${icon(ic, 20)}<span>${ask === id ? 'Click again' : name}</span></button>`).join('');
  const outs = S.outs == null ? `<div class="hint pad">${icon('volume', 13)}looking for devices…</div>`
    : !S.outs.length ? `<div class="hint pad">${icon('info', 13)}No sound output devices</div>`
    : S.outs.map((o) => { const [title, sub] = outName(o.name); return `<button class="out ${o.default ? 'on' : ''}" data-a="out" data-v="${esc(o.id)}">${icon(outIcon(o.name), 18)}<span class="grow"><b>${esc(title)}</b>${sub ? `<small>${esc(sub)}</small>` : ''}</span>${o.default ? icon('check', 16) : ''}</button>`; }).join('');
  const P = S.periph;
  const devs = P && P.devices.length ? P.devices.map(devCard).join('')
    : `<div class="dev empty">${icon('mouse', 22)}<span>${esc(P ? P.note || 'No Logitech devices found' : 'Looking for the mouse…')}</span><small>The charge is read straight from the Lightspeed receiver — no G HUB needed</small></div>`;
  return `
    <div class="ctl-grid">
      <div>
        <div class="sect first">${icon('volume', 13)}Sound</div>
        <div class="vol">${icon(a && a.muted ? 'mute' : 'volume', 18)}<input type="range" id="vol" min="0" max="100" value="${a ? a.volume : 50}" aria-label="Volume" ${a ? '' : 'disabled'}><b data-b="vol">${a ? a.volume : '—'}</b></div>
        <div class="outs">${outs}</div>
      </div>
      <div>
        <div class="sect first">${icon('mouse', 13)}Devices<span class="grow"></span><button class="tab" data-a="periph-refresh" aria-label="Refresh charge" title="Refresh charge">${icon('restart')}</button></div>
        ${devs}
        <div class="sect">${icon('sun', 13)}Brightness</div>
        ${screensHTML()}
      </div>
    </div>
    ${mixHTML()}
    ${linksHTML()}
    <div class="sect">${icon('power', 13)}Power<span class="grow"></span><span class="hint">${icon('info', 13)}sleep, restart and shutdown need a second click</span></div>
    <div class="tiles four power-row">${power}</div>`;
}

// Подпись к «Движению»: что сейчас в Windows и что выбрано здесь (motion.js).
function motionSub() {
  const on = Motion.on();
  if (Motion.windowsOff()) return on ? 'animations are off in Windows, but Saar moves anyway' : '“Animation effects” are off in Windows, so Saar stands still · turn on to make it move';
  return on ? 'same as Windows: animations are on' : 'turned off here: Saar stands still, though animations are on in Windows';
}
// Включить или выключить обе клавиши перевода; занятую другой программой Windows не отдаст.
function trKeys() {
  invoke('tr_hotkeys', { on: S.trKey }).then((ok) => { [S.trHot, S.liveHot] = ok || [false, false]; render(); }).catch(() => {});
}
function pageSettings() {
  const key = (k) => `<kbd>${k}</kbd>`;
  return `
    <div class="set upd">${icon('download', 18)}<span class="grow">Saar ${esc(S.version)}<small>${esc(updStatus())}${S.ownMb ? ` · uses ${S.ownMb} MB of memory${S.mini.id ? ' including the site window' : ''}${S.idle.calm ? `, ${S.idle.calm[0]} when idle` : ''}` : ''}</small></span><button class="cap small" data-a="page" data-v="news">${icon('spark', 14)}What's new</button>${updButton(false)}${updBar()}</div>
    <div class="set">${icon('power', 18)}<span class="grow">Start with Windows</span><button class="switch ${S.auto ? 'on' : ''}" data-a="auto" role="switch" aria-checked="${!!S.auto}" aria-label="Start with Windows"><i></i></button></div>
    ${introSets()}
    <div class="set">${icon('keyboard', 18)}<span class="grow">Hide or show the island<small>or with the mouse wheel over the island: up to hide, down to expand</small></span>${key('Ctrl')}${key('Shift')}${key('Space')}</div>
    <div class="set">${bugIcon(20)}<span class="grow">Open or close Claude<small>${talkReady() ? 'hold and talk, and your question lands in the chat · holding your buddy works too' : 'with dictation it works by voice too: hold the keys or your buddy and talk'}</small></span>${key('Ctrl')}${key('Alt')}${key('Space')}</div>
    ${callsSet()}
    <div class="set">${icon('search', 18)}<span class="grow">Quick bar: search, math, timer, translation, apps, “claude …”<small>${S.quickHot === false ? 'Alt + Space is taken by another app (for example, PowerToys Run)' : 'opens Home with the cursor in the bar · Esc to close'}</small></span>${key('Alt')}${key('Space')}</div>
    <div class="set">${icon('translate', 18)}<span class="grow">Screen translation: select text and the translation appears next to it<small>${!S.trKey ? 'the shortcut is off · translate from Screen or with the word “translate” in the bar' : S.trHot === false ? 'Ctrl + Alt + T is taken by another app · translate from Screen or with the word “translate” in the bar' : 'works in borderless games too · Enter to copy, Esc to close'}</small></span>${key('Ctrl')}${key('Alt')}${key('T')}<button class="switch ${S.trKey ? 'on' : ''}" data-a="tr-key" role="switch" aria-checked="${S.trKey}" aria-label="Screen translation shortcut"><i></i></button></div>
    ${filesSet()}
    ${talkSet()}
    ${wordsSet()}
    ${readSet()}
    <div class="set">${icon('clip', 18)}<span class="grow">Drop with actions<small>copied, captured, downloaded — buttons appear next to the island: translate, Claude, to note, to Shelf; amounts in my currency (button on the right)</small></span><button class="cap small" data-a="home-cur" aria-label="My currency: change" title="My currency: copied amounts are converted into it">${homeCur()} ${CUR_SIGN[homeCur()] || ''}</button><button class="switch ${S.tips ? 'on' : ''}" data-a="tips" role="switch" aria-checked="${S.tips}" aria-label="Drop with actions"><i></i></button></div>
    <div class="set">${icon('sunrise', 18)}<span class="grow">Morning: weather, reminders and mouse charge<small>when you first turn the PC on that day, quietly in the capsule</small></span><button class="switch ${S.helloOn ? 'on' : ''}" data-a="hello-on" role="switch" aria-checked="${S.helloOn}" aria-label="Morning summary"><i></i></button></div>
    <div class="set">${icon('chart', 18)}<span class="grow">Evening: your day in numbers<small>${S.dayOff ? 'counting is off — turn it on in Today' : 'time at the PC, in games and with music · counted only on this PC'}</small></span><button class="cap small" data-a="eve-at" aria-label="When to show the summary">${icon('clock', 14)}${S.eveAt}:00</button><button class="switch ${S.eveOn ? 'on' : ''}" data-a="eve-on" role="switch" aria-checked="${S.eveOn}" aria-label="Evening summary"><i></i></button></div>
    <div class="set">${icon('clock', 18)}<span class="grow">Breaks: your buddy reminds you to stretch<small>${S.breakOn ? `after ${hm(S.breakEvery * 60)} at the computer without a break · quiet in games, calls and movies` : 'off'}</small></span><button class="cap small" data-a="break-every" aria-label="How soon to remind">${icon('timer', 14)}${hmShort(S.breakEvery * 60)}</button><button class="switch ${S.breakOn ? 'on' : ''}" data-a="break-on" role="switch" aria-checked="${S.breakOn}" aria-label="Remind about breaks"><i></i></button></div>
    <div class="set">${icon('gift', 18)}<span class="grow">Game giveaways: say what became free<small>${S.freeOn ? 'Epic and Steam · quietly, once for each · silent while you play' : 'off — I don\'t ask the stores'}</small></span><button class="cap small" data-a="page" data-v="free">${icon('chev', 14)}Open</button><button class="switch ${S.freeOn ? 'on' : ''}" data-a="free-on" role="switch" aria-checked="${S.freeOn}" aria-label="Game giveaways"><i></i></button></div>
    ${nySet('below, in the “Motion” row')}
    <div class="set">${icon('bell', 18)}<span class="grow">Chat messages in the island<small>${esc(msgSub())}${S.msgMute.length ? ` · hidden apps: ${S.msgMute.length}` : ''}</small></span>${S.msgMute.length ? '<button class="cap small" data-a="msg-unmute">Show all</button>' : ''}${S.msgOn && S.msgAccess === 'denied' ? `<button class="cap small" data-a="msg-settings">${icon('gear', 14)}Settings</button>` : ''}<button class="switch ${S.msgOn ? 'on' : ''}" data-a="msg-on" role="switch" aria-checked="${S.msgOn}" aria-label="Chat messages"><i></i></button></div>
    ${coachSet()}
    ${modesSet()}
    <div class="set">${icon('wand', 18)}<span class="grow">Scenes: game, evening, focus, call<small>what Saar does by itself — turn each on or off</small></span><button class="cap small" data-a="page" data-v="scenes">${icon('chev', 14)}Open</button></div>
    <div class="set">${bugIcon(20, 'curious')}<span class="grow">Buddy's tips<small>at most once a day — a feature you haven't used yet; never repeats what you know</small></span><button class="switch ${S.hintsOn ? 'on' : ''}" data-a="hints" role="switch" aria-checked="${S.hintsOn}" aria-label="Buddy's tips"><i></i></button></div>
    <div class="set">${icon('drop', 18)}<span class="grow">Motion: liquid shapes, spring, dancing to music<small>${motionSub()}</small></span><button class="switch ${Motion.on() ? 'on' : ''}" data-a="motion" role="switch" aria-checked="${Motion.on()}" aria-label="Island motion"><i></i></button></div>
    ${reportSet()}
    <div class="buttons"><span class="grow"></span><button class="cap small" data-a="quit">${icon('x', 14)}Quit Saar</button></div>`;
}


function pageWeather() {
  const w = S.weather;
  if (!w) return `<div class="row"><div class="art">${icon('cloud', 26)}</div><div class="grow"><div class="title">Weather</div><div class="sub">${weatherBusy ? 'Checking the weather…' : 'No data — check the internet or the city'}</div></div></div>
    <div class="buttons"><button class="cap grow" data-a="page" data-v="city">${icon('pin', 16)}Choose a city</button></div>`;
  const [ic, word] = sky(w.code, w.day);
  const today = w.days[0] || { min: w.t, max: w.t };
  // Ближайшие часы: линия температуры, над ней цифры, под ней небо и вероятность осадков.
  const hs = w.hours.slice(0, 8), lo = Math.min(...hs.map((h) => h.t)), hi = Math.max(...hs.map((h) => h.t));
  const yOf = (t) => 30 + (1 - (hi > lo ? (t - lo) / (hi - lo) : 0.5)) * 26;
  const line = hs.map((h, i) => `${(i + 0.5) * 100},${yOf(h.t).toFixed(1)}`).join(' ');
  const hours = `<div class="wx-hours">
      <svg viewBox="0 0 ${hs.length * 100} 64" preserveAspectRatio="none" aria-hidden="true"><polygon points="50,64 ${line} ${hs.length * 100 - 50},64"/><polyline points="${line}"/></svg>
      ${hs.map((h, i) => `<div class="wx-h" style="--y:${yOf(h.t).toFixed(1)}px"><b>${deg(h.t)}</b><i></i><span class="wx-sky">${icon(sky(h.code, h.day)[0], 17)}</span><span>${i ? hourText(h.h) : 'now'}</span><small>${h.pp >= 20 ? icon('drop', 10) + h.pp + '%' : ''}</small></div>`).join('')}
    </div>`;
  // Неделя: полоска показывает, где диапазон дня лежит внутри диапазона всей недели.
  const ds = w.days.slice(0, 7), wlo = Math.min(...ds.map((d) => d.min)), whi = Math.max(...ds.map((d) => d.max)), span = whi - wlo || 1;
  const days = ds.map((d, i) => `<div class="wx-d ${i ? '' : 'now'}"><span>${new Date(d.d).toLocaleDateString('en-US', { weekday: 'short' })}</span>${icon(sky(d.code)[0], 16)}<em>${deg(d.min)}</em><u><i style="left:${((d.min - wlo) / span * 100).toFixed(1)}%;right:${((whi - d.max) / span * 100).toFixed(1)}%"></i></u><b>${deg(d.max)}</b></div>`).join('');
  const uv = w.uv == null ? '—' : Math.round(w.uv) + (w.uv < 3 ? ' · low' : w.uv < 6 ? ' · moderate' : w.uv < 8 ? ' · high' : ' · dangerous');
  const fact = (icn, label, value) => `<div class="wx-f"><span>${icon(icn, 13)}${label}</span><b>${value}</b></div>`;
  const soon = w.rainIn != null ? `<span class="wx-soon wet">${icon(w.t <= 0 ? 'snow' : 'rain', 14)}${w.t <= 0 ? 'snow' : 'rain'} in ~${w.rainIn} min</span>` : `<span class="wx-soon">${icon('check', 14)}no rain in the next hour</span>`;
  return `
    <div class="wx-hero">
      <div class="wx-now">${icon(ic, 40)}<b>${deg(w.t)}</b></div>
      <div class="grow"><div class="title">${word.charAt(0).toUpperCase() + word.slice(1)}</div>
        <div class="sub">${icon('temp', 14)}feels like ${deg(w.feels)}<span class="dot"></span>${icon('up', 13)}${deg(today.max)}<span class="wx-low">${icon('down', 13)}${deg(today.min)}</span></div>
        ${soon}</div>
      <button class="cap small" data-a="page" data-v="city" aria-label="Change city">${icon('pin', 14)}${esc(S.city.name)}</button>
    </div>
    <div class="wx-grid">
      <div>
        ${hours}
        <div class="wx-facts">
          ${fact('wind', 'Wind', UNITS.mph ? Math.round(w.wind * 2.237) + ' mph' : Math.round(w.wind) + ' m/s')}
          ${fact('drop', 'Humidity', w.hum != null ? Math.round(w.hum) + '%' : '—')}
          ${fact('gauge', 'Pressure', w.press == null ? '—' : UNITS.f ? (w.press * 0.02953).toFixed(2) + ' inHg' : EN ? Math.round(w.press) + ' hPa' : Math.round(w.press * 0.75006) + ' mm')}
          ${fact('sun', 'UV index', uv)}
          ${fact('rain', 'Precipitation', w.rain == null ? '—' : UNITS.f ? (w.rain / 25.4).toFixed(2) + ' in' : w.rain.toFixed(1) + ' mm')}
          ${fact('sunrise', 'Sun', w.rise && w.set ? [w.rise, w.set].map((t) => clock(new Date(t)).replace(/ [AP]M/, '')).join('–') : '—')}
        </div>
      </div>
      <div class="wx-week"><div class="wx-cap">${icon('calendar', 13)}Week<span class="grow"></span>min · max</div>${days}</div>
    </div>`;
}

function pageCity() {
  return `
    <div class="row"><div class="art">${icon('pin', 26)}</div><div class="grow"><div class="title">City for weather</div><div class="sub">${S.cityError ? esc(S.cityError) : 'Type a name and click Save'}</div></div></div>
    <div class="buttons">
      <input class="field grow" id="city" type="text" placeholder="For example, London" value="${esc(S.city ? S.city.name : '')}" autocomplete="off" spellcheck="false" aria-label="City name">
      <button class="cap fill" data-a="city-save">${icon('check', 16)}Save</button>
    </div>`;
}

function spark(values, color) {
  if (values.length < 2) return '';
  const pts = values.map((v, i) => `${(i / 59 * 100).toFixed(1)},${(22 - clamp(v / 100) * 20).toFixed(1)}`).join(' ');
  return `<polyline points="${pts}" fill="none" stroke="${color}" stroke-width="1.5" stroke-linejoin="round" stroke-linecap="round" vector-effect="non-scaling-stroke"/>`;
}
function pagePc() {
  const s = S.stats;
  if (!s) return `<div class="row"><div class="art">${icon('cpu', 26)}</div><div class="grow"><div class="title">Computer</div><div class="sub">Gathering data…</div></div></div>`;
  const row = (ic, name, key, extra) => `<div class="p-row">${icon(ic, 18)}<div class="p-main"><div class="p-head"><span>${name}</span><b data-b="${key}"></b></div><div class="track"><i data-b="${key}bar"></i></div>${extra || ''}</div></div>`;
  return `
    <div class="p-chart"><svg viewBox="0 0 100 24" preserveAspectRatio="none" data-b="chart" aria-hidden="true"></svg><span>${icon('cpu', 13)}CPU${s.gpu ? ` <i></i>${icon('gpu', 13)}GPU` : ''} · last 2 minutes</span></div>
    ${row('cpu', 'Processor', 'cpu')}
    ${row('ram', 'Memory', 'ram', '<small data-b="ramgb"></small>')}
    ${s.gpu ? row('gpu', esc(s.gpu.name || 'Graphics card'), 'gpu', '<small data-b="gpuinfo"></small>') : ''}
    ${S.power && S.power.has_battery ? `<div class="p-net">${icon(S.power.plugged ? 'bolt' : 'battery', 16)}<span>Battery</span><b>${S.power.percent}%</b><span>${S.power.plugged ? '· charging' : '· on battery'}</span></div>` : ''}
    <div class="p-net">${icon('down', 16)}<span>Download</span><b data-b="netdown"></b><span class="dot"></span>${icon('upload', 16)}<span>Upload</span><b data-b="netup"></b></div>
    ${cleanHTML()}`;
}

function pageAdd() {
  const pinned = (key) => S.dock.some((d) => (d.path || d.id) === key);
  const mark = (on) => `<span class="tick ${on ? 'on' : ''}">${on ? icon('check', 14) : icon('plus', 14)}</span>`;
  const apps = S.running === null ? `<div class="hint pad">${icon('grid', 13)}Looking at what's open…</div>`
    : !S.running.length ? `<div class="hint pad">${icon('info', 13)}Open the app you need — it will show up here</div>`
    : S.running.map((a, i) => `<button class="pick" data-a="pin-app" data-v="${i}">${a.icon ? `<img src="${a.icon}" alt="">` : `<span class="mono">${esc(a.name.slice(0, 1))}</span>`}<span>${esc(a.name)}</span>${mark(pinned(a.path))}</button>`).join('');
  const webs = WEB_PRESETS.map((w, i) => `<button class="pick" data-a="pin-web" data-v="${i}"><img src="${favicon(w.url)}" alt=""><span>${esc(w.name)}</span>${mark(pinned(w.id))}</button>`).join('');
  const custom = S.dock.filter((d) => d.type === 'web' && !WEB_PRESETS.some((w) => w.id === d.id))
    .map((d) => `<button class="pick" data-a="unpin" data-v="${esc(d.id)}"><img src="${favicon(d.url)}" alt=""><span>${esc(d.name)}</span>${mark(true)}</button>`).join('');
  return `
    <div class="scroll">
      <div class="sec">${icon('grid', 13)}Open apps</div>${apps}
      <div class="sec">${icon('globe', 13)}Services in a mini window</div>${webs}${custom}
    </div>
    <div class="buttons">
      <input class="field grow" id="url" type="text" placeholder="Your own site: example.com" autocomplete="off" spellcheck="false" aria-label="Site address">
      <button class="cap" data-a="pin-url">${icon('plus', 16)}Add</button>
    </div>`;
}

function cardHTML(list, cur, page) {
  if (introHere(cur, page)) return introCard();
  const body = page === 'act' ? pageAct(cur) : page === 'new' ? pageNew() : page === 'weather' ? pageWeather()
    : page === 'city' ? pageCity() : page === 'pc' ? pagePc() : page === 'add' ? pageAdd()
    : page === 'clip' ? pageClip() : page === 'shelf' ? pageShelf() : page === 'note' ? pageNote() : page === 'settings' ? pageSettings()
    : page === 'ai' ? pageAi() : page === 'screen' ? pageScreen() : page === 'game' ? pageGame() : page === 'text' ? pageText() : page === 'control' ? pageControl()
    : page === 'day' ? pageDay(false) + dayFoot() : page === 'qr' ? pageQr() : page === 'scenes' ? pageScenes() : page === 'fresh' ? pageFresh() : page === 'free' ? pageFree() : page === 'ny' ? pageNy() : page === 'phone' ? pagePhone()
    : page === 'places' ? pagePlaces() : page === 'checkup' ? pageCheckup() : page === 'play' ? pagePlay() : page === 'report' ? pageReport() : page === 'talk' ? pageTalk() : page === 'gist' ? pageGist() : page === 'subs' ? pageSubs() : page === 'cs' ? pageCs() : page === 'news' ? pageNews() : pageHome();
  // Вкладки сверху: пять дел с подписями и шестерёнка «Настроек»; под ними — подвкладки этого дела.
  const as = page === 'ny' ? page : PAGE_AS[page] || page, grp = groupOf(page);      // у «Нового года» горит своя кнопка справа
  const updDot = S.upd.target && S.upd.state !== 'latest';   // новая версия ждёт в «Настройках»
  const pageV = (v) => (v === 'weather' && !S.city && T ? 'city' : v);
  const nav = GROUPS.map(([g, ic, label, pages]) => `<button class="nt ${grp && grp[0] === g ? 'on' : ''}" data-a="page" data-v="${pageV(pages[0][0])}">${icon(ic, 21)}<span>${label}</span></button>`).join('')
    + `<button class="nt gear ${as === 'settings' ? 'on' : ''}" data-a="page" data-v="settings" aria-label="Settings" title="Settings">${icon('gear', 22)}${updDot ? '<i class="nt-dot" aria-label="Update available"></i>' : ''}</button>`;
  const count = (v) => { const n = v === 'clip' ? S.clips.length + S.clipImgs.length : v === 'shelf' ? S.shelf.length : 0; return n ? `<small>${n}</small>` : v === 'phone' && telOn() ? '<i class="teldot on"></i>' : ''; };
  const sub = grp && grp[0] === 'home' && as === 'home' ? modeBar() : grp && grp[3].length > 1 ? `<div class="subnav" data-g="${grp[0]}">${grp[3].map(([v, ic, label]) => `<button class="st ${as === v ? 'on' : ''}" data-a="page" data-v="${pageV(v)}">${icon(ic, 15)}<span>${label}</span>${count(v)}</button>`).join('')}${grp[0] === 'home' ? nyPill() : ''}</div>` : '';
  const tabs = list.filter((a) => a.kind !== 'talk').map((a) => `<button class="tab ${page === 'act' && cur && a.id === cur.id ? 'on' : ''}" style="--tab:${colorOf(a.kind)}" data-a="tab" data-v="${a.id}" aria-label="${esc(nameOf(a))}">${iconOf(a)}</button>`).join('');
  const plus = `<button class="tab ${page === 'new' ? 'on' : ''}" style="--tab:var(--timer)" data-a="page" data-v="new" aria-label="New timer">${icon('timer')}<sup>+</sup></button>`;
  const player = page === 'act' && cur && cur.kind === 'media' ? `<button class="cap small" data-a="m-open">${icon('open', 14)}Player</button>` : '';
  return `<div class="nav">${nav}</div>${sub}<div class="body" data-page="${page}">${body}</div><div class="foot">${tabs}${plus}${talkFoot(page) || csFoot(page) || '<span class="grow"></span>'}${player}<button class="cap small" data-a="collapse">${icon('up', 14)}Collapse</button><button class="tab" data-a="hide" aria-label="Hide the island completely" title="Hide completely — bring back: wheel down at the screen edge or Ctrl+Shift+Space">${icon('eyeoff')}</button></div>`;
}

// Меняющиеся цифры и полоски — без пересборки разметки, чтобы не терять нажатия.
function update(list = stack(), cur = topOf(list)) {
  const set = (key, text) => document.querySelectorAll(`[data-b="${key}"]`).forEach((el) => { if (el.textContent !== text) el.textContent = text; });
  const width = (key, p) => document.querySelectorAll(`[data-b="${key}"]`).forEach((el) => { el.style.width = `${clamp(p) * 100}%`; el.classList.toggle('hot', p >= 0.9); });
  set('now', clock(new Date()));
  if (S.rec) set('recft', fmt(Date.now() - S.rec.at));
  if (S.ckTrial) set('ckleft', String(ckLeft()));
  if (callNow()) set('callt', fmt(Date.now() - (S.callAt || Date.now())));
  gameBar(true);
  if (!S.textDone) set('textstats', textStats());
  if (S.audio) set('vol', String(S.audio.volume));
  if (cur && cur.kind === 'timer') {
    const t = cur.t;
    set('left', fmt(leftOf(t)));
    set('until', (t.end ? `until ${clock(new Date(t.end))}` : 'paused') + (/^(?:Таймер на|Timer for) /.test(t.name) ? '' : ` · ${t.name}`));
    width('tbar', progressOf(cur));
  } else if (cur && cur.kind === 'media' && S.media && S.media.duration_ms) {
    const m = S.media;
    set('mpos', fmt(m.position_ms)); set('mleft', '−' + fmt(m.duration_ms - m.position_ms));
    width('mbar', progressOf(cur));
  }
  const s = S.stats;
  if (s && S.mode === 'open') {
    set('cpu', s.cpu + '%'); width('cpubar', s.cpu / 100);
    set('ram', s.ram + '%'); width('rambar', s.ram / 100);
    set('ramgb', `${s.ram_used_gb.toFixed(1)} of ${Math.round(s.ram_total_gb)} GB`);
    if (s.gpu) {
      set('gpu', s.gpu.load + '%'); width('gpubar', s.gpu.load / 100);
      set('gpuinfo', `${s.gpu.temp}° · memory ${s.gpu.vram}%`);
    }
    set('net', speed(s.down)); width('netbar', Math.min(1, s.down / 12.5e6));
    set('netdown', speed(s.down)); set('netup', speed(s.up));
    const chart = $('[data-b="chart"]');
    if (chart) chart.innerHTML = spark(S.cpuHist, 'var(--system)') + (s.gpu ? spark(S.gpuHist, 'var(--media-base)') : '');
  }
  nyUpdate(set);
  telUpdate(set, width);
  mdUpdate(set, width);
  talkUpdate(set);
  S.dls.forEach((d) => set('dl' + d.id, `${bytes(d.size)} · ${speed(d.speed)}`));
  // Загрузка: сколько осталось, неизвестно — по контуру бежит огонёк.
  const spin = !!(cur && cur.kind === 'dl' && !S.toast && S.kind !== 'mini');
  if (spin !== ring.classList.contains('spin')) { ring.classList.toggle('spin', spin); if (spin) Beat.wake(); else ring.style.strokeDashoffset = ''; }
  // Зовут к раунду — вокруг слов идёт закупка: видно, успеваешь ли.
  const p = S.kind === 'cs' ? csShare() : S.toast || S.kind === 'mini' ? 0 : clamp(progressOf(cur));
  ringMove(spin ? 0 : p);
  ring.style.strokeDasharray = spin ? '' : `${p * 100} 100`;
  ring.style.opacity = spin || p > 0.012 ? 1 : 0;
  const b = $('[data-b="bring"]');
  if (b) b.style.strokeDasharray = `${clamp(progressOf(S.side)) * 100} 100`;
}

// На сколько пикселей сдвинулся контур капсулы: медленному переход не нужен, а сменилась задача — пусть перетечёт (style.css, #ring).
let ringAt = 0;
function ringMove(p) {
  const px = Math.abs(p - ringAt) * 600;      // контур капсулы — около 600 px
  ringAt = p;
  const move = px > 12 ? 'sweep' : px > 1.5 ? 'quick' : '';
  if (ring.dataset.move !== move) ring.dataset.move = move;
}

/* ---------- размеры и область нажатий ---------- */
// Страница длиннее окна прокручивается внутри карточки: у .body появляется класс tall и предел высоты.
// Мерим по scrollHeight, не снимая предела, — иначе каждая подгонка сбрасывала бы прокрутку.
let tallNoted = '';
// Низ длинной страницы мягко гаснет, пока ниже есть что прокрутить (класс end — дошли до конца).
const scrollEnd = (b) => b.classList.toggle('end', !b.classList.contains('tall') || b.scrollTop + b.clientHeight >= b.scrollHeight - 2);
document.addEventListener('scroll', (e) => {
  if (!(e.target.classList && e.target.classList.contains('tall'))) return;
  scrollEnd(e.target);
  mapSoon();      // после прокрутки кнопки в других местах
}, true);
function fitCard() {
  const body = card.querySelector('.body');
  if (!body) return;
  const room = CARD_MAX - (card.offsetHeight - body.offsetHeight);   // минус вкладки, низ и поля
  const tall = body.scrollHeight > room + 1;
  body.classList.toggle('tall', tall);
  const mh = tall ? room + 'px' : '';
  if (body.style.maxHeight !== mh) body.style.maxHeight = mh;
  scrollEnd(body);
  const note = tall ? `${S.page} ${body.scrollHeight}>${room}` : '';
  if (note !== tallNoted) { tallNoted = note; if (note) invoke('note', { text: 'card tall ' + note }); }
}
let rectTimer, lastArea = 0;
function layout(list = stack()) {
  let w, h, rect;
  const hasDrop = S.mode === 'compact' && !!S.drop;
  const hasBubble = S.mode === 'compact' && !!S.side && !S.toast && !hasDrop && S.kind !== 'call';
  const hasBuddy = S.mode === 'compact';
  if (S.mode === 'open') {
    fitCard();
    w = CARD_W; h = card.offsetHeight;
    island.style.width = w + 'px'; island.style.height = h + 'px';
    rect = [(WIN_W - w) / 2, 0, w, TOP + h];
  } else if (S.mode === 'hidden') {
    island.style.width = ''; island.style.height = '';
    rect = S.game ? [0, 0, 0, 0] : [(WIN_W - 120) / 2, 0, 120, 16];      // в игре клики проходят насквозь
  } else {
    w = S.kind === 'idle' && nyEve() ? WIDTH.idleNy : S.kind === 'idle' && S.weather ? WIDTH.idleWeather : S.kind === 'notice' && callFresh() ? WIDTH.claude : S.toast && S.toast.w ? S.toast.w : S.kind === 'talk' && S.talk.text ? WIDTH.talking : S.kind === 'talk' && S.talk.ask ? WIDTH.asking : WIDTH[S.kind] || WIDTH.idle;
    // Слева — значок Claude, справа — кружок задачи или капля с действиями; вся группа остаётся по центру.
    // Зазор 11 px: при меньшем «жидкий» фильтр склеивает соседей и в покое.
    const dw = droplet.offsetWidth, right = hasDrop ? 11 + dw : hasBubble ? 47 : 0;
    // Жучка держат — он остаётся под пальцем, а капсула растёт от него вправо, до края окна.
    const held = Number.isFinite(askAt);
    if (held) w = Math.min(w, WIN_W / 2 - right - 58 - askAt);
    island.style.width = w + 'px'; island.style.height = ''; island.style.setProperty('--w', w);
    const shift = held ? askAt + 47 + w / 2 : (47 - right) / 2;
    island.style.marginLeft = shift + 'px';
    // Кружки и капля «вытекают» из краёв капсулы: скрытые сидят внутри её края, видимые — рядом.
    bubble.style.transform = `translateX(${hasBubble ? w / 2 + 11 + shift : w / 2 - 34 + shift}px)`;
    droplet.style.transform = `translateX(${hasDrop ? w / 2 + 11 + shift : w / 2 + shift - Math.max(36, dw / 2 + 8)}px)`;
    buddy.style.transform = `translateX(${shift - w / 2 - 47}px)`;
    rect = [(WIN_W - w) / 2 + shift - 53, 0, w + 59 + right, TOP + 36 + 6];
  }
  if (S.mode !== 'compact') {
    island.style.marginLeft = '';
    // Карточка и полоска втягивают кружки в себя.
    bubble.style.transform = 'translateX(-18px)'; buddy.style.transform = 'translateX(-18px)'; droplet.style.transform = 'translateX(-18px)';
  }
  document.documentElement.classList.toggle('game', S.game && S.mode === 'hidden');
  syncBar();
  $('#g-buddy').classList.toggle('lit', S.mini.id === 'claude' && S.mode === 'compact');
  flow();
  bubble.classList.toggle('on', hasBubble);
  droplet.classList.toggle('on', hasDrop);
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
  if ((mode === 'open') !== (S.mode === 'open')) invoke('stats_watch', { on: mode === 'open' });
  island.dataset.from = S.mode;
  introMode(S.mode, mode);
  S.mode = mode;
  if (mode !== 'compact') { S.toast = null; S.drop = null; S.dropHover = null; }
  if (mode !== 'open') { S.page = null; typing(false); tipDone(); filesClose(); plClose(); if (S.gist) S.gistView = null; }
  else invoke('island_up');
  island.dataset.mode = mode;
  gooMode(mode);
  cardRest();
  render();
  lyricRun();
  Beat.wake();
  invoke('note', { text: `mode=${mode} kind=${S.kind}` });
}
Beat.rest(() => S.mode === 'hidden' || S.unseen);      // островок спрятан — жучку не для кого моргать
// Фильм или созвон на весь экран: окна нет на экране вовсе. Время, таймеры и сообщения идут, рисование стоит.
listen('unseen', (e) => { S.unseen = !!e.payload; invoke('note', { text: 'unseen=' + S.unseen }); danceCheck(); flow(); Beat.wake(); gistBack(); });
// Карточка свернулась и погасла — её содержимое (картинки буфера, миниатюры полки, бегущие полоски) больше не держим.
let restTimer;
function cardRest() {
  clearTimeout(restTimer);
  if (S.mode !== 'open') restTimer = setTimeout(() => { card.textContent = ''; }, 500);
}
// keep — страницу открыла строка Alt+Пробел: клавиатура остаётся у Saar, закроет страницу Esc или другое окно.
function go(page, keep) {
  S.page = page; S.cityError = '';
  if (page === 'add' && !T) { render(); return; }
  if (page === 'game') { S.procs = null; setTimeout(loadProcs, 0); loadPm(); csLoad(); }
  if (page === 'checkup') used('checkup');
  if (page === 'play') { used('play'); loadPm(); }
  if (/^(?:game|checkup|play)$/.test(page) && Date.now() - ckAt > (page === 'checkup' ? 20e3 : 10 * 60e3)) ckLoad(page);
  if (page === 'report') reportLoad();
  if (page === 'control') { mixOpen(); loadOuts(); invoke('peripherals_refresh'); loadRadios(); loadScreens(); }
  if (page === 'pc') loadClean();
  if (page === 'free') { used('free'); if (T && Date.now() - Math.max(S.free.at, freeAskAt) > 20 * 60e3) loadFree('page'); }
  if (page === 'phone') telEnter();
  if (page === 'cs') { S.csErr = ''; csLoad(); }
  if (page === 'gist' && S.gists) gistsLoad();      // конспекты — обычные файлы: их могли удалить или вернуть и без Saar
  if (page === 'places') { S.pl.msg = S.pl.fresh = null; setTimeout(plLook, 0); } else plClose();
  if (page === 'weather' && !(S.weather && Date.now() - S.weather.stamp < 20 * 60e3)) loadWeather();
  if (page === 'day') { loadDays(); if (S.day) store.set('dayOpen', S.day.date); }
  if (page === 'scenes') { duckLoad(); used('scenes'); loadScreens(); }
  if (page !== 'note') S.noteRename = null;
  if (page !== 'home') filesClose();
  if (page === 'shelf') { S.shelfMsg = S.dropping ? null : S.shelfMsg; setTimeout(() => shelfRefresh(), 0); }
  if (page !== 'shelf') S.shelfSel = [];
  S.remError = false;
  if (page === 'settings') { S.ownMb = 0; if (T) invoke('own_size').then(ownSize).catch(() => {}); readLoad(); invoke('autostart', { on: null }).then((on) => { S.auto = !!on; render(); }); invoke('quick_hotkey').then((ok) => { S.quickHot = !!ok; render(); }).catch(() => {}); }
  if (page === 'add') { S.running = null; invoke('running_apps').then((apps) => { S.running = apps || []; render(); }); }
  // Перешёл мышью на страницу без полей — строка Alt+Пробел закончилась, и её «ушёл в другое окно» карточку уже не свернёт.
  if (!keep && !['city', 'add', 'note', 'new', 'clip', 'text', 'home', 'ai', 'report', 'places'].includes(page)) { quickSession = false; typing(false); }
  S.clipQuery = ''; S.textDone = ''; S.confirm = null;
  S.copied = -1;
  render();
  invoke('note', { text: `page=${page}` });
}

/* ---------- ввод с клавиатуры ---------- */
// Обычно окно островка не забирает фокус у программы, в которой работаешь.
// Пока курсор стоит в поле ввода — забирает, потом отдаёт обратно.
let typingOn = false;
function typing(on) {
  if (on === typingOn) return;
  typingOn = on;
  invoke('typing', { on });
  if (!on && document.activeElement && document.activeElement.blur) document.activeElement.blur();
}
document.addEventListener('pointerdown', (e) => {
  if (e.target.closest('input, textarea')) typing(true);
});
document.addEventListener('input', (e) => {
  if (e.target.id === 'ask') askShow();
  if (e.target.id === 'plnew') S.pl.name = e.target.value;
  if (e.target.id === 'plsite') S.pl.site = e.target.value;
  if (e.target.id === 'report') S.report = e.target.value;
  if (e.target.id === 'aiq') { S.aiq = e.target.value; store.set('aiq', S.aiq); }
  if (e.target.id === 'note') { const n = curNote(); n.text = e.target.value; saveNotes(); }
  if (e.target.id === 'clipq') { S.clipQuery = e.target.value; render(); }
  if (e.target.id === 'text') { S.text = e.target.value; store.set('text', S.text); S.textDone = ''; update(); }
  if (e.target.id === 'vol') { const v = Number(e.target.value); if (S.audio) S.audio.volume = v; volSetAt = Date.now(); invoke('set_volume', { percent: v }); update(); }
  if (e.target.classList && e.target.classList.contains('mixr')) mixSet(e.target.dataset.k, Number(e.target.value));
  if (e.target.classList && e.target.classList.contains('bri')) setBrightness(Number(e.target.dataset.i), Number(e.target.value));
});
document.addEventListener('keydown', (e) => {
  if (e.key === 'Enter' && e.target.id === 'tname') actions.start();
  if (e.key === 'Enter' && e.target.id === 'remind') actions['rem-add']();
  if (e.key === 'Enter' && e.target.id === 'todo') actions['todo-add']();
  if (e.key === 'Enter' && e.target.id === 'ntitle') e.target.blur();
  if (e.key === 'Enter' && e.target.id === 'city') actions['city-save']();
  if (e.target.id === 'ask' && /^Arrow(?:Down|Up)$/.test(e.key) && filesStep(e.key === 'ArrowDown' ? 1 : -1)) e.preventDefault();
  if (e.key === 'Enter' && e.target.id === 'ask') { if (e.shiftKey && filesPicked()) return fileReveal(filesPicked()); if (!e.ctrlKey && quickRun()) return; ask(e.ctrlKey ? 'ai' : 'google'); }
  if (e.key === 'Enter' && e.target.id === 'url') actions['pin-url']();
  if (e.key === 'Enter' && e.target.id === 'plnew') actions['place-save']();
  if (e.key === 'Enter' && e.target.id === 'plsite') actions['place-site'](S.pl.edit);
  if (e.key === 'Enter' && e.target.id === 'plname') e.target.blur();
  if (e.key === 'Escape') { typing(false); setMode('compact'); }
});

// Название вкладки заметки: ушёл из поля — сохранилось.
document.addEventListener('focusout', (e) => {
  if (e.target.id === 'plname') return plRename(e.target);
  if (e.target.id !== 'ntitle') return;
  const n = S.notes.find((x) => x.id === S.noteRename);
  if (n) { const t = e.target.value.trim(); n.title = t && t !== noteTitle({ ...n, title: '' }) ? t.slice(0, 24) : ''; saveNotes(); }
  S.noteRename = null; render();
});

// Картинка не загрузилась (нет сети, у сайта нет значка) — показать нейтральный значок.
document.addEventListener('error', (e) => {
  const el = e.target;
  if (el && el.tagName === 'IMG' && !el.dataset.failed) { el.dataset.failed = '1'; el.outerHTML = `<span class="mono">${icon('globe', 16)}</span>`; }
}, true);

/* ---------- действия ---------- */
function cycle(step) {
  const list = stack();
  if (list.length < 2) return;
  const i = Math.max(0, list.findIndex((a) => a.id === (topOf(list) || {}).id));
  S.current = list[(i + step + list.length) % list.length].id; S.page = null;
  render();
}
function openMini(app) {
  if (!T) S.mini = S.mini.id === app.id ? { id: null, title: null, full: false } : { id: app.id, title: app.name, full: false };   // просмотр в браузере
  invoke('mini_toggle', { id: app.id, url: app.url, title: app.name });
  if (S.mode === 'open') setMode('compact');
  render();
}
function saveDock() { store.set('dock', S.dock); }
function togglePin(item) {
  const key = item.path || item.id;
  const i = S.dock.findIndex((d) => (d.path || d.id) === key);
  if (i >= 0) S.dock.splice(i, 1); else if (S.dock.length < 13) S.dock.push(item);
  saveDock(); render();
}
const actions = {
  ...LIVE_ACTS,
  ...HEAR_ACTS,
  ...CS_ACTS,
  ...COACH_ACTS,
  ...PLACE_ACTS,
  ...INTRO_ACTS,
  ...NEWS_ACTS,
  ...MODE_ACTS,
  ...TALK_ACTS,
  ...REPLY_ACTS,
  ...GIST_ACTS,
  'rec-start': () => {
    if (S.rec || S.recBusy) return;
    if (!T) { S.rec = { at: Date.now(), audio: S.recAudio }; S.current = 'rec'; setMode('compact'); return; }
    S.recBusy = true; render();
    invoke('rec_start', { audio: S.recAudio }).then(() => setMode('compact'))
      .catch((e) => { S.recBusy = false; S.recLast = { ok: false, error: String(e) }; render(); });
  },
  'rec-stop': () => {
    if (!S.rec || S.recBusy) return;
    if (!T) { S.recLast = { ok: true, secs: (Date.now() - S.rec.at) / 1000, size: 12.4e6, path: 'C:\\Users\\me\\Videos\\Saar\\Saar 2026-12-19 18-40-02.mp4', audio: S.rec.audio }; S.rec = null; S.current = null; render(); return; }
    S.recBusy = true; render();
    invoke('rec_stop');
  },
  'rec-audio': () => { S.recAudio = !S.recAudio; store.set('recAudio', S.recAudio); render(); },
  'rec-open': () => { if (S.recLast && S.recLast.path) { invoke('launch_app', { path: S.recLast.path }); setMode('compact'); } },
  'rec-folder': () => { if (S.recLast && S.recLast.path) invoke('shelf_reveal', { path: S.recLast.path }); },
  'rec-shelf': () => { if (S.recLast && S.recLast.path) { shelfAdd([S.recLast.path], 'rec'); go('shelf'); } },
  'note-tab': (v) => {
    if (S.noteCur === v || (!S.noteCur && S.notes[0] && S.notes[0].id === v)) {
      S.noteRename = v; render();
      setTimeout(() => { const el = $('#ntitle'); if (el) { typing(true); el.focus(); el.select(); } }, 30);
      return;
    }
    S.noteCur = v; S.noteRename = null; S.confirm = null; saveNotes(); render();
  },
  'note-new': (v) => {
    const n = { id: 'n' + Date.now().toString(36), kind: v === 'list' ? 'list' : 'text', title: '', text: '', items: [] };
    S.notes.push(n); S.noteCur = n.id; S.confirm = null; saveNotes(); render();
    setTimeout(() => { const el = $(n.kind === 'list' ? '#todo' : '#note'); if (el) { typing(true); el.focus(); } }, 60);
  },
  'note-del': () => {
    if (S.confirm !== 'note-del') { S.confirm = 'note-del'; render(); setTimeout(() => { if (S.confirm === 'note-del') { S.confirm = null; render(); } }, 4000); return; }
    S.confirm = null;
    const cur = curNote(), i = S.notes.indexOf(cur);
    S.notes.splice(i, 1);
    if (!S.notes.length) S.notes.push({ id: 'n' + Date.now().toString(36), kind: 'text', title: '', text: '', items: [] });
    S.noteCur = S.notes[Math.max(0, i - 1)].id; saveNotes(); render();
  },
  'todo-add': () => {
    const el = $('#todo'), text = el ? el.value.trim() : '';
    if (!text) return;
    const n = curNote();
    n.items.push({ id: 't' + Date.now().toString(36) + Math.random().toString(36).slice(2, 5), text: text.slice(0, 200), done: false });
    saveNotes(); render();
    setTimeout(() => { const f = $('#todo'); if (f) { f.value = ''; typing(true); f.focus(); } }, 20);
  },
  'todo-tick': (v) => { const i = curNote().items.find((x) => x.id === v); if (i) { i.done = !i.done; saveNotes(); if (i.done) markDone('todo', true); render(); } },
  'todo-del': (v) => { const n = curNote(); n.items = n.items.filter((x) => x.id !== v); saveNotes(); render(); },
  'todo-clear': () => { const n = curNote(); n.items = n.items.filter((x) => !x.done); saveNotes(); render(); },
  clean: (v) => {
    const key = 'clean:' + v;
    if (S.confirm !== key) { S.confirm = key; render(); setTimeout(() => { if (S.confirm === key) { S.confirm = null; render(); } }, 4000); return; }
    S.confirm = null;
    if (!T || isDemo) { S.cleanMsg = 'nothing is deleted in preview'; render(); return; }
    S.cleanMsg = 'cleaning…'; render();
    invoke('clean', { what: v }).then((r) => {
      S.cleanMsg = r.dry ? `test: ${bytes(r.freed)} would be freed`
        : v === 'bin' ? (r.ok ? `Recycle Bin is empty · freed ${bytes(r.freed)}` : 'Windows didn\'t let me empty the Recycle Bin')
        : `freed ${bytes(r.freed)}${r.skipped ? ` · ${r.skipped} in use by apps — skipped` : ''}`;
      loadClean();
      setTimeout(() => { S.cleanMsg = ''; render(); }, 7000);
    });
  },
  'clean-scan': () => loadClean(),
  'cimg-copy': (v) => {
    if (!T) { cimgSay(v, 'copied'); return; }
    invoke('clip_image_copy', { id: v }).then((ok) => cimgSay(v, ok ? 'copied again' : 'didn\'t work'));
  },
  'cimg-mark': (v) => markOpen(v),
  'cimg-pin': (v) => pinClip(v),
  'pins-close': () => { invoke('pins_close'); if (!T) { S.pins = 0; render(); } },
  'cimg-save': (v) => {
    if (!T) { cimgSay(v, 'saved'); return; }
    invoke('clip_image_save', { id: v }).then((path) => cimgSay(v, path ? 'saved to Pictures' : 'not saved'));
  },
  'cimg-shelf': (v) => {
    if (!T) { cimgSay(v, 'on the Shelf'); return; }
    invoke('clip_image_save', { id: v }).then((path) => { if (!path) return cimgSay(v, 'not saved'); shelfAdd([path], 'clip-image'); cimgSay(v, 'on the Shelf'); });
  },
  radio: (v) => {
    const r = S.radios, key = v === 'bluetooth' ? 'bluetooth' : 'wifi';
    if (!r || r[key] == null) return;
    const want = !r[key];
    r[key] = want; render();
    if (!T || isDemo) return;
    invoke('set_radio', { kind: key, on: want }).then((done) => {
      if (done === false) { r[key] = !want; S.radioDenied = true; render(); return; }
      setTimeout(loadRadios, 900); setTimeout(loadRadios, 3500);
    });
  },
  'open-uri': (v) => { invoke('launch_app', { path: v }); setMode('compact'); },
  'shelf-paste': () => {
    if (!T || isDemo) { shelfSay('the clipboard is empty in preview', 'info'); return; }
    invoke('shelf_paste').then((paths) => shelfAdd(paths, 'paste'));
  },
  'shelf-copy': (v) => {
    const paths = shelfPaths(v);
    if (!paths.length) return;
    if (!T) { shelfSay(`${files(paths.length)} copied — paste with Ctrl+V`, 'copy'); return; }
    invoke('shelf_copy', { paths }).then((ok) => shelfSay(ok ? `${files(paths.length)} copied — paste with Ctrl+V` : 'clipboard is busy — try again', ok ? 'copy' : 'info'));
  },
  'shelf-reveal': (v) => { const f = S.shelf[+v]; if (f) invoke('shelf_reveal', { path: f.path }).then((ok) => { if (ok === false) shelfSay('file not found', 'info'); }); },
  'shelf-open': (v) => { const f = S.shelf[+v]; if (f) { invoke('launch_app', { path: f.path }); setMode('compact'); } },
  'shelf-remove': (v) => {
    const f = S.shelf[+v];
    if (!f) return;
    S.shelf.splice(+v, 1); S.shelfSel = S.shelfSel.filter((p) => p !== f.path);
    saveShelf(); render();
  },
  'shelf-item': (v) => {
    const f = S.shelf[+v];
    if (!f || f.missing) return;
    S.shelfSel = S.shelfSel.includes(f.path) ? S.shelfSel.filter((p) => p !== f.path) : [...S.shelfSel, f.path];
    render();
  },
  'shelf-unsel': () => { S.shelfSel = []; render(); },
  'shelf-grab': () => shelfSay(`drag this button into a folder or chat — it moves ${S.shelfSel.length ? 'the selected ones' : 'all files'}`, 'grip'),
  'shelf-clear': () => {
    if (S.confirm !== 'shelf-clear') { S.confirm = 'shelf-clear'; render(); setTimeout(() => { if (S.confirm === 'shelf-clear') { S.confirm = null; render(); } }, 4000); return; }
    S.confirm = null; S.shelf = []; S.shelfSel = []; saveShelf();
    shelfSay('the Shelf is empty — the files themselves are where they were', 'check');
  },
  open: () => openCard('click'),
  // Кнопка капли: капля уходит, действие выполняется.
  drop: (v) => {
    const a = S.drop && S.drop.acts.find((x) => x.id === v);
    if (!a) return;
    invoke('note', { text: `drop tap ${S.drop.key} ${a.id}` });
    S.fresh = null;      // уже сделал — карточка «только что» больше не нужна
    dropOff(); render();
    a.run();
  },
  hide: () => setMode('hidden'),
  collapse: () => setMode('compact'),
  'ask-google': () => ask('google'),
  'calc-copy': () => { if (!quickRun()) calcCopy(); },
  'file-open': (v) => { const f = S.files && S.files.list[+v]; if (f && Date.now() - shelfDragEnd > 400 && !S.dragOut) fileOpen(f); },
  'file-reveal': (v) => { const f = S.files && S.files.list[+v]; if (f) fileReveal(f); },
  'file-shelf': (v) => { const f = S.files && S.files.list[+v]; if (f) { used('files'); shelfAdd([f.path], 'quick').then(filesShow); } },
  'files-on': () => { S.filesOn = !S.filesOn; store.set('filesOn', S.filesOn); if (!S.filesOn) filesClose(); render(); },
  'quick-app': (v) => { const a = (S.apps || []).find((x) => x.id === v); if (a) launchStart(a); },
  'tip-tr': async () => {
    const t = S.tip; if (!t || t.busy) return;
    t.busy = true; t.failed = false; t.out = ''; render();
    try { const [out] = await translate(t.src); t.out = out; } catch (e) { t.out = 'Translation failed: ' + trWhy(e); t.failed = true; }
    t.busy = false; render(); invoke('note', { text: 'tip translated ' + !t.failed });
  },
  'tip-gt': () => { const t = S.tip; if (t && t.src) invoke('mini_open', { id: 'gtranslate', url: gtranslateUrl(t.src), title: 'Google Translate' }); },
  'snip-again': () => {
    const r = S.snip; if (!r || !r.text) return;
    ownCopy = r.text;
    invoke('copy_text', { text: r.text }).then((ok) => { r.copied = ok; toast(ok ? 'check' : 'info', ok ? 'Copied' : 'Clipboard is busy', ok ? 'copied' : 'try again'); lastSig = ''; render(); });
  },
  'snip-tr-copy': () => { if (S.snip && S.snip.out) { ownCopy = S.snip.out; invoke('copy_text', { text: S.snip.out }); toast('check', 'Copied', 'translation copied'); } },
  'snip-gt': () => { if (S.snip && S.snip.text) invoke('mini_open', { id: 'gtranslate', url: gtranslateUrl(S.snip.text), title: 'Google Translate' }); },
  'tr-key': () => { S.trKey = !S.trKey; store.set('trKey', S.trKey); trKeys(); render(); },
  'qr-copy': () => { if (!S.qr) return; ownCopy = S.qr.url; invoke('copy_text', { text: S.qr.url }); S.qrCopied = true; render(); },
  // Раздачи: страница игры — в Steam, если он стоит (там он уже вошёл), иначе в браузере.
  'ny-on': () => { NY.set(!NY.on()); invoke('note', { text: `ny on=${NY.on()}` }); if (!NY.on() && S.page === 'ny') go('home'); },
  'ny-salute': () => { S.nySaw = true; store.set('nySaw', true); setMode('compact'); toast('spark', NY.left() > 0 ? 'Happy holidays!' : 'Happy New Year!', String(NY.year())); salute(); },
  'free-get': (v) => { const g = freeById(v); if (!g) return; invoke('note', { text: `free open ${g.app || g.url}` }); invoke('launch_app', { path: g.app || g.url }); freeGone(v); setMode('compact'); render(); },
  'free-web': (v) => { const g = freeById(v); if (!g) return; invoke('launch_app', { path: g.url }); freeGone(v); setMode('compact'); render(); },
  'free-skip': (v) => { freeGone(v); render(); },
  'free-refresh': () => loadFree('page'),
  'free-on': () => { S.freeOn = !S.freeOn; store.set('freeOn', S.freeOn); if (S.freeOn) loadFree('page'); render(); },
  'tel-grant': () => telGrant(),
  'tel-try': () => telOpen(),
  'tel-more': () => { S.telMore = !S.telMore; telSince = Date.now(); render(); if (S.telMore) telOpen(); },
  'tel-close': () => telClose(),
  'tel-link': () => { if (S.tel.link) copyOwn(S.tel.link, 'link for your phone'); },
  'tel-open': (v) => {
    const g = S.telGot[+v];
    if (!g) return;
    if (g.kind === 'text') { copyOwn(g.text); setMode('compact'); return; }
    if (telRisky(g)) actions['dl-folder'](g.path); else invoke('launch_app', { path: g.path });
    setMode('compact');
  },
  'tel-one': (v) => { const n = S.notices.find((x) => x.id === v); if (!n) return; invoke('launch_app', { path: n.tel[0].path }); actions.dismiss(v); },
  'tel-copy': (v) => { const n = S.notices.find((x) => x.id === v); if (!n) return; actions.dismiss(v); telCopy(n.tel); },
  'tel-folder': () => { const g = S.telGot.find((x) => x.path); if (g) invoke('shelf_reveal', { path: g.path }); setMode('compact'); },
  'tel-clip': () => { if (S.clipLast === 'image' && S.clipImgs[0]) cimgTo('tel', S.clipImgs[0].id); else if (S.clips[0]) telGive(S.clips[0]); render(); },
  'tel-untext': (v) => { S.telTexts = S.telTexts.filter((_, i) => i !== +v); telSync(); render(); },
  'qr-open': () => { if (!S.qr) return; invoke('launch_app', { path: S.qr.url }); setMode('compact'); },
  'tip-copy': (v) => { const t = S.tip; const text = t && (v === 'out' ? t.out : t[v]); if (!text) return; ownCopy = text; invoke('copy_text', { text }); S.tipCopied = v; render(); },
  tips: () => { S.tips = !S.tips; store.set('tips', S.tips); render(); },
  motion: () => {
    const v = !Motion.on();
    Motion.set(v === !Motion.windowsOff() ? null : v, persist);
    invoke('note', { text: `motion on=${Motion.on()} windows-off=${Motion.windowsOff()} chosen=${Motion.chosen()}` });
    render();
  },
  'hello-on': () => { S.helloOn = !S.helloOn; store.set('helloOn', S.helloOn); render(); },
  'eve-on': () => { S.eveOn = !S.eveOn; store.set('eveOn', S.eveOn); render(); },
  'eve-at': () => { const at = [20, 21, 22, 23]; S.eveAt = at[(at.indexOf(S.eveAt) + 1) % at.length]; store.set('eveAt', S.eveAt); render(); },
  'day-track': () => { const on = S.dayOff; S.dayOff = !on; if (S.day) S.day.off = !on; invoke('day_track', { on }); render(); },
  'day-clear': () => {
    if (S.confirm !== 'day-clear') { S.confirm = 'day-clear'; render(); setTimeout(() => { if (S.confirm === 'day-clear') { S.confirm = null; render(); } }, 4000); return; }
    S.confirm = null; invoke('day_clear');
    S.days = []; if (S.day) S.day = { ...S.day, pc: 0, game: 0, music: 0, first: '', last: '' };
    render();
  },
  'home-cur': () => { S.homeCur = MY_CURS[(MY_CURS.indexOf(homeCur()) + 1) % MY_CURS.length]; store.set('homeCur', S.homeCur); render(); },
  'ai-open': (v) => { const ai = AIS.find((a) => a[0] === v); if (ai) aiOpen(ai, S.aiq.trim()); },
  'ai-out': () => { S.aiOut = S.aiOut === 'browser' ? 'mini' : 'browser'; store.set('aiOut', S.aiOut); render(); },
  'aiq-paste': () => { if (S.clips[0] != null) { S.aiq = S.clips[0]; store.set('aiq', S.aiq); const el = $('#aiq'); if (el) el.value = S.aiq; } },
  'ask-ai': () => ask('ai'),
  'ask-next': () => { const typed = ($('#ask') || {}).value || ''; S.ai = AIS[(AIS.indexOf(aiNow()) + 1) % AIS.length][0]; store.set('ai', S.ai); render(); const el = $('#ask'); if (el) el.value = typed; },
  'game-toggle': () => { S.gameOn = !S.gameOn; store.set('game', S.gameOn); invoke('game_mode', { on: S.gameOn }); render(); },
  'bar-side': (v) => setBarSide(v),
  'bar-mode': (v) => setBarMode(v),
  'bar-reset': (v) => { delete S.barSides[v]; store.set('barSides', S.barSides); invoke('note', { text: `bar reset exe=${v}` }); syncBar(); render(); },
  'fps-toggle': () => { S.fpsOn = !S.fpsOn; store.set('fpsOn', S.fpsOn); invoke('fps_enable', { on: S.fpsOn }); if (!S.fpsOn) S.fps = null; barText = ''; gameBar(); render(); },
  'perf-grant': () => pmGrant(),
  'perf-toggle': () => { const want = !S.perf; invoke('power_plan', { high: want }).then((ok) => { if (ok || !T) { S.perf = want; S.perfFail = false; } else S.perfFail = true; render(); }); },
  'proc-refresh': () => loadProcs(),
  out: (v) => {
    const o = (S.outs || []).find((x) => x.id === v);
    if (!o || o.default) return;
    S.outs = S.outs.map((x) => ({ ...x, default: x.id === v })); render();      // отмечаем сразу, не дожидаясь Windows
    invoke('set_audio_output', { id: v }).then((ok) => { if (ok === false) toast('info', 'Couldn\'t switch the sound', '', null); setTimeout(loadOuts, 600); });
  },
  'periph-refresh': () => { invoke('peripherals_refresh'); toast('mouse', 'Checking the charge', '', null); },
  'proc-close': (v) => {
    const key = 'close:' + v;
    if (S.confirm !== key) { S.confirm = key; render(); setTimeout(() => { if (S.confirm === key) { S.confirm = null; render(); } }, 4000); return; }
    S.confirm = null; invoke('close_app', { name: v }).then(() => setTimeout(loadProcs, 400));
  },
  'rem-add': () => {
    const el = $('#remind'), r = el && parseReminder(el.value);
    if (!r) { S.remError = !!(el && el.value.trim()); render(); return; }
    used('remind');
    S.reminders.push(r); store.set('reminders', S.reminders); S.remError = false; el.value = ''; render();
  },
  'rem-del': (v) => { S.reminders = S.reminders.filter((r) => r.id !== v); store.set('reminders', S.reminders); render(); },
  snip: (v) => { setMode('compact'); invoke('snip_start', { mode: v }); if (!T) { S.snip = v === 'color' ? { kind: v, ok: true, text: '#F0A07C' } : v === 'tr' ? { kind: v, ok: true, text: 'The quick brown fox jumps over the lazy dog.', out: 'Der schnelle braune Fuchs springt über den faulen Hund.', to: 'ru' } : v === 'text' || v === 'qr' ? { kind: v, ok: true, text: v === 'qr' ? 'https://github.com/LGF5411/Saar' : 'Sample of recognized text. The second line from the screen.' } : { kind: v, ok: true, path: 'C:\\Users\\me\\Pictures\\Saar\\Saar 2026-12-18 21-50-05.png', w: 1920, h: 1080 }; S.page = 'screen'; setMode('open'); } },
  'snip-open': () => { if (S.snip && S.snip.path) invoke('launch_app', { path: S.snip.path }); },
  'snip-folder': () => { if (S.snip && S.snip.path) invoke('launch_app', { path: S.snip.path.replace(/[\\/][^\\/]*$/, '') }); },
  'snip-link': () => { if (S.snip && isLink(S.snip.text)) invoke('launch_app', { path: S.snip.text.trim() }); },
  'snip-to-text': () => { if (S.snip) { S.text = S.snip.text; store.set('text', S.text); go('text'); } },
  'snip-translate': () => { if (S.snip) { S.text = S.snip.text; store.set('text', S.text); go('text'); translateText(); } },
  translate: () => translateText(),
  next: () => cycle(1),
  page: (v) => go(v === 'home' ? (topOf() ? 'home' : null) : v),
  tab: (v) => { S.current = v; S.page = null; typing(false); render(); },
  minus: () => { S.newMin = Math.max(1, S.newMin - 1); render(); },
  plus: () => { S.newMin = Math.min(180, S.newMin + 1); render(); },
  preset: (v) => { S.newMin = Number(v); render(); },
  start: () => { const el = $('#tname'); addTimer(S.newMin, el && el.value.trim()); typing(false); render(); },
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
    const was = S.timers.find((x) => x.id === v);
    if (was && was.done) { petMood = 'proud'; petUntil = Date.now() + 2400; }
    S.timers = S.timers.filter((x) => x.id !== v); saveTimers();
    if (S.current === v) S.current = null;
    if (!stack().length) setMode('compact');
    render();
  },
  dismiss: (v) => {
    S.notices = S.notices.filter((n) => n.id !== v);
    if (S.current === v) S.current = null;
    setMode('compact'); render();
  },
  // Загрузки: открыть файл, показать в папке, положить на полку.
  'dl-open': (v) => { const n = S.notices.find((x) => x.id === v); if (!n || !n.file) return; invoke('launch_app', { path: n.file.path }); actions.dismiss(v); },
  'dl-folder': (v) => { if (v) invoke('shelf_reveal', { path: v }); setMode('compact'); },
  'dl-shelf': (v) => { const n = S.notices.find((x) => x.id === v); if (!n || !n.file) return; actions.dismiss(v); shelfAdd([n.file.path], 'download'); },
  // Сообщения: открыть программу, прочитано, не показывать эту программу, включить в «Настройках».
  'msg-open': (v) => { const m = S.msgs.find((x) => String(x.id) === String(v)); if (m) invoke('toast_open', { aumid: m.aumid }); setMode('compact'); },
  'msg-read': (v) => { S.msgs = []; actions.dismiss(v); },
  'msg-mute': (v) => {
    if (!v) return;
    S.msgMute = [...new Set([...S.msgMute, v])]; store.set('msgMute', S.msgMute);
    S.msgs = S.msgs.filter((m) => m.aumid !== v);
    if (!S.msgs.length) S.notices = S.notices.filter((n) => n.key !== 'msg');
    setMode('compact'); render();
  },
  'msg-unmute': () => { S.msgMute = []; store.set('msgMute', []); render(); },
  'msg-on': () => msgEnable(!S.msgOn),
  'calls-on': () => callsEnable(!S.callsOn),
  'call-open': (v) => callOpen(v),
  'call-read': () => { callsSeen(() => true); setMode('compact'); },
  'msg-settings': () => invoke('launch_app', { path: 'ms-settings:privacy-notifications' }),
  // Сценарии (Система → Сценарии).
  scene: (v) => {
    if (!(v in S.sc)) return;
    S.sc[v] = !S.sc[v]; saveScenes();
    invoke('note', { text: `scene ${v} on=${S.sc[v]}` });
    if (v === 'evening') { if (sceneTest) eveTestNight = S.sc.evening; eveningTick(true); }
    if (v === 'game' && !S.sc.game && S.gameSess) gameEnd('off');
    render();
  },
  'eve-bri': () => {
    S.eveBri = EVE_BRI[(EVE_BRI.indexOf(S.eveBri) + 1) % EVE_BRI.length]; store.set('eveBri', S.eveBri);
    if (S.eve && S.eve.on && !S.eve.manual && !S.eve.none) { S.eve.to = S.eveBri; S.eve.done = false; eveSave(); eveningTick(true); }
    render();
  },
  'eve-from': () => { S.eveFrom = EVE_FROM[(EVE_FROM.indexOf(S.eveFrom) + 1) % EVE_FROM.length]; store.set('eveFrom', S.eveFrom); eveningTick(true); render(); },
  'eve-off': (v) => { S.sc.evening = false; saveScenes(); invoke('note', { text: 'scene evening on=false from=notice' }); eveningTick(true); if (v) actions.dismiss(v); else render(); },
  'focus-start': (v) => startFocus(v === 'new' ? S.newMin : Number(v)),
  'focus-rest': (v) => { actions.remove(v); startBreak(5); },
  'focus-more': (v) => { actions.remove(v); startFocus(25); },
  'focus-msgs': (v) => {
    actions.remove(v);
    const n = S.notices.find((x) => x.key === 'msg');
    if (!n) return;
    S.current = n.id; S.page = null;
    if (S.mode !== 'open') setMode('open'); else render();
  },
  'call-skip': () => {
    if (!S.callApp) return;
    invoke('note', { text: `scene call skip app=${S.callApp}` });
    S.callSkip = [...new Set([...S.callSkip, S.callApp])].slice(-12); store.set('callSkip', S.callSkip);
    setMode('compact'); render();
  },
  'call-unskip': () => { S.callSkip = []; store.set('callSkip', []); render(); },
  'game-pick': (v) => {
    const exe = S.gameExe;
    if (!exe || !v || v.toLowerCase() === exe.toLowerCase()) return;
    const list = S.gameClose[exe] || [];
    if (!list.includes(v) && (S.procs || []).some((p) => p.name === v && p.keep)) return;      // на ней держится сама игра
    const next = list.includes(v) ? list.filter((x) => x !== v) : [...list, v].slice(0, 12);
    if (next.length) S.gameClose[exe] = next; else delete S.gameClose[exe];
    store.set('gameClose', S.gameClose);
    invoke('note', { text: `scene game pick exe=${exe} close=${next.join(',') || '-'}` });
    render();
  },
  'game-power': () => { S.gamePower = !S.gamePower; store.set('gamePower', S.gamePower); render(); },
  'game-back': (v) => {
    const back = S.gameBack || [];
    if (T && back.length) invoke('apps_back', { paths: back.map((c) => c.path) }).then((done) => {
      const bad = back.filter((c, i) => done && done[i] === false);
      if (bad.length) toast('info', 'Didn\'t open', closedNames(bad), null);
    }).catch(() => {});
    invoke('note', { text: `scene game back ${back.map((c) => c.name).join(',')}` });
    S.gameBack = null;
    actions.dismiss(v);
    if (back.length) toast('restart', 'Bringing back', closedNames(back), null);
  },
  // Подсказки жучка.
  'hint-try': (v) => {
    const h = S.hint && S.hint.run ? S.hint : null;
    actions.dismiss(v);
    if (!h) return;
    used(h.used);
    invoke('note', { text: `hint try ${h.id}` });
    setTimeout(h.run, 80);
  },
  'hints-off': (v) => { S.hintsOn = false; store.set('hintsOn', false); invoke('note', { text: 'hints off' }); actions.dismiss(v); },
  hints: () => { S.hintsOn = !S.hintsOn; store.set('hintsOn', S.hintsOn); render(); },
  // Карточка «только что скопировал или снял экран»: свернуться и сделать.
  fresh: (v) => {
    const f = freshNow(), a = f && f.acts.find((x) => x.id === v);
    if (!a) return;
    invoke('note', { text: `fresh tap ${f.kind} ${a.id}` });
    S.fresh = null;
    setMode('compact');
    a.run();
  },
  // «?» в строке: пример встаёт в строку.
  'quick-ex': (v) => {
    const el = $('#ask'); if (!el || v == null) return;
    el.value = v; typing(true); el.focus(); el.setSelectionRange(v.length, v.length);
    askShow();
  },
  // Перерывы.
  'rest-go': () => startBreak(5),
  'rest-later': (v) => { restAt = Date.now() + 15 * 60e3; actions.dismiss(v); },
  'rest-skip': (v) => { store.set('restSkip', dayKey()); actions.dismiss(v); },
  'break-on': () => { S.breakOn = !S.breakOn; store.set('breakOn', S.breakOn); render(); },
  'break-every': () => { S.breakEvery = BREAK_EVERY[(BREAK_EVERY.indexOf(S.breakEvery) + 1) % BREAK_EVERY.length]; store.set('breakEvery', S.breakEvery); restAt = 0; render(); },
  'm-prev': () => invoke('media_control', { action: 'prev' }),
  'm-next': () => invoke('media_control', { action: 'next' }),
  'm-toggle': () => { if (S.media) { S.media.playing = !S.media.playing; render(); } invoke('media_control', { action: 'toggle' }); },
  'm-open': () => { invoke('focus_app', { app: S.media ? S.media.app : '' }); setMode('compact'); },
  claude: () => { if (S.calls.length) return callOpen(); petMood = petMood === 'wink' ? 'love' : 'wink'; petUntil = Date.now() + 2400; showMood(); openMini(CLAUDE); },
  // Claude рядом: рассказать о дне, спланировать утро, показать кусок экрана.
  'claude-day': (v) => { const text = dayStory((S.day && S.day.date) || dayKey()); if (!text) return; if (v) actions.dismiss(v); tellClaude(text, 'day'); },
  'claude-plan': (v) => { if (v) actions.dismiss(v); tellClaude(morningStory(), 'plan'); },
  'claude-shot': () => {
    setMode('compact'); invoke('snip_start', { mode: 'ask' });
    if (!T) { S.mini = { id: 'claude', title: 'Claude', full: false }; toast('clip', 'Claude has the picture', 'paste it with Ctrl+V'); }
  },
  'mini-full': () => { if (!T) S.mini.full = !S.mini.full; invoke('mini_full'); render(); },
  'mini-close': () => { if (!T) S.mini = { id: null, title: null, full: false }; invoke('mini_close'); render(); },
  dock: (v) => {
    const d = S.dock[Number(v)]; if (!d) return;
    if (d.type === 'web') return openMini(d);
    invoke('launch_app', { path: d.path }); setMode('compact');
  },
  clip: (v) => {
    const text = S.clips[Number(v)]; if (text == null) return;
    ownCopy = text; invoke('copy_text', { text }).then((ok) => invoke('note', { text: `copied ok=${ok} len=${text.length}` }));
    S.copied = Number(v); render();
  },
  auto: () => { const want = !S.auto; S.auto = want; render(); invoke('autostart', { on: want }).then((on) => { if (T) { S.auto = !!on; render(); } }); },
  quit: () => { const back = S.duck ? duckBack() : Promise.resolve(); Promise.race([back, new Promise((r) => setTimeout(r, 1500))]).finally(() => invoke('quit')); },
  'mix-mute': (v) => mixMute(v),
  'duck-to': () => duckNext(),
  'duck-only': () => duckOnly(),
  'update-check': () => { S.upd = { ...S.upd, state: 'checking', error: '' }; render(); invoke('update_check'); },
  'update-install': () => {
    if (!T) return;
    S.upd = { ...S.upd, state: 'download', pct: 0, error: '' }; render();
    invoke('update_install').catch((e) => { S.upd = { ...S.upd, state: 'error', error: String(e) }; if (String(e) === 'none') S.upd.target = ''; render(); });
  },
  'text-op': (v) => {
    const op = TEXT_OPS[Number(v)]; if (!op) return;
    try { S.text = op[1](S.text); S.textDone = `${op[0]} — done`; } catch { S.textDone = `${op[0]}: this text doesn't fit`; }
    store.set('text', S.text); const el = $('#text'); if (el) el.value = S.text; render();
  },
  'text-paste': () => { if (S.clips[0] != null) { S.text = S.clips[0]; store.set('text', S.text); const el = $('#text'); if (el) el.value = S.text; S.textDone = 'Pasted from the clipboard'; render(); } },
  'text-copy': () => { if (!S.text) return; ownCopy = S.text; invoke('copy_text', { text: S.text }); S.textDone = 'Copied'; render(); },
  power: (v) => {
    if (v !== 'lock' && S.confirm !== v) { S.confirm = v; render(); setTimeout(() => { if (S.confirm === v) { S.confirm = null; render(); } }, 4000); return; }
    S.confirm = null; invoke('power_action', { action: v }); setMode('compact');
  },
  'clip-clear': () => { S.clips = []; S.copied = -1; S.clipImgs = []; S.clipLast = 'text'; invoke('clip_images_clear'); render(); },
  'mic-toggle': () => { invoke('mic_toggle').then((muted) => { if (muted != null) { S.mic = { ...S.mic, muted }; render(); } }); },
  'pin-app': (v) => { const a = S.running && S.running[Number(v)]; if (a) togglePin({ type: 'app', path: a.path, name: a.name, icon: a.icon }); },
  'pin-web': (v) => { const w = WEB_PRESETS[Number(v)]; if (w) togglePin({ type: 'web', ...w }); },
  unpin: (v) => { S.dock = S.dock.filter((d) => d.id !== v); saveDock(); render(); },
  'pin-url': () => {
    const el = $('#url'); let url = (el && el.value || '').trim();
    if (!url) return;
    if (!/^https?:\/\//i.test(url)) url = 'https://' + url;
    try {
      const host = new URL(url).hostname.replace(/^www\./, '');
      if (!host.includes('.')) return;
      const name = host.split('.')[0];
      togglePin({ type: 'web', id: 'w-' + host.replace(/[^a-z0-9]/gi, '-'), url, name: name.charAt(0).toUpperCase() + name.slice(1) });
      el.value = '';
    } catch {}
  },
  'city-save': async () => {
    const el = $('#city'); const name = (el && el.value || '').trim();
    if (!name) return;
    try {
      const hit = await findCity(name);
      if (!hit) { S.cityError = `Couldn't find “${name}” — try another spelling`; return render(); }
      S.city = { ...hit, own: true }; store.set('city', S.city); S.weather = null; typing(false); S.page = S.intro ? null : 'weather'; loadWeather(); render();
    } catch { S.cityError = 'Can\'t reach the weather service'; render(); }
  },
};

// Карточка могла перерисоваться, пока кнопка мыши нажата (пришло сообщение, прошла минута «Дня в цифрах»): той кнопки уже нет,
// и click браузер не пришлёт. Тогда нажимается такая же кнопка на том же месте.
let press = null;
document.addEventListener('pointerdown', (e) => {
  const el = e.button === 0 && e.target.closest('[data-a]');
  press = el ? { node: e.target, a: el.dataset.a, v: el.dataset.v } : null;
});
document.addEventListener('pointerup', (e) => {
  const was = press; press = null;
  if (!was || e.button !== 0 || was.node.isConnected) return;
  const el = e.target.closest && e.target.closest('[data-a]');
  if (el && el.dataset.a === was.a && el.dataset.v === was.v) el.click();
});
document.addEventListener('click', (e) => {
  if (S.mode === 'hidden') { if (e.target.closest('#island')) setMode('compact'); return; }
  const el = e.target.closest('[data-a]');
  if (Date.now() - shelfDragEnd < 600) return;      // кнопку отпустили в конце перетаскивания — это не нажатие
  // После нажатия карточка может стать ниже и «уйти» из-под курсора — не сворачиваем сразу.
  graceUntil = Date.now() + 4000;
  if (el && actions[el.dataset.a]) actions[el.dataset.a](el.dataset.v);
});

// Колесо: вверх — свернуть и спрятать, вниз — показать и раскрыть, вбок — листать стопку.
let wheelAt = 0;
document.addEventListener('wheel', (e) => {
  const scrolls = (el) => !!el && el.scrollHeight > el.clientHeight + 1;
  const t = e.target.closest ? e.target : null;
  if (t && (scrolls(t.closest('.scroll')) || scrolls(t.closest('.body.tall')))) { spun(); return; }   // внутри списка или длинной страницы колесо прокручивает её
  e.preventDefault();
  if (Date.now() - wheelAt < 320) return;
  const dx = e.deltaX, dy = e.deltaY;
  if (Math.abs(dx) > Math.abs(dy) && Math.abs(dx) > 8) { wheelAt = Date.now(); return cycle(dx > 0 ? 1 : -1); }
  if (Math.abs(dy) < 4) return;
  wheelAt = Date.now();
  if (dy < 0) setMode(S.mode === 'open' ? 'compact' : 'hidden');
  else if (S.mode === 'hidden') setMode('compact');
  else if (S.mode !== 'open') { used('wheel'); openCard('wheel'); }
}, { passive: false });

// Ушёл с карточки — она сама сворачивается (кроме сработавшего таймера и набора текста).
let leaveTimer, graceUntil = 0;
island.addEventListener('mouseleave', () => {
  clearTimeout(leaveTimer);
  if (S.mode !== 'open') return;
  leaveTimer = setTimeout(() => {
    const cur = topOf();
    const busy = typingOn || telHold() || introHere(cur, pageOf(cur)) || (pageOf(cur) === 'act' && cur && cur.kind === 'alarm');
    if (S.mode === 'open' && !busy) setMode('compact');
  }, Math.max(900, graceUntil - Date.now()));
});
island.addEventListener('mouseenter', () => clearTimeout(leaveTimer));

/* ---------- события системы ---------- */
listen('media', (e) => {
  if (isDemo) return;        // в примере музыка ненастоящая
  // Сразу после перемотки плеер ещё секунду сообщает старое место — верим своему.
  if (e.payload && S.media && Date.now() < seekHold && e.payload.title === S.media.title) e.payload.position_ms = S.media.position_ms;
  const was = S.media && S.media.playing;
  S.media = e.payload || null;
  loadLyrics();
  if (!S.media) { S.art = null; tintFromArt(null); if (S.current === 'media') S.current = null; }
  if (S.media && S.media.playing && !was) quietYield();       // заиграла музыка — привет или итоги дня уступают ей капсулу
  render();
});
listen('media-art', (e) => { if (isDemo) return; S.art = e.payload || null; tintFromArt(S.art); render(); });
listen('audio', (e) => {
  const { value, initial } = e.payload, prev = S.audio;
  S.audio = value;
  if (initial || !value || !prev) return;
  if (Date.now() - volSetAt < 1500 && value.device === prev.device) return render();     // это мы сами двигаем ползунок
  if (value.device !== prev.device) { toast(outIcon(value.device || ''), outName(value.device)[0] || 'New sound device', 'sound goes here', null); if (S.page === 'control') loadOuts(); }
  else if (value.muted) toast('mute', 'Sound is off', '0%', 0);
  else toast('volume', 'Volume', value.volume + '%', value.volume / 100);
});
listen('power', (e) => {
  const { value, initial } = e.payload, prev = S.power;
  S.power = value;
  if (initial || !value || !prev || !value.has_battery || value.plugged === prev.plugged) return;
  toast(value.plugged ? 'bolt' : 'battery', value.plugged ? 'Charger connected' : 'Running on battery', value.percent + '%', value.percent / 100);
});
let ownCopy = null, volSetAt = 0;
listen('clip', (e) => {
  const p = e.payload, text = typeof p === 'string' ? p : p && p.text; if (!text) return;
  if (text === ownCopy) { ownCopy = null; return; }      // это мы сами вернули текст из истории
  S.clips = [text, ...S.clips.filter((t) => t !== text)].slice(0, 12); S.copied = -1; S.clipLast = 'text';
  render();
  if (!(p && p.own)) clipTip(text);      // текст с экрана, цвет, QR скопировал сам Saar — результат уже на экране
});

// Alt+Пробел: открыть «Главную» и сразу печатать. Ушёл в другое окно — карточка сворачивается.
let quickSession = false;
function quickOpen() {
  quickSession = true;
  introLine = !!S.intro;
  used('quick');
  loadApps();
  if (S.mode !== 'open') setMode('open');
  go('home');
  typingOn = false; typing(true);
  setTimeout(() => { const el = $('#ask'); if (el) { el.focus(); el.select(); askShow(); } }, 60);
}
listen('quick', quickOpen);
window.addEventListener('blur', () => {
  if (!quickSession) return;
  quickSession = false;
  invoke('quick_forget');      // сам ушёл в другое окно — фокус остаётся там
  if (S.mode === 'open') setMode('compact');
});
listen('files-more', filesMore);
listen('places', (e) => plStep(e.payload || {}));
listen('claude-done', (e) => callDone(e.payload || {}));      // Claude зовёт сам — calls.js
listen('claude-writing', callOffer);
listen('claude-seen', () => callsSeen((c) => c.from === 'app'));
listen('mic', (e) => {
  const was = S.mic.apps || [], apps = e.payload.apps || [];
  S.mic = { app: apps.includes(S.callApp) ? S.callApp : apps[0] || null, apps, muted: e.payload.muted };
  callTick();
  const fresh = apps.find((a) => !was.includes(a));
  if (!e.payload.initial && fresh) toast('mic', 'Microphone is on', fresh, null);
  render();
});
listen('stats', (e) => { S.stats = e.payload; watchStats(S.stats); render(); });
listen('mini', (e) => { S.mini = e.payload || { id: null, title: null, full: false }; if (S.mini.id === 'claude') callsSeen((c) => c.from === 'mini'); render(); });
listen('toggle-hide', () => setMode(S.mode === 'hidden' ? 'compact' : 'hidden'));
listen('show', () => { if (S.mode === 'hidden') setMode('compact'); });

/* ---------- запуск ---------- */
// Проверочный запуск: записать, где на экране какие кнопки, чтобы сценарий проверки мог по ним нажимать. Пишется, когда всё
// 0,7 с стоит на месте; список, который всё дополняется, дольше 1,5 с не ждём — запишем и потом ещё раз.
let selftest = false, mapTimer = 0, mapSince = 0, mapAgain = false;
function mapSoon() {
  if (!selftest) return;
  if (!mapTimer) mapSince = performance.now();
  else if (performance.now() - mapSince > 1500) { mapAgain = true; return; }
  clearTimeout(mapTimer);
  mapTimer = setTimeout(() => { mapTimer = 0; writeMap(); if (mapAgain) { mapAgain = false; mapSoon(); } }, 700);
}
function writeMap() {
  const map = {};
  document.querySelectorAll('[data-a], input, textarea').forEach((el) => {
    const r = el.getBoundingClientRect();
    if (!r.width || getComputedStyle(el).pointerEvents === 'none' || el.closest('#compact, #card') && getComputedStyle(el.closest('#compact, #card')).pointerEvents === 'none') return;
    // Прокрученное за край длинной страницы не нажать — в карту не попадает (проверка сначала прокручивает).
    const box = el.closest('.body.tall');
    if (box) { const b = box.getBoundingClientRect(), cy = r.top + r.height / 2; if (cy < b.top + 4 || cy > b.bottom - 4) return; }
    const key = el.id && /^(INPUT|TEXTAREA)$/.test(el.tagName) ? '#' + el.id : el.dataset.k != null ? 'vol:' + mixExe({ key: el.dataset.k }) : el.dataset.a + (el.dataset.v ? ':' + el.dataset.v : '');
    if (!(key in map)) map[key] = [Math.round(r.left + r.width / 2), Math.round(r.top + r.height / 2)];
  });
  invoke('note', { text: 'map ' + JSON.stringify(map) });
}
let isDemo = false;
function demo() {
  // Пример данных: просмотр в браузере и проверочный запуск. Ничего не сохраняет.
  isDemo = true; persist = false; S.timers = [];
  S.media = { title: 'Midnight City', artist: 'M83', app: 'Spotify.exe', playing: true, position_ms: 84000, duration_ms: 243000 };
  addTimer(25);
  S.periph = { receivers: 1, note: '', devices: [{ name: 'PRO X SUPERLIGHT 2', kind: 'mouse', percent: 73, charging: false, full: false, level: 'good' }] };
  // В примере — выдуманные строки, только чтобы показать, как выглядит блок текста.
  S.lyrics = { state: 'ok', lines: ['First line of the sample', 'Lyrics move here in time with the music', 'The current line is always big and bright', 'The next one waits its turn', 'And the sung one drifts up and fades', 'So you see the words without opening the player'].flatMap((text, i) => [0, 1, 2, 3, 4, 5, 6, 7, 8, 9].map((k) => ({ t: (k * 6 + i) * 4000, text }))).sort((a, b) => a.t - b.t) };
  setInterval(() => { if (S.media && S.media.playing) S.media.position_ms = Math.min(S.media.duration_ms, S.media.position_ms + 500); }, 500);
  if (!T) {
    S.dock = [{ type: 'web', ...WEB_PRESETS[0] }, { type: 'web', ...WEB_PRESETS[1] }, { type: 'app', path: 'figma.exe', name: 'Figma' }];
    S.clips = ['https://github.com/LGF5411/saar', 'Hi! This is the second line from the clipboard history — long text is cut so the list stays neat.', '#ffb340'];
    S.mic = { app: 'Lobby', apps: ['Lobby'], muted: false }; S.callApp = 'Lobby';
    S.shelf = [
      { path: 'C:\\Users\\me\\Pictures\\saar-island-v3.png', name: 'saar-island-v3.png', size: 1843200 },
      { path: 'C:\\Users\\me\\Videos\\Lobby-Battle-v5.mp4', name: 'Lobby-Battle-v5.mp4', size: 48234496 },
      { path: 'C:\\Users\\me\\Documents\\CV 2026.pdf', name: 'CV 2026.pdf', size: 312000 },
      { path: 'C:\\Users\\me\\Downloads\\Kontora.zip', name: 'Kontora.zip', size: 5400000 },
      { path: 'C:\\Users\\me\\Desktop\\Saar', name: 'Saar', size: 0, dir: true },
      { path: 'C:\\Users\\me\\Music\\demo-beat.wav', name: 'demo-beat.wav', size: 9100000 },
      { path: 'C:\\Users\\me\\Downloads\\old-draft.fig', name: 'old-draft.fig', size: 0, missing: true },
    ];
    S.running = [{ name: 'Figma', path: 'figma.exe' }, { name: 'Chrome', path: 'chrome.exe' }, { name: 'Code', path: 'code.exe' }];
    S.apps = ['Steam', 'Telegram', 'Discord', 'Spotify', 'Notepad', 'Calculator', 'Steam VR', 'Logitech G HUB', 'Telegram Desktop Beta'].map((name, i) => ({ name, id: 'demo' + i }));
    // «День в цифрах»: выдуманная неделя, только чтобы показать, как выглядит страница.
    const k = (i) => dayKey(new Date(Date.now() - i * 864e5)), H = 3600;
    S.days = [[6, 5.2, 1.1, 1.4], [5, 7.4, 0.5, 2.2], [4, 3.1, 0, 0.6], [3, 8.8, 3.2, 1.0], [2, 6.0, 1.8, 2.5], [1, 5.4, 1.5, 1.2]].map(([i, pc, game, music]) => ({
      date: k(i), pc: pc * H, game: game * H, music: music * H, first: '09:40', last: '23:10', games: game ? { 'Counter-Strike 2': game * H } : {},
      apps: { 'Google Chrome': 2.1 * H, 'Visual Studio Code': 1.4 * H, Telegram: 0.6 * H }, tracks: { 'M83 — Midnight City': 900 }, done: { timer: 2, todo: 3 } }));
    S.days.push({ date: k(0), pc: 0, games: { 'Counter-Strike 2': 4800, Terraria: 1300 }, apps: { 'Google Chrome': 7900, 'Visual Studio Code': 5200, Telegram: 2100, 'Проводник': 900 },
      tracks: { 'M83 — Midnight City': 1300, 'Daft Punk — Instant Crush': 800 }, done: { timer: 3, todo: 5, shot: 2 } });
    S.day = { date: k(0), pc: 6 * H + 1200, game: 6100, music: 5400, first: '09:42', last: clock(new Date()), idle: 3, off: false };
    const soon = (h) => Math.ceil((Date.now() + h * 3600e3) / 1800e3) * 1800e3;
    S.reminders = [{ id: 'r1', at: soon(2), text: 'Call mom' }, { id: 'r2', at: soon(4), text: 'Pick up the parcel' }];
    setInterval(() => {
      const wave = (base, k) => Math.round(base + 18 * Math.sin(Date.now() / k) + 6 * Math.random());
      S.stats = { cpu: wave(34, 4000), ram: 61, ram_used_gb: 9.8, ram_total_gb: 16, gpu: { name: 'RTX 4050 Laptop GPU', load: wave(22, 2600), temp: 54, vram: 31 }, down: 2.4e6, up: 1.2e5 };
      watchStats(S.stats); render();
    }, 2000);
  }
}

showMood();
// Общий ход страницы: дважды в секунду, пока на островке идут цифры или открыта карточка, иначе раз в секунду.
const busyNow = () => S.mode === 'open' || S.toast || S.drop || S.rec || S.game || S.timers.length || (S.media && S.media.playing) || callNow() || nyHush() || S.talk || csAway();
function pulse() {
  setTimeout(pulse, S.mode !== 'hidden' && !S.unseen && busyNow() ? 500 : 1000);
  tickTimers();
  tickReminders();
  showMood();
  dropTick();
  sceneTick();
  if (S.toast && Date.now() > S.toast.until) S.toast = null;
  if (S.mode === 'open' && S.page === 'control' && Date.now() - S.radiosAt > 6000) loadRadios();
  if (S.updLater && !S.game) updNotice();
  mdTick();
  freeTick();
  ckTick();
  nyTick();
  telTick();
  talkTick();
  csTick();
  render();
}
setTimeout(pulse, 500);
setInterval(loadWeather, 15 * 60e3);

(async () => {
  let boot = null;
  try { boot = await invoke('boot'); } catch {}
  if (!T) document.documentElement.classList.add('demo');
  selftest = !!(boot && boot.selftest); S.version = (boot && boot.version) || '';
  if (EN) {
    const r = (boot && boot.region) || {};
    Object.assign(UNITS, { f: !!r.inches, mph: !!r.inches || r.country === 'GB', h12: !!r.hours12 });
    if (r.country) store.set('trTo', { ...store.get('trTo', {}), land: r.country });
  }
  // Просмотр в браузере: ?hello — утро, ?evening — вечер (как проверка на GitHub с SAAR_DAY_TEST).
  const qs = new URLSearchParams(location.search);
  dayTest = !!(boot && boot.dayTest) || (!T && (qs.has('hello') || qs.has('evening')));
  breakTest = !!(boot && boot.breakTest) || (!T && qs.has('rest'));
  sceneTest = !!(boot && boot.sceneTest) || (!T && qs.has('scene'));
  freeTest = !!(boot && boot.freeTest);
  mdTest = !!(boot && boot.modeTest) || (!T && qs.has('mode'));
  // Проверочный запуск: режим не зависит от часов машины и ни о чём не молчит. Сами режимы проверяются отдельно (SAAR_MODE_TEST).
  if (selftest && !mdTest) { S.md = { id: 'game', how: 'start', at: 0, why: '' }; S.mdOn = false; }
  ckTest = !!(boot && boot.coachTest === 'demo') || (!T && qs.has('coach')); ckSoon = !!(boot && boot.coachTest === 'real');
  if (ckTest) { S.plays = PLAY_DEMO(); S.ckDone = {}; S.ckSaid = []; S.playSaid = {}; }
  // Просмотр в браузере: ?ny=70 — до Нового года 70 секунд (на GitHub — SAAR_NY_TEST).
  const nySec = (boot && boot.nyTest) || (!T && +qs.get('ny')) || 0;
  if (nySec) { nyTest = true; NY.pretend(nySec); }
  if (!T || (boot && boot.demo)) demo();
  if (sceneTest) { S.gameClose = { ...S.gameClose, 'powershell.exe': ['SaarAsk.exe', 'SaarTray.exe', 'msedge.exe'] }; S.gamePower = true; S.used = {}; S.hintsSeen = []; EVE_RAMP = 60e3; }
  if (S.gameSess) S.gameSess = { left: [], ...S.gameSess, pid: 0 };      // Saar перезапустился посреди игры: дальше узнаём её по имени файла
  if (!T && qs.has('call')) S.micAt = Date.now() - 5000;
  if (!sceneTest) usedBefore();
  gooMode(S.mode);
  render();
  layout();
  flow(2500);
  invoke('ready');
  duckLoad();
  invoke('mini_state');
  invoke('peripherals_refresh');
  if (S.shelf.length) shelfRefresh();
  invoke('game_mode', { on: S.gameOn });
  gameRecall();
  invoke('fps_enable', { on: S.fpsOn });
  loadPm();
  if (T) trKeys();
  earsLoad();
  csLoad();
  invoke('note', { text: `started kind=${S.kind} stack=${stack().length}` });
  invoke('note', { text: `motion on=${Motion.on()} windows-off=${Motion.windowsOff()} chosen=${Motion.chosen()}` });
  loadRates();
  mdStart();
  if (selftest) invoke('note', { text: 'calc probe ' + JSON.stringify([calcTry('15% от 2400'), calcTry('1200 + 20%'), calcTry('2*(3+4)'), calcTry('saar island')]) });
  if (selftest && T) translate('Good morning. How are you?').then((r) => invoke('note', { text: `translate probe ok to=${r[1]} len=${r[0].length}` })).catch((e) => invoke('note', { text: 'translate probe error ' + e }));
  if (selftest && T) findLyrics('Yesterday', 'The Beatles', 0).then((l) => invoke('note', { text: `lyrics probe ok lines=${l ? l.length : 0}` })).catch((e) => invoke('note', { text: 'lyrics probe error ' + e }));
  loadWeather();
  loadDays();
  freeStart();
  ckStart();
  if (!T) telDemoStart();
  if ((S.msgOn || S.callsOn) && T) toastsEnable();
  introStart(!!(boot && boot.firstRun) || (!T && qs.has('intro')));
  newsStart(!!(boot && boot.firstRun), boot && boot.newsTest);
  langBack();
  // Первое включение за день: Saar запустился вместе с Windows — поздороваться (если сегодня ещё не здоровался).
  if (T || qs.has('hello')) setTimeout(() => helloCheck('start'), T ? 2500 : 300);
  if (dayTest && (T || qs.has('evening'))) setTimeout(() => eveningCheck(true), T ? 30000 : 600);
})();
