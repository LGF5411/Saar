/* Перевод на слух (0.45): русские субтитры к английской речи — YouTube, стрим, кино, созвон. Saar слушает то, что играет на ПК (hear.rs):
   слова узнаёт то же распознавание, что у диктовки, переводит тот же переводчик, что у живого перевода, показывает то же окно (live.html).
   Всё на самом ПК, звук не сохраняется. Здесь — страница «Субтитры»: на слух или с экрана, скачать, чего не хватает, и где показывать;
   капсула и карточка, пока субтитры идут, — в live.js. */
const WORDS_SIZE = 31117736;      // переводчик — words-1
const HEAR_OVER = { none: 'Звук играть не на чем: нет колонок и наушников', quiet: 'Субтитры выключены: 20 минут без английской речи' };
const HEAR_TOP = [[false, 'Внизу'], [true, 'Вверху']];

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
  if (!(S.mode === 'open' && S.page === 'subs')) notify('hear', 'subs', 'Субтитры на слух готовы', 'Включить: «Экран» → «Субтитры»', 10 * 60e3, true);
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
  const text = HEAR_OVER[p.why] || `Распознавание не ответило${p.error ? ': ' + p.error : ''}`;
  if (S.mode === 'open') { S.hearBad = text; render(); } else talkSay(p.why === 'quiet' ? 'subs' : 'volume', text, 6000);
}
const hearSig = () => [S.hearTop, S.hearBad, S.hearGet && 1, S.page === 'subs' && hearBusy() && hearParts().map(([have]) => mbOf(have))];

/* ---------- страница «Субтитры» ---------- */
function pageSubs() {
  if (S.live) return pageLive();
  const ready = hearReady(), busy = hearBusy(), [have, size] = loadSum(hearParts()), e = S.ears || {}, w = S.words || {}, error = e.error || w.error;
  const way = (ic, name, text, button) => `<div class="tile still sb-way">${icon(ic, 24)}<b>${name}</b><small>${text}</small>${button}</div>`;
  const get = e.able === false ? '<span class="sb-no">Процессору этого ПК не хватает команд AVX2</span>'
    : ready ? `<button class="cap fill" data-a="hear-go">${icon('play', 16)}Включить</button>`
    : busy ? `<button class="cap" data-a="hear-hold">${icon('pause', 16)}Остановить</button>`
    : `<button class="cap fill" data-a="hear-get">${icon('download', 16)}${have > 1e6 ? `Докачать · ${mbOf(size - have)} МБ` : `Скачать · ${mbOf(size)} МБ, один раз`}</button>`;
  return `
    ${S.hearBad ? `<div class="hint pad bad">${icon('info', 13)}${esc(S.hearBad)}</div>` : ''}
    <div class="tiles">
      ${way('volume', 'На слух', EN ? 'YouTube, стрим, кино, созвон: слушаю звук ПК и пишу сказанное внизу экрана' : 'YouTube, стрим, кино, созвон: слышу английскую речь и пишу по-русски внизу экрана', get)}
      ${way('crop', 'С экрана', EN ? 'Игра или видео, где надписи на другом языке: выдели место, и перевод встанет рядом' : 'Игра или видео, где английский текст уже есть: выдели место, и перевод встанет рядом', `<button class="cap" data-a="live-move">${icon('crop', 16)}Выделить место</button>`)}
    </div>
    ${busy && !ready ? `<div class="tk-get"><span>Скачиваю: <b>${mbOf(have)}</b> из ${mbOf(size)} МБ</span><div class="track"><i style="width:${(have / size * 100).toFixed(1)}%"></i></div></div>`
      : error && !ready ? `<div class="hint pad bad">${icon('info', 13)}Не скачалось: ${esc(error)}</div>` : ''}
    <div class="set">${icon('subs', 18)}<span class="grow">Где показывать на слух<small>поверх видео и игр, клики проходят сквозь субтитры</small></span>${HEAR_TOP.map(([top, name]) => `<button class="cap small ${top === S.hearTop ? 'on' : ''}" data-a="hear-top" data-v="${top ? 1 : ''}">${name}</button>`).join('')}</div>
    ${liveKeySet()}
    <div class="hint pad">${icon('info', 13)}Слушает и переводит сам ПК, звук не сохраняется. Пока субтитры идут, нужно около 0,5 ГБ памяти, выключишь — отдам</div>`;
}
const mdSubs = () => (S.live ? mdTile(['live-open'], 'subs', S.live.ear ? 'Субтитры на слух' : 'Живой перевод', 'Уже переводит', esc(S.live.app || 'открыть и остановить'))
  : hearReady() ? mdTile(['hear-go'], 'subs', 'Субтитры', EN ? 'Речь — текстом' : 'Речь — по-русски', EN ? 'слушаю то, что играет на ПК' : 'слушаю английский звук ПК')
  : mdTile(['page', 'subs'], 'subs', 'Субтитры', EN ? 'К речи и надписям' : 'Английский — по-русски', 'на слух или с экрана'));
// «на слух», «слушай видео» — начать; просто «субтитры» — то, что скачано.
const HEAR_ASK = /^(?:(?:перевод(?:и|ить)?|субтитры|переклад|субтитри)\s+на\s+слух|на\s+слух|(?:слушай|переводи)\s+(?:видео|звук|речь|фильм|кино|стрим|ютуб|youtube)|перевод\s+(?:видео|звука|речи|фильма|стрима|ютуба?|youtube)|live\s+captions?|captions?)$/i;
function hearQuick(t) {
  const subs = /^(?:субтитры|субтитри|subtitles?)$/i.test(t);
  if (!HEAR_ASK.test(t) && !(subs && hearReady())) return null;
  return S.live ? { kind: 'hear', ic: 'subs', text: 'Убрать субтитры', hint: 'Enter — убрать' }
    : hearReady() ? { kind: 'hear', ic: 'subs', text: EN ? 'Субтитры на слух: пишу то, что говорят' : 'Субтитры на слух: английская речь по-русски', hint: 'Enter — включить' }
    : { kind: 'hear', ic: 'subs', text: 'Субтитры на слух: к видео, стриму, кино', hint: 'Enter — открыть' };
}
const HEAR_ACTS = {
  'hear-go': () => hearGo(),
  'hear-get': () => hearLoad(),
  'hear-hold': () => { S.hearGet = null; invoke('talk_hold'); render(); },
  'hear-top': (v) => { S.hearTop = !!v; store.set('hearTop', S.hearTop); hearSet(); render(); },
};
