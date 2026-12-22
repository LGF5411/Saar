// Перевод — общий для островка (index.html), окна выделения (snip.html) и живого перевода (live.html).
// Английский → русский переводит сам ПК, если скачан переводчик (words.js): без интернета и без лимита.
// Всё остальное — открытый сервис MyMemory без ключа: кириллица → английский, прочее → русский.
// Бесплатно — несколько тысяч знаков в день с одного адреса; кончились — предлагаем Google Переводчик в мини-окне.
const LANG = { ru: 'русский', en: 'английский' };
async function translate(text) {
  if (isEnglish(text) && await wordsReady()) {
    try { return [await wordsSay(text), 'ru']; } catch (e) { trNote('words failed ' + e); }      // не вышло — как раньше, через сервис
  }
  const cyr = /[а-яёіїєґ]/i.test(text), from = cyr ? (/[іїєґ]/i.test(text) ? 'uk' : 'ru') : 'autodetect', to = cyr ? 'en' : 'ru';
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
    const j = await (await fetch(`https://api.mymemory.translated.net/get?q=${encodeURIComponent(part.trim())}&langpair=${from}|${to}`)).json();
    const said = j && j.responseData && j.responseData.translatedText;
    // Лимит сервис иногда сообщает не ошибкой, а «переводом»: MYMEMORY WARNING: YOU USED ALL AVAILABLE FREE TRANSLATIONS…
    if (Number(j.responseStatus) !== 200 || !said || /^MYMEMORY WARNING|^QUERY LENGTH LIMIT/i.test(said)) throw new Error(j.responseDetails || said || 'нет ответа');
    out.push(said + (/\n$/.test(part) ? '\n' : ' '));
  }
  return [out.join('').trim(), to];
}
// Тот же текст в Google Переводчике (сайт, в мини-окне) — когда бесплатный лимит на сегодня кончился.
function gtranslateUrl(text) {
  const to = /[а-яёіїєґ]/i.test(text) ? 'en' : 'ru';
  return `https://translate.google.com/?sl=auto&tl=${to}&op=translate&text=${encodeURIComponent(String(text).slice(0, 1800))}`;
}
// Почему перевод не удался — коротко и по-человечески.
const trLimit = (e) => /AVAILABLE FREE|LIMIT|429/i.test(String((e && e.message) || e));
function trWhy(e) {
  return trLimit(e) ? 'на сегодня бесплатный перевод закончился' : 'нет связи с сервисом перевода';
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
  const words = String(text).toLowerCase().replace(/’/g, "'").match(/[\p{L}']+/gu) || [];
  if (!words.length || words.filter((w) => /[^a-z']/.test(w)).length > words.length * 0.15) return false;
  const count = (k) => words.filter((w) => TR_WORDS[k].has(w)).length, en = count('en');
  // Одно совпавшее слово ещё ничего не значит: «Die!» в игре — не немецкий артикль.
  return Object.keys(TR_WORDS).every((k) => k === 'en' || count(k) <= Math.max(en, 1));
}
// Движок один на всех и живёт в странице островка (words.js): остальные окна просят его событием и ждут ответа.
const trT = window.__TAURI__;
const trNote = (text) => { if (trT) trT.core.invoke('note', { text }); };
let trReady = null, trN = 0;
const trWait = new Map(), trWho = Math.random().toString(36).slice(2, 8);
async function wordsReady() {
  if (!trT) return false;
  if (trReady === null) trReady = trT.core.invoke('words_state').then((s) => !!(s && s.ready)).catch(() => false);
  return trReady;
}
if (trT) {
  trT.event.listen('words', (e) => { if (e.payload.state === 'ready') trReady = Promise.resolve(true); else if (e.payload.state === 'none') trReady = Promise.resolve(false); });
  trT.event.listen('words-said', (e) => { const w = trWait.get(e.payload.id); if (w) { trWait.delete(e.payload.id); w(e.payload); } });
}
// Пустая строка — только разбудить движок: загрузка модели занимает около секунды.
async function wordsSay(text) {
  const lines = text.split('\n');
  let said;
  if (typeof wordsTranslate === 'function') said = await wordsTranslate(lines);
  else {
    const id = `${trWho}-${++trN}`;
    const r = await new Promise((ok) => {
      const late = setTimeout(() => { trWait.delete(id); ok({ error: 'движок не ответил' }); }, 12000);
      trWait.set(id, (p) => { clearTimeout(late); ok(p); });
      trT.event.emit('words-ask', { id, lines });
    });
    if (r.error) throw new Error(r.error);
    said = r.out;
  }
  return said.join('\n').trim();
}

/* ---------- живой перевод: где следили в прошлый раз ---------- */
// Места помним от угла окна и вместе с его размером, свежие — в конце: { app, win: [ширина, высота], at: [x, y, ширина, высота] }.
function livePlaces() {
  try { const list = JSON.parse(localStorage.getItem('saar.livePlaces')); return Array.isArray(list) ? list : []; } catch (e) { return []; }
}
// w — окно, где работают сейчас. Оно того же размера — то же место (same); другого (сменили разрешение, видео не на весь
// экран) — место в тех же долях окна. Окно за краем или на другом мониторе — предлагать нечего.
function livePlaceOf(w, screenW, screenH) {
  const mine = w ? livePlaces().filter((p) => p.app === w.app) : [];
  const as = (p) => Math.abs(p.win[0] - w.w) < 9 && Math.abs(p.win[1] - w.h) < 9;
  const p = mine.filter(as).pop() || mine.pop();
  if (!p) return null;
  const same = as(p), kx = same ? 1 : w.w / p.win[0], ky = same ? 1 : w.h / p.win[1];
  const r = { x: w.x + p.at[0] * kx, y: w.y + p.at[1] * ky, w: p.at[2] * kx, h: p.at[3] * ky, same };
  return r.x < -4 || r.y < -4 || r.x + r.w > screenW + 4 || r.y + r.h > screenH + 4 ? null : r;
}
