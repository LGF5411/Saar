// Сделано из src/gist.js (lang/build.js) — править там.
/* Конспект видео (0.49): включил лекцию — Saar слушает то, что играет на ПК, и пишет текст с временем (gist.rs), а кончилась — предлагает
   спросить у Claude главное. Слышит сам ПК, звук не сохраняется, микрофон закрыт. Текст лежит файлом на этом ПК, пока его не удалят;
   к Claude он попадает, только когда человек сам отправит его из чата: Saar ставит вопрос в поле и подсказывает Ctrl+V.
   Здесь — страница «Конспект», капсула, кнопка в плеере и сами вопросы. */
const GIST_SHORT = 3000;            // вместе с вопросом столько помещается в адрес чата; длиннее — через буфер обмена
const GIST_FEW = 15;                // меньше стольких слов gist.rs не хранит
const GIST_LONG = 5 * 60e3;         // ролик от пяти минут — уже есть что конспектировать
const GIST_SITES = /chrome|edge|firefox|mozilla|opera|brave|vivaldi|browser|\bzen\b|308046B0AF4A39CB/i;      // последнее — так Windows называет Firefox
const GIST_TELL = 'Opens a chat with Claude, the question is already there: check it and send';
const GIST_ASKS = [['main', 'Main points'], ['more', 'In detail'], ['quiz', 'Quiz me']];

const gistWords = (n) => `${n.toLocaleString('en-US')} ${plural(n, ['word', 'words', 'words'])}`;
const gistTime = (secs) => hm(Math.max(60, secs));
const gistName = (c) => c.title || `Notes, ${clock(new Date(c.id))}`;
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
const GIST_OFF = { sound: 'No sound: no speakers or headphones', stop: 'No speech was heard, nothing to write down', end: 'The video is over, and there was no speech in it', quiet: 'Notes are off: no speech for a while' };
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
    const text = p.why === 'error' ? `Speech recognition didn't answer${p.error ? ': ' + p.error : ''}` : GIST_OFF[p.why] || GIST_OFF.stop;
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
  notify('gist', 'gist', wait ? 'Video paused' : 'Notes ready', '', 3600e3, true, { gist: c, wait });
  gistOffer(c, wait);
}
// Смотрят на весь экран — островка не видно: кнопки подождут, пока видео не свернут.
let gistLate = null;
function gistOffer(c, wait) {
  gistLate = S.unseen ? [c, wait] : null;
  if (S.unseen) return;
  offer('gist', [
    { id: 'main', art: bugIcon(18, 'curious'), text: 'Main points', label: 'Ask Claude for the main points', run: () => gistAsk(c.id, 'main') },
    { id: 'open', ic: 'gist', label: 'Open the text', run: () => gistShown(c.id) },
  ], { ic: 'gist', html: gistSaid({ gist: c, wait }) }, 15e3);
}
// Видео свернули — островок снова видно (app.js, unseen).
function gistBack() {
  const late = gistLate;
  if (S.unseen || !late) return;
  gistLate = null;
  setTimeout(() => { if (S.notices.some((n) => n.key === 'gist' && n.gist.id === late[0].id)) gistOffer(...late); }, 700);
}
const gistSaid = ({ gist, wait }) => (wait ? 'Video paused <span>· text is ready</span>' : `Notes ready <span>· ${gistTime(gist.secs)}</span>`);
function gistShown(id) { gistHush(); gistOpen(id); go('gist'); setMode('open'); }

/* ---------- что уже есть ---------- */
const gistsLoad = () => invoke('gist_list').then((list) => { S.gists = list || []; render(); }).catch(() => {});
function gistOpen(id) {
  S.gistDone = '';
  return invoke('gist_read', { id: Number(id) }).then((g) => { S.gistView = g || null; if (!g) gistsLoad(); render(); }).catch(() => {});
}
const gistDay = (t) => new Date(t).toLocaleDateString('en-US', { day: 'numeric', month: 'long', year: 'numeric' });
const gistAgo = (t) => {
  const days = Math.round((new Date(dayKey() + 'T12:00') - new Date(dayKey(new Date(t)) + 'T12:00')) / 864e5);
  return days < 1 ? `today at ${clock(new Date(t))}` : days < 2 ? 'yesterday' : new Date(t).toLocaleDateString('en-US', { day: 'numeric', month: 'long' });
};
// Как обычный файл: сверху название, канал и день.
const gistFull = ({ card, text }) => [gistName(card), [card.who, gistDay(card.id), gistTime(card.secs)].filter(Boolean).join(' · '), '', text].join('\n');

/* ---------- вопрос для Claude ---------- */
function gistPrompt(kind, c) {
  const what = `${c.title ? `«${c.title}»` : 'untitled'}${c.who ? `, ${c.who}` : ''}, ${gistTime(c.secs)}`;
  const text = 'The transcript is attached: my PC made it by ear, so some words may be wrong, and the brackets show the time from the start. Skip the ads.';
  if (kind === 'more') return `Make detailed notes from a video: ${what}.\n${text}\nSplit them into topics with headings and timestamps, and keep the definitions, numbers, examples and conclusions. Write in English.`;
  if (kind === 'quiz') return `Quiz me on a video: ${what}.\n${text}\nAsk seven questions, one at a time, from easy to hard. After each answer tell me if it's right, and remind me what the video said about it and at which minute. Write in English.`;
  return `Give me the main points of a video: ${what}.\n${text}\nFirst, one sentence on what it's about. Then 5–7 main ideas, each with its time. Finish with what is worth remembering or doing. Write in English.`;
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
  const say = state === 'write' ? 'finishing' : state === 'rest' ? (why === 'pause' ? 'video paused' : 'video over') : words || 'listening';
  return [icon('gist'), `Video notes <span>· ${say}</span>`, words ? `<span class="tk-write">${hmShort(Math.max(60, card.secs))}</span>` : ''];
}
const gistSig = () => [S.gist && [S.gist.state, S.gist.why, S.gist.card.id, S.gist.card.words, S.gist.card.title], S.gists && S.gists.map((c) => c.id), S.gistView && S.gistView.card.id, S.gistBad, S.gistDone, gistFits(S.media), S.page === 'gist' && S.media && S.media.title];

/* ---------- страница «Конспект» ---------- */
// Абзац с временем. То же видео ещё открыто — время нажимается, и видео встаёт на это место.
const gistSecs = (at) => at.split(':').reduce((all, x) => all * 60 + Number(x), 0);
function gistText(paras, seek) {
  return paras.map(([at, text]) => `<p>${!at ? '' : seek ? `<button data-a="gist-seek" data-v="${gistSecs(at)}" title="Play the video from here">${at}</button> ` : `<i>${at}</i> `}${esc(text)}</p>`).join('');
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
      <button class="tk-mic" data-a="gist-go" aria-label="Start taking notes" title="Start taking notes">${icon('gist', 30)}</button>
      <div class="grow"><div class="title">${video ? esc(m.title) : 'Play a video and press here'}</div>
        <div class="sub wrap">${video ? 'Press, and I\'ll start writing from here. When the video is over, I\'ll offer to ask Claude for the main points' : 'I listen to what plays on the PC and write it down. When the video is over, I\'ll offer to ask Claude for the main points'}</div></div>
    </div>
    ${S.gistBad ? `<div class="hint pad bad">${icon('info', 13)}${esc(S.gistBad)}</div>` : ''}
    ${S.gists.length ? `<div class="scroll tk-list gs-list">${S.gists.map(gistRow).join('')}</div>` : `<div class="hint pad">${icon('info', 13)}Your notes will be here: lectures, courses, podcasts. The text stays only on this PC until you delete it</div>`}
    <div class="hint pad">${icon('cpu', 13)}The PC itself listens, 25 languages, no audio is saved. Writing takes about 0.4 GB of memory, freed when done</div>`;
}
function gistRow(c) {
  const ask = S.confirm === 'gist-' + c.id;
  return `<div class="tk-row"><button class="grow gs-open" data-a="gist-open" data-v="${c.id}"><b>${esc(gistName(c))}</b><small>${c.who ? `<i>${esc(c.who)}</i> · ` : ''}${gistAgo(c.id)} · ${gistTime(c.secs)}</small></button>
    <button class="cap small" data-a="gist-main" data-v="${c.id}" title="Ask Claude for the main points">${bugIcon(17, 'curious')}Main points</button>
    <button class="tab ${ask ? 'ask' : ''}" data-a="gist-del" data-v="${c.id}" aria-label="${ask ? 'Really delete?' : 'Delete'}" title="${ask ? 'Really delete?' : 'Delete'}">${icon('trash', 16)}</button></div>`;
}
// Пока пишется: что уже есть и как закончить.
function gistNow() {
  const { state, why, card, tail } = S.gist, far = card.words ? `${gistTime(card.secs)}, ${gistWords(card.words)}` : '', busy = state === 'write' ? 'disabled' : '';
  const say = busy ? 'Writing the last words…' : state === 'rest' ? (why === 'pause' ? (far ? `Video paused: ${far}. Press play, and I'll go on` : 'Video paused. Press play, and I\'ll start') : `Video over: ${far || 'no speech'}`)
    : far ? `Writing: ${far}. I'll tell you when the video is over` : 'Listening. The first words will appear in about twenty seconds';
  return `
    <div class="row tk-hero">
      <button class="tk-mic on" data-a="gist-stop" aria-label="Finish" title="Finish" ${busy}>${icon('stop', 28)}</button>
      <div class="grow"><div class="title">${esc(card.title || 'Taking notes')}</div><div class="sub wrap">${say}</div></div>
    </div>
    ${tail.length ? `<div class="gs-text gs-live"><div>${gistText(tail)}</div></div>` : `<div class="hint pad">${icon('info', 13)}You can go full screen: the island won't get in the way</div>`}
    <div class="buttons"><button class="cap claude grow" data-a="gist-end" ${busy || (card.words < GIST_FEW ? 'disabled' : '')}>${bugIcon(22, 'curious')}Finish and ask for the main points</button><button class="cap" data-a="gist-stop" ${busy}>${icon('check', 16)}Finish</button></div>`;
}
const gistButtons = (id) => `<button class="cap claude grow" data-a="gist-ask" data-v="main:${id}" title="${GIST_TELL}">${bugIcon(22, 'curious')}Ask Claude for the main points</button>`;
function gistShow({ card, text }) {
  const b = (a, ic, label) => `<button class="tab" data-a="${a}" aria-label="${label}" title="${label}">${icon(ic, 17)}</button>`;
  return `
    <div class="row gs-head">${b('gist-back', 'back', S.gist ? 'Back' : 'All notes')}<div class="grow"><div class="title">${esc(gistName(card))}</div><div class="sub">${esc([card.who, gistAgo(card.id), gistTime(card.secs), gistWords(card.words)].filter(Boolean).join(' · '))}</div></div>
      ${b('gist-copy', S.gistDone === 'copy' ? 'check' : 'copy', 'Copy all the text')}${b('gist-file', 'file', 'Save as a file in Documents')}</div>
    <div class="scroll gs-text">${gistText(gistParas(text), card.title && S.media && S.media.title === card.title)}</div>
    <div class="buttons">${gistButtons(card.id)}${GIST_ASKS.slice(1).map(([kind, name]) => `<button class="cap" data-a="gist-ask" data-v="${kind}:${card.id}">${name}</button>`).join('')}</div>`;
}
// Сообщение «Конспект готов», раскрытое из капсулы.
function gistDone({ id, n }) {
  const c = n.gist;
  return `
    <div class="row"><div class="art tk-art">${icon('gist', 26)}</div><div class="grow"><div class="title">${esc(gistName(c))}</div><div class="sub wrap">${n.wait ? 'Video paused, the text is ready' : 'Notes ready'}: ${gistTime(c.secs)}, ${gistWords(c.words)}</div></div></div>
    <div class="buttons">${gistButtons(c.id)}<button class="cap" data-a="gist-text" data-v="${c.id}">${icon('gist', 16)}Open the text</button><button class="cap" data-a="dismiss" data-v="${id}">${icon('check', 16)}Got it</button></div>`;
}
function gistFirst() {
  const fact = (art, name, text) => `<div class="tile still tk-fact">${art}<b>${name}</b><small>${text}</small></div>`;
  return `
    <div class="row"><div class="art tk-art">${icon('gist', 26)}</div><div class="grow"><div class="title">Watch the lecture, I'll take the notes</div><div class="sub wrap">I listen to what plays on the PC and write it down, then you ask Claude for the main points. The PC itself listens, no internet needed, no audio is saved</div></div></div>
    <div class="tiles three">
      ${fact(icon('play', 20), 'Any video', 'YouTube, a course, a podcast, a file: 25 languages, no switching')}
      ${fact(icon('clock', 20), 'With timestamps', 'each paragraph has its place in the video: press it, and it plays from there')}
      ${fact(bugIcon(24, 'curious'), 'The gist in a minute', 'five to seven ideas from Claude, detailed notes or a quiz')}
    </div>
    ${talkLoad('gist')}`;
}

/* ---------- плеер, строка, кнопки ---------- */
const gistButton = (m) => (S.gist ? `<button class="cap small on" data-a="page" data-v="gist">${icon('gist', 15)}${S.gist.card.words ? gistWords(S.gist.card.words) : 'Listening'}</button>`
  : gistFits(m) ? `<button class="cap small" data-a="gist-go" title="Listen to the video and write it down">${icon('gist', 15)}Take notes</button>` : '');
const GIST_ASK = /^(?:конспект(?:ы|и)?(?:\s+(?:видео|лекции|урока|відео|лекції))?|законспект(?:ируй|ировать|уй|увати)(?:\s+(?:видео|лекцию|відео|лекцію))?|(?:запиши|запись)\s+(?:видео|лекци[юи])\s+текстом|расшифров(?:ка|уй|ать)(?:\s+видео)?|(?:video|lecture|class)\s+notes?|notes?\s+from\s+(?:a\s+)?video|transcri(?:be|pt)(?:\s+(?:the\s+)?video)?)$/i;
function gistQuick(t) {
  if (!GIST_ASK.test(t)) return null;
  return S.gist ? { kind: 'gist', ic: 'gist', text: `Taking notes: ${S.gist.card.words ? gistWords(S.gist.card.words) : 'listening'}`, hint: 'Enter — open' }
    : talkReady() ? { kind: 'gist', ic: 'gist', text: gistFits(S.media) ? `Notes: ${cut(S.media.title, 40)}` : 'Video notes: I listen and write it down', hint: 'Enter — start' }
    : { kind: 'gist', ic: 'gist', text: 'Video notes: you watch the lecture, I write it down', hint: 'Enter — open' };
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
    invoke('gist_save', { name: gistName(S.gistView.card), text: gistFull(S.gistView) }).then(() => setMode('compact')).catch((e) => { S.gistBad = `The file wasn't saved: ${e}`; S.gistView = null; render(); });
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
