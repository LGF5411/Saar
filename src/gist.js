/* Конспект видео (0.49): включил лекцию — Saar слушает то, что играет на ПК, и пишет текст с временем (gist.rs), а кончилась — предлагает
   спросить у Claude главное. Слышит сам ПК, звук не сохраняется, микрофон закрыт. Текст лежит файлом на этом ПК, пока его не удалят;
   к Claude он попадает, только когда человек сам отправит его из чата: Saar ставит вопрос в поле и подсказывает Ctrl+V.
   Здесь — страница «Конспект», капсула, кнопка в плеере и сами вопросы. */
const GIST_SHORT = 3000;            // вместе с вопросом столько помещается в адрес чата; длиннее — через буфер обмена
const GIST_FEW = 15;                // меньше стольких слов gist.rs не хранит
const GIST_LONG = 5 * 60e3;         // ролик от пяти минут — уже есть что конспектировать
const GIST_SITES = /chrome|edge|firefox|mozilla|opera|brave|vivaldi|browser|\bzen\b|308046B0AF4A39CB/i;      // последнее — так Windows называет Firefox
const GIST_TELL = 'Откроется чат с Claude, вопрос уже в поле: проверь и отправь';
const GIST_ASKS = [['main', 'Главное'], ['more', 'Подробно'], ['quiz', 'Проверь меня']];

const gistWords = (n) => `${n.toLocaleString('ru-RU')} ${plural(n, ['слово', 'слова', 'слов'])}`;
const gistTime = (secs) => hm(Math.max(60, secs));
const gistName = (c) => c.title || `Конспект, ${clock(new Date(c.id))}`;
// Видео кончилось, и об этом уже сказано: второй кружок с тем же самым ни к чему.
const gistSeen = () => !!S.gist && !(S.gist.state === 'rest' && S.notices.some((n) => n.key === 'gist'));
// Похоже на лекцию, подкаст или фильм, а не на песню: в браузере — от пяти минут или прямой эфир, в плеере — от двадцати.
// Windows 10 не всегда говорит, чей это плеер (Edge там без имени), — тогда считаем его браузером.
const gistFits = (m) => !!m && (!m.app || GIST_SITES.test(m.app) ? !m.duration_ms || m.duration_ms >= GIST_LONG : m.duration_ms >= 4 * GIST_LONG);

/* ---------- начать и закончить ---------- */
function gistGo() {
  S.gistView = null;
  if (S.gist || !talkReady()) { go('gist'); setMode('open'); return; }
  S.gistBad = S.gistThen = ''; S.gistTold = 0;
  used('gist');
  S.gist = { state: 'on', card: { id: 0, title: '', who: '', secs: 0, words: 0 }, tail: [] };
  S.current = 'gist';
  invoke('gist_start');
  flow(1200);
  setMode('compact');
  render();
}
// then — что сделать, когда допишутся последние слова: вид вопроса для Claude или ничего.
function gistStop(then) {
  if (!S.gist) return;
  S.gistThen = then || '';
  S.gist = { ...S.gist, state: 'write' };
  invoke('gist_stop'); render();
}
const GIST_OFF = { sound: 'Звука нет: ни колонок, ни наушников', stop: 'Речи не было слышно, записывать нечего', end: 'Видео кончилось, а речи в нём не слышно', quiet: 'Конспект выключен: долго не было речи' };
function gistEvent(p) {
  const was = S.gist;
  if (p.state === 'on' || p.state === 'rest' || p.state === 'write') {
    if (p.state === 'on' && was && was.state === 'rest' && was.card.id === p.card.id) { S.gistTold = 0; gistHush(); }      // видео просто стояло на паузе
    S.gist = { state: was && was.state === 'write' ? 'write' : p.state, why: p.why, card: p.card, tail: p.tail || [] };
    if (p.state === 'rest' && p.card.words >= GIST_FEW) { gistsLoad(); gistReady(p.card, p.why); }
    return render();
  }
  // Началось следующее видео: прежний конспект готов, а пишется уже новый.
  const next = p.why === 'next', then = next ? '' : S.gistThen;
  if (!next) { S.gist = null; S.gistThen = ''; if (S.current === 'gist') S.current = null; flow(1200); }
  if (p.state === 'none') {
    if (next) return render();      // в прежнем ничего не сказали, а новое уже пишется
    const text = p.why === 'error' ? `Распознавание не ответило${p.error ? ': ' + p.error : ''}` : GIST_OFF[p.why] || GIST_OFF.stop;
    if (S.mode === 'open') S.gistBad = text; else talkSay('gist', text, 6000);
    return render();
  }
  gistsLoad();
  if (then) return gistAsk(p.card.id, then);
  const here = S.mode === 'open' && S.page === 'gist' && p.why === 'stop';      // нажали «Закончить» — текст сразу перед глазами
  if (here) gistOpen(p.card.id); else if (S.gistTold !== p.card.id) gistReady(p.card, p.why);
  render();
}
const gistHush = () => { S.notices = S.notices.filter((n) => n.key !== 'gist'); if (S.drop && S.drop.key === 'gist') dropOff(); };
// Готово — тихо и с кнопками; на паузе — то же самое, вдруг дальше смотреть не будут.
function gistReady(c, why) {
  S.gistTold = c.id;
  const wait = why === 'pause';
  notify('gist', 'gist', wait ? 'Видео на паузе' : 'Конспект готов', '', 3600e3, true, { gist: c, wait });
  gistOffer(c, wait);
}
// Смотрят на весь экран — островка не видно: кнопки подождут, пока видео не свернут.
let gistLate = null;
function gistOffer(c, wait) {
  gistLate = S.unseen ? [c, wait] : null;
  if (S.unseen) return;
  offer('gist', [
    { id: 'main', art: bugIcon(18, 'curious'), text: 'Главное', label: 'Спросить у Claude главное', run: () => gistAsk(c.id, 'main') },
    { id: 'open', ic: 'gist', label: 'Открыть текст', run: () => gistShown(c.id) },
  ], { ic: 'gist', html: gistSaid({ gist: c, wait }) }, 15e3);
}
// Видео свернули — островок снова видно (app.js, unseen).
function gistBack() {
  const late = gistLate;
  if (S.unseen || !late) return;
  gistLate = null;
  setTimeout(() => { if (S.notices.some((n) => n.key === 'gist' && n.gist.id === late[0].id)) gistOffer(...late); }, 700);
}
const gistSaid = ({ gist, wait }) => (wait ? 'Видео на паузе <span>· текст уже есть</span>' : `Конспект готов <span>· ${gistTime(gist.secs)}</span>`);
function gistShown(id) { gistHush(); gistOpen(id); go('gist'); setMode('open'); }

/* ---------- что уже есть ---------- */
const gistsLoad = () => invoke('gist_list').then((list) => { S.gists = list || []; render(); }).catch(() => {});
function gistOpen(id) {
  S.gistDone = '';
  return invoke('gist_read', { id: Number(id) }).then((g) => { S.gistView = g || null; if (!g) gistsLoad(); render(); }).catch(() => {});
}
const gistDay = (t) => new Date(t).toLocaleDateString('ru-RU', { day: 'numeric', month: 'long', year: 'numeric' });
const gistAgo = (t) => {
  const days = Math.round((new Date(dayKey() + 'T12:00') - new Date(dayKey(new Date(t)) + 'T12:00')) / 864e5);
  return days < 1 ? `сегодня в ${clock(new Date(t))}` : days < 2 ? 'вчера' : new Date(t).toLocaleDateString('ru-RU', { day: 'numeric', month: 'long' });
};
// Как обычный файл: сверху название, канал и день.
const gistFull = ({ card, text }) => [gistName(card), [card.who, gistDay(card.id), gistTime(card.secs)].filter(Boolean).join(' · '), '', text].join('\n');

/* ---------- вопрос для Claude ---------- */
function gistPrompt(kind, c) {
  const what = `${c.title ? `«${c.title}»` : 'без названия'}${c.who ? `, ${c.who}` : ''}, ${gistTime(c.secs)}`;
  const text = 'Расшифровку прилагаю: её на слух сделал мой ПК, поэтому в словах бывают ошибки, а в скобках — время от начала. Рекламу пропусти.';
  if (kind === 'more') return `Сделай подробный конспект видео: ${what}.\n${text}\nРаздели на темы с заголовками и временем, сохрани определения, числа, примеры и выводы. Пиши по-русски.`;
  if (kind === 'quiz') return `Проверь меня по видео: ${what}.\n${text}\nЗадай семь вопросов, по одному, от простых к сложным. После каждого ответа скажи, верно ли, и напомни, что об этом было в видео и на какой минуте. Пиши по-русски.`;
  return `Расскажи главное из видео: ${what}.\n${text}\nСначала одной фразой, о чём оно. Потом 5–7 главных мыслей, у каждой время. В конце — что из этого стоит запомнить или сделать. Пиши по-русски.`;
}
async function gistAsk(id, kind) {
  const g = await invoke('gist_read', { id: Number(id) }).catch(() => null);
  if (!g) return gistsLoad();
  S.gistTold = g.card.id;
  gistHush();
  if (S.gist && S.gist.state === 'rest' && S.gist.card.id === g.card.id && !(S.media && S.media.playing)) gistStop();      // видео кончилось, и ждать больше нечего
  const ask = gistPrompt(kind, g.card), all = `${ask}\n\n${g.text}`;
  if (all.length <= GIST_SHORT) return tellClaude(all, 'gist');
  ownCopy = g.text;
  await invoke('copy_text', { text: g.text });
  tellClaude(ask, 'gist', true);
}

/* ---------- капсула ---------- */
function gistCapsule() {
  const { state, why, card } = S.gist, words = card.words ? gistWords(card.words) : '';
  const say = state === 'write' ? 'дописываю' : state === 'rest' ? (why === 'pause' ? 'видео на паузе' : 'видео кончилось') : words || 'слушаю';
  return [icon('gist'), `Конспект <span>· ${say}</span>`, words ? `<span class="tk-write">${hmShort(Math.max(60, card.secs))}</span>` : ''];
}
const gistSig = () => [S.gist && [S.gist.state, S.gist.why, S.gist.card.id, S.gist.card.words, S.gist.card.title], S.gists && S.gists.map((c) => c.id), S.gistView && S.gistView.card.id, S.gistBad, S.gistDone, gistFits(S.media), S.page === 'gist' && S.media && S.media.title];

/* ---------- страница «Конспект» ---------- */
// Абзац с временем. То же видео ещё открыто — время нажимается, и видео встаёт на это место.
const gistSecs = (at) => at.split(':').reduce((all, x) => all * 60 + Number(x), 0);
function gistText(paras, seek) {
  return paras.map(([at, text]) => `<p>${!at ? '' : seek ? `<button data-a="gist-seek" data-v="${gistSecs(at)}" title="Включить видео с этого места">${at}</button> ` : `<i>${at}</i> `}${esc(text)}</p>`).join('');
}
const gistParas = (text) => text.split('\n\n').map((p) => { const m = p.match(/^\[([\d:]+)\] ([\s\S]*)$/); return m ? [m[1], m[2]] : ['', p]; });
function pageGist() {
  if (!talkReady()) return gistFirst();
  if (S.gistView) return gistShow(S.gistView);      // открыли готовый текст — он, даже если пишется уже следующее видео
  if (S.gist) return gistNow();
  if (!S.gists) { S.gists = []; gistsLoad(); }
  const m = S.media, video = gistFits(m);
  return `
    <div class="row tk-hero">
      <button class="tk-mic" data-a="gist-go" aria-label="Начать конспект" title="Начать конспект">${icon('gist', 30)}</button>
      <div class="grow"><div class="title">${video ? esc(m.title) : 'Включи видео и нажми'}</div>
        <div class="sub wrap">${video ? 'Нажми, и начну писать с этого места. Когда видео кончится, предложу спросить у Claude главное' : 'Слушаю то, что играет на ПК, и пишу текст. Когда видео кончится, предложу спросить у Claude главное'}</div></div>
    </div>
    ${S.gistBad ? `<div class="hint pad bad">${icon('info', 13)}${esc(S.gistBad)}</div>` : ''}
    ${S.gists.length ? `<div class="scroll tk-list gs-list">${S.gists.map(gistRow).join('')}</div>` : `<div class="hint pad">${icon('info', 13)}Здесь будут конспекты: лекции, курсы, подкасты. Текст лежит только на этом ПК, пока не удалишь</div>`}
    <div class="hint pad">${icon('cpu', 13)}Слышит сам ПК, 25 языков, звук не сохраняется. Пока пишу, нужно около 0,4 ГБ памяти, закончу и отдам</div>`;
}
function gistRow(c) {
  const ask = S.confirm === 'gist-' + c.id;
  return `<div class="tk-row"><button class="grow gs-open" data-a="gist-open" data-v="${c.id}"><b>${esc(gistName(c))}</b><small>${c.who ? `<i>${esc(c.who)}</i> · ` : ''}${gistAgo(c.id)} · ${gistTime(c.secs)}</small></button>
    <button class="cap small" data-a="gist-main" data-v="${c.id}" title="Спросить у Claude главное">${bugIcon(17, 'curious')}Главное</button>
    <button class="tab ${ask ? 'ask' : ''}" data-a="gist-del" data-v="${c.id}" aria-label="${ask ? 'Точно удалить?' : 'Удалить'}" title="${ask ? 'Точно удалить?' : 'Удалить'}">${icon('trash', 16)}</button></div>`;
}
// Пока пишется: что уже есть и как закончить.
function gistNow() {
  const { state, why, card, tail } = S.gist, far = card.words ? `${gistTime(card.secs)}, ${gistWords(card.words)}` : '', busy = state === 'write' ? 'disabled' : '';
  const say = busy ? 'Дописываю последние слова…' : state === 'rest' ? (why === 'pause' ? (far ? `Видео на паузе: ${far}. Включишь, и продолжу` : 'Видео на паузе. Включишь, и начну') : `Видео кончилось: ${far || 'речи не было'}`)
    : far ? `Пишу: ${far}. Скажу, когда видео кончится` : 'Слушаю. Первые слова появятся секунд через двадцать';
  return `
    <div class="row tk-hero">
      <button class="tk-mic on" data-a="gist-stop" aria-label="Закончить" title="Закончить" ${busy}>${icon('stop', 28)}</button>
      <div class="grow"><div class="title">${esc(card.title || 'Пишу конспект')}</div><div class="sub wrap">${say}</div></div>
    </div>
    ${tail.length ? `<div class="gs-text gs-live"><div>${gistText(tail)}</div></div>` : `<div class="hint pad">${icon('info', 13)}Видео можно развернуть на весь экран: островок не помешает</div>`}
    <div class="buttons"><button class="cap claude grow" data-a="gist-end" ${busy || (card.words < GIST_FEW ? 'disabled' : '')}>${bugIcon(22, 'curious')}Закончить и спросить главное</button><button class="cap" data-a="gist-stop" ${busy}>${icon('check', 16)}Закончить</button></div>`;
}
const gistButtons = (id) => `<button class="cap claude grow" data-a="gist-ask" data-v="main:${id}" title="${GIST_TELL}">${bugIcon(22, 'curious')}Спросить у Claude главное</button>`;
function gistShow({ card, text }) {
  const b = (a, ic, label) => `<button class="tab" data-a="${a}" aria-label="${label}" title="${label}">${icon(ic, 17)}</button>`;
  return `
    <div class="row gs-head">${b('gist-back', 'back', S.gist ? 'Назад' : 'Все конспекты')}<div class="grow"><div class="title">${esc(gistName(card))}</div><div class="sub">${esc([card.who, gistAgo(card.id), gistTime(card.secs), gistWords(card.words)].filter(Boolean).join(' · '))}</div></div>
      ${b('gist-copy', S.gistDone === 'copy' ? 'check' : 'copy', 'Скопировать весь текст')}${b('gist-file', 'file', 'Сохранить файлом в «Документы»')}</div>
    <div class="scroll gs-text">${gistText(gistParas(text), card.title && S.media && S.media.title === card.title)}</div>
    <div class="buttons">${gistButtons(card.id)}${GIST_ASKS.slice(1).map(([kind, name]) => `<button class="cap" data-a="gist-ask" data-v="${kind}:${card.id}">${name}</button>`).join('')}</div>`;
}
// Сообщение «Конспект готов», раскрытое из капсулы.
function gistDone({ id, n }) {
  const c = n.gist;
  return `
    <div class="row"><div class="art tk-art">${icon('gist', 26)}</div><div class="grow"><div class="title">${esc(gistName(c))}</div><div class="sub wrap">${n.wait ? 'Видео на паузе, а текст уже есть' : 'Конспект готов'}: ${gistTime(c.secs)}, ${gistWords(c.words)}</div></div></div>
    <div class="buttons">${gistButtons(c.id)}<button class="cap" data-a="gist-text" data-v="${c.id}">${icon('gist', 16)}Открыть текст</button><button class="cap" data-a="dismiss" data-v="${id}">${icon('check', 16)}Понятно</button></div>`;
}
function gistFirst() {
  const fact = (art, name, text) => `<div class="tile still tk-fact">${art}<b>${name}</b><small>${text}</small></div>`;
  return `
    <div class="row"><div class="art tk-art">${icon('gist', 26)}</div><div class="grow"><div class="title">Смотри лекцию, а конспект напишу я</div><div class="sub wrap">Слушаю то, что играет на ПК, и пишу текст, а в конце спросишь у Claude главное. Слышит сам ПК, без интернета, звук не сохраняется</div></div></div>
    <div class="tiles three">
      ${fact(icon('play', 20), 'Любое видео', 'YouTube, курс, подкаст, фильм с диска: 25 языков, переключать не нужно')}
      ${fact(icon('clock', 20), 'С временем', 'у каждого абзаца своё место в видео: нажмёшь, и оно включится оттуда')}
      ${fact(bugIcon(24, 'curious'), 'Главное за минуту', 'пять-семь мыслей от Claude, подробный конспект или вопросы для проверки')}
    </div>
    ${talkLoad('gist')}`;
}

/* ---------- плеер, строка, кнопки ---------- */
const gistButton = (m) => (S.gist ? `<button class="cap small on" data-a="page" data-v="gist">${icon('gist', 15)}${S.gist.card.words ? gistWords(S.gist.card.words) : 'Слушаю'}</button>`
  : gistFits(m) ? `<button class="cap small" data-a="gist-go" title="Слушать видео и писать текст">${icon('gist', 15)}Конспект</button>` : '');
const GIST_ASK = /^(?:конспект(?:ы|и)?(?:\s+(?:видео|лекции|урока|відео|лекції))?|законспект(?:ируй|ировать|уй|увати)(?:\s+(?:видео|лекцию|відео|лекцію))?|(?:запиши|запись)\s+(?:видео|лекци[юи])\s+текстом|расшифров(?:ка|уй|ать)(?:\s+видео)?|(?:video|lecture|class)\s+notes?|notes?\s+from\s+(?:a\s+)?video|transcri(?:be|pt)(?:\s+(?:the\s+)?video)?)$/i;
function gistQuick(t) {
  if (!GIST_ASK.test(t)) return null;
  return S.gist ? { kind: 'gist', ic: 'gist', text: `Конспект пишется: ${S.gist.card.words ? gistWords(S.gist.card.words) : 'слушаю'}`, hint: 'Enter — открыть' }
    : talkReady() ? { kind: 'gist', ic: 'gist', text: gistFits(S.media) ? `Конспект: ${cut(S.media.title, 40)}` : 'Конспект видео: слушаю и пишу текст', hint: 'Enter — начать' }
    : { kind: 'gist', ic: 'gist', text: 'Конспект видео: смотришь лекцию, а текст пишу я', hint: 'Enter — открыть' };
}
const GIST_ACTS = {
  'gist-go': () => gistGo(),
  'gist-get': () => { S.talkWant = 'gist'; actions['talk-get'](); },
  'gist-stop': () => gistStop(),
  'gist-end': () => gistStop('main'),
  'gist-open': (v) => gistOpen(v),
  'gist-text': (v) => gistShown(v),
  'gist-back': () => { S.gistView = null; render(); },
  'gist-main': (v) => gistAsk(v, 'main'),
  'gist-ask': (v) => { const [kind, id] = v.split(':'); gistAsk(id, kind); },
  'gist-seek': (v) => { if (!S.media) return; S.media.position_ms = v * 1000; seekHold = Date.now() + 1500; invoke('media_seek', { ms: v * 1000 }); if (!S.media.playing) actions['m-toggle'](); },
  'gist-copy': () => {
    if (!S.gistView) return;
    ownCopy = gistFull(S.gistView); invoke('copy_text', { text: ownCopy });
    S.gistDone = 'copy'; render();
    setTimeout(() => { S.gistDone = ''; render(); }, 1400);
  },
  'gist-file': () => {
    if (!S.gistView) return;
    invoke('gist_save', { name: gistName(S.gistView.card), text: gistFull(S.gistView) }).then(() => setMode('compact')).catch((e) => { S.gistBad = `Файл не сохранился: ${e}`; S.gistView = null; render(); });
  },
  // Со второго нажатия: файл удаляется насовсем.
  'gist-del': (v) => {
    const key = 'gist-' + v;
    if (S.confirm !== key) { S.confirm = key; render(); setTimeout(() => { if (S.confirm === key) { S.confirm = null; render(); } }, 4000); return; }
    S.confirm = null;
    S.gists = S.gists.filter((c) => c.id !== Number(v));
    if (S.notices.some((n) => n.key === 'gist' && n.gist.id === Number(v))) gistHush();
    invoke('gist_remove', { id: Number(v) }); render();
  },
};
