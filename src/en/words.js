// Сделано из src/words.js (lang/build.js) — править там.
/* Переводчик на самом ПК (0.36): движок и модель Firefox (Mozilla, лицензия MPL-2.0). Работает в отдельном потоке этой
   страницы (tr/worker.js), текст никуда не отправляется. Модель скачивается один раз и только по нажатию — words_* в lib.rs.
   Один на все окна: перевод с экрана и живой перевод просят его событием words-ask, ответ — words-said. */
const WORDS_IDLE = 3 * 60e3;      // движок держит в памяти около 400 МБ: не нужен — отпускаем
let wordsThread = null, wordsLoading = null, wordsRest = 0, wordsN = 0;
const wordsWait = new Map();

function wordsCall(message, move = []) {
  return new Promise((ok, no) => {
    const id = ++wordsN;
    wordsWait.set(id, [ok, no]);
    wordsThread.postMessage({ id, ...message }, move);
  });
}
function wordsStop(why = 'the engine is off') {
  clearTimeout(wordsRest);
  if (wordsThread) wordsThread.terminate();
  wordsThread = null; wordsLoading = null;
  wordsWait.forEach(([, no]) => no(new Error(why)));
  wordsWait.clear();
}
function wordsStart() {
  if (wordsLoading) return wordsLoading;
  const t0 = performance.now();
  wordsThread = new Worker('tr/worker.js');
  wordsThread.onmessage = ({ data }) => {
    const w = wordsWait.get(data.id);
    if (!w) return;
    wordsWait.delete(data.id);
    if (data.error) w[1](new Error(data.error)); else w[0](data.out);
  };
  wordsThread.onerror = (e) => { invoke('note', { text: `words thread error ${e.message}` }); wordsStop('the engine stopped'); };
  wordsLoading = (async () => {
    const [model, vocab] = await Promise.all([0, 1].map((index) => invoke('words_piece', { index })));
    await wordsCall({ load: 'enru', model, vocab }, [model, vocab]);
    invoke('note', { text: `words loaded ms=${Math.round(performance.now() - t0)}` });
  })();
  wordsLoading.catch((e) => { invoke('note', { text: `words load failed ${e}` }); wordsStop(String(e)); });
  return wordsLoading;
}
async function wordsTranslate(lines) {
  await wordsStart();
  clearTimeout(wordsRest);
  wordsRest = setTimeout(() => { invoke('note', { text: 'words rest' }); wordsStop(); }, WORDS_IDLE);
  // Пустые строки и строки без букв переводить нечего: движок вернул бы их с лишними знаками.
  const real = lines.map((l, i) => [l.trim(), i]).filter(([l]) => /\p{L}/u.test(l));
  if (!real.length) return lines;
  const said = await wordsCall({ tr: ['enru'], texts: real.map(([l]) => l) }), out = [...lines];
  real.forEach(([, i], n) => { out[i] = said[n]; });
  return out;
}
// Просьба другого окна (событие words-ask, слушатель — в app.js).
async function wordsAnswer({ id, lines }) {
  let answer;
  try { answer = { id, out: await wordsTranslate(lines) }; } catch (error) { answer = { id, error: String((error && error.message) || error) }; }
  if (T) T.event.emit('words-said', answer);
}
