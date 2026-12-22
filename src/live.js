/* Живой перевод (0.36): выделил место с субтитрами или репликами — Saar смотрит на него и сам переводит каждую новую.
   Смотрит и читает Rust (live_run в lib.rs, решения — sys/src/live.rs), перевод показывает своё сквозное окно (live.html),
   переводит сам ПК (words.js). Здесь — островок: кружок рядом с музыкой, карточка с последними репликами, пауза и «Убрать». */
const LIVE_KEEP = 60;             // столько реплик помнит карточка: только в памяти, с диска их не достать
const liveWord = (n) => `${n} ${plural(n, ['реплика', 'реплики', 'реплик'])}`;

function liveEvent(name, p) {
  if (name === 'on') {
    const was = S.live, cur = topOf();
    // Перенёс на другое место — реплики остаются: это то же кино.
    S.live = { state: 'on', app: p.app || '', at: Date.now(), zoom: store.get('liveZoom', 1), said: was ? was.said : [] };
    used('live');
    // Где следили в этой программе — то же место в следующий раз: по клавише сразу, в выделении (snip.html) — по Enter.
    if (p.app && p.place) {
      const [x, y, w, h, W, H] = p.place, others = livePlaces().filter((o) => o.app !== p.app || o.win[0] !== W || o.win[1] !== H);
      store.set('livePlaces', [...others, { app: p.app, win: [W, H], at: [x, y, w, h] }].slice(-30));
    }
    // Впереди остаётся то, что там было (музыка, таймер), перевод встаёт кружком рядом; капсула свободна — показывает его.
    if (cur && cur.kind !== 'live' && !(cur.kind === 'media' && !S.media.playing) && !(cur.kind === 'notice' && cur.n.quiet)) S.current = cur.id;
    else if (S.mode !== 'open') S.current = 'live';
    invoke('note', { text: `live island on app=${S.live.app}` });
    flow(1200);
  } else if (name === 'off') {
    S.live = null;
    if (S.current === 'live') S.current = null;
    flow(1200);
  } else if (!S.live) return;
  else if (name === 'paused') S.live.state = p ? 'paused' : 'on';
  else if (name === 'wait') { if (S.live.state !== 'paused') S.live.state = p || 'on'; }     // 'over' или 'gone'; пусто — снова видно
  else if (name === 'black') S.live.state = 'black';
  else if (name === 'said') {
    if (p.own) return;                                   // уже по-русски
    if (S.live.state === 'black') S.live.state = 'on';
    S.live.said = [{ n: p.n, src: p.src, out: p.out || '', why: p.failed || '', at: Date.now() }, ...S.live.said.filter((s) => s.src !== p.src)].slice(0, LIVE_KEEP);
  }
  render();
}
// Ctrl+Alt+Shift+T, не уходя из игры: идёт — выключить, не идёт — следить там же, где в прошлый раз. Места в этом окне ещё нет
// или переводчик не скачан — открывается выделение, там это и решается.
async function liveKey() {
  const L = S.live, k = window.devicePixelRatio || 1;
  if (L) { if (L.state === 'paused') invoke('live_pause', { on: false }); else invoke('live_stop'); return; }
  const at = livePlaceOf(await invoke('live_front'), screen.width * k, screen.height * k);
  if (at && at.same && await wordsReady()) invoke('live_here', { x: at.x, y: at.y, w: at.w, h: at.h });
  else invoke('snip_start', { mode: 'live' });
}
const liveSig = () => (S.live ? [S.live.state, S.live.app, S.live.zoom, S.live.said.length, S.live.said[0] && S.live.said[0].n + S.live.said[0].src.length, S.liveCopied] : 0) + JSON.stringify(S.words || 0);
const liveSay = () => ({ on: 'Слежу за текстом', paused: 'Перевод на паузе', over: 'Жду: окно перекрыто', gone: 'Окно закрылось, жду его', black: 'Это место не снимается' })[S.live.state];

function liveCapsule() {
  const L = S.live;
  return [icon(L.state === 'paused' ? 'pause' : 'translate'), `${L.state === 'on' ? 'Перевожу' : liveSay()}${L.app && L.state !== 'over' && L.state !== 'gone' ? ` <span>· ${esc(L.app)}</span>` : ''}`, L.state === 'on' ? '<i class="lv-eye"></i>' : ''];
}
function pageLive() {
  const L = S.live, paused = L.state === 'paused', last = L.said[0];
  const row = (s) => `<button class="lv" data-a="live-copy" data-v="${s.n}" title="Скопировать"><b>${esc(s.out || (s.why ? 'Не перевелось: ' + s.why : '…'))}</b><small>${esc(s.src.replace(/\n/g, ' '))}</small>${S.liveCopied === s.n ? icon('check', 15) : ''}</button>`;
  const sub = L.state === 'black' ? 'Фильмы с защитой и банки не дают себя снимать, перевести их не выйдет'
    : `${L.app ? esc(L.app) + '<span class="dot"></span>' : ''}${L.said.length ? liveWord(L.said.length) : 'как появится текст, покажу перевод рядом с ним'}`;
  return `
    <div class="row">
      <div class="art">${icon(paused ? 'pause' : 'translate', 26)}</div>
      <div class="grow"><div class="title">${liveSay()}</div><div class="sub">${sub}</div></div>
      <button class="cap" data-a="live-pause">${icon(paused ? 'play' : 'pause', 16)}${paused ? 'Дальше' : 'Пауза'}</button>
    </div>
    ${last ? `<div class="scroll lv-list">${L.said.map(row).join('')}</div>` : ''}
    <div class="buttons">
      <button class="cap fill grow" data-a="live-stop"${S.liveHot ? ' title="Или Ctrl + Alt + Shift + T. Ещё раз — снова на этом же месте"' : ''}>${icon('x', 16)}Убрать перевод</button>
      <button class="cap" data-a="live-move">${icon('crop', 16)}Другое место</button>
      <button class="cap" data-a="live-zoom" data-v="-1" aria-label="Мельче" title="Перевод на экране мельче">A−</button>
      <button class="cap" data-a="live-zoom" data-v="1" aria-label="Крупнее" title="Перевод на экране крупнее">A+</button>
    </div>`;
}
/* Строка на странице «Экран»: начать слежение или вернуться к идущему. */
function liveRow() {
  const L = S.live;
  return `<div class="recrow"><span class="rr-ic calm">${icon('translate', 20)}</span>
      <span class="grow"><b>Живой перевод</b><small>${L ? `${liveSay()}${L.app ? ' · ' + esc(L.app) : ''}` : 'субтитры и реплики в играх, сразу по-русски рядом с ними'}</small></span>
      ${L ? `<button class="cap" data-a="live-open">${icon('open', 16)}Открыть</button>` : `<button class="cap" data-a="live-move">${icon('crop', 16)}Выделить</button>`}</div>`;
}
/* Строки в «Настройках»: клавиша живого перевода и переводчик на самом ПК — скачать, увидеть, сколько занимает, удалить. */
function wordsSet() {
  const w = S.words || {}, what = 'английский → русский без интернета и дневного лимита';
  const sub = w.busy ? `скачиваю: ${w.pct || 0} %` : w.error ? `не скачался: ${esc(w.error)}` : w.ready ? `${what} · 31 МБ на диске` : `${what} · из Firefox, открытый`;
  const button = w.busy ? '' : w.ready ? `<button class="cap small" data-a="words-remove">${icon('trash', 14)}Удалить</button>` : `<button class="cap small" data-a="words-get">${icon('download', 14)}Скачать · 31 МБ</button>`;
  const hot = !S.trKey ? 'клавиша выключена вместе с Ctrl + Alt + T' : S.liveHot === false ? 'клавиша занята другой программой' : 'субтитры и реплики в игре, не уходя из неё · в первый раз выдели место';
  return `<div class="set">${icon('eye', 18)}<span class="grow">Живой перевод: включить там же, где в прошлый раз, и выключить<small>${hot}</small></span>${['Ctrl', 'Alt', 'Shift', 'T'].map((x) => `<kbd>${x}</kbd>`).join('')}</div>
    <div class="set">${icon('globe', 18)}<span class="grow">Переводчик на самом ПК<small>${sub}</small></span>${button}</div>`;
}
function wordsEvent(p) {
  S.words = p.state === 'get' ? { busy: true, pct: p.pct } : p.state === 'ready' ? { ready: true } : p.state === 'error' ? { error: p.error } : {};
  if (p.state === 'none') wordsStop();
  render();
}
const LIVE_ACTS = {
  'live-open': () => { S.current = 'live'; S.page = null; render(); },
  'words-get': () => { S.words = { busy: true, pct: 0 }; render(); invoke('words_get'); },
  'words-remove': () => invoke('words_remove'),
  'live-pause': () => invoke('live_pause', { on: S.live && S.live.state !== 'paused' }),
  'live-stop': () => { invoke('live_stop'); setMode('compact'); },
  'live-move': () => { setMode('compact'); setTimeout(() => invoke('snip_start', { mode: 'live' }), 150); },
  'live-zoom': (v) => {
    if (!S.live) return;
    S.live.zoom = Math.round(Math.min(1.8, Math.max(0.7, S.live.zoom + Number(v) * 0.15)) * 100) / 100;
    store.set('liveZoom', S.live.zoom);
    if (T) T.event.emit('live-size', S.live.zoom);
    render();
  },
  'live-copy': (v) => {
    const s = S.live && S.live.said.find((x) => String(x.n) === String(v));
    if (!s) return;
    copyOwn(s.out || s.src);
    S.liveCopied = s.n; render();
    setTimeout(() => { S.liveCopied = 0; render(); }, 1400);
  },
};
// «живой перевод», «субтитры» в строке: начать, а если уже идёт — убрать.
const LIVE_ASK = /^(?:живой\s+перевод|субтитры|перевод\s+субтитров|следи(?:ть)?\s+за\s+(?:текстом|субтитрами|экраном)|живий\s+переклад|субтитри|live(?:\s+translat\w*)?|subtitles?)$/i;
function liveQuick(t) {
  if (!LIVE_ASK.test(t)) return null;
  return S.live ? { kind: 'live', ic: 'translate', text: 'Убрать живой перевод', hint: 'Enter — убрать' }
    : { kind: 'live', ic: 'translate', text: 'Живой перевод: выдели место с субтитрами или репликами', hint: 'Enter — выделить' };
}
