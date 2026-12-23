/* Живой перевод (0.36): выделил место с субтитрами или репликами — Saar смотрит на него и сам переводит каждую новую.
   Смотрит и читает Rust (live_run в lib.rs, решения — sys/src/live.rs), перевод показывает своё сквозное окно (live.html),
   переводит сам ПК (words.js). На слух (0.45, S.live.ear) — то же самое, только слова берутся из звука: hear.rs и hear.js.
   Здесь — островок: кружок рядом с музыкой, карточка с последними репликами, пауза и «Убрать». */
const LIVE_KEEP = 60;             // столько реплик помнит карточка: только в памяти, с диска их не достать
const liveWord = (n) => `${n} ${plural(n, ['реплика', 'реплики', 'реплик'])}`;

function liveEvent(name, p) {
  if (name === 'on') {
    const was = S.live, cur = topOf(), ear = !!p.ear;
    // Перенёс на другое место — реплики остаются: это то же кино.
    S.live = { state: 'on', ear, app: p.app || '', at: Date.now(), zoom: store.get('liveZoom', 1), said: was && was.ear === ear ? was.said : [] };
    S.hearLast = ear; S.hearBad = ''; store.set('hearLast', ear);
    used(ear ? 'hear' : 'live');
    // Переводчик просыпается около секунды: пусть успеет к первым словам.
    if (ear && !EN) wordsTranslate(['']).catch(() => {});
    // Впереди остаётся то, что там было (музыка, таймер), перевод встаёт кружком рядом; капсула свободна — показывает его.
    if (!ear) readLoad();
    if (cur && cur.kind !== 'live' && !(cur.kind === 'media' && !S.media.playing) && !(cur.kind === 'notice' && cur.n.quiet)) S.current = cur.id;
    else if (S.mode !== 'open') S.current = 'live';
    invoke('note', { text: `live island on app=${ear ? 'ear' : S.live.app}` });
    flow(1200);
  } else if (name === 'off') {
    S.live = null;
    wordsRelease(WORDS_OVER);
    if (S.current === 'live') S.current = null;
    flow(1200);
  } else if (!S.live) return;
  else if (name === 'paused') S.live.state = p ? 'paused' : 'on';
  else if (name === 'wait') { if (S.live.state !== 'paused') S.live.state = p || 'on'; }     // 'over', 'gone', на слух — 'foreign'; пусто — снова можно
  else if (name === 'black') { S.live.state = 'black'; S.live.game = p === true; }
  else if (name === 'said') {
    if (p.own) return;                                   // уже по-русски
    if (S.live.state === 'black') S.live.state = 'on';
    S.live.said = [{ n: p.n, src: p.src, out: p.out || '', why: p.failed || '', at: Date.now() }, ...S.live.said.filter((s) => s.src !== p.src)].slice(0, LIVE_KEEP);
  }
  render();
}
const liveSig = () => (S.live ? [S.live.state, S.live.game, S.live.app, S.live.zoom, S.live.said.length, S.live.said[0] && S.live.said[0].n + S.live.said[0].src.length, S.liveCopied] : 0) + JSON.stringify([S.words || 0, S.read || 0]);
const liveSay = () => ({ on: !S.live.ear ? 'Слежу за текстом' : S.live.said.length && !EN ? 'Перевожу на слух' : 'Слушаю звук ПК', foreign: 'Говорят не по-английски', paused: 'Перевод на паузе', over: 'Жду: окно перекрыто', gone: 'Окно закрылось, жду его', black: 'Вижу только чёрный экран' })[S.live.state];

function liveCapsule() {
  const L = S.live, where = L.ear ? (L.state === 'on' ? 'на слух' : '') : L.state === 'on' || L.state === 'paused' ? esc(L.app) : '';
  return [icon(liveIcon()), `${L.state !== 'on' ? liveSay() : L.ear && EN ? 'Субтитры' : 'Перевожу'}${where ? ` <span>· ${where}</span>` : ''}`, L.state === 'on' ? '<i class="lv-eye"></i>' : ''];
}
const liveIcon = () => (S.live.state === 'paused' ? 'pause' : S.live.ear ? 'subs' : 'translate');
function pageLive() {
  const L = S.live, paused = L.state === 'paused', last = L.said[0];
  const row = (s) => `<button class="lv" data-a="live-copy" data-v="${s.n}" title="Скопировать"><b>${esc(s.out || (s.why ? 'Не перевелось: ' + s.why : '…'))}</b>${s.out === s.src ? '' : `<small>${esc(s.src.replace(/\n/g, ' '))}</small>`}${S.liveCopied === s.n ? icon('check', 15) : ''}</button>`;
  const sub = L.state === 'black' ? (L.game ? 'Если игра уже идёт, включи в её настройках «окно без рамки»: в полном экране она не даёт себя снимать' : 'Если субтитры уже идут, а перевода нет, это видео не даёт себя снимать')
    : L.state === 'foreign' ? 'Перевожу только с английского: заговорят по-английски, продолжу'
    : L.ear ? (L.said.length ? `${liveWord(L.said.length)}<span class="dot"></span>звук не сохраняется` : `как заговорят${EN ? '' : ' по-английски'}, субтитры встанут ${S.hearTop ? 'вверху' : 'внизу'} экрана`)
    : `${L.app ? esc(L.app) + '<span class="dot"></span>' : ''}${L.said.length ? liveWord(L.said.length) : 'как появится текст, покажу перевод рядом с ним'}`;
  return `
    <div class="row">
      <div class="art">${icon(liveIcon(), 26)}</div>
      <div class="grow"><div class="title">${liveSay()}</div><div class="sub">${sub}</div></div>
      <button class="cap" data-a="live-pause">${icon(paused ? 'play' : 'pause', 16)}${paused ? 'Дальше' : 'Пауза'}</button>
    </div>
    ${last ? `<div class="scroll lv-list">${L.said.map(row).join('')}</div>` : ''}
    ${L.ear ? '' : readSet()}
    <div class="buttons">
      <button class="cap fill grow" data-a="live-stop"${S.liveHot ? ` title="${L.ear ? 'Или Ctrl + Alt + Shift + T. Ещё раз — снова на слух' : 'Или Ctrl + Alt + Shift + T. Ещё раз — снова на этом же месте'}"` : ''}>${icon('x', 16)}${L.ear ? 'Убрать субтитры' : 'Убрать перевод'}</button>
      ${L.ear ? `<button class="cap" data-a="hear-top" data-v="${S.hearTop ? '' : 1}">${icon(S.hearTop ? 'down' : 'up', 16)}${S.hearTop ? 'Вниз' : 'Вверх'}</button>` : `<button class="cap" data-a="live-move">${icon('crop', 16)}Другое место</button>`}
      <button class="cap" data-a="live-zoom" data-v="-1" aria-label="Мельче" title="Перевод на экране мельче">A−</button>
      <button class="cap" data-a="live-zoom" data-v="1" aria-label="Крупнее" title="Перевод на экране крупнее">A+</button>
    </div>`;
}
/* Клавиша субтитров — в «Настройках» и на странице «Субтитры». */
function liveKeySet() {
  const hot = !S.trKey ? 'клавиша выключена вместе с Ctrl + Alt + T' : S.liveHot === false ? 'клавиша занята другой программой' : 'на слух или на том же месте экрана · работает и в игре, не уходя из неё';
  return `<div class="set">${icon('keyboard', 18)}<span class="grow">Субтитры: включить, как в прошлый раз, и выключить<small>${hot}</small></span>${['Ctrl', 'Alt', 'Shift', 'T'].map((x) => `<kbd>${x}</kbd>`).join('')}</div>`;
}
/* Строки в «Настройках»: клавиша субтитров и переводчик на самом ПК — скачать, увидеть, сколько занимает, удалить. */
function wordsSet() {
  const w = S.words || {}, what = 'английский → русский без интернета и дневного лимита';
  const sub = w.busy ? `скачиваю: ${w.pct || 0} %` : w.error ? `не скачался: ${esc(w.error)}` : w.ready ? `${what} · 31 МБ на диске` : `${what} · из Firefox, открытый`;
  const button = w.busy ? '' : w.ready ? `<button class="cap small" data-a="words-remove">${icon('trash', 14)}Удалить</button>` : `<button class="cap small" data-a="words-get">${icon('download', 14)}Скачать · 31 МБ</button>`;
  return `${liveKeySet()}
    ${EN ? '' : `<div class="set">${icon('globe', 18)}<span class="grow">Переводчик на самом ПК<small>${sub}</small></span>${button}</div>`}`;
}
/* Чтение английского: в русской Windows бывает только русское распознавание текста. Есть английское — предлагать нечего. */
function readLoad() { invoke('read_state').then((r) => { S.read = r; render(); }).catch(() => {}); }
function readSet() {
  const r = S.read;
  if (!r || (r.en && !r.added)) return '';
  const sub = r.en ? 'готово: субтитры читаются без путаницы в буквах' : r.busy ? 'Windows скачивает английское распознавание, обычно это около минуты'
    : r.error ? esc(r.error) : 'в Windows нет английского распознавания, и отдельные слова путаются · добавит сама Windows, бесплатно';
  return `<div class="set">${icon(r.en ? 'check' : 'text', 18)}<span class="grow">Читать английский точнее<small>${sub}</small></span>${r.en || r.busy ? '' : `<button class="cap small" data-a="read-add">${icon('download', 14)}Добавить</button>`}</div>`;
}
function wordsEvent(p) {
  S.words = p.state === 'get' ? { busy: true, pct: p.pct } : p.state === 'ready' ? { ready: true } : p.state === 'error' ? { error: p.error } : {};
  if (p.state === 'none') wordsStop();
  if (p.state === 'ready') hearGot();
  render();
}
const LIVE_ACTS = {
  'live-open': () => { S.current = 'live'; S.page = null; render(); },
  'words-get': () => { S.words = { busy: true, pct: 0 }; render(); invoke('words_get'); },
  'words-remove': () => invoke('words_remove'),
  'read-add': () => { S.read = { en: false, busy: true }; render(); invoke('read_add'); },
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
const LIVE_ASK = /^(?:живой\s+перевод|субтитры|перевод\s+субтитров|следи(?:ть)?\s+за\s+(?:текстом|субтитрами|экраном)|живий\s+переклад|субтитри|live(?:\s+translat\w*)?|translate\s+subtitles|subtitles?)$/i;
function liveQuick(t) {
  if (!LIVE_ASK.test(t)) return null;
  return S.live ? { kind: 'live', ic: 'translate', text: 'Убрать живой перевод', hint: 'Enter — убрать' }
    : { kind: 'live', ic: 'translate', text: 'Живой перевод: выдели место с субтитрами или репликами', hint: 'Enter — выделить' };
}
