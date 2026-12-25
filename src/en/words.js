// Сделано из src/words.js (lang/build.js) — править там.
/* Переводчик на самом ПК (0.36): движок и модели Firefox (Mozilla, лицензия MPL-2.0). Работает в отдельном потоке этой
   страницы (tr/worker.js), текст никуда не отправляется. Модели скачиваются один раз и только по нажатию — words_* в lib.rs.
   На русский (субтитры, живой перевод, перевод со снимка) и на английский (0.48, «Ответ по-английски») — у каждого свой поток:
   память движок отдаёт, только когда поток закрыт. Переводит эта страница за все окна: они просят событием words-ask,
   ответ — words-said. */
const WORDS_IDLE = 3 * 60e3;      // движок не нужен — отпускаем
const WORDS_OVER = 30e3;          // перевод выключили сами — отпускаем быстрее

// log — имя в журнале, to — чьи файлы просить у lib.rs, pairs — { пара языков: [файл модели, файл словаря, первое слово] }.
function wordsEngine({ log, to, idle, pairs }) {
  let thread = null, loading = null, pair = '', rest = 0, n = 0;
  const wait = new Map();
  const call = (message, move = []) => new Promise((ok, no) => {
    const id = ++n;
    wait.set(id, [ok, no]);
    thread.postMessage({ id, ...message }, move);
  });
  function stop(why = 'the engine is off') {
    clearTimeout(rest);
    if (thread) thread.terminate();
    thread = null; loading = null;
    wait.forEach(([, no]) => no(new Error(why)));
    wait.clear();
  }
  // Отпустить движок, если за это время ничего не попросят перевести.
  function release(ms) {
    clearTimeout(rest);
    if (thread) rest = setTimeout(() => { invoke('note', { text: `${log} rest` }); stop(); }, ms);
  }
  // Пара в потоке одна: вторая рядом заняла бы ещё полгигабайта.
  function start(want) {
    if (loading && pair === want) return loading;
    if (thread) stop('another language is needed');
    pair = want;
    const t0 = performance.now(), [model, vocab, first] = pairs[want], own = thread = new Worker('tr/worker.js');
    own.onmessage = ({ data }) => {
      const w = wait.get(data.id);
      if (!w) return;
      wait.delete(data.id);
      if (data.error) w[1](new Error(data.error)); else w[0](data.out);
    };
    own.onerror = (e) => { invoke('note', { text: `${log} thread error ${e.message}` }); if (thread === own) stop('the engine stopped'); };
    const now = loading = (async () => {
      const files = await Promise.all([model, vocab].map((index) => invoke('words_piece', to ? { index, to } : { index })));
      if (thread !== own) throw new Error('the engine is no longer needed');
      await call({ load: want, model: files[0], vocab: files[1] }, files);
      // Первый перевод собирает модель целиком, это ещё полсекунды: пусть пройдёт до настоящих слов. Потом занятая загрузкой
      // память уже не нужна — её забирает Windows (words_warm в lib.rs).
      await call({ tr: [want], texts: [first] });
      invoke('note', { text: `${log} loaded ${want} ms=${Math.round(performance.now() - t0)}` });
      setTimeout(() => invoke('words_warm'), 1500);
    })();
    now.catch((e) => { invoke('note', { text: `${log} load failed ${e}` }); if (thread === own) stop(String(e)); });
    return now;
  }
  async function translate(lines, want) {
    await start(want);
    release(idle);
    // Пустые строки и строки без букв переводить нечего: движок вернул бы их с лишними знаками.
    const real = lines.map((l, i) => [l.trim(), i]).filter(([l]) => /\p{L}/u.test(l));
    if (!real.length) return lines;
    const said = await call({ tr: [want], texts: real.map(([l]) => l) }), out = [...lines];
    real.forEach(([, i], k) => { out[i] = said[k]; });
    return out;
  }
  return { start, translate, release, stop };
}

const wordsHome = wordsEngine({ log: 'words', idle: WORDS_IDLE, pairs: { enru: [0, 1, 'Hello.'] } });
const wordsAway = wordsEngine({ log: 'words-en', to: 'en', idle: 90e3, pairs: { ruen: [0, 1, 'Привет.'], uken: [2, 3, 'Привіт.'] } });
const { release: wordsRelease, stop: wordsStop } = wordsHome;
const wordsTranslate = (lines) => wordsHome.translate(lines, 'enru');
/* Русское или украинское — по-английски. Короткое — языком чатов (slang.js), длинное — как есть. */
async function wordsEnglish(lines) {
  const text = lines.join(' ');
  if (lines.length === 1 && text.length <= 300) return [await toEnglish(text, wordsAway.translate)];
  return wordsAway.translate(lines, slangUkr(text) ? 'uken' : 'ruen');
}
// Просьба другого окна (событие words-ask, слушатель — в app.js).
async function wordsAnswer({ id, lines, to }) {
  let answer;
  try { answer = { id, out: await (to === 'en' ? wordsEnglish : wordsTranslate)(lines) }; } catch (error) { answer = { id, error: String((error && error.message) || error) }; }
  if (T) T.event.emit('words-said', answer);
}
