// Сделано из src/talk.js (lang/build.js) — править там.
/* Диктовка (0.44): держишь клавишу и говоришь, отпустил — и текст стоит там, где курсор. Нажал коротко — слушает без рук: каждая
   фраза ложится сама, пока не нажмёшь ещё раз или не замолчишь. Микрофон, распознавание и печать — talk.rs; слушает сам ПК, без
   интернета. Здесь — островок: капсула «Слушаю», страница «Диктовка» с последними фразами, скачать распознавание, выбрать клавишу.
   Держишь жучка или Ctrl+Alt+Пробел (0.47) — сказанное становится вопросом в чате Claude. Отправляет его человек.
   Та же клавиша с Shift (0.48) — печатает по-английски: reply.js. */
const TALK_KEYS = [['ctrl+alt+d', 'Ctrl + Alt + D'], ['f8', 'F8'], ['', 'No key']];
const TALK_KEEP = 20;            // столько фраз помнит страница: только в памяти
const TALK_SIZE = 490944928;     // сколько занимает распознавание, пока talk.rs не ответил сам
// Почему напечатать не вышло: текст тогда ждёт в буфере обмена.
const TALK_WHY = { game: 'I don\'t type in games', desktop: 'Nowhere to type', button: 'Nowhere to type', field: 'The cursor isn\'t in a field', admin: 'Can\'t type here', moved: 'Window changed', keys: 'Keys still held', words: 'Couldn\'t translate' };
const TALK_OFF = { none: 'No microphone found', busy: 'Another app is using the microphone', lost: 'The microphone disconnected', silence: 'Didn\'t catch that' };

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
  const e = S.ears = { ...S.ears, busy: p.state === 'get', error: p.state === 'error' ? p.error || 'didn\'t work' : '' };
  if (p.have != null) e.have = p.have;
  if (p.state === 'ready') {
    e.ready = true;
    talkHot();
    if (S.hearGet || S.replyGet) { hearGot(); replyGot(); }
    else if (S.mode === 'open' && (S.page === 'talk' || S.page === 'gist')) { /* страница сама станет готовой */ }
    else if (S.talkWant === 'gist') notify('talk', 'gist', 'Ready to take notes', 'Play a video and press Notes → Video notes', 10 * 60e3, true);
    else notify('talk', 'mic', S.talkWant === 'ask' ? 'Your buddy is listening' : 'Dictation is ready', S.talkWant === 'ask' ? 'Hold it and talk: your question lands in the chat' : S.talkKey ? `Hold ${talkKeyName()} and talk` : 'Open “Notes” → “Dictation”', 10 * 60e3, true);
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
  if (typed) return talkSay('check', 'Typed', 1200);
  if (p.state === 'done') {
    const acts = [
      { id: 'claude', ic: 'spark', label: 'Ask Claude', run: () => talkClaude(p.text) },
      { id: 'note', ic: 'edit', label: 'To note', run: () => noteAdd(p.text) },
    ];
    return offer('talk', acts, { ic: 'clip', html: `${TALK_WHY[p.why] || 'Copied'} <span>· ${p.why === 'words' ? 'your words are copied' : 'paste it with Ctrl+V'}</span>`, w: p.why === 'words' ? 352 : 326 }, 9000) || talkSay('clip', 'Copied, press Ctrl+V', 5000);
  }
  const fix = talkFix(p.why);
  if (fix) return offer('talk', [{ id: 'fix', text: fix[1], label: fix[1], run: fix[2] }], { ic: 'micoff', html: fix[0] }, 9000) || talkSay('micoff', fix[0], 5000);
  talkSay(p.why === 'silence' ? 'mic' : 'micoff', talkOff(p), p.why === 'silence' ? 1800 : 5000);
}
const talkOff = (p) => TALK_OFF[p.why] || (p.why === 'error' ? `Speech recognition didn't answer${p.error ? ': ' + p.error : ''}` : `The microphone didn't open (${p.why})`);
// Что поправить одним нажатием: [что не так, кнопка, действие].
function talkFix(why) {
  return why === 'muted' ? ['The microphone is off', 'Turn on', () => invoke('mic_toggle').then((muted) => { if (muted != null) S.mic = { ...S.mic, muted }; talkSay(muted ? 'micoff' : 'mic', muted ? 'The microphone is off' : 'Microphone is on', 1800); render(); })]
    : why === 'denied' ? ['Windows is blocking the microphone', 'Settings', () => invoke('launch_app', { path: 'ms-settings:privacy-microphone' })] : null;
}
// В игре островка не видно: коротко говорит строка с FPS.
function talkInGame(p, typed) {
  S.talkBar = { ic: p.state === 'done' ? 'clip' : 'micoff', text: typed ? 'typed' : p.why === 'words' ? 'couldn\'t translate' : p.state === 'done' ? 'copied, Ctrl+V' : p.why === 'silence' ? 'didn\'t catch that' : p.why === 'muted' ? 'microphone is off' : 'no microphone', until: Date.now() + 4500 };
}
function talkBar() {
  const t = S.talk, said = S.talkBar;
  return t && !t.page ? `<span class="tk-bar">${icon('mic', 12)}${t.state === 'english' ? 'translating' : t.state === 'write' ? 'typing' : t.english ? 'listening · EN' : 'listening'}</span>` : said ? `<span class="tk-bar">${icon(said.ic, 12)}${said.text}</span>` : '';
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
  talkSay('spark', 'It\'s in the chat, press Enter to send', 4000);
}

/* ---------- капсула ---------- */
function talkCapsule() {
  const t = S.talk;
  return [icon('mic'), t.text ? '<span class="tk-now"><b data-b="talk"></b></span>' : t.state !== 'on' ? 'Working out the words' : `Listening <span>· ${t.english ? 'I\'ll type English' : t.ask ? 'let go and I\'ll ask Claude' : !t.free ? 'let go and I\'ll type' : S.talkKey ? 'press again to finish' : 'click to finish'}</span>`,
    t.state === 'on' ? eq(true) : `<span class="tk-write">${t.state === 'english' ? 'translating' : 'typing'}</span>`];
}
const talkWait = (t) => (t.state === 'english' ? 'Translating…' : t.state === 'write' ? 'Working out the words…' : '');
// Карточка открыта на другой странице, а клавишу нажали: сказанное видно внизу, рядом с вкладками; не вышло — там же почему.
function talkFoot(page) {
  const t = S.talk, bad = !t && S.talkBad, fix = bad && talkFix(bad.why);
  if (page === 'talk' || (t && page === 'act' && topOf().kind === 'talk')) return '';
  if (bad) return `<span class="grow tk-foot">${icon(bad.state === 'done' ? 'clip' : bad.why === 'silence' ? 'mic' : 'micoff', 15)}<span>${bad.state === 'done' ? `${TALK_WHY[bad.why] || 'Copied'} · ${bad.why === 'words' ? 'your words are copied' : 'paste it with Ctrl+V'}` : esc(fix ? fix[0] : talkOff(bad))}</span>${fix ? `<button class="cap small" data-a="talk-fix">${fix[1]}</button>` : ''}</span>`;
  return t ? `<span class="grow tk-foot">${icon('mic', 15)}<span class="tk-now"><b data-b="talk"></b></span>${t.text ? '' : talkWait(t) || 'Listening…'}</span>` : '';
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
  const now = t ? `<div class="tk-text ${t.text ? '' : 'wait'}">${t.text ? '<span data-b="talkfull"></span>' : talkWait(t) || (t.english ? 'Listening, speak Russian…' : 'Listening, go ahead…')}</div>
        <div class="sub wrap">${t.english && t.state === 'english' ? 'Translating into English…' : t.page ? `Press the button when you're done: the ${t.english ? 'translation' : 'text'} stays here` : t.free ? `Typing${t.english ? ' in English' : ''} where your cursor is. Press the button to finish` : `Let go of the keys and I'll type${t.english ? ' in English' : ''} where your cursor is`}</div>`
    : bad && bad.state === 'done' ? `<div class="title">${TALK_WHY[bad.why] || 'Couldn\'t type it'}</div><div class="sub wrap">${bad.why === 'words' ? S.wordsEn && S.wordsEn.lost ? 'The translator file is gone from the disk. Download it again with the button below; what you said is on the clipboard' : 'What you said is on the clipboard as is. Try again; if that doesn\'t help, delete the translator and download it again' : `${bad.why === 'admin' ? 'This app runs as administrator, and Windows won\'t let anyone type into it. ' : ''}The text is on the clipboard: paste it with Ctrl+V where you need it`}</div>`
    : bad ? `<div class="title">${esc(fix ? fix[0] : talkOff(bad))}</div><div class="sub wrap">${bad.why === 'silence' ? 'Say it again, a little louder or closer to the microphone' : fix ? 'Turn it on and you can talk' : bad.why === 'error' ? 'Try again; if that doesn\'t help, delete speech recognition and download it again' : 'Check the microphone and try again'}</div>`
    : `<div class="title">${S.talkKey ? `Hold ${talkKeyName()} and talk` : 'Press and talk'}</div>
        <div class="sub wrap">${S.talkKey ? 'Let go, and the text appears where your cursor is. Tap the keys, and I listen hands-free until you go quiet' : 'The text stays here: copy it, give it to Claude or put it in a note'}</div>`;
  return `
    <div class="row tk-hero">
      <button class="tk-mic ${t ? 'on' : ''}" data-a="talk-page" aria-label="${t ? 'Finish' : 'Dictate here'}" title="${t ? 'Finish' : 'Dictate here'}">${icon(t ? 'stop' : 'mic', 28)}</button>
      <div class="grow">${now}</div>
      ${!t && fix ? `<button class="cap" data-a="talk-fix">${fix[1]}</button>` : ''}
    </div>
    ${S.said.length ? `<div class="scroll tk-list">${S.said.map(talkRow).join('')}</div>` : `<div class="hint pad">${icon('info', 13)}Your latest phrases will be here, in memory only. The button above dictates right here</div>`}
    ${replySet()}
    <div class="set tk-bug">${bugIcon(20, 'listen')}<span class="grow">Ask Claude out loud<small>hold your buddy, left of the island, or Ctrl + Alt + Space: let go, and your question is in the chat</small></span></div>
    <div class="set">${icon('keyboard', 18)}<span class="grow">Dictation key<small>${S.talkHot === false ? 'taken by another app, pick another one' : S.talkKey ? 'hold or tap · in any app' : 'start from here or from “Home”'}</small></span>${TALK_KEYS.map(([id, name]) => `<button class="cap small ${id === S.talkKey ? 'on' : ''}" data-a="talk-key" data-v="${id}">${name}</button>`).join('')}</div>
    <div class="set">${icon('drive', 18)}<span class="grow">Speech recognition on this PC<small>${talkSize()} MB on disk · 25 languages, no switching · sound is not saved</small></span><button class="cap small ${S.confirm === 'talk' ? 'ask' : ''}" data-a="talk-remove">${icon('trash', 14)}${S.confirm === 'talk' ? 'Really delete?' : 'Delete'}</button></div>`;
}
function talkRow(s) {
  const b = (a, ic, label) => `<button class="tab" data-a="${a}" data-v="${s.n}" aria-label="${label}" title="${label}">${icon(ic, 16)}</button>`;
  const when = `${msgAgo(s.at)}${s.why === '' ? ' · typed' : s.why === 'claude' ? ' · question for Claude' : TALK_WHY[s.why] ? ' · on the clipboard' : ''}`;
  return `<div class="tk-row"><div class="grow"><b>${esc(s.text)}</b><small>${s.from ? `<i>${esc(s.from)}</i> · ` : ''}${when}</small></div>${b('talk-copy', S.talkCopied === s.n ? 'check' : 'copy', 'Copy')}${b('talk-claude', 'spark', 'Ask Claude')}${b('talk-note', 'edit', 'To note')}</div>`;
}
// Распознавания ещё нет: что это даст и кнопка «Скачать». Пришли спросить Claude или ответить по-английски — рассказ про это.
function talkFirst() {
  const reply = S.talkWant === 'reply' || !!S.replyGet;
  const fact = (ic, name, text) => `<div class="tile still tk-fact">${ic ? icon(ic, 20) : bugIcon(24, 'listen')}<b>${name}</b><small>${text}</small></div>`;
  const [title, sub, ...facts] = reply ? ['Reply in English by voice', 'Speak Russian or Ukrainian, and English is typed into your Discord, Steam or browser chat. This PC listens and translates on its own, no internet, and sound is not saved',
    ['keyboard', 'Hold and talk', `${replyKeyName()}: let go of the keys, and the English text is there`], ['chat', 'The way chats talk', 'Slang comes out as people really type it: “One more game”, “My bad”'], ['check', 'You press send', 'I never press Enter: read it, fix it and send']]
    : [S.talkWant === 'ask' ? 'Ask me out loud' : 'Talk, and the text appears where your cursor is', `${S.talkWant === 'ask' ? 'Hold your buddy and talk: let go, and your question is in the Claude chat.' : 'In a chat, an email, a document, a search box: 25 languages, no switching.'} Your PC does the listening: no internet, no sound kept`,
      ['keyboard', 'Hold and talk', `${TALK_KEYS[0][1]}: let go of the keys and the text is there`], ['mic', 'Or hands-free', 'tap the keys: phrases are typed as you go until you go quiet'], ['', 'Ask me', 'hold your buddy, left of the island: your question goes to the Claude chat']];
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
  return e.able === false ? `<div class="hint pad bad">${icon('info', 13)}This PC's processor lacks AVX2, and speech recognition won't work without it</div>`
    : e.busy || (reply && w.busy) ? `<div class="tk-get"><span>${reply ? 'Downloading' : 'Downloading speech recognition'}: <b>${mbOf(have)}</b> of ${mbOf(size)} MB</span><div class="track"><i style="width:${(have / size * 100).toFixed(1)}%"></i></div></div><div class="buttons"><span class="hint grow">${icon('info', 13)}you can collapse the island: I'll tell you when it's ready</span><button class="cap" data-a="talk-hold">${icon('pause', 16)}Pause</button></div>`
    : `${error ? `<div class="hint pad bad">${icon('info', 13)}Download failed: ${esc(error)}</div>` : ''}<div class="buttons"><button class="cap fill grow" data-a="${what}-get">${icon('download', 16)}${have > 1e6 ? `Resume · ${mbOf(size - have)} MB left` : `Download · ${mbOf(size)} MB, just once`}</button></div>`;
}

/* ---------- «Главная», «Настройки», строка, кнопки ---------- */
function mdTalk() {
  return talkReady() ? mdTile(['talk-go'], 'mic', 'Dictation', 'Say it instead of typing', S.talkKey ? `or hold ${talkKeyName()}` : 'text appears at your cursor')
    : S.ears && S.ears.busy ? mdTile(['page', 'talk'], 'mic', 'Dictation', 'Downloading', `${mbOf(S.ears.have || 0)} of ${talkSize()} MB`)
    : mdTile(['page', 'talk'], 'mic', 'Dictation', 'Type with your voice', 'no internet needed');
}
const talkSet = () => `<div class="set">${icon('mic', 18)}<span class="grow">Dictation: you talk, and the text appears where your cursor is<small>${talkReady() ? S.talkHot === false ? 'the key is taken by another app, pick another one' : 'hold and talk, or tap once' : `the PC itself listens, no internet · download once, ${talkSize()} MB`}</small></span>${talkReady() && S.talkHot !== false ? talkKeys() : ''}<button class="cap small" data-a="page" data-v="talk">${icon('chev', 14)}Open</button></div>`;
const TALK_ASK = /^(?:диктовк[аиу]|диктовать|диктуй|(?:печатать|писать|писати)\s+голосом|голосом|голосовой\s+ввод|голосов(?:е|ий)\s+введення|диктув(?:ати|ання)|dictat(?:e|ion)|voice\s+(?:typing|input)|speech\s+to\s+text)$/i;
function talkQuick(t) {
  if (!TALK_ASK.test(t)) return null;
  return talkReady() ? { kind: 'talk', ic: 'mic', text: 'Dictation: talk, and the text appears where your cursor is', hint: 'Enter — start' }
    : { kind: 'talk', ic: 'mic', text: 'Dictation: type with your voice in any app', hint: 'Enter — open' };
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
