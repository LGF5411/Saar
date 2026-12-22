// Сделано из src/mix.js (lang/build.js) — править там.
/* Звук по программам (0.35): громкость каждой — как в микшере Windows, только под рукой: «Система → Управление», ползунок
   плеера в карточке музыки, «громкость хром 30» в строке Alt+Пробел. Громкость помнит сама Windows, Saar её не хранит.
   На созвоне музыка становится тише и потом возвращается сама; двигал её руками — дальше не трогаю.
   Команды app_sounds, set_app_sound, music_duck, music_back, windows_ducking — lib.rs, работа с Windows — sys/src/mix.rs. */
const MIX_EVERY = 1000;                 // пока громкость на экране — спрашивать Windows раз в секунду
const DUCK_TO = [35, 50, 20, 0];        // сколько оставить от громкости музыки на созвоне; 0 — не трогать
const DUCK_KEEP = 14 * 864e5;           // плеер закрыли посреди созвона: столько ждём его, чтобы вернуть громкость
let mixAt = 0, mixBusy = false, mixHold = 0, mixDown = '', mixOrder = [], mixTimer = 0, mixSaid = '';

const mixMusic = () => { const cur = topOf(); return S.mode === 'open' && !!cur && cur.kind === 'media' && pageOf(cur) === 'act'; };
const mixSeen = () => (S.mode === 'open' && S.page === 'control') || mixMusic();
const mixExe = (a) => (a.key.split(/[\\/]/).pop() || '').toLowerCase();
const mixApp = (key) => (S.mix ? S.mix.list.find((a) => a.key === key) : null);
const mixPlayer = () => (S.mix && S.mix.player != null ? mixApp(S.mix.player) : null);
// Порядок строк не меняется, пока на них смотрят: замолчавшая программа не убегает вниз из-под курсора.
function mixList() {
  const list = S.mix ? S.mix.list : [];
  const at = (a) => { const i = mixOrder.indexOf(a.key); return i < 0 ? 1e3 : i; };
  return list.slice().sort((x, y) => at(x) - at(y)).slice(0, 10);
}
const MIX_DEMO = [
  { key: 'C:\\Program Files\\Spotify\\Spotify.exe', name: 'Spotify', volume: 65, muted: false, playing: true, level: 0.4 },
  { key: 'C:\\Games\\cs2.exe', name: 'Counter-Strike 2', volume: 80, muted: false, playing: true, level: 0.2 },
  { key: 'C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe', name: 'Google Chrome', volume: 100, muted: false, playing: false, level: 0 },
  { key: 'C:\\Discord\\Discord.exe', name: 'Discord', volume: 100, muted: true, playing: false, level: 0 },
  { key: '', name: 'Windows sounds', volume: 45, muted: false, playing: false, level: 0 },
];
function loadMix(then) {
  const done = () => { mixShow(); if (then) then(); };
  mixAt = Date.now();
  if (!T || isDemo) { S.mix = S.mix || { list: MIX_DEMO.map((a) => ({ ...a })), player: MIX_DEMO[0].key }; mixKeep(); done(); return; }
  if (mixBusy) return;
  mixBusy = true;
  invoke('app_sounds', { player: (S.media && S.media.app) || '' }).then((m) => {
    if (Date.now() >= mixHold) { S.mix = m; mixKeep(); }      // ползунок в руках — ответ Windows подождёт
  }).catch(() => { S.mix = S.mix || { list: [], player: null }; }).finally(() => { mixBusy = false; done(); });
}
// Новые программы — в конец, исчезнувшие — убрать.
function mixKeep() {
  const keys = S.mix.list.map((a) => a.key);
  mixOrder = [...mixOrder.filter((k) => keys.includes(k)), ...keys.filter((k) => !mixOrder.includes(k))];
  const say = S.mix.list.map((a) => `${mixExe(a) || 'windows'}=${a.volume}${a.muted ? ' muted' : ''}${a.playing ? ' playing' : ''}`).join(', ');
  if (say !== mixSaid) { mixSaid = say; invoke('note', { text: `mix ${say || 'empty'} player=${mixPlayer() ? mixExe(mixPlayer()) : '-'}` }); }
}
// Открыли страницу — порядок заново: сначала те, что звучат.
function mixOpen() { mixOrder = []; mixHold = 0; loadMix(); }
function mixTick() { if (mixSeen() && Date.now() - mixAt >= MIX_EVERY && Date.now() >= mixHold) loadMix(); }
const mixSig = () => (mixSeen() ? [S.mix ? mixList().map((a) => [a.key, a.muted || !a.volume, a.playing]) : null, S.mix && S.mix.player] : 0);
// Цифры и ползунки — на месте, без пересборки карточки: иначе ползунок выскочит из-под пальца.
function mixShow() {
  if (!mixSeen()) return;
  render();
  document.querySelectorAll('.mixr').forEach((el) => {
    const a = mixApp(el.dataset.k); if (!a) return;
    if (el.dataset.k !== mixDown && +el.value !== a.volume) el.value = a.volume;
    const b = el.parentElement.querySelector('.mix-v') || el.parentElement.parentElement.querySelector('.mix-v');
    if (b && b.textContent !== String(a.volume)) b.textContent = String(a.volume);
  });
}
// Ползунок шлёт часто — Windows получает не больше 16 раз в секунду и обязательно последнее значение.
function mixSet(key, v) {
  const a = mixApp(key); if (!a) return;
  const unmute = a.muted && v > 0;
  a.volume = v; if (unmute) a.muted = false;
  mixHold = Date.now() + 1200;
  duckMine(key);
  clearTimeout(mixTimer);
  mixTimer = setTimeout(() => invoke('set_app_sound', { key, percent: v, muted: unmute ? false : null }), 60);
  mixShow();
}
function mixMute(key) {
  const a = mixApp(key); if (!a) return;
  a.muted = !a.muted;
  mixHold = Date.now() + 1200;
  duckMine(key);
  invoke('set_app_sound', { key, percent: null, muted: a.muted });
  render();
}
document.addEventListener('pointerdown', (e) => { if (e.target.classList && e.target.classList.contains('mixr')) mixDown = e.target.dataset.k; });
document.addEventListener('pointerup', () => { mixDown = ''; });

/* ---------- на экране ---------- */
function mixIcon(a, size) {
  if (!a.key) return `<span class="qi" style="--s:${size}px">${icon('monitor', size - 4)}</span>`;
  if (T && !isDemo) shelfThumb(a.key);
  return `<span class="qi" data-thumb="${esc(a.key)}" style="--s:${size}px">${S.thumbs[a.key] ? `<img src="${S.thumbs[a.key]}" alt="">` : icon('speaker', size - 4)}</span>`;
}
const mixRange = (a) => `<input type="range" class="mixr" data-k="${esc(a.key)}" min="0" max="100" value="${a.volume}" aria-label="Volume: ${esc(a.name)}">`;
function mixHTML() {
  const head = (hint) => `<div class="sect">${icon('sliders', 13)}App volume${hint ? `<span class="grow"></span><span class="hint">${icon('mute', 13)}${hint}</span>` : ''}</div>`;
  if (!S.mix) return head('') + `<div class="hint pad">${icon('volume', 13)}listening to apps…</div>`;
  const list = mixList();
  if (!list.length) return head('') + `<div class="hint pad">${icon('info', 13)}No app is playing sound right now. Start music, a video or a game — it will show up here</div>`;
  return head('an app\'s icon mutes that app') + `<div class="mixes">${list.map((a) => {
    const off = a.muted || !a.volume;
    return `<div class="mix ${a.playing ? 'on' : ''} ${off ? 'off' : ''}">
        <button class="mix-ic" data-a="mix-mute" data-v="${esc(a.key)}" aria-pressed="${a.muted}" aria-label="${a.muted ? 'Turn on' : 'Turn off'} sound: ${esc(a.name)}" title="${a.muted ? 'Unmute' : 'Mute'}">${mixIcon(a, 26)}${off ? `<i>${icon('mute', 12)}</i>` : ''}</button>
        <div class="grow"><b>${esc(a.name)}</b>${mixRange(a)}</div>
        <b class="mix-v">${a.volume}</b>
      </div>`;
  }).join('')}</div>`;
}
// Карточка музыки: рядом с общей громкостью — только плеер. Музыку тише, а игру и собеседника слышно как прежде.
function mixPlayerHTML() {
  const a = mixPlayer();
  if (!a) return '';
  return `<div class="vol slim" title="Volume: only ${esc(a.name)}">${mixIcon(a, 20)}<small>${esc(a.name)}</small>${mixRange(a)}<b class="mix-v">${a.volume}</b></div>`;
}

/* ---------- «громкость хром 30» ---------- */
const MIX_WORDS = {
  хром: 'chrome', гугл: 'chrome', эдж: 'msedge', едж: 'msedge', edge: 'msedge', фаерфокс: 'firefox', файрфокс: 'firefox', лиса: 'firefox', опера: 'opera', брейв: 'brave', браузер: 'chrome|msedge|firefox|opera|brave|vivaldi',
  дискорд: 'discord', діскорд: 'discord', дс: 'discord', телеграм: 'telegram', телега: 'telegram', вайбер: 'viber', вотсап: 'whatsapp', ватсап: 'whatsapp', зум: 'zoom', тимс: 'teams', скайп: 'skype',
  browser: 'chrome|msedge|firefox|opera|brave|vivaldi', google: 'chrome', cs: 'cs2|csgo', спотифай: 'spotify', спотіфай: 'spotify', стим: 'steam', стім: 'steam', кс: 'cs2|csgo', кс2: 'cs2', дота: 'dota', террария: 'terraria', терария: 'terraria', терарія: 'terraria', майнкрафт: 'minecraft|javaw', обс: 'obs',
};
function mixFind(raw) {
  const q = raw.trim().toLowerCase(), list = S.mix ? S.mix.list : [];
  if (/^(?:музык[аиу]|музик[аиу]|плеера?|песн[яи]|music|player)$/.test(q)) return mixPlayer();
  if (/^(?:игр[аыу]|гр[аиу]|game)$/.test(q)) return S.gameExe ? list.find((a) => mixExe(a) === S.gameExe.toLowerCase()) : null;
  if (/^(?:систем[аыу]|windows|system|notifications?|виндовс|винда|уведомлени[яй])$/.test(q)) return list.find((a) => !a.key);
  const words = MIX_WORDS[q] ? MIX_WORDS[q].split('|') : [q, swapLayout(q)].filter((w) => w.length > 1);
  const score = (a) => Math.min(...words.map((w) => {
    const exe = mixExe(a).replace(/\.exe$/, ''), n = a.name.toLowerCase();
    return !a.key ? 9 : exe === w || n === w ? 0 : exe.startsWith(w) || n.startsWith(w) ? 1 : n.split(/[\s\-_.]+/).some((p) => p.startsWith(w)) ? 2 : w.length > 2 && (exe.includes(w) || n.includes(w)) ? 3 : 9;
  }), 9);
  return list.map((a) => ({ a, s: score(a) })).filter((m) => m.s < 9).sort((x, y) => x.s - y.s || y.a.playing - x.a.playing).map((m) => m.a)[0] || null;
}
// Плашка под строкой: «громкость хром 30», «музыка 40», «громкость 20 дискорд», «без звука хром».
function mixQuick(t) {
  let m, who = '', v = null;
  if ((m = t.match(/^(?:громкость|гучність|звук|volume)\s+([^\d%][^%]*?)\s+(\d{1,3})\s*%?$/i))) { who = m[1]; v = +m[2]; }
  else if ((m = t.match(/^(?:громкость|гучність|звук|volume)\s+(\d{1,3})\s*%?\s+([^\d%].*)$/i))) { who = m[2]; v = +m[1]; }
  else if ((m = t.match(/^(музыка|музика|music)\s+(\d{1,3})\s*%?$/i))) { who = m[1]; v = +m[2]; }
  else if ((m = t.match(/^(?:без звука|без звуку|выключи звук|вимкни звук|(?:un)?mute)\s+(.{2,})$/i))) who = m[1];
  else return null;
  if (!S.mix || Date.now() - mixAt > 3000) loadMix(askShow);
  if (!S.mix) return { kind: 'mix', ic: 'volume', text: 'Listening to apps…', hint: '' };
  const a = mixFind(who.replace(/^(?:у|в|на)\s+/i, ''));
  if (!a) return { kind: 'mix', ic: 'info', text: `“${cut(who, 24)}” isn't playing now`, hint: 'volume can be changed while the app has sound' };
  if (v == null) return { kind: 'mix', ic: a.muted ? 'volume' : 'mute', text: `${a.name}: ${a.muted ? 'unmute' : 'no sound'}`, hint: 'Enter', key: a.key, name: a.name, mute: !a.muted };
  v = Math.min(100, v);
  return { kind: 'mix', ic: 'volume', text: `${a.name}: volume ${v}%`, hint: `Enter — set · now ${a.muted ? 'no sound' : a.volume + '%'}`, key: a.key, name: a.name, v };
}
function mixRun(q) {
  const a = mixApp(q.key);
  duckMine(q.key);
  if (a) { a.muted = q.v == null ? q.mute : false; if (q.v != null) a.volume = q.v; }
  if (q.v == null) { invoke('set_app_sound', { key: q.key, percent: null, muted: q.mute }); toast(q.mute ? 'mute' : 'volume', q.name, q.mute ? 'no sound' : 'sound is on', null); return; }
  invoke('set_app_sound', { key: q.key, percent: q.v, muted: false });
  toast('volume', q.name, q.v + '%', q.v / 100);
}

/* ---------- на созвоне музыка тише ---------- */
// S.duck — чью громкость убавили, сколько было и стало; хранится на диске: Saar закрыли посреди созвона — вернёт после запуска.
// Сам Windows по умолчанию глушит на разговоре всё подряд, и игру тоже («Звук» → «Связь»): две приглушалки сразу — почти тишина,
// поэтому Saar убавляет музыку, только когда Windows этого не делает, и один раз, после созвона, предлагает поменять их местами.
// Настройка Windows действует со следующего разговора: идущий он доглушит по-старому, Saar в него не вмешивается (duckSkip).
const DUCK_ROWS = ['the top row', 'the second row', 'the third row', 'the bottom row'];      // «Звук» → «Связь», сверху вниз: 0, 1, 2, 3
let duckTried = null, duckBusy = false, duckAt = 0, duckWait = 0, duckCall = false, duckSkip = false, duckLoud = '', duckAskAt = 0, duckLook = 0;
const duckSave = () => store.set('duck', S.duck);
const duckOn = () => S.duckTo > 0 && S.sc.call;
const talking = () => !!(S.sc.call && S.callApp && S.micAt && Date.now() - S.micAt >= 4000);      // и во время игры тоже: callNow — только вне её
const duckSig = () => [S.duck && S.duck.now, S.duckTo, S.winDuck, S.duckHelp, duckSkip];
// Он сам двинул громкость плеера — это теперь его громкость, после созвона не возвращаю.
function duckMine(key) { if (S.duck && S.duck.key.toLowerCase() === String(key).toLowerCase()) { S.duck = null; duckSave(); } }
function duckTick() {
  if (!T || isDemo || duckBusy) return;
  if (!talking()) {
    if (duckCall) {      // только что договорили; спросить — чуть позже: сначала «Созвон окончен» и отложенные сообщения
      duckAskAt = duckLoud && !S.duckAsked ? Date.now() + 5000 : 0;
      duckCall = duckSkip = false; duckTried = null;
    }
    if (S.duck && Date.now() - duckAt >= duckWait) duckBack();
    else if (duckAskAt && S.game) duckAskAt = Date.now() + 5000;      // спрошу после игры
    else if (duckAskAt && Date.now() >= duckAskAt) duckOffer();
    return;
  }
  if (!duckCall) { duckCall = true; duckLoud = ''; duckAskAt = 0; duckBusy = true; duckLoad().finally(() => { duckBusy = false; }); return; }      // настройку Windows могли поменять
  const player = S.media && S.media.playing ? S.media.app || '' : null;      // '' — Windows не сказала, чья музыка: узнаем по звуку
  if (S.winDuck == null) return;
  if (S.winDuck !== 3) { duckLoud = S.game ? 'game' : duckLoud || (player != null ? 'music' : ''); return; }      // глушит сам Windows
  if (S.duck || duckSkip || S.game || !duckOn() || player == null || duckTried === player) return;      // в игре музыку не трогаю
  duckTried = player; duckBusy = true;
  invoke('music_duck', { player, call: S.callApp, percent: S.duckTo }).then((d) => {
    if (!d) return;
    S.duck = { ...d, at: Date.now() }; duckAt = 0; duckWait = 0; duckSave();
    if (S.mode === 'compact') toast('note', 'Call', 'music is quieter', null);
  }).catch(() => {}).finally(() => { duckBusy = false; render(); });
}
function duckBack() {
  const d = S.duck;
  duckBusy = true; duckAt = Date.now();
  return invoke('music_back', { key: d.key, was: d.was, now: d.now }).then((how) => {
    // Плеер закрыт или молчит: Windows запомнила ему тихую громкость — вернуть, когда зазвучит.
    if (how === 'absent' && Date.now() - d.at < DUCK_KEEP) { duckWait = Math.min(60e3, Math.max(3000, duckWait * 2)); return; }
    if (S.duck === d) { S.duck = null; duckSave(); }
  }).catch(() => {}).finally(() => { duckBusy = false; render(); });
}
// Был созвон под музыку или в игре, и Windows глушила всё: предложить один раз, прямо у островка. Он занят — подождать свободной минуты.
function duckOffer() {
  if (S.duckAsked || S.winDuck === 3 || !duckOn() || Date.now() - duckAskAt > 15 * 60e3) { duckAskAt = 0; return; }
  if (S.mode !== 'compact' || S.drop || S.toast) return;
  const game = duckLoud === 'game';
  const ok = offer('duck', [
    { id: 'duck-only', ic: 'note', label: game ? 'I\'ll lower only the music' : 'I\'ll lower the music and leave the game alone', text: 'Yes', run: duckOnly },
    { id: 'duck-no', ic: 'x', label: 'Let Windows decide', run: () => {} },
  ], { ic: 'mic', html: game ? 'Keep the game loud during calls?' : 'Lower only the music during calls?' }, 9000);
  if (ok) { duckAskAt = 0; S.duckAsked = true; store.set('duckAsked', true); }
}
// Windows больше не глушит всё подряд — этим занимается Saar, и только с музыкой. Как было — запоминаем.
function duckOnly() {
  const was = S.winDuck;
  winDuckSet(3, () => {
    if (was != null && was !== 3) { S.winDuckWas = was; store.set('winDuckWas', was); }
    duckSkip = talking();
    toast('note', duckSkip ? 'Another time' : 'During calls', 'only music gets quieter', null);
  });
}
// Поменять настройку Windows. Не вышло само — окно «Звук» осталось на экране: подсказать строку и подождать минуту.
function winDuckSet(how, then) {
  const ask = (set) => invoke('windows_ducking', { set }).then((v) => (T ? v : how)).catch(() => null);
  const stop = () => { clearInterval(duckLook); S.duckHelp = null; };
  const done = () => { stop(); S.winDuck = how; then(); render(); };
  stop();
  ask(how).then((v) => {
    if (v === how) { done(); return; }
    S.duckHelp = how;
    offer('duck-help', [{ id: 'duck-ok', text: 'Got it', label: 'In the Sound window that opened', run: () => {} }], { ic: 'volume', html: `“Communications”: ${DUCK_ROWS[how]} and “OK”` }, 20e3);
    render();
    let left = 30;
    duckLook = setInterval(() => ask(null).then((now) => { if (now === how) done(); else if (!--left) { stop(); render(); } }), 2000);
  });
}
function duckNext() {
  S.duckTo = DUCK_TO[(DUCK_TO.indexOf(S.duckTo) + 1) % DUCK_TO.length]; store.set('duckTo', S.duckTo);
  if (!S.duckTo) {
    if (S.winDuckWas != null) winDuckSet(S.winDuckWas, () => { S.winDuckWas = null; store.set('winDuckWas', null); });
    if (S.duck) duckBack();
  }
  render();
}
const duckLoad = () => invoke('windows_ducking', { set: null }).then((v) => { S.winDuck = T ? v : S.winDuck == null ? 1 : S.winDuck; render(); }).catch(() => {});
// Карточка «Созвон» в «Сценариях».
function duckActs() {
  if (!S.sc.call) return '';
  const to = `<button class="cap small" data-a="duck-to" aria-label="Music during calls" title="How much of the music volume to keep">${icon('note', 14)}${S.duckTo ? `Music ${S.duckTo}%` : 'Leave music alone'}</button>`;
  return S.duckTo && S.winDuck != null && S.winDuck !== 3 ? `<button class="cap small" data-a="duck-only" title="Windows will stop muting everything, Saar will lower only the music">${icon('note', 14)}Lower only the music</button>` : to;
}
const duckState = () => (S.duckHelp != null ? ` · one step is left for you: the Sound window, the Communications tab, ${DUCK_ROWS[S.duckHelp]} and “OK”`
  : S.duck && callNow() ? ` · ${S.duck.name}: volume ${S.duck.now}% instead of ${S.duck.was}%`
  : duckOn() && S.winDuck != null && S.winDuck !== 3 ? ' · during calls Windows itself lowers everything, the game too'
  : duckOn() && duckSkip ? ' · only the music gets quieter — from the next call' : '');
