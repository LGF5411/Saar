// Сделано из src/reply.js (lang/build.js) — править там.
/* Ответ по-английски (0.48): держишь клавишу диктовки вместе с Shift и говоришь по-русски или по-украински, а в чат Discord, Steam или
   браузера печатается по-английски. Слушает и печатает talk.rs, а переводит эта страница: язык чатов — slang.js, модели Firefox —
   words.js (36 МБ, скачиваются один раз и только по нажатию). Капсула и страница — общие с диктовкой, в talk.js. Enter нажимает человек. */
const REPLY_SIZE = 36340042;      // переводчик на английский — words-2

const replyWords = () => !!(S.wordsEn && S.wordsEn.ready);
const replyReady = () => talkReady() && replyWords();
const replyKeyName = () => (S.talkKey === 'f8' ? 'Shift + F8' : 'Ctrl + Alt + Shift + D');

/* ---------- скачать и включить клавишу ---------- */
// Одной кнопкой — всё, чего не хватает: переводчик, а у кого ещё нет диктовки, то и распознавание. S.replyGet — что из этого качаем сейчас.
const replyParts = () => loadParts(S.replyGet, S.wordsEn, REPLY_SIZE);
function replyLoad() {
  S.replyGet = { talk: !talkReady(), words: !replyWords() };
  if (S.replyGet.talk) { S.ears = { ...S.ears, busy: true, error: '' }; invoke('talk_get'); }
  if (S.replyGet.words) { S.wordsEn = { busy: true, pct: 0 }; invoke('words_get', { to: 'en' }); }
  render();
}
// Скачалось последнее, чего не хватало.
function replyGot() {
  if (!S.replyGet || !replyReady()) return;
  S.replyGet = null;
  if (!(S.mode === 'open' && S.page === 'talk')) notify('reply', 'translate', 'Reply in English is ready', S.talkKey ? `Hold ${replyKeyName()} and speak Russian` : 'To start: Notes → Dictation', 10 * 60e3, true);
}
function replyEvent(p) {
  S.wordsEn = p.state === 'get' ? { busy: true, pct: p.pct } : p.state === 'ready' ? { ready: true } : p.state === 'error' ? { error: p.error || 'didn\'t work' } : {};
  if (p.state === 'none') wordsAway.stop();
  if (p.state === 'ready') replyGot();
  if (p.state !== 'get') replyHot();
  render();
}
// Клавиша занята у Windows, только пока есть чем слушать и переводить.
function replyHot() {
  const key = replyReady() ? S.talkKey : '';
  if (!key && S.replyHot === null) return;
  invoke('talk_key', { key, english: true }).then((ok) => { S.replyHot = key ? !!ok : null; render(); }).catch(() => {});
}

/* ---------- перевод ---------- */
// Начали говорить — переводчик просыпается: к концу фразы он готов. Язык — тот же, что в прошлый раз.
const replyWake = () => wordsAway.start(store.get('replyPair', 'ruen')).catch(() => {});
// talk.rs ждёт перевод сказанного (talk_said). Знакомое — «привет», «го ещё катку» — готово и без движка.
async function replySay({ id, text }) {
  let answer;
  try {
    answer = { text: await toEnglish(text, (lines, pair) => {
      if (pair !== store.get('replyPair', 'ruen')) store.set('replyPair', pair);
      return wordsAway.translate(lines, pair);
    }) };
  } catch (e) {
    answer = { error: String((e && e.message) || e) };
    replyLost();
  }
  invoke('talk_said', { id, ...answer });
}
// Не вышло — может, файла уже нет на диске (чистка, антивирус). Клавиша остаётся: в ответ на неё Saar скажет, что не так, а не промолчит.
async function replyLost() {
  const w = await invoke('words_state', { to: 'en' }).catch(() => null);
  if (w && !w.ready && !w.busy && replyWords()) { S.wordsEn = { lost: true }; render(); }
}

/* ---------- страница «Диктовка», строка, кнопки ---------- */
// Показать, что это даст и что скачать; уже скачано — страница та же, а кнопка «Попробовать» на ней.
function replyFirst() {
  S.talkWant = 'reply';
  go('talk'); setMode('open');
}
function replySet() {
  const w = S.wordsEn || {}, ask = S.confirm === 'reply';
  const sub = w.busy ? `downloading the translator: ${w.pct || 0}%` : w.ready ? (S.replyHot === false ? 'the key is taken by another app, pick another one' : 'hold and speak Russian or Ukrainian')
    : w.lost ? 'the translator is gone from the disk, download it again' : w.error ? `the translator didn't download: ${esc(w.error)}` : 'speak Russian or Ukrainian, and English is typed into the chat';
  const buttons = w.busy ? '' : !w.ready ? `<button class="cap small" data-a="reply-get">${icon('download', 14)}${w.error || w.lost ? 'Try again' : `Download · ${mbOf(REPLY_SIZE)} MB`}</button>`
    : `${ask ? '' : `${S.talkKey && S.replyHot !== false ? replyKeyName().split(' + ').map((k) => `<kbd>${k}</kbd>`).join('') : ''}<button class="cap small" data-a="reply-try">${icon('mic', 14)}Try it</button>`}<button class="cap small ${ask ? 'ask' : ''}" data-a="reply-remove" aria-label="Delete the translator" title="Delete the translator, ${mbOf(REPLY_SIZE)} MB">${icon('trash', 14)}${ask ? 'Really delete?' : ''}</button>`;
  return `<div class="set">${icon('translate', 18)}<span class="grow">Reply in English<small>${sub}</small></span>${buttons}</div>`;
}
const replySig = () => [S.replyHot, S.wordsEn && [S.wordsEn.ready, S.wordsEn.busy, S.wordsEn.pct, S.wordsEn.error, S.wordsEn.lost], S.talkWant];
// Без рук в ту программу, где был курсор.
function replyGo() {
  setMode('compact');
  setTimeout(() => invoke('talk_start', { page: false, english: true }), 250);
}
const REPLY_ASK = /^(?:(?:ответ(?:ить|ь)?|печата(?:ть|й)|писать|пиши|диктовать|диктовка|чат)\s+(?:по-английски|на\s+английском)|по-английски|(?:відповісти|відповідь|писати)\s+англійською|англійською|(?:reply|answer|type|write)\s+in\s+english|in\s+english)$/i;
function replyQuick(t) {
  if (!REPLY_ASK.test(t)) return null;
  return replyReady() ? { kind: 'reply', ic: 'translate', text: 'Speak Russian and I\'ll type English where your cursor is', hint: 'Enter — start' }
    : { kind: 'reply', ic: 'translate', text: 'Reply in English: speak Russian, English is typed', hint: 'Enter — open' };
}
const REPLY_ACTS = {
  'reply-go': () => replyGo(),
  'reply-get': () => replyLoad(),
  'reply-try': () => { S.talkBad = null; invoke(S.talk ? 'talk_stop' : 'talk_start', { page: true, english: true }); render(); },
  'reply-remove': () => {
    if (S.confirm !== 'reply') { S.confirm = 'reply'; render(); setTimeout(() => { if (S.confirm === 'reply') { S.confirm = null; render(); } }, 4000); return; }
    S.confirm = null;
    invoke('words_remove', { to: 'en' });      // ответ — событием words-en
    render();
  },
};
