// Сделано из src/intro.js (lang/build.js) — править там.
/* Знакомство (0.40): первый запуск на новом ПК. Язык, чем человек займётся (0.43), три движения — каждое можно сделать прямо сейчас,
   и Saar поставит галочку, — и что включить. У кого Saar уже стоял, само не появляется: «Настройки» → «Знакомство» или слово «знакомство» в строке.
   Где остановились — saar.intro: сменил язык — Saar открывается заново и продолжает; бросил посреди — покажется ещё один раз. */
const INTRO_SHOWS = 2, INTRO_BACK = 9000;      // сколько раз начинать самому; через сколько вернуть спрятанный островок
const INTRO_LAST = 3;      // привет · чем займёшься · три движения · что включить
let introLine = false, introOwn = false;       // открыта строка Alt+Пробел; карточку раскрыл сам Saar, а не человек

const introSave = () => store.set('intro', S.intro);
const introNote = () => S.notices.find((n) => n.key === 'intro');
// Сейчас на карточке именно знакомство.
const introHere = (cur, page) => !!S.intro && page === 'act' && !!cur && cur.kind === 'notice' && cur.n.key === 'intro';
const introSig = () => [S.intro, (introNote() || {}).title, S.langMsg];
const introAsk = (title) => { const n = introNote(); if (n) n.title = title; };
// При запуске: первый раз на этом ПК, продолжение после смены языка или брошенное в прошлый раз.
function introStart(first) {
  const was = store.get('intro', null);
  if (was ? was.done || (!was.go && was.shows >= INTRO_SHOWS) : !first) return;
  S.intro = { step: 0, did: {}, shows: 0, ...was };
  if (!S.intro.go) S.intro.shows++;
  const wait = S.intro.go ? 700 : 1800;      // сначала островок виден свёрнутым — таким он и будет почти всегда
  delete S.intro.go; introSave();
  introSoon(wait);
}
const introSoon = (ms) => setTimeout(() => { if (S.intro) { if (S.game || S.unseen || S.rec) introSoon(5000); else introOpen(); } }, ms);
function introOpen() {
  if (!introNote()) notify('intro', 'info', 'Click me', '', 12 * 3600e3);
  S.current = introNote().id; S.page = null;
  if (S.intro.step === INTRO_LAST) introAuto();
  introOwn = true; setMode('open'); introOwn = false;
  render();
  petMood = 'hello'; petUntil = Date.now() + 6000; showMood();
  invoke('note', { text: `intro open step=${S.intro.step} shows=${S.intro.shows}` });
}
function introEnd(done) {
  const did = Object.keys(S.intro.did).join(',');
  S.intro = null; store.set('intro', { done: true });
  S.notices = S.notices.filter((n) => n.key !== 'intro'); S.current = null;
  invoke('note', { text: `intro ${done ? 'done' : 'later'} did=${did}` });
  if (done) { petMood = 'love'; petUntil = Date.now() + 4000; showMood(); go('home'); return; }
  setMode('compact'); toast('info', 'The tour is in Settings', '', null);
}
const introAuto = () => invoke('autostart', { on: null }).then((on) => { S.auto = !!on; render(); }).catch(() => {});

/* ---------- галочки: Saar видит, что человек сделал ---------- */
function introDid(what) {
  if (!S.intro || S.intro.did[what]) return;
  S.intro.did[what] = true; introSave();
  petMood = 'proud'; petUntil = Date.now() + 2600; showMood();
  invoke('note', { text: 'intro did ' + what });
}
// Вид островка сменился: из капсулы раскрыли, спрятали и вернули, закрыли строку.
function introMode(was, now) {
  if (!S.intro || !introNote()) return;
  if (introLine) {
    if (now === 'open') return;
    introLine = false; introDid('line'); setTimeout(() => { if (S.intro && S.mode === 'compact') introOpen(); }, 500);
    return;
  }
  if (was === 'compact' && now === 'open' && !introOwn) introDid('open');
  if (was === 'hidden') { introDid('hide'); introAsk('Here I am. Click to go on'); }
  if (was === 'open') introAsk('Click me');
  // Спрятал, а как вернуть — не вышло: островок возвращается сам.
  if (now === 'hidden') setTimeout(() => { if (S.intro && introNote() && S.mode === 'hidden' && !S.game) setMode('compact'); }, INTRO_BACK);
}

/* ---------- страницы ---------- */
const introLangs = () => `<div class="seg" role="group" aria-label="Language">${[['ru', 'Русский'], ['en', 'English']].map(([v, name]) => `<button class="cap small ${(EN ? 'en' : 'ru') === v ? 'on' : ''}" data-a="lang" data-v="${v}" lang="${v}">${name}</button>`).join('')}</div>`;
const introHi = () => `
    <div class="in-hi">
      <div class="in-bug">${bugIcon(76, 'hello')}</div>
      <div class="in-h">Hi, this is Saar</div>
      <p>An island at the top of your screen. It adapts to what you're doing: work, a game or a break. Until you need it, it stays small and out of the way.</p>
      ${introLangs()}
    </div>`;
// Чем человек займётся: отсюда начинается суть Saar — у каждого занятия своя «Главная».
const INTRO_MODES = {
  work: 'Focus, a to-do list, the clipboard, screenshots and windows in their places',
  game: 'FPS and ping in the corner, a report after the game, and giveaways',
  rest: 'Music, live translation, the weather and your day in numbers',
};
const introWho = () => `
    <div class="in-top"><div class="in-h">What are you up to?</div><div class="sub">Saar shows what you need, the rest can wait</div></div>
    <div class="tiles three" role="radiogroup" aria-label="Mode">${Object.entries(MODES).map(([id, m]) => `<button class="tile in-mode ${id === S.md.id ? 'on' : ''}" data-a="intro-mode" data-v="${id}" role="radio" aria-checked="${id === S.md.id}"><i>${icon(m.ic, 34)}</i><b>${m.name}</b><small>${INTRO_MODES[id]}</small></button>`).join('')}</div>
    <div class="in-self">${icon('wand', 22)}<span>From here the mode changes by itself: a game starts, it's Game; a work app opens, it's Work. When it isn't clear, I'll ask once, quietly.</span></div>`;
// Что попробовать: имя, как это сделать и рисунок — маленький экран, где это происходит.
const introTries = () => [
  ['open', 'Open', 'Click Collapse, then click the island', '<i class="is-isl"></i><i class="is-hand"></i>'],
  ['hide', 'Hide', 'Scroll the mouse wheel over the island: up, then down', '<i class="is-isl"></i><i class="is-mouse"><i></i></i>'],
  ['line', 'Ask', S.quickHot === false ? 'Another app uses Alt + Space. Click here and type “15% of 2400”' : 'Press Alt + Space and type “15% of 2400”',
    `<i class="is-isl"><b>15% of 2400</b><em>= 360</em></i><kbd>Alt</kbd><kbd>Space</kbd>`],
];
function introTry() {
  const did = S.intro.did, all = introTries().every(([k]) => did[k]);
  return `
    <div class="in-top"><div class="in-h">${all ? 'That’s all you need' : 'Three moves'}</div><div class="sub">${all ? 'The rest is buttons you can see' : 'Try them right now, I’ll wait'}</div></div>
    <div class="tiles three in-tries">${introTries().map(([k, name, how, pic]) => `<button class="tile in-try ${did[k] ? 'did' : ''}" data-a="intro-try" data-v="${k}"><span class="in-scene ${k}" aria-hidden="true">${pic}</span><span class="in-name">${name}<span class="in-ok">${icon('check', 15)}</span></span><small>${how}</small></button>`).join('')}</div>
    <div class="in-claude">${bugIcon(24, 'curious')}<span>The little bug left of the island is Claude. Click it to open a chat, with your own account.</span></div>`;
}
function introSet() {
  const sw = (on, act, label) => `<button class="switch ${on ? 'on' : ''}" data-a="${act}" role="switch" aria-checked="${!!on}" aria-label="${label}"><i></i></button>`;
  return `
    <div class="in-top"><div class="in-h">What to turn on</div><div class="sub">You can change it all later in Settings</div></div>
    <div class="set">${icon('power', 18)}<span class="grow">Start with Windows</span>${sw(S.auto, 'auto', 'Start with Windows')}</div>
    <div class="set">${icon('pin', 18)}<span class="grow">Weather${S.city ? `: ${esc(S.city.name)}` : ''}<small>${!S.city ? 'no city yet' : S.city.own ? 'now, by the hour and for the week' : 'guessed from your Windows time zone'}</small></span><button class="cap small" data-a="page" data-v="city">${S.city ? 'Change city' : 'Choose a city'}</button></div>
    <div class="set">${icon('bell', 18)}<span class="grow">Chat messages in the island<small>${esc(msgSub())}</small></span>${S.msgOn && S.msgAccess === 'denied' ? `<button class="cap small" data-a="msg-settings">${icon('gear', 14)}Settings</button>` : ''}${sw(S.msgOn, 'msg-on', 'Chat messages')}</div>
    <div class="set">${icon('gift', 18)}<span class="grow">Game giveaways: say what became free<small>Epic and Steam · quietly, once for each</small></span>${sw(S.freeOn, 'free-on', 'Game giveaways')}</div>
    <div class="set">${icon('chart', 18)}<span class="grow">Evenings: your day in numbers<small>time at the PC, in games and with music · counted only on this PC</small></span>${sw(S.eveOn, 'eve-on', 'Evening summary')}</div>`;
}
// Карточка знакомства — без вкладок и нижней строки: на ней только одно дело.
function introCard() {
  const at = S.intro.step, all = introTries().every(([k]) => S.intro.did[k]);
  const next = (v, label, on) => `<button class="cap ${on ? 'fill' : ''}" data-a="intro-step" data-v="${v}">${label}</button>`;
  const keys = [
    `<button class="cap" data-a="intro-later">Not now</button>${next(1, 'Show me', true)}`,
    `${next(0, 'Back')}${next(2, 'Continue', true)}`,
    `<button class="cap" data-a="collapse">${icon('up', 15)}Collapse</button>${next(INTRO_LAST, 'Continue', all)}`,
    `${next(2, 'Back')}<button class="cap fill" data-a="intro-done">${icon('check', 16)}Done</button>`,
  ][at];
  return `<div class="body intro" data-page="intro${at}">${[introHi, introWho, introTry, introSet][at]()}</div>
    <div class="in-foot"><span class="in-dots" role="img" aria-label="Step ${at + 1} of ${INTRO_LAST + 1}">${[0, 1, 2, 3].map((i) => `<i class="${i === at ? 'on' : ''}"></i>`).join('')}</span><span class="grow"></span>${keys}</div>`;
}
const introSets = () => `
    <div class="set">${icon('globe', 18)}<span class="grow">Language<small>${S.langMsg ? esc(S.langMsg) : 'Saar will reopen. It takes a couple of seconds and nothing is lost'}</small></span>${introLangs()}</div>
    <div class="set">${bugIcon(20, 'hello')}<span class="grow">Tour<small>modes, three moves and what to turn on: what a new person sees</small></span><button class="cap small" data-a="intro-start">${icon('chev', 14)}Open</button></div>`;
function introQuick(t) {
  if (/^(?:знакомство|обучение|знайомство|навчання|welcome|tour|intro|tutorial)$/i.test(t)) return { kind: 'intro', ic: 'info', text: 'Tour: three moves and what to turn on', hint: 'Enter — open' };
  if (/^(?:язык|мова|language|lang)$/i.test(t)) return { kind: 'lang', ic: 'globe', text: 'Language: English, Русский', hint: 'Enter opens Settings' };
  return null;
}

/* ---------- язык ---------- */
// Страница другого языка — другой файл, а меню и ошибки говорит сама программа, поэтому Saar перезапускается целиком и
// возвращается туда, где язык сменили.
function langSet(v) {
  if (v === (EN ? 'en' : 'ru')) return;
  if (S.intro) { S.intro.go = true; introSave(); } else store.set('back', { page: 'settings', at: Date.now() });
  if (!T) { location.href = (EN ? '../index.html' : 'en/index.html') + location.search; return; }
  invoke('set_lang', { lang: v }).catch((e) => {
    store.set('back', null); if (S.intro) { delete S.intro.go; introSave(); }
    S.langMsg = String(e); render();
  });
}
function langBack() {
  const was = store.get('back', null);
  if (!was) return;
  store.set('back', null);
  if (Date.now() - was.at < 60e3) setTimeout(() => { go(was.page); setMode('open'); }, 700);
}

const INTRO_ACTS = {
  lang: langSet,
  'intro-start': () => { S.intro = { step: 0, did: {}, shows: 1 }; introSave(); introOpen(); },
  'intro-later': () => introEnd(false),
  'intro-done': () => introEnd(true),
  'intro-step': (v) => { S.intro.step = Number(v); introSave(); if (S.intro.step === INTRO_LAST) introAuto(); invoke('note', { text: 'intro step=' + v }); render(); },
  'intro-mode': (v) => { used('modes'); mdSet(v, 'start'); },
  // Нажали на саму плитку — островок показывает это движение сам.
  'intro-try': (v) => {
    if (v === 'line') { quickOpen(); setTimeout(() => { const el = $('#ask'); if (el) { el.value = '15% of 2400'; askShow(); } }, 160); return; }
    if (v === 'open') { setMode('compact'); return; }
    setMode('hidden'); setTimeout(() => { if (S.intro && S.mode === 'hidden') { setMode('compact'); setTimeout(() => { if (S.intro && S.mode === 'compact') introOpen(); }, 700); } }, 1100);
  },
};
