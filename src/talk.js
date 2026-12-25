/* Диктовка (0.44): держишь клавишу и говоришь, отпустил — и текст стоит там, где курсор. Нажал коротко — слушает без рук: каждая
   фраза ложится сама, пока не нажмёшь ещё раз или не замолчишь. Микрофон, распознавание и печать — talk.rs; слушает сам ПК, без
   интернета. Здесь — островок: капсула «Слушаю», страница «Диктовка» с последними фразами, скачать распознавание, выбрать клавишу.
   Держишь жучка или Ctrl+Alt+Пробел (0.47) — сказанное становится вопросом в чате Claude. Отправляет его человек.
   Та же клавиша с Shift (0.48) — печатает по-английски: reply.js. */
const TALK_KEYS = [['ctrl+alt+d', 'Ctrl + Alt + D'], ['f8', 'F8'], ['', 'Без клавиши']];
const TALK_KEEP = 20;            // столько фраз помнит страница: только в памяти
const TALK_SIZE = 490944928;     // сколько занимает распознавание, пока talk.rs не ответил сам
// Почему напечатать не вышло: текст тогда ждёт в буфере обмена.
const TALK_WHY = { game: 'В игре не печатаю', desktop: 'Некуда печатать', button: 'Некуда печатать', field: 'Курсор не в поле', admin: 'Сюда печатать нельзя', moved: 'Окно сменилось', keys: 'Клавиши зажаты', words: 'Перевод не вышел' };
const TALK_OFF = { none: 'Микрофон не найден', busy: 'Микрофон занят другой программой', lost: 'Микрофон отключился', silence: 'Не расслышал' };

const ASK_HOLD = 300;            // жучка держат дольше — это уже вопрос, а не нажатие
const ASK_FAR = 800;             // слушать ещё нечем: рассказать об этом, только если держат явно
const ASK_SLIP = 1100;           // подержали не дольше и промолчали — значит, просто нажали не спеша

const mbOf = (n) => Math.round(n / 1e6);
const talkSize = () => mbOf((S.ears && S.ears.size) || TALK_SIZE);
const talkKeyName = () => (TALK_KEYS.find(([id]) => id === S.talkKey) || TALK_KEYS[0])[1];
const talkKeys = () => (S.talkKey ? talkKeyName().split(' + ').map((k) => `<kbd>${k}</kbd>`).join('') : '');
const talkReady = () => !!(S.ears && S.ears.ready);

/* ---------- распознавание: скачано ли; клавиша ---------- */
function earsLoad() {
  return invoke('talk_state').then((e) => { S.ears = e || {}; talkHot(); render(); }).catch(() => {});
}
// Клавиша занята у Windows, только пока есть чем слушать.
function talkHot() {
  replyHot();
  return invoke('talk_key', { key: talkReady() ? S.talkKey : '' }).then((ok) => { S.talkHot = S.talkKey && talkReady() ? !!ok : null; render(); }).catch(() => {});
}
function earsEvent(p) {
  const e = S.ears = { ...S.ears, busy: p.state === 'get', error: p.state === 'error' ? p.error || 'не вышло' : '' };
  if (p.have != null) e.have = p.have;
  if (p.state === 'ready') {
    e.ready = true;
    talkHot();
    if (S.hearGet || S.replyGet) { hearGot(); replyGot(); }
    else if (S.mode === 'open' && (S.page === 'talk' || S.page === 'gist')) { /* страница сама станет готовой */ }
    else if (S.talkWant === 'gist') notify('talk', 'gist', 'Можно писать конспекты', 'Включи видео и нажми «Заметки» → «Конспект»', 10 * 60e3, true);
    else notify('talk', 'mic', S.talkWant === 'ask' ? 'Жучок слушает' : 'Диктовка готова', S.talkWant === 'ask' ? 'Зажми его и говори: вопрос сам встанет в чат' : S.talkKey ? `Держи ${talkKeyName()} и говори` : 'Открой «Заметки» → «Диктовка»', 10 * 60e3, true);
  }
  render();
}

/* ---------- как идёт диктовка ---------- */
function talkEvent(p) {
  const t = S.talk && S.talk.id === p.id ? S.talk : null;
  if (p.state === 'on') {
    S.talk = { id: p.id, state: 'on', free: !!p.free, page: !!p.page, ask: !!p.ask, english: !!p.english, at: Date.now(), text: '' };
    S.talkBad = null;
    used(p.ask ? 'ask' : p.english ? 'reply' : 'talk');
    if (p.english) replyWake();
    talkUp(p.page);
    flow(1200);
  } else if (p.state === 'done' || p.state === 'off') return talkEnd(p, t);
  else if (p.state === 'first') return askFirst();
  else if (!t) return;      // прошлая фраза ещё пишется, а клавишу уже нажали снова
  else if (p.state === 'free') t.free = true;
  else if (p.state === 'write' || p.state === 'english') t.state = p.state;
  else if (p.state === 'text') t.text = p.text || '';
  if (p.ask) showMood();
  render();
  if (p.state === 'text' && S.mode === 'open') layout();      // текст на странице растёт
}
// Спрятанный островок показывается, пока слушает, и прячется снова; поверх фильма на весь экран — тоже (peek в lib.rs).
function talkUp(page) {
  dropOff(); S.toast = null;
  if (S.game || page) return;
  if (S.unseen) { S.talkPeek = true; invoke('peek', { on: true }); }
  if (S.mode === 'hidden') { S.talkHid = true; setMode('compact'); }
}
function talkEnd(p, t) {
  const typed = p.state === 'done' ? !p.why : p.why === 'said';
  if (p.text) S.said = [{ n: p.id, text: p.text, from: p.from || '', why: typed ? '' : p.why, at: Date.now() }, ...S.said].slice(0, TALK_KEEP);
  if (p.english) wordsAway.release(WORDS_OVER);
  if (typed) markDone('talk');
  if (!t) {
    if (S.talk) return render();      // уже говорят следующую фразу
    talkUp();                         // микрофон не открылся: «слушаю» не было, а сказать почему нужно
  }
  S.talk = null;
  askAt = null;
  flow(1200);
  if (p.ask) showMood();
  if (p.ask && askDone(p, t)) { /* вопрос уже у Claude */ }
  else if (S.game) talkInGame(p, typed);
  else if (S.mode === 'open') {
    // Карточка открыта: напечатано — ничего не говорю, иначе — почему, на странице «Диктовка» или строкой внизу любой другой.
    if (!typed && p.why !== 'page') S.talkBad = { ...p, until: Date.now() + 8000 };
  } else talkTell(p, typed);
  render();
}
const TALK_WIDE = 372;           // капсула под длинное объяснение
const talkSay = (ic, label, ms) => { toast(ic, label, '', null, false, label.length > 26 ? TALK_WIDE : 0); if (S.toast) S.toast.until = Date.now() + ms; };
// Свёрнутый островок: напечатано — короткая галочка, не напечатано — капля с тем, что можно сделать.
function talkTell(p, typed) {
  if (typed) return talkSay('check', 'Напечатано', 1200);
  if (p.state === 'done') {
    const acts = [
      { id: 'claude', ic: 'spark', label: 'Спросить Claude', run: () => talkClaude(p.text) },
      { id: 'note', ic: 'edit', label: 'В заметку', run: () => noteAdd(p.text) },
    ];
    return offer('talk', acts, { ic: 'clip', html: `${TALK_WHY[p.why] || 'Скопировано'} <span>· ${p.why === 'words' ? 'сказанное в буфере' : 'вставь Ctrl+V'}</span>`, w: p.why === 'words' ? 352 : 326 }, 9000) || talkSay('clip', 'Скопировано, вставь Ctrl+V', 5000);
  }
  const fix = talkFix(p.why);
  if (fix) return offer('talk', [{ id: 'fix', text: fix[1], label: fix[1], run: fix[2] }], { ic: 'micoff', html: fix[0] }, 9000) || talkSay('micoff', fix[0], 5000);
  talkSay(p.why === 'silence' ? 'mic' : 'micoff', talkOff(p), p.why === 'silence' ? 1800 : 5000);
}
const talkOff = (p) => TALK_OFF[p.why] || (p.why === 'error' ? `Распознавание не ответило${p.error ? ': ' + p.error : ''}` : `Микрофон не открылся (${p.why})`);
// Что поправить одним нажатием: [что не так, кнопка, действие].
function talkFix(why) {
  return why === 'muted' ? ['Микрофон выключен', 'Включить', () => invoke('mic_toggle').then((muted) => { if (muted != null) S.mic = { ...S.mic, muted }; talkSay(muted ? 'micoff' : 'mic', muted ? 'Микрофон выключен' : 'Микрофон включён', 1800); render(); })]
    : why === 'denied' ? ['Windows не даёт микрофон', 'Параметры', () => invoke('launch_app', { path: 'ms-settings:privacy-microphone' })] : null;
}
// В игре островка не видно: коротко говорит строка с FPS.
function talkInGame(p, typed) {
  S.talkBar = { ic: p.state === 'done' ? 'clip' : 'micoff', text: typed ? 'вставлено' : p.why === 'words' ? 'перевод не вышел' : p.state === 'done' ? 'в буфере, Ctrl+V' : p.why === 'silence' ? 'не расслышал' : p.why === 'muted' ? 'микрофон выключен' : 'микрофона нет', until: Date.now() + 4500 };
}
function talkBar() {
  const t = S.talk, said = S.talkBar;
  return t && !t.page ? `<span class="tk-bar">${icon('mic', 12)}${t.state === 'english' ? 'перевожу' : t.state === 'write' ? 'пишу' : t.english ? 'слушаю · EN' : 'слушаю'}</span>` : said ? `<span class="tk-bar">${icon(said.ic, 12)}${said.text}</span>` : '';
}
// Круг вокруг большой кнопки дышит вместе с голосом, а у жучка, которого спрашивают, поднимаются усики.
function talkLevel(v) {
  if (S.talk && S.talk.ask) bugEars(v);
  const mic = S.talk && S.mode === 'open' && card.querySelector('.tk-mic');
  if (mic) mic.style.setProperty('--lv', v.toFixed(2));
}
function talkTick() {
  if (S.talkBar && Date.now() > S.talkBar.until) S.talkBar = null;
  if (S.talkBad && S.page !== 'talk' && Date.now() > S.talkBad.until) S.talkBad = null;
  if (!(S.talkHid || S.talkPeek) || S.talk) return;
  // Раскрыли островок руками — значит, прятать уже не нужно; поверх фильма он всё равно только на время.
  if (S.mode !== 'compact') S.talkHid = false;
  if (S.mode === 'open' || S.toast || S.drop) return;
  if (S.talkPeek) invoke('peek', { on: false });
  if (S.talkHid) setMode('hidden');
  S.talkPeek = S.talkHid = false;
}

/* ---------- спросить Claude голосом (0.47) ---------- */
// Жучок — в капсуле или в доке карточки: нажал — открыл Claude, держишь — говоришь. Пока держат, слушает talk.rs; он же смотрит,
// не отпустили ли мышь: палец мог уехать с островка, и страница об этом не узнала бы.
let askTimer = 0, askHeld = false, askAt = null;
document.addEventListener('pointerdown', (e) => {
  clearTimeout(askTimer); askHeld = false;
  const bug = e.button === 0 && e.target.closest && e.target.closest('[data-a="claude"]');
  if (!bug) return;
  const mouse = e.pointerType === 'mouse';
  askTimer = setTimeout(() => {
    askHeld = true;
    clearTimeout(petTimer);
    petMood = 'listen'; petUntil = Date.now() + 1500; showMood();      // микрофон ещё открывается, а уши уже торчком
    // Капсула станет шире, а жучок под пальцем останется на месте (layout).
    askAt = bug === buddy ? parseFloat((/translateX\((-?[\d.]+)/.exec(buddy.style.transform) || [])[1]) : null;
    invoke('talk_ask', { down: true, mouse });
  }, talkReady() ? ASK_HOLD : ASK_FAR);
}, true);
['pointerup', 'pointercancel'].forEach((type) => document.addEventListener(type, () => {
  clearTimeout(askTimer);
  if (!askHeld) return;
  invoke('talk_ask', { down: false, mouse: false });
  setTimeout(() => { askHeld = false; }, 400);
}, true));
// Отпустили после вопроса — это не нажатие.
document.addEventListener('click', (e) => { if (askHeld) { e.stopPropagation(); e.preventDefault(); } }, true);

// Слушать ещё нечем: показать, что скачать. Держать жучка под пальцем больше незачем — островок вернётся на середину.
function askFirst() {
  S.talkWant = 'ask';
  askAt = null;
  go('talk'); setMode('open');
}
// Договорили. true — дальше объяснять нечего: вопрос у Claude, или это было просто неспешное нажатие.
function askDone(p, t) {
  if (p.state === 'done') { askClaude(p.text); return true; }
  if (p.why !== 'silence' || !t || Date.now() - t.at > ASK_SLIP) return false;
  actions.claude();
  return true;
}
// Чат открыт — вопрос ложится в его поле, туда, где курсор (ask_put в talk.rs); закрыт или пуст — откроется новый с готовым вопросом.
async function askClaude(text) {
  const how = S.mini.id === 'claude' ? await invoke('ask_put', { text }) : 'new';
  if (how === 'clip') return claudeClip(true);
  if (how === 'typed') { petMood = 'love'; petUntil = Date.now() + 2400; showMood(); }
  else if (text.length > 3000) return talkClaude(text);
  else tellClaude(text, 'ask');
  talkSay('spark', 'Вопрос в чате, Enter отправит', 4000);
}

/* ---------- капсула ---------- */
function talkCapsule() {
  const t = S.talk;
  return [icon('mic'), t.text ? '<span class="tk-now"><b data-b="talk"></b></span>' : t.state !== 'on' ? 'Разбираю слова' : `Слушаю <span>· ${t.english ? 'напишу по-английски' : t.ask ? 'отпусти, и спрошу Claude' : !t.free ? 'отпусти, и напечатаю' : S.talkKey ? 'нажми ещё раз, и закончу' : 'нажми, и закончу'}</span>`,
    t.state === 'on' ? eq(true) : `<span class="tk-write">${t.state === 'english' ? 'перевожу' : 'пишу'}</span>`];
}
const talkWait = (t) => (t.state === 'english' ? 'Перевожу…' : t.state === 'write' ? 'Разбираю слова…' : '');
// Карточка открыта на другой странице, а клавишу нажали: сказанное видно внизу, рядом с вкладками; не вышло — там же почему.
function talkFoot(page) {
  const t = S.talk, bad = !t && S.talkBad, fix = bad && talkFix(bad.why);
  if (page === 'talk' || (t && page === 'act' && topOf().kind === 'talk')) return '';
  if (bad) return `<span class="grow tk-foot">${icon(bad.state === 'done' ? 'clip' : bad.why === 'silence' ? 'mic' : 'micoff', 15)}<span>${bad.state === 'done' ? `${TALK_WHY[bad.why] || 'Скопировано'} · ${bad.why === 'words' ? 'сказанное в буфере' : 'вставь Ctrl+V'}` : esc(fix ? fix[0] : talkOff(bad))}</span>${fix ? `<button class="cap small" data-a="talk-fix">${fix[1]}</button>` : ''}</span>`;
  return t ? `<span class="grow tk-foot">${icon('mic', 15)}<span class="tk-now"><b data-b="talk"></b></span>${t.text ? '' : talkWait(t) || 'Слушаю…'}</span>` : '';
}
// Видно конец сказанного: начало уезжает под мягкий край.
function talkUpdate(set) {
  const t = S.talk;
  if (!t) return;
  set('talk', t.text.slice(-120));
  set('talkfull', t.text);
  document.querySelectorAll('.tk-now').forEach((box) => box.classList.toggle('long', box.firstChild.offsetWidth > box.clientWidth));
}
const talkSig = () => [replySig(), S.talk && [S.talk.id, S.talk.state, S.talk.free, !!S.talk.text], S.said.length && S.said[0].n + S.said.length / 100, S.talkCopied, S.talkKey, S.talkHot, S.talkBad && S.talkBad.id, S.ears && [S.ears.ready, S.ears.busy, S.ears.error, S.ears.able, S.ears.busy && mbOf(S.ears.have || 0)], S.page === 'talk' && S.mode === 'open' && Math.floor(Date.now() / 60e3)];

/* ---------- страница «Диктовка» ---------- */
function pageTalk() {
  if (!talkReady()) return talkFirst();
  const t = S.talk, bad = S.talkBad, fix = bad && talkFix(bad.why);
  const now = t ? `<div class="tk-text ${t.text ? '' : 'wait'}">${t.text ? '<span data-b="talkfull"></span>' : talkWait(t) || (t.english ? 'Слушаю, говори по-русски…' : 'Слушаю, говори…')}</div>
        <div class="sub wrap">${t.english && t.state === 'english' ? 'Перевожу на английский…' : t.page ? `Нажми кнопку, когда договоришь: ${t.english ? 'перевод' : 'текст'} останется здесь` : t.free ? `Печатаю${t.english ? ' по-английски' : ''} там, где курсор. Нажми кнопку, и закончу` : `Отпустишь клавиши, и напечатаю${t.english ? ' по-английски' : ''} там, где курсор`}</div>`
    : bad && bad.state === 'done' ? `<div class="title">${TALK_WHY[bad.why] || 'Напечатать не вышло'}</div><div class="sub wrap">${bad.why === 'words' ? S.wordsEn && S.wordsEn.lost ? 'Файл переводчика пропал с диска. Скачай его ещё раз, кнопка ниже, а сказанное лежит в буфере обмена' : 'Сказанное лежит в буфере обмена как есть. Попробуй ещё раз; не поможет, удали и скачай переводчик заново' : `${bad.why === 'admin' ? 'Эта программа запущена от администратора, и Windows не даёт в неё печатать. ' : ''}Текст уже в буфере обмена: вставь его Ctrl+V там, где нужно`}</div>`
    : bad ? `<div class="title">${esc(fix ? fix[0] : talkOff(bad))}</div><div class="sub wrap">${bad.why === 'silence' ? 'Скажи ещё раз, чуть громче или ближе к микрофону' : fix ? 'Включи, и можно говорить' : bad.why === 'error' ? 'Попробуй ещё раз; не поможет — удали и скачай распознавание заново' : 'Проверь микрофон и попробуй ещё раз'}</div>`
    : `<div class="title">${S.talkKey ? `Держи ${talkKeyName()} и говори` : 'Нажми и говори'}</div>
        <div class="sub wrap">${S.talkKey ? 'Отпустишь, и текст встанет там, где курсор. Нажмёшь коротко, и слушаю без рук, пока не замолчишь' : 'Текст останется здесь: его можно скопировать, отдать Claude или положить в заметку'}</div>`;
  return `
    <div class="row tk-hero">
      <button class="tk-mic ${t ? 'on' : ''}" data-a="talk-page" aria-label="${t ? 'Закончить' : 'Диктовать сюда'}" title="${t ? 'Закончить' : 'Диктовать сюда'}">${icon(t ? 'stop' : 'mic', 28)}</button>
      <div class="grow">${now}</div>
      ${!t && fix ? `<button class="cap" data-a="talk-fix">${fix[1]}</button>` : ''}
    </div>
    ${S.said.length ? `<div class="scroll tk-list">${S.said.map(talkRow).join('')}</div>` : `<div class="hint pad">${icon('info', 13)}Здесь будут последние фразы, только в памяти. А кнопка сверху записывает прямо сюда</div>`}
    ${replySet()}
    <div class="set tk-bug">${bugIcon(20, 'listen')}<span class="grow">Спросить Claude голосом<small>зажми жучка слева от островка или держи Ctrl + Alt + Пробел: отпустишь, и вопрос в чате</small></span></div>
    <div class="set">${icon('keyboard', 18)}<span class="grow">Клавиша диктовки<small>${S.talkHot === false ? 'занята другой программой, выбери другую' : S.talkKey ? 'держать или нажать · в любой программе' : 'начать можно отсюда или с «Главной»'}</small></span>${TALK_KEYS.map(([id, name]) => `<button class="cap small ${id === S.talkKey ? 'on' : ''}" data-a="talk-key" data-v="${id}">${name}</button>`).join('')}</div>
    <div class="set">${icon('drive', 18)}<span class="grow">Распознавание речи на этом ПК<small>${talkSize()} МБ на диске · 25 языков, переключать не нужно · звук не сохраняется</small></span><button class="cap small ${S.confirm === 'talk' ? 'ask' : ''}" data-a="talk-remove">${icon('trash', 14)}${S.confirm === 'talk' ? 'Точно удалить?' : 'Удалить'}</button></div>`;
}
function talkRow(s) {
  const b = (a, ic, label) => `<button class="tab" data-a="${a}" data-v="${s.n}" aria-label="${label}" title="${label}">${icon(ic, 16)}</button>`;
  const when = `${msgAgo(s.at)}${s.why === '' ? ' · напечатано' : s.why === 'claude' ? ' · вопрос Claude' : TALK_WHY[s.why] ? ' · в буфер обмена' : ''}`;
  return `<div class="tk-row"><div class="grow"><b>${esc(s.text)}</b><small>${s.from ? `<i>${esc(s.from)}</i> · ` : ''}${when}</small></div>${b('talk-copy', S.talkCopied === s.n ? 'check' : 'copy', 'Скопировать')}${b('talk-claude', 'spark', 'Спросить Claude')}${b('talk-note', 'edit', 'В заметку')}</div>`;
}
// Распознавания ещё нет: что это даст и кнопка «Скачать». Пришли спросить Claude или ответить по-английски — рассказ про это.
function talkFirst() {
  const reply = S.talkWant === 'reply' || !!S.replyGet;
  const fact = (ic, name, text) => `<div class="tile still tk-fact">${ic ? icon(ic, 20) : bugIcon(24, 'listen')}<b>${name}</b><small>${text}</small></div>`;
  const [title, sub, ...facts] = reply ? ['Отвечай по-английски голосом', 'Говоришь по-русски или по-украински, а в чат Discord, Steam или браузера печатается по-английски. Слушает и переводит сам ПК, без интернета, звук не сохраняется',
    ['keyboard', 'Держи и говори', `${replyKeyName()}: отпустишь клавиши, и английский текст на месте`], ['chat', 'Язык чатов', '«го ещё одну катку» станет «One more game»'], ['check', 'Отправляешь ты', 'Enter не нажимаю: прочитай, поправь и отправляй']]
    : [S.talkWant === 'ask' ? 'Спроси меня голосом' : 'Говори, а текст появится там, где курсор', `${S.talkWant === 'ask' ? 'Зажми жучка и говори: отпустишь, и вопрос уже в чате Claude.' : 'В чате, письме, документе, поиске: 25 языков, переключать не нужно.'} Слушает сам ПК, без интернета, звук не сохраняется`,
      ['keyboard', 'Держи и говори', `${TALK_KEYS[0][1]}: отпустишь клавиши, и текст на месте`], ['mic', 'Или без рук', 'нажми коротко: фразы ложатся сами, пока не замолчишь'], ['', 'Спроси меня', 'зажми жучка слева от островка: вопрос встанет в чат Claude']];
  return `
    <div class="row"><div class="art tk-art">${icon(reply ? 'translate' : 'mic', 26)}</div><div class="grow"><div class="title">${title}</div><div class="sub wrap">${sub}</div></div></div>
    <div class="tiles three">
      ${facts.map((x) => fact(...x)).join('')}
    </div>
    ${talkLoad(reply ? 'reply' : 'talk')}`;
}
// Скачать распознавание и как оно качается: одно и то же у диктовки, ответа по-английски и конспекта (what: talk, reply, gist).
function talkLoad(what) {
  const e = S.ears || {}, w = S.wordsEn || {}, reply = what === 'reply';
  const [have, size] = reply ? loadSum(replyParts()) : [e.have || 0, e.size || TALK_SIZE], error = e.error || (reply && w.error);
  return e.able === false ? `<div class="hint pad bad">${icon('info', 13)}Процессору этого ПК не хватает команд AVX2, без них распознавание речи не заработает</div>`
    : e.busy || (reply && w.busy) ? `<div class="tk-get"><span>${reply ? 'Скачиваю' : 'Скачиваю распознавание речи'}: <b>${mbOf(have)}</b> из ${mbOf(size)} МБ</span><div class="track"><i style="width:${(have / size * 100).toFixed(1)}%"></i></div></div><div class="buttons"><span class="hint grow">${icon('info', 13)}островок можно свернуть: скажу, когда будет готово</span><button class="cap" data-a="talk-hold">${icon('pause', 16)}Остановить</button></div>`
    : `${error ? `<div class="hint pad bad">${icon('info', 13)}Не скачалось: ${esc(error)}</div>` : ''}<div class="buttons"><button class="cap fill grow" data-a="${what}-get">${icon('download', 16)}${have > 1e6 ? `Докачать · осталось ${mbOf(size - have)} МБ` : `Скачать · ${mbOf(size)} МБ, один раз`}</button></div>`;
}

/* ---------- «Главная», «Настройки», строка, кнопки ---------- */
function mdTalk() {
  return talkReady() ? mdTile(['talk-go'], 'mic', 'Диктовка', 'Сказать, не печатать', S.talkKey ? `или держи ${talkKeyName()}` : 'текст встанет, где курсор')
    : S.ears && S.ears.busy ? mdTile(['page', 'talk'], 'mic', 'Диктовка', 'Скачивается', `${mbOf(S.ears.have || 0)} из ${talkSize()} МБ`)
    : mdTile(['page', 'talk'], 'mic', 'Диктовка', 'Печатать голосом', 'без интернета');
}
const talkSet = () => `<div class="set">${icon('mic', 18)}<span class="grow">Диктовка: говоришь, а текст появляется там, где курсор<small>${talkReady() ? S.talkHot === false ? 'клавиша занята другой программой, выбери другую' : 'держать и говорить или нажать один раз' : `слушает сам ПК, без интернета · скачать один раз, ${talkSize()} МБ`}</small></span>${talkReady() && S.talkHot !== false ? talkKeys() : ''}<button class="cap small" data-a="page" data-v="talk">${icon('chev', 14)}Открыть</button></div>`;
const TALK_ASK = /^(?:диктовк[аиу]|диктовать|диктуй|(?:печатать|писать|писати)\s+голосом|голосом|голосовой\s+ввод|голосов(?:е|ий)\s+введення|диктув(?:ати|ання)|dictat(?:e|ion)|voice\s+(?:typing|input)|speech\s+to\s+text)$/i;
function talkQuick(t) {
  if (!TALK_ASK.test(t)) return null;
  return talkReady() ? { kind: 'talk', ic: 'mic', text: 'Диктовка: говори, а текст появится там, где курсор', hint: 'Enter — начать' }
    : { kind: 'talk', ic: 'mic', text: 'Диктовка: печатать голосом в любой программе', hint: 'Enter — открыть' };
}
// Без рук в ту программу, где был курсор: карточка сворачивается, и фокус успевает вернуться.
function talkGo() {
  setMode('compact');
  setTimeout(() => invoke('talk_start', { page: false }), 250);
}
// Длинное в адрес чата не поместится: оно едет через буфер обмена, дальше Ctrl+V.
function talkClaude(text) {
  if (text.length <= 3000) return tellClaude(text, 'talk');
  copyOwn(text);
  claudeClip(true);
}
const saidOf = (v) => S.said.find((s) => String(s.n) === String(v));
const TALK_ACTS = {
  'talk-go': () => talkGo(),
  'talk-page': () => { S.talkBad = null; invoke(S.talk ? 'talk_stop' : 'talk_start', { page: true }); render(); },
  'talk-stop': () => invoke('talk_stop'),
  'talk-fix': () => { const fix = S.talkBad && talkFix(S.talkBad.why); S.talkBad = null; if (fix) fix[2](); render(); },
  'talk-get': () => { S.ears = { ...S.ears, busy: true, error: '' }; render(); invoke('talk_get'); },
  'talk-hold': () => { S.replyGet = null; invoke('talk_hold'); },
  'talk-remove': () => {
    if (S.confirm !== 'talk') { S.confirm = 'talk'; render(); setTimeout(() => { if (S.confirm === 'talk') { S.confirm = null; render(); } }, 4000); return; }
    S.confirm = null;
    S.ears = { ...S.ears, ready: false, have: 0 }; talkHot(); render();
    invoke('talk_remove').then(earsLoad).catch(earsLoad);
  },
  'talk-key': (v) => { S.talkKey = v || ''; store.set('talkKey', S.talkKey); talkHot(); render(); },
  'talk-copy': (v) => {
    const s = saidOf(v); if (!s) return;
    copyOwn(s.text);
    S.talkCopied = s.n; render();
    setTimeout(() => { S.talkCopied = 0; render(); }, 1400);
  },
  'talk-claude': (v) => { const s = saidOf(v); if (s) talkClaude(s.text); },
  'talk-note': (v) => { const s = saidOf(v); if (s) { noteAdd(s.text); go('note'); } },
};
