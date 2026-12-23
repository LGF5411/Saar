// Сделано из src/modes.js (lang/build.js) — править там.
/* Режимы (0.43, его идея 23.12): Работа, Игра, Отдых. Saar подстраивается под занятие: что стоит первым на «Главной», о чём он говорит
   и о чём пока молчит. Вкладки при этом остаются на своих местах.
   Чем занят человек, видно по программе впереди, а в браузере — по названию вкладки (src-tauri/sys/src/doing.rs). Это живёт в памяти и никуда
   не уходит; на диске только выбранный режим и ответы вроде «LightBurn — для работы». Когда не ясно — один тихий вопрос рядом с капсулой. */
const MODES = {
  work: { ic: 'brief', name: 'Work', ask: 'Working?', say: 'I only call when it matters; giveaways and game tips can wait' },
  game: { ic: 'gamepad', name: 'Game', ask: 'Playing?', say: 'I stay quiet during the game and show everything that came after it' },
  rest: { ic: 'sofa', name: 'Relax', ask: 'Switch to Relax?', say: 'Giveaways, the weather and your day, with no break reminders' },
};
let mdTest = false;                 // проверка: минуты идут как секунды (SAAR_MODE_TEST)
const mdMs = (min) => min * (mdTest ? 1000 : 60e3);
const MD_HOLD = 120;                // минут: выбранное руками столько сам не меняю
const MD_SEE = 10;                  // и столько после выбора не спрашиваю: Saar судит по последним десяти минутам
const MD_AGAIN = 180;               // не ответили — о том же занятии спрошу не раньше
const MD_NO = 600;                  // ответ «Нет» — до завтра
const MD_GAP = 45;                  // между любыми двумя вопросами
const MD_ASK = 12e3;                // столько вопрос держится рядом с капсулой, мс
let mdAskedAt = 0, mdTold = 0;

// Первый раз режим берётся по часам: в будни днём «Работа», вечером и в выходные «Отдых».
function mdFirst() {
  const d = new Date(), h = d.getHours();
  return { id: d.getDay() % 6 && h >= 8 && h < 18 ? 'work' : 'rest', how: 'start', at: 0, why: '' };
}
const mdLoad = () => { const was = store.get('md', null); return was && MODES[was.id] ? { why: '', ...was } : mdFirst(); };
// Режим выбран руками недавно: пока спрашиваю, а не меняю.
const mdHeld = () => S.md.how === 'hand' && Date.now() - S.md.at < mdMs(MD_HOLD);
const mdSelf = () => S.mdOn && !mdHeld();
const mdQuoted = (id) => `${MODES[id].name} mode`;

// how: start — по часам, auto — заметил сам, answer — ответили «Да», hand — выбран в островке; why — по какой программе видно.
function mdSet(id, how, why = '') {
  const was = S.md.id;
  S.md = { id, how, at: Date.now(), why };
  mdKeep();
  invoke('note', { text: `mode ${id} how=${how} was=${was}` });
  render();
}
const mdKeep = () => store.set('md', { id: S.md.id, how: S.md.how, at: S.md.at });
// Режим остаётся, но больше не держится как выбранный руками.
const mdLoose = () => { S.md = { ...S.md, how: 'start' }; mdKeep(); };
// Вместе с «Работой», когда её выбрали в островке: рабочее место и фокус.
function mdTogether() {
  const place = S.places.find((p) => p.id === S.mdWith.place);
  if (S.mdWith.focus && !focusNow()) startFocus(S.focusMin);
  if (place) placeGo(place.id);
}

/* ---------- узнаёт сам, а где не ясно — спрашивает ---------- */
// Что сказала программа: занятие стало другим или незнакомой программой пользуются давно.
function mdEvent(p) {
  if (p.what === 'new') return mdNew(p);
  S.doing = p.kind ? { kind: p.kind, name: p.name, at: Date.now() } : null;
  mdTick();
}
function mdTick() {
  const d = S.doing, now = Date.now();
  if (!S.mdOn || S.intro || !d || d.kind === S.md.id || now - d.at > 15 * 60e3) return;
  // Игра на весь экран видна точно, и спрашивать в ней нельзя.
  if (S.game) { if (d.kind === 'game') mdSet('game', 'auto', d.name); return; }
  if (d.kind === 'rest' && focusNow()) return;      // идёт фокус: видео — часть работы
  if (now - (S.mdNo[d.kind] || 0) < mdMs(MD_NO)) return;
  if (S.md.how === 'hand' && now - S.md.at < mdMs(MD_SEE)) return;
  if (S.mdAuto[d.kind] && !mdHeld()) {
    if (S.mode === 'open') return;      // раскрытую «Главную» под рукой не перестраиваю
    mdSet(d.kind, 'auto', d.name);
    if (++mdTold <= 3) toast(MODES[d.kind].ic, mdQuoted(d.kind), cut(d.name, 16), null);
    return;
  }
  if (now - (S.mdAsked[d.kind] || 0) < mdMs(MD_AGAIN) || !mdQuiet()) return;
  S.mdAsked = { ...S.mdAsked, [d.kind]: now }; store.set('mdAsked', S.mdAsked);
  mdAsk(d.kind, MODES[d.kind].ask, () => mdYes(d.kind, d.name), () => {
    S.mdNo = { ...S.mdNo, [d.kind]: Date.now() }; store.set('mdNo', S.mdNo);
  }, `Keep ${MODES[S.md.id].name}`);
}
const mdQuiet = () => Date.now() - mdAskedAt > mdMs(MD_GAP) && freeQuiet();
function mdAsk(kind, text, yes, no, noLabel) {
  mdAskedAt = Date.now();
  offer('mode', [
    { id: 'yes', text: 'Yes', label: mdQuoted(kind), run: yes },
    { id: 'no', text: 'No', label: noLabel, run: no },
  ], { ic: MODES[kind].ic, html: esc(text) }, MD_ASK);
}
// Ответили «Да»: дальше это занятие включается без вопроса.
function mdYes(kind, name) {
  used('modes');
  S.mdAuto = { ...S.mdAuto, [kind]: true }; store.set('mdAuto', S.mdAuto);
  mdSet(kind, 'answer', name);
  toast(MODES[kind].ic, mdQuoted(kind), 'automatic from now', null);
}
// Незнакомая программа уже десять минут впереди: спросить, запомнить ответ и больше про неё не спрашивать.
function mdNew(p) {
  if (!S.mdOn || S.intro || S.mdApps[p.exe] || !mdQuiet()) return;
  const was = S.mdSeen[p.exe] || { n: 0, at: 0 }, kind = p.game ? 'game' : 'work', name = p.name || gameName(p.exe);
  if (was.n >= 2 || Date.now() - was.at < mdMs(24 * 60)) return;
  S.mdSeen = { ...S.mdSeen, [p.exe]: { n: was.n + 1, at: Date.now() } }; store.set('mdSeen', S.mdSeen);
  const keep = (what) => { S.mdApps = { ...S.mdApps, [p.exe]: { kind: what, name } }; mdKnow(); };
  mdAsk(kind, `${cut(name, 20)}: ${p.game ? 'is it a game?' : 'is it for work?'}`, () => { keep(kind); mdYes(kind, name); }, () => keep('no'), 'Don\'t ask again');
}
// Ответы — программе: по ним она узнаёт занятие в следующий раз.
function mdKnow() {
  store.set('mdApps', S.mdApps);
  return invoke('doing_know', { apps: Object.fromEntries(Object.entries(S.mdApps).map(([exe, a]) => [exe, a.kind])) });
}

// Запуск: отдать программе прежние ответы; страница открылась заново — занятие уже может быть известно.
const mdStart = () => mdKnow().then((kind) => { if (kind && !S.doing) S.doing = { kind, name: '', at: Date.now() }; }).catch(() => {});

// О чём сейчас не время: в «Работе» — раздачи и советы для игр, в «Отдыхе» — перерывы.
const MD_HUSH = { work: ['free', 'coach'], game: [], rest: ['break'] };
const mdSays = (what) => !MD_HUSH[S.md.id].includes(what);

/* ---------- «Главная» ---------- */
function modeBar() {
  const w = S.weather, self = mdSelf();
  const tip = self ? 'Saar switches the mode by itself, going by the app in front. Click, and it will change only when you choose'
    : S.mdOn ? `You chose this mode, so I won't change it until ${clock(new Date(S.md.at + mdMs(MD_HOLD)))}. Click, and I'll go back to noticing by myself`
    : 'The mode changes only when you choose. Click, and Saar will notice what you\'re doing again';
  const go = (v, ic, name) => `<button class="md-ic" data-a="page" data-v="${v}" aria-label="${name}" title="${name}">${icon(ic, 19)}</button>`;
  return `<div class="mdbar">
    <div class="modes"><div class="md-set" role="radiogroup" aria-label="Mode">${Object.entries(MODES).map(([id, m]) => `<button class="md ${id === S.md.id ? 'on' : ''}" data-a="mode" data-v="${id}" role="radio" aria-checked="${id === S.md.id}">${icon(m.ic, 20)}<span>${m.name}</span></button>`).join('')}</div>
      <button class="md-self ${self ? 'on' : ''}" data-a="mode-self" aria-pressed="${self}" aria-label="Switch the mode automatically" title="${tip}">${icon('wand', 18)}</button></div>
    <span class="grow"></span>
    <button class="mdwx" data-a="page" data-v="${S.city || !T ? 'weather' : 'city'}" aria-label="Weather details" title="Weather">${icon(w ? sky(w.code, w.day)[0] : 'cloud', 20)}${w ? `<span>${deg(w.t)}</span>` : ''}</button>
    ${go('day', 'chart', 'Today')}${go('ai', 'spark', 'AI')}${nyPill()}</div>`;
}
// Плитка — одно дело: чья она, главное крупно, подробность мелко.
const mdHead = (ic, name, side = '') => `<div class="md-h">${icon(ic, 17)}<span>${name}</span>${side ? `<small>${side}</small>` : ''}</div>`;
const mdAct = ([a, v]) => `data-a="${a}"${v == null ? '' : ` data-v="${esc(v)}"`}`;
const mdBox = (act, head, body, big) => `<button class="tile ${big ? 'md-big' : 'md-t'}" ${mdAct(act)}>${head}${body}</button>`;
const mdTile = (act, ic, name, main, sub, side) => mdBox(act, mdHead(ic, name, side), `<div class="t-name">${main}</div><div class="t-sub">${sub}</div>`);
const mdNone = (main, sub) => `<div class="md-none"><b>${main}</b><small>${sub}</small></div>`;

// Работа: фокус, дела, буфер, снимок, рабочее место.
function mdFocus() {
  const t = focusNow(), side = S.sc.focus ? 'messages will wait' : '';
  if (t) {
    return mdBox(['tab', t.id], mdHead('focus', 'Focus is on', S.held ? `${msgsWord(S.held)} waiting` : side),
      `<div class="md-row"><div class="digits" data-b="mdfocus">${fmt(leftOf(t))}</div><span class="grow"></span><span class="md-more">until ${clock(new Date(t.end))}</span></div><div class="track"><i data-b="mdfocusbar"></i></div>`, true);
  }
  return `<div class="tile md-big still">${mdHead('focus', 'Focus', side)}
      <div class="md-row"><div class="digits">${S.focusMin}:00</div><span class="grow"></span>${[25, 50, 90].map((n) => `<button class="cap small ${n === S.focusMin ? 'on' : ''}" data-a="focus-min" data-v="${n}" aria-label="${n} minutes">${n}</button>`).join('')}<button class="cap fill md-go" data-a="focus-start" data-v="${S.focusMin}">${solid('play', 15)}Start</button></div></div>`;
}
function mdTodo() {
  const lists = S.notes.filter((n) => n.kind === 'list' && n.items.length), left = (n) => n.items.filter((i) => !i.done);
  const list = lists.find((n) => n.id === S.noteCur) || lists.find((n) => left(n).length) || lists[0];
  if (!list) return mdTile(['md-list', ''], 'todo', 'To-do', 'Write a list', 'and tick things off');
  const open = left(list), all = list.items.length, head = mdHead('todo', esc(noteTitle(list)), `${all - open.length} of ${all}`);
  return mdBox(['md-list', list.id], head, open.length ? open.slice(0, 2).map((i) => `<div class="md-do"><span class="tick"></span><span>${esc(i.text)}</span></div>`).join('')
    : '<div class="t-name">All done</div><div class="t-sub">add something new</div>');
}
function mdClip() {
  const img = S.clipLast === 'image' && S.clipImgs[0], n = S.clips.length + S.clipImgs.length;
  return mdBox(['page', 'clip'], mdHead('clip', 'Clipboard', n ? String(n) : ''), img ? `<div class="t-img"><img src="${img.url}" alt=""></div>`
    : S.clips.length ? `<div class="t-clip">${esc(S.clips[0].slice(0, 110))}</div>`
    : '<div class="t-name">Nothing yet</div><div class="t-sub">what you copy shows up here</div>');
}
function mdPlace() {
  const list = S.places, p = list[0];
  if (!p) return mdTile(['page', 'places'], 'windows', 'Workspace', 'Remember windows', 'and open them with a word');
  if (list.length === 1) return mdTile(['place-go', p.id], 'windows', 'Workspace', esc(p.name), `open ${plCount(p.spots.length)}`);
  return mdTile(['page', 'places'], 'windows', 'Workspaces', esc(list.map((x) => x.name).join(', ')), 'open one of them', String(list.length));
}

// Игра: разбор прошлой, нагрузка на ПК, строка в игре, что закрывается перед ней, раздачи.
function mdPlay() {
  const p = S.plays[0];
  if (!p) return mdBox(['page', 'play'], mdHead('gauge', 'Game report'), mdNone('Play, and I\'ll report', 'what held the game back and what to turn down: after five minutes in full screen'), true);
  const [ic, who] = PLAY_WHO[p.limit] || PLAY_WHO[''];
  return mdBox(['md-play'], mdHead('gauge', 'Last game report', `${esc(cut(p.name, 26))} · ${hm(p.mins * 60)}`), `<div class="md-row"><div class="digits">${p.fps || '—'}</div>
      <div class="md-two"><b>average FPS</b><small>${p.low ? `${p.low} at the worst moments` : p.fps ? playDay(p.at) : 'needs permission from Windows'}</small></div><span class="grow"></span><span class="md-why">${icon(ic, 15)}${who.charAt(0).toLowerCase() + who.slice(1)}</span></div>`, true);
}
function mdPc() {
  const s = S.stats, n = S.ck ? ckCount() : 0;
  const line = (ic, name, key) => `<div class="m-row">${icon(ic, 15)}<span class="m-name">${name}</span><span class="m-bar"><i data-b="${key}bar"></i></span><span class="m-val" data-b="${key}"></span></div>`;
  return mdBox(['page', n ? 'checkup' : 'pc'], mdHead('gauge', 'PC', n ? `${n} ${plural(n, ['tip', 'tips', 'tips'])}` : ''),
    s ? line('cpu', 'CPU', 'cpu') + line('ram', 'RAM', 'ram') + (s.gpu ? line('gpu', 'GPU', 'gpu') : line('down', 'Network', 'net')) : '<div class="t-sub">gathering data…</div>');
}
function mdBarTile() {
  const side = BAR_SIDES.find((x) => x[0] === barSide()) || BAR_SIDES[2], mode = BAR_MODES.find((x) => x[0] === S.barMode) || BAR_MODES[1];
  return S.gameOn ? mdTile(['page', 'game'], 'chart', 'Game bar', 'FPS, load, ping', `${mode[1].toLowerCase()} · ${side[1].toLowerCase()}`)
    : mdTile(['page', 'game'], 'chart', 'Game bar', 'Off', 'FPS, load and ping over the game');
}
function mdClose() {
  const exe = S.gameExe, picked = (exe && S.sc.game && S.gameClose[exe]) || [], game = (S.plays.find((p) => p.exe === exe) || {}).name || gameName(exe);
  return picked.length ? mdTile(['page', 'game'], 'x', 'Close before a game', esc(gameName(picked[0])) + (picked.length > 1 ? ` and ${picked.length - 1} more` : ''), `${esc(cut(game, 20))}, back afterwards`)
    : mdTile(['page', 'game'], 'x', 'Close before a game', 'Nothing yet', 'choose apps');
}
function mdFree() {
  const list = S.freeOn ? freeWaiting() : [], g = list[0];
  if (!S.freeOn) return mdTile(['page', 'free'], 'gift', 'Game giveaways', 'Off', 'Epic and Steam, yours to keep');
  return g ? mdTile(['page', 'free'], 'gift', `Free on ${FREE_NAME[g.store]}`, esc(g.title), freeTill(g), list.length > 1 ? `${list.length - 1} left` : '')
    : mdTile(['page', 'free'], 'gift', 'Game giveaways', 'Nothing now', 'I\'ll say when there is');
}

// Отдых: плеер (или погода, когда тихо), субтитры, раздачи, день в цифрах, вечер.
function mdPlayer() {
  const m = S.media;
  return `<div class="tile md-big md-play still">
      <button class="md-song" data-a="tab" data-v="media" aria-label="Open music">${S.art ? `<img class="art" src="${S.art}" alt="">` : `<span class="art">${icon('note', 26)}</span>`}
        <span class="grow"><span class="title">${esc(m.title)}</span><span class="sub">${esc(m.artist || '')}</span>${m.duration_ms ? '<span class="track"><i data-b="mdsong"></i></span>' : ''}</span></button>
      <button class="glyph" data-a="m-prev" aria-label="Previous track">${solid('prev', 20)}</button><button class="glyph" data-a="m-toggle" aria-label="${m.playing ? 'Pause' : 'Play'}">${solid(m.playing ? 'pause' : 'play', 26)}</button><button class="glyph" data-a="m-next" aria-label="Next track">${solid('next', 20)}</button></div>`;
}
function mdWeather() {
  const w = S.weather;
  if (!w) return mdBox(['page', S.city || !T ? 'weather' : 'city'], mdHead('cloud', 'Weather'), S.city ? mdNone('Checking the weather…', esc(S.city.name)) : mdNone('Choose a city', 'the weather now, by the hour and for the week'), true);
  const [ic, word] = sky(w.code, w.day), today = w.days[0], soon = w.rainIn != null ? `${w.t <= 0 ? 'snow' : 'rain'} in ~${w.rainIn} min` : `feels like ${deg(w.feels)}`;
  return mdBox(['page', 'weather'], mdHead('pin', esc(S.city ? S.city.name : ''), soon), `<div class="md-row md-sky">${icon(ic, 42)}<div class="digits">${deg(w.t)}</div>
      <div class="md-two"><b>${word.charAt(0).toUpperCase() + word.slice(1)}</b>${today ? `<small>${deg(today.min)} … ${deg(today.max)}</small>` : ''}</div><span class="grow"></span>
      ${w.hours.slice(1, 5).map((h) => `<span class="md-hr"><small>${hourText(h.h)}</small>${icon(sky(h.code, h.day)[0], 18)}<b>${deg(h.t)}</b></span>`).join('')}</div>`, true);
}
const mdSubs = () => (S.live ? mdTile(['live-open'], 'subs', 'Live translation', 'Translating now', esc(S.live.app || 'open and stop'))
  : mdTile(['live-move'], 'subs', 'Live translation', 'Subtitles, translated', 'select a spot on the screen'));
function mdDay() {
  const d = S.day, bits = d ? [d.game >= 60 ? `games ${hmShort(d.game)}` : '', d.music >= 60 ? `music ${hmShort(d.music)}` : ''].filter(Boolean).map((x) => x.replace(/ /g, '\u00a0')) : [];
  return S.dayOff ? mdTile(['page', 'day'], 'chart', 'Today', 'Not counting', 'turn on your day in numbers')
    : mdTile(['page', 'day'], 'chart', 'Today', d && d.pc >= 60 ? `${hmShort(d.pc)} at the PC` : 'The day has just begun', bits.join(' · ') || 'counted only on this PC');
}
function mdEve() {
  const deaf = S.screens && !S.screens.length;
  return S.sc.evening && !deaf ? mdTile(['page', 'scenes'], 'moon', 'Evening', `Dimmer, down to ${S.eveBri}%`, `by itself, from ${clock(eveWindow().start)} till morning`)
    : mdTile(['page', 'scenes'], 'moon', 'Evening', deaf ? 'The monitor won\'t listen' : 'Same as daytime', deaf ? 'use its own brightness buttons' : 'turn on a darker evening');
}

const MD_HOME = {
  work: () => [mdFocus, mdTodo, mdClip, () => mdTile(['snip', 'area'], 'crop', 'Screenshot', 'Part of the screen', 'text, translation, markup'), mdPlace],
  game: () => [mdPlay, mdPc, mdBarTile, mdClose, mdFree],
  rest: () => [S.media ? mdPlayer : mdWeather, mdSubs, mdFree, mdDay, mdEve],
};
// Чем занято прямо сейчас: микрофон, полка; заряд мыши — в «Игре» всегда, иначе когда садится.
function mdRows() {
  const d = S.periph && S.periph.devices[0], p = d ? periphPct(d) : null, mic = S.mic.app;
  return shelfRow() + (S.md.id === 'game' || (p != null && p <= 20 && !d.charging) ? devRow() : '')
    + (mic ? `<div class="microw">${icon(S.mic.muted ? 'micoff' : 'mic', 16)}<span class="grow">Microphone: <b>${esc(mic)}</b>${S.mic.muted ? ' · muted' : ''}</span><button class="cap small" data-a="mic-toggle">${icon(S.mic.muted ? 'mic' : 'micoff', 14)}${S.mic.muted ? 'Turn on' : 'Turn off'}</button></div>` : '');
}
const mdWhy = () => ((S.md.how === 'auto' || S.md.how === 'answer') && S.md.why ? `${esc(cut(S.md.why, 24))} is in front. ` : '');
const modeHome = () => `<div class="md-grid">${MD_HOME[S.md.id]().map((tile) => tile()).join('')}</div>
    ${mdRows()}
    <div class="md-say">${icon('bell', 14)}<span>${mdWhy()}${MODES[S.md.id].say}</span></div>`;
// То, что меняется каждую секунду: остаток фокуса и место в песне.
function mdUpdate(set, width) {
  const t = focusNow(), m = S.media;
  if (t) { set('mdfocus', fmt(leftOf(t))); width('mdfocusbar', 1 - leftOf(t) / t.total); }
  if (m && m.duration_ms) width('mdsong', m.position_ms / m.duration_ms);
}
const mdSig = () => [S.md.id, S.md.how, S.md.why, S.mdOn, mdHeld(), S.mdWith, S.focusMin, S.mdApps, (focusNow() || {}).id, S.live && S.live.app];

/* ---------- «Настройки», строка и кнопки ---------- */
function modesSet() {
  const apps = Object.entries(S.mdApps), place = S.places.find((p) => p.id === S.mdWith.place);
  const kind = (k) => (MODES[k] ? MODES[k].name.toLowerCase() : 'neither');
  return `
    <div class="set">${icon('wand', 18)}<span class="grow">The mode changes by itself: work, game, relax<small>it sees which app is in front, and the tab title in a browser · this stays on this PC</small></span><button class="switch ${S.mdOn ? 'on' : ''}" data-a="mode-on" role="switch" aria-checked="${!!S.mdOn}" aria-label="Switch the mode automatically"><i></i></button></div>
    <div class="set">${icon('brief', 18)}<span class="grow">Together with Work<small>when you choose it in the island</small></span>${S.places.length ? `<button class="cap small ${place ? 'on' : ''}" data-a="mode-place" title="Which workspace to open">${icon('windows', 14)}${place ? esc(cut(place.name, 16)) : 'Workspace'}</button>` : ''}<button class="cap small ${S.mdWith.focus ? 'on' : ''}" data-a="mode-focus" aria-pressed="${!!S.mdWith.focus}">${icon('focus', 14)}Focus ${S.focusMin}</button></div>
    ${apps.length ? `<div class="set md-apps">${icon('todo', 18)}<span class="grow">Answers about apps<small>click to forget</small></span><span class="chips">${apps.map(([exe, a]) => `<button class="cap small" data-a="mode-forget" data-v="${esc(exe)}" aria-label="Forget: ${esc(a.name)}">${esc(cut(a.name, 18))} · ${kind(a.kind)}${icon('x', 13)}</button>`).join('')}</span></div>` : ''}`;
}
// «режим отдых», «режим работы», «играю», «game mode».
const MD_WORDS = {
  work: /^(?:режим\s+(?:работ[аы]|робот[аи])|работаю|працюю|work(?:ing)?\s+mode|mode\s+work)$/i,
  game: /^(?:режим\s+(?:игр[аы]|гр[аи])|играю|граю|gam(?:e|ing)\s+mode|mode\s+game)$/i,
  rest: /^(?:режим\s+(?:отдыха?|відпочин(?:ок|ку))|отдыхаю|відпочиваю|(?:rest|relax)\s+mode|mode\s+rest)$/i,
};
function modeQuick(t) {
  const id = Object.keys(MD_WORDS).find((k) => MD_WORDS[k].test(t));
  return id ? { kind: 'mode', ic: MODES[id].ic, text: mdQuoted(id), hint: S.md.id === id ? 'already on' : 'Enter to turn on', id } : null;
}
const mdSave = (key, value) => { S[key] = value; store.set(key, value); render(); };
const MODE_ACTS = {
  mode: (v) => { const was = S.md.id; used('modes'); mdSet(v, 'hand'); if (v === 'work' && was !== v) mdTogether(); },
  // Палочка рядом с режимами: узнавать самому или менять только по нажатию.
  'mode-self': () => { if (mdSelf()) return mdSave('mdOn', false); mdLoose(); mdSave('mdOn', true); },
  'mode-on': () => { mdLoose(); mdSave('mdOn', !S.mdOn); },
  'mode-forget': (v) => { const { [v]: gone, ...left } = S.mdApps; S.mdApps = left; mdKnow(); render(); },
  'mode-focus': () => mdSave('mdWith', { ...S.mdWith, focus: !S.mdWith.focus }),
  'mode-place': () => { const ids = ['', ...S.places.map((p) => p.id)]; mdSave('mdWith', { ...S.mdWith, place: ids[(ids.indexOf(S.mdWith.place) + 1) % ids.length] }); },
  'focus-min': (v) => mdSave('focusMin', Number(v)),
  'md-play': () => { S.play = S.plays[0] ? S.plays[0].at : 0; go('play'); },
  'md-list': (v) => { if (v) { S.noteCur = v; store.set('noteCur', v); } else actions['note-new']('list'); go('note'); },
};
