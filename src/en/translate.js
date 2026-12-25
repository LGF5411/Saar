// Сделано из src/translate.js (lang/build.js) — править там.
// Перевод — общий для островка (index.html), окна выделения (snip.html) и живого перевода (live.html).
// Английский → русский, а русский и украинский → английский переводит сам ПК, если скачан нужный переводчик (words.js): без
// интернета и без лимита.
// Всё остальное — открытый сервис MyMemory без ключа: кириллица → английский, прочее → русский.
// Бесплатно — несколько тысяч знаков в день с одного адреса; кончились — предлагаем Google Переводчик в мини-окне.
// Английский Saar (страницы из src/en/, их собирает lang/build.js) переводит всё на английский, а сам английский — на второй язык:
// его называют в строке («translate hello to french»), и он запоминается; пока не назвали — язык страны из «Региона» Windows.
const EN = document.documentElement.lang === 'en', HOME = EN ? 'en' : 'ru';
const TR_CODES = 'en es de fr it pt pl uk ru et lv lt fi sv da no nl cs sk hu ro bg hr sr el tr ar he hi id vi th ja ko zh'.split(' ');
const TR_LAND = { AT: 'de', CH: 'de', DE: 'de', FR: 'fr', BE: 'fr', LU: 'fr', IT: 'it', PT: 'pt', BR: 'pt', PL: 'pl', UA: 'uk', RU: 'ru', BY: 'ru', KZ: 'ru', EE: 'et', LV: 'lv', LT: 'lt', FI: 'fi', SE: 'sv', DK: 'da', NO: 'no',
  NL: 'nl', CZ: 'cs', SK: 'sk', HU: 'hu', RO: 'ro', MD: 'ro', BG: 'bg', HR: 'hr', RS: 'sr', GR: 'el', CY: 'el', TR: 'tr', IL: 'he', IN: 'hi', ID: 'id', VN: 'vi', TH: 'th', JP: 'ja', KR: 'ko', CN: 'zh', TW: 'zh', HK: 'zh' };
const langName = (code) => (EN ? new Intl.DisplayNames('en', { type: 'language' }).of(code) : code === 'en' ? 'English' : 'English');
const langOf = (name) => TR_CODES.find((code) => langName(code).toLowerCase() === name.trim().toLowerCase()) || null;
function trSecond() {
  let own = {};
  try { own = JSON.parse(localStorage.getItem('saar.trTo')) || {}; } catch (e) { /* ещё не выбирал */ }
  return EN ? own.said || TR_LAND[own.land] || 'es' : 'en';
}
// Русский ли текст: русское слово в английской фразе бывает и от распознавателя («Who told уои that?»), направление оно не меняет.
const CYR = /[а-яёіїєґ]/gi;
function isCyrillic(text, share = 0.2) {
  return (String(text).match(CYR) || []).length > (String(text).match(/\p{L}/gu) || []).length * share;
}
// `home` — переводить только на свой язык (живой перевод), `want` — на какой попросили.
async function translate(text, home, want) {
  const en = isEnglish(text);
  if (!EN && en && await wordsReady()) {
    try { return [await wordsSay(text), 'ru']; } catch (e) { trNote('words failed ' + e); }      // не вышло — как раньше, через сервис
  }
  const cyr = !en && isCyrillic(text), own = !home && (EN ? isOwn(text) : cyr), to = want || (own ? trSecond() : HOME);
  if (cyr && to === 'en' && await wordsReady('en')) {
    try { return [await wordsSay(text, 'en'), 'en']; } catch (e) { trNote('words-en failed ' + e); }
  }
  const from = EN && en && (own || want) ? 'en' : cyr && (EN || own) ? (/[іїєґ]/i.test(text) ? 'uk' : 'ru') : 'autodetect';
  // Сервис принимает до 500 символов за раз — режем по предложениям и строкам.
  const parts = []; let cur = '';
  text.split(/(?<=[.!?…\n])/).forEach((piece) => {
    while (piece.length > 440) { if (cur) { parts.push(cur); cur = ''; } parts.push(piece.slice(0, 440)); piece = piece.slice(440); }
    if ((cur + piece).length > 440) { parts.push(cur); cur = ''; }
    cur += piece;
  });
  if (cur) parts.push(cur);
  const out = [];
  for (const part of parts) {
    if (!part.trim()) { out.push(part); continue; }
    const j = await (await fetch(`https://api.mymemory.translated.net/get?q=${encodeURIComponent(part.trim())}&langpair=${from}|${to === 'zh' ? 'zh-CN' : to}`)).json();
    const said = j && j.responseData && j.responseData.translatedText;
    // Лимит сервис иногда сообщает не ошибкой, а «переводом»: MYMEMORY WARNING: YOU USED ALL AVAILABLE FREE TRANSLATIONS…
    // Короткая фраза без частых слов: английская она или нет, узнал сам сервис.
    if (/DISTINCT LANGUAGES/i.test(`${j.responseDetails} ${said}`)) {
      if (EN && !home && to === HOME && !want) return translate(text, false, trSecond());
      throw Object.assign(new Error('same'), { same: true });
    }
    if (Number(j.responseStatus) !== 200 || !said || /^MYMEMORY WARNING|^QUERY LENGTH LIMIT/i.test(said)) throw new Error(j.responseDetails || said || 'no answer');
    out.push(said + (/\n$/.test(part) ? '\n' : ' '));
  }
  return [out.join('').trim(), to];
}
// Тот же текст в Google Переводчике (сайт, в мини-окне) — когда бесплатный лимит на сегодня кончился.
function gtranslateUrl(text) {
  const to = isOwn(text) ? trSecond() : HOME;
  return `https://translate.google.com/?sl=auto&tl=${to === 'zh' ? 'zh-CN' : to}&op=translate&text=${encodeURIComponent(String(text).slice(0, 1800))}`;
}
// Почему перевод не удался — коротко и по-человечески.
const trLimit = (e) => /AVAILABLE FREE|LIMIT|429/i.test(String((e && e.message) || e));
function trWhy(e) {
  return e && e.same ? 'the text is already in that language' : trLimit(e) ? 'the free translation for today has run out' : 'can\'t reach the translation service';
}

/* ---------- переводчик на самом ПК ---------- */
// Английский ли это: движок знает только его, а «Привет» по-эстонски латиницей перевёл бы в кашу. Считаем частые слова языков.
const TR_COMMON = {
  en: "the and you to of is in it that for with this your have what are was but they he she we my will just there from out who when how where why don't i'm it's not can be been if so all get got now here",
  de: 'der die das und ist nicht ich du sie wir ein eine mit auf zu den von es für was sich auch noch nur wenn bin hast kann',
  fr: 'le la les et est pas je tu vous nous un une des que qui dans pour ce il elle ne au avec mais sur suis',
  es: 'el la los las y es que de un una por con para se lo su te como pero más si está estoy muy',
  it: 'il la le di che e è non un una per con si lo mi ti ma come sono sei questo',
  pt: 'o os as e é não que de um uma por com para se você eu mas está muito isso',
  pl: 'i w na nie się jest to że z do jak ale co ty ja być tak już',
  et: 'ja on ei see ma sa ta kui mis oma siis aga ning et kas mida olen oled seda siin',
  fi: 'ja on ei se että hän minä sinä mutta kun mitä olen ole tämä niin',
  nl: 'de het een en is niet ik je van dat wij op met zijn maar wat ben',
  sv: 'och är inte jag du det en ett som på med för att har vad',
};
const TR_WORDS = Object.fromEntries(Object.entries(TR_COMMON).map(([k, v]) => [k, new Set(v.split(' '))]));
function isEnglish(text) {
  if (isCyrillic(text, 0.35)) return false;
  const all = String(text).toLowerCase().replace(/’/g, "'").match(/[\p{L}']+/gu) || [], words = all.filter((w) => w.search(CYR) < 0);
  if (!words.length || words.filter((w) => /[^a-z']/.test(w)).length > words.length * 0.15) return false;
  const count = (k) => words.filter((w) => TR_WORDS[k].has(w)).length, en = count('en');
  if (all.length > words.length && !en) return false;      // «на YouTube»
  // Одно совпавшее слово ещё ничего не значит: «Die!» в игре — не немецкий артикль.
  return Object.keys(TR_WORDS).every((k) => k === 'en' || count(k) <= Math.max(en, 1));
}
// Свой ли это язык — тот, на котором говорит Saar. Английский — только если есть хоть одно его частое слово: «Ich liebe dich» тоже латиница.
const isOwn = (text) => (EN ? isEnglish(text) && (String(text).toLowerCase().replace(/’/g, "'").match(/[a-z']+/g) || []).some((w) => TR_WORDS.en.has(w)) : isCyrillic(text));
// Движок один на всех и живёт в странице островка (words.js): остальные окна просят его событием и ждут ответа.
const trT = window.__TAURI__;
const trNote = (text) => { if (trT) trT.core.invoke('note', { text }); };
const trReady = {};          // скачан ли переводчик на русский (ru) и на английский (en)
let trN = 0;
const trWait = new Map(), trWho = Math.random().toString(36).slice(2, 8);
async function wordsReady(to = 'ru') {
  if (!trT) return false;
  if (!trReady[to]) trReady[to] = trT.core.invoke('words_state', to === 'en' ? { to } : {}).then((s) => !!(s && s.ready)).catch(() => false);
  return trReady[to];
}
if (trT) {
  [['words', 'ru'], ['words-en', 'en']].forEach(([name, to]) => trT.event.listen(name, ({ payload: { state } }) => { if (state === 'ready' || state === 'none') trReady[to] = Promise.resolve(state === 'ready'); }));
  trT.event.listen('words-said', (e) => { const w = trWait.get(e.payload.id); if (w) { trWait.delete(e.payload.id); w(e.payload); } });
}
// Пустая строка — только разбудить движок: загрузка модели занимает около секунды.
async function wordsSay(text, to) {
  const lines = text.split('\n');
  let said;
  if (typeof wordsTranslate === 'function') said = await (to === 'en' ? wordsEnglish : wordsTranslate)(lines);
  else {
    const id = `${trWho}-${++trN}`;
    const r = await new Promise((ok) => {
      const late = setTimeout(() => { trWait.delete(id); ok({ error: 'the engine didn\'t answer' }); }, 12000);
      trWait.set(id, (p) => { clearTimeout(late); ok(p); });
      trT.event.emit('words-ask', { id, lines, to });
    });
    if (r.error) throw new Error(r.error);
    said = r.out;
  }
  return said.join('\n').trim();
}
