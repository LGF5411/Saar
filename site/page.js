/* Страница Saar. Прокрутка двигает часы: меняется небо, солнце идёт над морем, а островок вверху (demo/) делает то, что
   делал бы в этот час. Здесь же — два языка, кнопка скачивания под то, с чего зашли, и списки внизу. */
'use strict';
const $ = (s, el = document) => el.querySelector(s), $$ = (s, el = document) => [...el.querySelectorAll(s)];
const root = document.documentElement, frame = $('#saar');
const keep = { get(k) { try { return localStorage.getItem('saar.site.' + k); } catch { return null; } }, set(k, v) { try { localStorage.setItem('saar.site.' + k, v); } catch {} } };
const REPO = 'https://github.com/LGF5411/Saar', API = 'https://api.github.com/repos/LGF5411/Saar/releases/latest';

/* ---------- слова ---------- */
const EN = {
  skip: 'Skip to installation', frame: 'Live Saar island, try it', getShort: 'Download', hours: 'Hours of the day', links: 'Links',
  h1: 'Saar, an island on your screen',
  lead: 'A small black capsule at the top edge of Windows. It shows music and weather, translates what you copy, arranges your windows, and leaves the screen when a game starts.',
  get: 'Download for Windows', under: 'Free, <b data-size>4.8 MB</b>. Windows 10 and 11', hint: 'Here it is, live. Click it',
  'h-morning': 'Says good morning', 'p-morning': 'Weather, reminders, yesterday in numbers. Once, when you sit down at the computer. Then it folds up and waits.',
  'h-copy': 'Copy anything', 'p-copy': 'Buttons pop up next to it: another language gets “Translate”, a link gets a QR code for your phone, a price is shown in your currency. Try it on this phrase:', copyIt: 'Copy',
  'h-quick': 'One word puts your windows in place', 'p-quick': 'Alt + Space opens the bar: apps, files, math, timers. And “study” starts everything you study with and puts the windows back exactly where they stood.', 'again-quick': 'Type “study” again', w3: 'ferry<br>[ˈferi]',
  'h-call': 'On a call, music turns itself down', 'p-call': 'The microphone went on, so Saar lowered the player. Messages wait until the call is over, then the volume comes back.',
  'h-game': 'In a game, the island is gone', 'p-game': 'What stays is a line in the corner: FPS, graphics card, ping. <kbd>Ctrl + Alt + T</kbd>, select foreign text on the screen, and Saar translates it right there. Nothing is injected into the game.', subs: 'The bridge is out. We take the tunnel.',
  'h-night': 'In the evening it sums up the day', 'p-night': 'Time at the PC, time in games, things done. Counted on your PC only and never sent anywhere. The monitor dims towards the night, if it can.',
  'h-tomorrow': 'Tomorrow morning it can be yours', 'p-tomorrow': 'It installs in a minute and shows three moves on the first start.',
  'h-more': 'Also inside',
  'h-get': 'How to install', s1: 'Download the installer', s1p: 'The browser may ask whether to keep the file: not many people have downloaded it yet.',
  s2w: 'Windows protected your PC', s2m: 'More info', s2r: 'Run anyway', s2: 'Click “More info”, then “Run anyway”', s2p: 'Windows greets new apps without a digital signature this way. A signature costs money, and Saar doesn’t have one yet. Not sure? <a href="#check">Check the file</a> first.',
  s3w: 'Hello!', s3: 'Look up', s3p: 'The island says hello, asks for a language and shows how to open it, hide it and ask it.',
  'h-net': 'What goes to the internet', 'p-net': 'Saar has no server of its own and needs no account. These are all the addresses it contacts by itself, and what it tells them. Its windows are drawn by Microsoft Edge WebView2, a part of Windows with rules of its own.', n1: 'What for', n2: 'Where', n3: 'What it sends', n4: 'When',
  never: '<b>Goes nowhere:</b> what you copy, your messages, file names, screenshots and “Your day in numbers”.',
  'h-faq': 'Questions', foot: 'This island is made for one particular computer. Now it can live on yours too.', code: 'Code on GitHub', all: 'All versions', motion: 'Less motion', legal: 'Claude is a product of Anthropic, Windows of Microsoft. Saar is not affiliated with either.',
};
const RU = Object.fromEntries($$('[data-t]').map((el) => [el.dataset.t, el.innerHTML]));
Object.assign(RU, { frame: 'Живой островок Saar, можно нажимать', hours: 'Часы дня', links: 'Ссылки' });
const TEXT = {
  ru: {
    title: 'Островок Saar', mb: '4,8 МБ', phrase: 'The ferry leaves at half past six. Bring a warm jacket.', phraseLang: 'en', line: 'The bridge is out. We take the tunnel.',
    copied: 'Скопировано', toPc: 'Скопировать ссылку', toPcUnder: 'Saar живёт на Windows 10 и 11: открой ссылку на компьютере', linkCopied: 'Ссылка скопирована. Отправь её себе', linkFail: 'Не вышло скопировать. Адрес страницы — в строке браузера', notWin: 'Сейчас ты не на Windows, а Saar живёт только там',
    ver: (v, d) => `Версия ${v}${d ? ` от ${d}` : ''}, для 64-битных Windows 10 и 11`, more: 'Больше движения', less: 'Меньше движения',
    list: [['crop', 'Экран', 'Снимок со стрелками и подписями, текст с картинки, запись экрана со звуком'], ['tray', 'Полка', 'Подержит файлы, пока ищешь, куда их перетащить'], ['phone', 'Телефон рядом', 'Фото и файлы по Wi-Fi через QR-код, без приложения и облака'],
      ['volume', 'Громкость по программам', 'Браузер тише, игра громче, не открывая микшер'], ['timer', 'Таймеры и напоминания', 'Напиши «напомни через 20 минут чай»'], ['gift', 'Игры, которые стали бесплатными', 'Скажет один раз, когда в Epic или Steam раздают игру насовсем'],
      ['clip', 'История буфера', 'Последние тексты и картинки. Живёт в памяти, на диск не пишется'], ['gauge', 'Проверка ПК', 'Монитор на 60 Гц вместо 144, память медленнее, чем может: найдёт и подскажет'], ['note', 'Слова песни в такт', 'А кромка островка идёт волной под музыку'],
      ['spark', 'Claude по <kbd>Ctrl + Alt + Пробел</kbd>', 'Окно с твоим аккаунтом. Жучок слева от островка — это он'], ['search', 'Файлы одним словом', 'Часть имени в строке, Enter — и файл открыт'], ['focus', 'Фокус', 'Таймер, на время которого молчит вся Windows']],
    nets: [['Погода', 'open-meteo.com', 'Координаты города', 'Каждые 15 минут'], ['Слова песни', 'lrclib.net', 'Название и исполнителя', 'Когда началась новая песня'], ['Перевод', 'mymemory.translated.net', 'Текст, который переводишь', 'Только когда просишь перевести'], ['Курсы валют', 'open.er-api.com', 'Ничего', 'Два раза в день'],
      ['Бесплатные игры', 'Epic Games и Steam', 'Страну, чтобы раздачи были твои', 'Каждые 3 часа, можно выключить'], ['Новая версия', 'github.com', 'Ничего', 'Каждые 6 часов. Ставится только по нажатию'], ['Значки закреплённых сайтов', 'google.com', 'Адрес сайта', 'Когда сайт закреплён на островке'], ['Пинг в игре', '1.1.1.1', 'Ничего', 'Пока идёт игра']],
    faq: [['Это правда бесплатно?', 'Да. Рекламы, подписки и платной версии нет.'],
      ['check', 'Как проверить, что файл настоящий?', 'Код лежит на GitHub, и установщик собирается там же, у всех на виду. Контрольная сумма SHA-256 каждого файла есть на <a href="' + REPO + '/releases">странице версий</a>. У скачанного файла она должна быть такой же:<code>Get-FileHash .\\Saar-setup.exe</code><span id="sum"></span>'],
      ['Он не замедлит компьютер?', 'Без дела островок почти ничего не рисует, а в игре прячется и отдаёт память. Сколько он занимает прямо сейчас, Saar честно пишет в своих «Настройках».'],
      ['А античит в игре?', 'Saar ничего не внедряет в игру и не читает её память. FPS считает программа PresentMon от Intel через саму Windows, а строка — обычное окно поверх игры.'],
      ['Кто такой жучок?', 'Это Claude. Нажмёшь — откроется claude.ai с твоим аккаунтом. Без Claude всё остальное работает так же.'],
      ['Как удалить?', '«Параметры» → «Приложения» → Saar → «Удалить».'],
      ['Будет на Mac или телефоне?', 'Нет. Такой островок поверх всего можно сделать только на Windows. С телефоном Saar умеет обмениваться файлами.']],
  },
  en: {
    title: 'Saar island', mb: '4.8 MB', phrase: 'El ferry sale a las seis y media. Trae una chaqueta abrigada.', phraseLang: 'es', line: 'El puente está cortado. Vamos por el túnel.',
    copied: 'Copied', toPc: 'Copy the link', toPcUnder: 'Saar lives on Windows 10 and 11: open the link on your PC', linkCopied: 'Link copied. Send it to yourself', linkFail: 'Couldn’t copy. The address is in your browser’s bar', notWin: 'You are not on Windows now, and Saar only lives there',
    ver: (v, d) => `Version ${v}${d ? `, ${d}` : ''}, for 64-bit Windows 10 and 11`, more: 'More motion', less: 'Less motion',
    list: [['crop', 'Screen', 'Screenshots with arrows and labels, text from a picture, screen recording with sound'], ['tray', 'Shelf', 'Holds files while you look for the place to drop them'], ['phone', 'Phone nearby', 'Photos and files over Wi-Fi with a QR code, no app and no cloud'],
      ['volume', 'Volume per app', 'Browser quieter, game louder, without opening the mixer'], ['timer', 'Timers and reminders', 'Type “remind me in 20 min tea”'], ['gift', 'Games that became free', 'Tells you once when Epic or Steam gives a game away for good'],
      ['clip', 'Clipboard history', 'Recent texts and pictures. Kept in memory, never written to disk'], ['gauge', 'PC check', 'A 144 Hz monitor running at 60, memory slower than it can be: finds it and says what to do'], ['note', 'Lyrics in time', 'And the island’s edge waves to the music'],
      ['spark', 'Claude on <kbd>Ctrl + Alt + Space</kbd>', 'A window with your own account. The little bug left of the island is Claude'], ['search', 'Files in one word', 'Part of a name in the bar, Enter, and the file is open'], ['focus', 'Focus', 'A timer that keeps all of Windows quiet']],
    nets: [['Weather', 'open-meteo.com', 'The city’s coordinates', 'Every 15 minutes'], ['Lyrics', 'lrclib.net', 'Title and artist', 'When a new song starts'], ['Translation', 'mymemory.translated.net', 'The text you translate', 'Only when you ask for it'], ['Exchange rates', 'open.er-api.com', 'Nothing', 'Twice a day'],
      ['Free games', 'Epic Games and Steam', 'Your country, so that giveaways are yours', 'Every 3 hours, can be turned off'], ['New version', 'github.com', 'Nothing', 'Every 6 hours. Installs only when you click'], ['Icons of pinned sites', 'google.com', 'The site’s address', 'When a site is pinned to the island'], ['Ping in games', '1.1.1.1', 'Nothing', 'While a game is running']],
    faq: [['Is it really free?', 'Yes. No ads, no subscription, no paid version.'],
      ['check', 'How do I check that the file is genuine?', 'The code is on GitHub, and the installer is built there in the open. The SHA-256 checksum of every file is on the <a href="' + REPO + '/releases">releases page</a>. Your file should have the same one:<code>Get-FileHash .\\Saar-setup.exe</code><span id="sum"></span>'],
      ['Will it slow my computer down?', 'When idle, the island draws almost nothing, and in a game it hides and gives memory back. How much it uses right now is written in its Settings.'],
      ['What about anti-cheat?', 'Saar injects nothing into the game and doesn’t read its memory. FPS is measured by Intel’s PresentMon through Windows itself, and the line is an ordinary window on top.'],
      ['Who is the little bug?', 'That’s Claude. Click it and claude.ai opens with your account. Everything else works without Claude too.'],
      ['How do I remove it?', 'Settings → Apps → Saar → Uninstall.'],
      ['Mac or phone?', 'No. An island on top of everything is only possible on Windows. With a phone, Saar can exchange files.']],
  },
};
const ua = navigator.userAgent, onPhone = /Android|iPhone|iPad|iPod/i.test(ua) || (/Macintosh/.test(ua) && navigator.maxTouchPoints > 1), onWindows = /Windows NT/i.test(ua);
let lang = keep.get('lang') || (navigator.languages || [navigator.language || 'ru']).some((l) => /^(ru|uk|be|kk)/i.test(l)) && 'ru' || 'en';
if (/^#(en|ru)$/.test(location.hash)) lang = location.hash.slice(1);
let release = { version: '{{version}}', size: 0, date: '', sum: '' };

function speak(next) {
  lang = next; const T = TEXT[lang], dict = lang === 'en' ? EN : RU;
  root.lang = lang; document.title = T.title;
  $$('[data-t]').forEach((el) => { if (dict[el.dataset.t] != null) el.innerHTML = dict[el.dataset.t]; });
  frame.title = dict.frame; $('.hours').setAttribute('aria-label', dict.hours); $('footer nav').setAttribute('aria-label', dict.links);
  $$('[data-lang]').forEach((b) => b.setAttribute('aria-pressed', String(b.dataset.lang === lang)));
  $('#phrase').textContent = T.phrase; $('#line').textContent = T.line; $('#phrase').lang = $('#line').lang = T.phraseLang;
  $('#list').innerHTML = T.list.map(([ic, name, about]) => `<li>${icon(ic, 28)}<b>${name}</b><span>${about}</span></li>`).join('');
  const heads = ['n1', 'n2', 'n3', 'n4'].map((k) => dict[k]);
  $('#nets tbody').innerHTML = T.nets.map((r) => `<tr>${r.map((c, i) => `<td data-l="${heads[i]}">${c}</td>`).join('')}</tr>`).join('');
  $('#qa').innerHTML = T.faq.map((q, i) => (q.length === 3 ? `<details id="${q[0]}"><summary>${q[1]}</summary><p>${q[2]}</p></details>` : `<details${i ? '' : ' open'}><summary>${q[0]}</summary><p>${q[1]}</p></details>`)).join('');
  $('[data-bug]').innerHTML = bugIcon(30, 'hello');
  buttons(); shown(); motionText(); measure();
  const src = lang === 'en' ? 'demo/en/index.html' : 'demo/index.html';
  if (frame.getAttribute('src') !== src) { frame.classList.remove('on'); ready = false; frame.src = src; }
}
$$('[data-lang]').forEach((b) => b.addEventListener('click', () => { keep.set('lang', b.dataset.lang); speak(b.dataset.lang); }));

/* ---------- скачать: на Windows — файл, с телефона — ссылка для компьютера ---------- */
function buttons() {
  const T = TEXT[lang];
  if (onPhone) {
    $$('[data-get]').forEach((a) => { a.removeAttribute('href'); a.setAttribute('role', 'button'); a.tabIndex = 0; (a.querySelector('span') || a).textContent = T.toPc; });
    $$('.under:not([data-ver])').forEach((u) => { u.textContent = T.toPcUnder; });
  } else if (!onWindows) $$('.under:not([data-ver])').forEach((u) => { u.textContent = T.notWin; });
}
let saidTimer = 0;
function said(text) { const el = $('.said'); el.textContent = text; el.hidden = false; clearTimeout(saidTimer); saidTimer = setTimeout(() => { el.hidden = true; }, 3200); }
async function copy(text) {
  try { await navigator.clipboard.writeText(text); return true; } catch {}
  const t = document.createElement('textarea'); t.value = text; t.style.cssText = 'position:fixed;opacity:0'; document.body.append(t); t.select();
  let ok = false; try { ok = document.execCommand('copy'); } catch {} t.remove(); return ok;
}
document.addEventListener('click', async (e) => {
  const a = e.target.closest('[data-get]');
  if (a && onPhone) { e.preventDefault(); said(await copy(location.href.split('#')[0]) ? TEXT[lang].linkCopied : TEXT[lang].linkFail); }
  const inner = e.target.closest('a[href="#check"]'); if (inner) $('#check').open = true;
});
// Версия, размер и сумма — как в последнем выпуске; не ответил GitHub — остаётся то, с чем страницу собрали.
function shown() {
  const mb = release.size ? (release.size / 1048576).toFixed(1).replace('.', lang === 'en' ? '.' : ',') + (lang === 'en' ? ' MB' : ' МБ') : TEXT[lang].mb;
  $$('[data-size]').forEach((el) => { el.textContent = mb; });
  const date = release.date ? new Date(release.date).toLocaleDateString(lang === 'en' ? 'en-GB' : 'ru-RU', { day: 'numeric', month: 'long' }) : '';
  $('[data-ver]').textContent = TEXT[lang].ver(release.version, date);
  const sum = $('#sum'); if (sum && release.sum) sum.innerHTML = `<code>${release.sum.replace(/[^0-9a-f]/gi, '').toUpperCase()}</code>`;
}
fetch(API).then((r) => (r.ok ? r.json() : null)).then((r) => {
  const file = r && (r.assets || []).find((f) => /setup\.exe$/i.test(f.name)); if (!file) return;
  release = { version: String(r.tag_name).replace(/^v/, ''), size: file.size, date: r.published_at, sum: String(file.digest || '').replace(/^sha256:/, '') }; shown();
}).catch(() => {});

/* ---------- небо по часам ---------- */
const names = ['sky1', 'sky2', 'sky3', 'sea1', 'sea2', 'sun', 'glow', 'far', 'crown', 'crown2', 'soil', 'soil2', 'rock', 'near', 'cloud'];
const HOURS = {
  morning: { c: '9fd3ee cbe8f3 ffe3bd a3d2dc 286f85 fff0c4 fff6da 8dbccb 2b5c56 21493f 46685a 38564c 6f8a8c 3f5d66 ffffff', n: { mid: 48, sx: 38, sy: 67, mx: 72, my: 118, stars: 0, beam: 0, dim: 0 } },
  copy: { c: '66bdea b3e1f5 e8f7f4 86cadc 17708e fff6cf ffffff 83bacb 2f6a58 23523f 557a5c 43644d 7d989a 3f6470 ffffff', n: { mid: 48, sx: 40, sy: 33, mx: 72, my: 118, stars: 0, beam: 0, dim: 0 } },
  quick: { c: '3aa3e4 8bcff1 d5f0f8 57b6d6 126c93 fff9dc ffffff 74b1c9 2f705a 235640 5d8560 496d50 86a1a2 3e6673 ffffff', n: { mid: 48, sx: 50, sy: 3.4, mx: 72, my: 118, stars: 0, beam: 0, dim: 0 } },
  call: { c: '57b0e2 b4dcea ffe0a9 82b9c2 236d88 fff0b8 fff3cf 87b2bb 316754 254f3e 5f7e57 4b6648 85999a 3f6069 fff8ea', n: { mid: 48, sx: 78, sy: 38, mx: 72, my: 118, stars: 0, beam: 0, dim: 0 } },
  game: { c: '21466f 3f5f79 ff9b63 c98063 12314b ffb07a ffcfa3 35566c 17343c 10272f 263f42 1c3136 33505a 0f2733 7f8ea0', n: { mid: 64, sx: 79, sy: 75, mx: 66, my: 112, stars: 0.35, beam: 0, dim: 0.7 } },
  night: { c: '18325c 1f4270 33618f 285274 0b1c30 ffb07a d6e8f6 1f4164 0e2431 091a24 16303a 0f222b 233e4a 0b1d29 355479', n: { mid: 48, sx: 84, sy: 118, mx: 73, my: 20, stars: 1, beam: 0.75, dim: 1 } },
};
const rgb = (hex) => [0, 2, 4].map((i) => parseInt(hex.slice(i, i + 2), 16));
for (const h of Object.values(HOURS)) h.c = h.c.split(' ').map(rgb);
const nowHour = () => { const h = new Date().getHours(); return h < 5 || h >= 22 ? 'night' : h < 10 ? 'morning' : h < 12 ? 'copy' : h < 15 ? 'quick' : h < 18 ? 'call' : 'game'; };
const first = nowHour();
if (first === 'game' || first === 'night') $('#top').classList.add('dark');
if ([11, 0, 1].includes(new Date().getMonth())) root.classList.add('winter');

// На первом и последнем экране слова крупные: утреннее солнце встаёт правее, чтобы не светить сквозь них.
const scenes = $$('main section').map((el, i, all) => {
  const hour = el.dataset.hour === 'now' ? first : el.dataset.hour, sky = HOURS[hour], wide = (i === 0 || i === all.length - 1) && sky.n.sx < 48;
  return { el, id: el.dataset.scene, hour, sky: wide ? { ...sky, n: { ...sky.n, sx: 63 } } : sky, words: $('.words', el), top: 0, h: 0 };
});
let vh = innerHeight, vw = innerWidth, ready = false, at = '', sent = '', box = null, bar = null, painted = '';
const clamp = (v, a = 0, b = 1) => Math.min(b, Math.max(a, v)), smooth = (v) => v * v * (3 - 2 * v);
function measure() {
  vh = innerHeight; vw = innerWidth;
  for (const s of scenes) { s.h = s.words.offsetHeight; s.el.style.setProperty('--h', s.h + 'px'); s.el.style.setProperty('--wh', s.h + 'px'); }
  for (const s of scenes) s.top = s.el.offsetTop;
  const line = 126 - $('.sea').offsetHeight / vh * 100;      // где горизонт, в % высоты (26vh — запас неба над морем)
  Object.assign(HOURS.game.n, { sy: line + 1, mid: line - 9 });      // закат: солнце ровно на горизонте, рыжее небо — ниже слов
  painted = ''; paint(); place();
}
function paint() {
  const y = scrollY;
  let i = 0; while (i + 1 < scenes.length && y > scenes[i + 1].top - vh * 0.95) i++;
  const prev = scenes[Math.max(0, i - 1)], cur = scenes[i];
  const k = i ? smooth(clamp((y - (cur.top - vh * 0.95)) / (vh * 0.5))) : 1, key = i + ':' + k.toFixed(3);
  if (key !== painted) {
    painted = key;
    const a = prev.sky, b = cur.sky, st = root.style;
    names.forEach((n, j) => st.setProperty('--' + n, `rgb(${a.c[j].map((v, q) => Math.round(v + (b.c[j][q] - v) * k)).join(' ')})`));
    for (const n in b.n) st.setProperty('--' + n, (a.n[n] + (b.n[n] - a.n[n]) * k).toFixed(2));
    st.setProperty('--gx', (b.n.my < 60 && k > 0.5 ? b.n.mx : a.n.sx + (b.n.sx - a.n.sx) * k).toFixed(2));
    st.setProperty('--now', (k > 0.5 ? cur : prev).hour === 'game' || (k > 0.5 ? cur : prev).hour === 'night' ? '#fff' : '#0d2229');
  }
  // Слова поднимаются из-за моря и тают, пока уходят вверх под островок.
  for (const s of scenes) {
    const into = clamp((y - (s.top - vh * 0.72)) / (vh * 0.24)), out = clamp((y - (s.top + s.el.offsetHeight - vh * 0.97)) / (vh * 0.3));
    const o = (s === scenes[0] ? 1 : into) * (s === scenes[scenes.length - 1] ? 1 : 1 - out), v = o.toFixed(2);
    if (s.o !== v) { s.o = v; s.words.style.opacity = v; s.words.style.visibility = o < 0.02 ? 'hidden' : ''; const more = $('.desk, .subs, .hint', s.el); if (more) more.style.opacity = v; }
  }
  const mid = y + vh * 0.42; let now = scenes[0];
  for (const s of scenes) if (s.top <= mid) now = s;
  root.classList.toggle('past', y > vh * 0.75);
  const shore = $('.shore').getBoundingClientRect().top;
  root.classList.toggle('ashore', shore < vh * 0.8); root.classList.toggle('land', shore < 60);
  if (now.id !== at) { at = now.id; root.dataset.at = at; $$('.hours a').forEach((l) => { if (l.hash === '#' + now.el.id) l.setAttribute('aria-current', 'true'); else l.removeAttribute('aria-current'); }); play(); }
}
let ticking = false;
addEventListener('scroll', () => { if (!ticking) { ticking = true; requestAnimationFrame(() => { ticking = false; paint(); }); } }, { passive: true });
addEventListener('resize', measure);
if (document.fonts) document.fonts.ready.then(measure);

/* ---------- островок: живёт в своём окне, как в Windows, — нажатия мимо него проходят к странице ---------- */
const tell = (m) => { if (ready && frame.contentWindow) frame.contentWindow.postMessage(m, '*'); };
let sceneTimer = 0;
function play() {
  clearTimeout(sceneTimer);
  const desk = $('.desk'); desk.classList.toggle('on', at === 'quick'); if (at !== 'quick') desk.dataset.n = '0';
  sceneTimer = setTimeout(() => { if (sent !== at) { sent = at; tell({ saar: 'scene', id: at }); } place(); }, sent ? 160 : 0);
}
// Карточка шире свободного места — вся группа уменьшается; в игре остаётся только строка, и она уходит в правый угол.
function place() {
  if (!box) return;
  const [x, , w, h] = box, open = w >= 600, pad = open ? 26 : 20;
  if (at === 'game' && bar && w === 0) {
    const s = Math.min(1, (vw - 20) / bar[2]), to = (vw - 10 - (bar[0] + bar[2]) * s) - (vw / 2 - 380 * s);
    frame.style.clipPath = `inset(0 ${Math.max(0, 760 - bar[0] - bar[2] - 8)}px ${Math.max(0, 740 - bar[1] - bar[3] - 10)}px ${Math.max(0, bar[0] - 8)}px)`;
    frame.style.transform = `translateX(${to.toFixed(1)}px) scale(${s.toFixed(3)})`;
    return;
  }
  let s = Math.min(1, (vw - 14) / (open ? w : w + 8)), side = 0;
  if (open) {
    if (vw >= 1100) s = Math.min(s, (vh - 58) / 660, (vw - 2 * (Math.min(vw * 0.25, 480) + vw * 0.042 + 22)) / w);
    else if (vh < 560) { s = Math.min(vw * 0.36 / w, (vh - 20) / h); side = vw / 2 - w * s / 2 - 12; }
    else if (at !== 'now') s = Math.min(s, Math.max(0.36, (parseFloat(getComputedStyle(scenes.find((q) => q.id === at).words).top) - 20) / h));      // карточка — над словами
  }
  frame.style.transform = `translateX(${side.toFixed(1)}px) scale(${s.toFixed(3)})`;
  frame.style.clipPath = w ? `inset(0 ${Math.max(0, 760 - x - w - pad)}px ${Math.max(0, 740 - h - pad)}px ${Math.max(0, x - pad)}px round ${open ? 40 : 30}px)` : 'inset(0 0 100% 0)';
}
addEventListener('message', (e) => {
  const m = e.data || {}; if (!m.saar || e.source !== frame.contentWindow) return;
  if (m.saar === 'ready') { ready = true; sent = ''; tell({ saar: 'motion', on: !still }); frame.classList.add('on'); play(); }
  if (m.saar === 'rect') { box = m.rect; place(); }
  if (m.saar === 'bar') { bar = m.rect; place(); }
  if (m.saar === 'place') $('.desk').dataset.n = String(m.ready);
});
// Нажал на островок — подсказка больше не нужна.
addEventListener('blur', () => { if (document.activeElement === frame) root.classList.add('touched'); });
$('#copy-it').addEventListener('click', async () => { await copy(TEXT[lang].phrase); tell({ saar: 'clip', text: TEXT[lang].phrase }); });
document.addEventListener('copy', () => { const t = String(getSelection()).trim(); if (t && at === 'copy') tell({ saar: 'clip', text: t }); });
$$('[data-again]').forEach((b) => b.addEventListener('click', () => { $('.desk').dataset.n = '0'; tell({ saar: 'again', id: b.dataset.again }); }));

/* ---------- движение: включено, пока не попросили меньше ---------- */
let still = keep.get('still') === '1';
function motionText() { const b = $('#motion'); b.textContent = still ? TEXT[lang].more : TEXT[lang].less; b.setAttribute('aria-pressed', String(still)); root.classList.toggle('still', still); }
$('#motion').addEventListener('click', () => { still = !still; keep.set('still', still ? '1' : '0'); motionText(); tell({ saar: 'motion', on: !still }); });

speak(lang);
