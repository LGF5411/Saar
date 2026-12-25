// Сделано из src/hear.js (lang/build.js) — править там.
/* Перевод на слух (0.45): русские субтитры к английской речи — YouTube, стрим, кино, созвон. Saar слушает то, что играет на ПК (hear.rs):
   слова узнаёт то же распознавание, что у диктовки, переводит тот же переводчик, что у живого перевода, показывает то же окно (live.html).
   Всё на самом ПК, звук не сохраняется. Здесь — страница «Субтитры»: на слух или с экрана, скачать, чего не хватает, и где показывать;
   капсула и карточка, пока субтитры идут, — в live.js. */
const WORDS_SIZE = 31117736;      // переводчик — words-1
const HEAR_OVER = { none: 'There is nothing to play sound: no speakers or headphones', quiet: 'Captions are off: no English for 20 minutes' };
const HEAR_TOP = [[false, 'Bottom'], [true, 'Top']];

// По-английски островок показывает то, что сказано: переводчик ему не нужен.
const wordsHere = () => EN || !!(S.words && S.words.ready);
const hearReady = () => talkReady() && wordsHere();
/* Скачивание одной кнопкой: распознавание, переводчик или оба. S.hearGet — что из этого качаем сейчас. */
const hearParts = () => loadParts(S.hearGet, EN ? { ready: true } : S.words, WORDS_SIZE);
// Сколько уже есть и сколько всего: распознавание и переводчик words — те из них, которых ещё нет или которые качаем сейчас (get).
function loadParts(get, words, size) {
  const e = S.ears || {}, w = words || {}, now = get || {}, ears = e.size || TALK_SIZE;
  return [...(!e.ready || now.talk ? [[e.ready ? ears : e.have || 0, ears]] : []), ...(!w.ready || now.words ? [[w.ready ? size : (w.pct || 0) / 100 * size, size]] : [])];
}
const loadSum = (parts) => parts.reduce(([a, b], [have, size]) => [a + have, b + size], [0, 0]);
const hearBusy = () => !!((S.ears && S.ears.busy) || (S.hearGet && S.words && S.words.busy));
function hearLoad() {
  S.hearGet = { talk: !talkReady(), words: !wordsHere() };
  if (S.hearGet.talk) { S.ears = { ...S.ears, busy: true, error: '' }; invoke('talk_get'); }
  if (S.hearGet.words) { S.words = { busy: true, pct: 0 }; invoke('words_get'); }
  render();
}
// Скачалось последнее, чего не хватало.
function hearGot() {
  if (!S.hearGet || !hearReady()) return false;
  S.hearGet = null;
  if (!(S.mode === 'open' && S.page === 'subs')) notify('hear', 'subs', 'Captions are ready', 'Turn on: Screen → Subtitles', 10 * 60e3, true);
  return true;
}
function hearGo() {
  if (!hearReady()) { go('subs'); setMode('open'); return; }
  S.hearBad = '';
  invoke('hear_start');
  setMode('compact');
}
// Что помнить между запусками: что включали в прошлый раз (его же включит клавиша) и где показывать.
const hearSet = () => invoke('hear_set', { last: S.hearLast, top: S.hearTop });
function hearOver(p) {
  const text = HEAR_OVER[p.why] || `Speech recognition didn't answer${p.error ? ': ' + p.error : ''}`;
  if (S.mode === 'open') { S.hearBad = text; render(); } else talkSay(p.why === 'quiet' ? 'subs' : 'volume', text, 6000);
}
const hearSig = () => [S.hearTop, S.hearBad, S.hearGet && 1, S.page === 'subs' && hearBusy() && hearParts().map(([have]) => mbOf(have))];

/* ---------- страница «Субтитры» ---------- */
function pageSubs() {
  if (S.live) return pageLive();
  const ready = hearReady(), busy = hearBusy(), [have, size] = loadSum(hearParts()), e = S.ears || {}, w = S.words || {}, error = e.error || w.error;
  const way = (ic, name, text, button) => `<div class="tile still sb-way">${icon(ic, 24)}<b>${name}</b><small>${text}</small>${button}</div>`;
  const get = e.able === false ? '<span class="sb-no">This PC\'s processor lacks AVX2 instructions</span>'
    : ready ? `<button class="cap fill" data-a="hear-go">${icon('play', 16)}Turn on</button>`
    : busy ? `<button class="cap" data-a="hear-hold">${icon('pause', 16)}Pause</button>`
    : `<button class="cap fill" data-a="hear-get">${icon('download', 16)}${have > 1e6 ? `Finish · ${mbOf(size - have)} MB` : `Download · ${mbOf(size)} MB, just once`}</button>`;
  return `
    ${S.hearBad ? `<div class="hint pad bad">${icon('info', 13)}${esc(S.hearBad)}</div>` : ''}
    <div class="tiles">
      ${way('volume', 'By ear', EN ? 'YouTube, a stream, a film, a call: I listen to the PC\'s sound and write what is said at the bottom of the screen' : 'YouTube, a stream, a film, a call: I hear the English and write it in Russian at the bottom of the screen', get)}
      ${way('crop', 'From the screen', EN ? 'A game or a video with text in another language: select the spot, and the translation appears next to it' : 'A game or a video that already has English text: select the spot, and the translation appears next to it', `<button class="cap" data-a="live-move">${icon('crop', 16)}Select the spot</button>`)}
    </div>
    ${busy && !ready ? `<div class="tk-get"><span>Downloading: <b>${mbOf(have)}</b> of ${mbOf(size)} MB</span><div class="track"><i style="width:${(have / size * 100).toFixed(1)}%"></i></div></div>`
      : error && !ready ? `<div class="hint pad bad">${icon('info', 13)}Download failed: ${esc(error)}</div>` : ''}
    <div class="set">${icon('subs', 18)}<span class="grow">Where to show captions<small>on top of videos and games, clicks go through the captions</small></span>${HEAR_TOP.map(([top, name]) => `<button class="cap small ${top === S.hearTop ? 'on' : ''}" data-a="hear-top" data-v="${top ? 1 : ''}">${name}</button>`).join('')}</div>
    ${liveKeySet()}
    <div class="hint pad">${icon('info', 13)}The PC itself listens, the sound is not saved. While captions are on, about 0.5 GB of memory is needed; turn them off and it is given back</div>`;
}
const mdSubs = () => (S.live ? mdTile(['live-open'], 'subs', S.live.ear ? 'Captions by ear' : 'Live translation', 'Translating now', esc(S.live.app || 'open and stop'))
  : hearReady() ? mdTile(['hear-go'], 'subs', 'Subtitles', EN ? 'Speech as text' : 'Speech in Russian', EN ? 'I listen to what the PC plays' : 'I listen to the PC\'s English sound')
  : mdTile(['page', 'subs'], 'subs', 'Subtitles', EN ? 'For speech and on-screen text' : 'English into Russian', 'by ear or from the screen'));
// «на слух», «слушай видео» — начать; просто «субтитры» — то, что скачано.
const HEAR_ASK = /^(?:(?:перевод(?:и|ить)?|субтитры|переклад|субтитри)\s+на\s+слух|на\s+слух|(?:слушай|переводи)\s+(?:видео|звук|речь|фильм|кино|стрим|ютуб|youtube)|перевод\s+(?:видео|звука|речи|фильма|стрима|ютуба?|youtube)|live\s+captions?|captions?)$/i;
function hearQuick(t) {
  const subs = /^(?:субтитры|субтитри|subtitles?)$/i.test(t);
  if (!HEAR_ASK.test(t) && !(subs && hearReady())) return null;
  return S.live ? { kind: 'hear', ic: 'subs', text: 'Remove captions', hint: 'Enter — remove' }
    : hearReady() ? { kind: 'hear', ic: 'subs', text: EN ? 'Captions by ear: I write what is said' : 'Captions by ear: English speech in Russian', hint: 'Enter to turn on' }
    : { kind: 'hear', ic: 'subs', text: 'Captions by ear: for a video, a stream, a film', hint: 'Enter — open' };
}
const HEAR_ACTS = {
  'hear-go': () => hearGo(),
  'hear-get': () => hearLoad(),
  'hear-hold': () => { S.hearGet = null; invoke('talk_hold'); render(); },
  'hear-top': (v) => { S.hearTop = !!v; store.set('hearTop', S.hearTop); hearSet(); render(); },
};
