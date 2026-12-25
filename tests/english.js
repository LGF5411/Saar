// Английский Saar: страницы из src/en/ (их собирает lang/build.js), команды по-английски, единицы и направление перевода.
const EN = 'en/index.html', REGION = { country: 'US', hours12: true, inches: true };
// Всё, что видно человеку: текст, подсказки, подписи для чтения вслух. И не вылезло ли что за край карточки.
const look = () => {
  const bad = [], RU = /[А-Яа-яЁёІіЇїЄєҐґ]/;
  document.querySelectorAll('body *').forEach((e) => {
    if (e.closest('[lang="ru"]')) return;      // «Русский» в выборе языка
    for (const n of e.childNodes) if (n.nodeType === 3 && RU.test(n.data) && !e.closest('script,style')) bad.push(n.data.trim().slice(0, 90));
    for (const a of ['title', 'aria-label', 'placeholder', 'alt', 'value']) { const v = e.getAttribute(a); if (v && RU.test(v)) bad.push(`${a}: ${v.slice(0, 90)}`); }
  });
  const c = document.querySelector('#card'), r = c && c.getBoundingClientRect();
  if (r && r.width > 400) c.querySelectorAll('*').forEach((e) => { const q = e.getBoundingClientRect(); if (q.width && (q.right > r.right + 1 || q.left < r.left - 1) && !e.closest('.pl-map')) bad.push(`за краем: ${e.className} ${e.textContent.trim().slice(0, 40)}`); });
  return [...new Set(bad)];
};
const weather = (p, asked = []) => p.route(/open-meteo\.com/, (r) => {
  asked.push(r.request().url());
  const h = [0, 1, 2, 3, 4, 5, 6, 7], days = Array.from({ length: 7 }, (_, i) => `2026-12-${22 + i}`);
  r.fulfill({ contentType: 'application/json', headers: { 'access-control-allow-origin': '*' }, body: JSON.stringify({ results: [{ name: 'London', latitude: 51.5, longitude: 0 }],
    current: { temperature_2m: 10, apparent_temperature: -20, weather_code: 3, is_day: 1, wind_speed_10m: 10, relative_humidity_2m: 80, surface_pressure: 1010 },
    hourly: { time: h.map((i) => `2026-12-22T${12 + i}:00`), temperature_2m: h, weather_code: h.map(() => 61), precipitation_probability: h.map(() => 70), is_day: h.map(() => 1) },
    daily: { time: days, weather_code: [3, 61, 71, 0, 2, 95, 45], temperature_2m_max: days.map(() => 5), temperature_2m_min: days.map(() => 0), sunrise: days.map((d) => d + 'T08:05'), sunset: days.map((d) => d + 'T15:50'), uv_index_max: days.map(() => 1), precipitation_sum: days.map(() => 2) }, minutely_15: { precipitation: [0, 0, 0] } }) });
});

module.exports = ({ open, check }) => ({
  async pages() {
    // Каждая страница с примером данных: ни одного русского слова, всё помещается.
    const p = await open({ region: REGION }, { file: EN, saved: { city: { name: 'London', lat: 51.5, lon: 0 } } });
    await weather(p); await p.w(() => { S.weather = null; loadWeather(true); demo(); }); await p.waitForTimeout(700);
    for (const name of ['home', 'weather', 'city', 'day', 'ai', 'screen', 'text', 'places', 'clip', 'shelf', 'phone', 'note', 'pc', 'control', 'game', 'scenes', 'settings', 'checkup', 'play', 'report', 'free', 'ny', 'new', 'add', 'news']) {
      await p.show(name); const bad = await p.w(look); check(name, !bad.length, bad);
      await p.shot('en-' + name);
    }
    for (const id of ['work', 'rest']) { await p.w((m) => { S.md = { ...S.md, id: m }; }, id); await p.show('pc'); await p.show('home'); const bad = await p.w(look); check('home ' + id, !bad.length, bad); await p.shot('en-home-' + id); }
    await p.w(() => setMode('compact')); await p.waitForTimeout(500);
    const bad = await p.w(look); check('капсула', !bad.length, bad);
    for (const step of [0, 1, 2, 3]) { await p.w((n) => { actions['intro-start'](); actions['intro-step'](n); }, step); await p.waitForTimeout(500); const ru = await p.w(look); check('знакомство ' + step, !ru.length, ru); }
  },
  async gist() {
    // Конспект видео: рассказ, готова, пишется, на паузе, кончилось, текст и список — по-русски ни слова, всё помещается.
    const now = Date.now(), PARA = [['12:01', 'Repeating makes the curve flatter.'], ['12:40', 'So come back to it in a day, a week and a month.']];
    const gists = [['How memory works', 'Simply Science', 2460, 5120, 'x '.repeat(4000)], ['', '', 40, 20, 'One, two, three.']].map(([title, who, secs, words, text], i) => ({ card: { id: now - 60e3 - i * 2 * 864e5, title, who, secs, words }, text: '[0:07] ' + text }));
    const world = (more) => open({ region: REGION, ears: { ready: true, have: 490944928 }, gists, ...more }, { file: EN, saved: { ny: false, coachOn: false } });
    const seen = async (p, name) => { await p.calm(); const bad = await p.w(look); check(name, !bad.length, bad); await p.shot('en-gist-' + name); };
    const say = async (p, state, why, words = 1240, error = '') => { await p.w((x) => W.emit('gist', x), { state, why, error, card: { ...gists[0].card, secs: 754, words }, tail: words ? PARA : [] }); await p.waitForTimeout(300); };
    const fits = () => p.w(() => { const t = $('#compact .c-label'); return !t || t.scrollWidth <= t.clientWidth + 1; });
    let p = await world({ ears: { ready: false } }); await p.show('gist'); await seen(p, 'first'); check('обещание', /Watch the lecture, I'll take the notes/.test(await p.text('#card')), await p.text('#card'));
    p = await world(); await p.w(() => W.emit('media', { app: 'Chrome', title: 'How memory works', artist: 'Simply Science', playing: true, position_ms: 754000, duration_ms: 2520000 })); await p.show('gist'); await seen(p, 'ready');
    await p.click('.gs-open'); await p.waitForTimeout(300); await seen(p, 'view'); await p.w(() => { S.gistView = null; gistGo(); }); await p.show('gist'); await seen(p, 'now-empty');
    for (const [state, why] of [['on', ''], ['rest', 'pause'], ['write', 'stop']]) { await say(p, state, why); await seen(p, 'now-' + state); }
    for (const why of ['sound', 'stop', 'quiet', 'end', 'error']) { await say(p, 'none', why, 2, 'timeout'); await seen(p, 'none-' + why); await p.w(() => gistGo()); await p.waitForTimeout(400); await say(p, 'none', why, 2, 'timeout'); await seen(p, 'cap-none-' + why); check('помещается: ' + why, await fits(), await p.text('#compact')); await p.show('gist'); await p.w(() => { S.gist = { state: 'on', card: { id: 1, title: '', who: '', secs: 0, words: 0 }, tail: [] }; }); }
    p = await world(); await p.w(() => gistGo()); await p.waitForTimeout(300);
    for (const [state, why] of [['on', ''], ['rest', 'pause'], ['on', ''], ['rest', 'end']]) { await say(p, state, why); await seen(p, `cap-${state}-${why}`); check(`помещается: ${state} ${why}`, await fits(), await p.text('#compact')); }
    await p.w(() => setMode('open')); await p.waitForTimeout(600); await seen(p, 'done');
    const [ask, kinds] = await p.w(() => [['main', 'more', 'quiz'].map((k) => gistPrompt(k, { title: 'How memory works', who: '', secs: 2460 })).join(' '), ['video notes', 'lecture notes', 'transcribe the video'].map((t) => (quickTry(t) || {}).kind).join()]);
    check('вопросы для Claude по-английски', !/[А-Яа-я]/.test(ask) && /Write in English/.test(ask), ask); check('в строке', kinds === 'gist,gist,gist', kinds);
  },
  async reply() {
    // Диктовка и ответ по-английски: рассказ, скачивание, готово, говорит, перевод не вышел — по-русски ни слова, всё помещается.
    const READY = { ready: true, have: 490944928 }, world = (more) => open({ region: REGION, ears: READY, wordsEn: true, ...more }, { file: EN, saved: { ny: false, coachOn: false } });
    const seen = async (p, name) => { await p.calm(); const bad = await p.w(look); check(name, !bad.length, bad); await p.shot('en-reply-' + name); };
    const say = (p, state, more) => p.w(([s, m]) => W.emit('talk', { id: 1, state: s, english: true, ...m }), [state, more || {}]);
    let p = await world({ ears: { ready: false }, wordsEn: false }); await p.w(() => replyFirst()); await p.waitForTimeout(600); await seen(p, 'first');
    check('сколько качать и что обещано', /Reply in English by voice/.test(await p.text('#card')) && /Download · 527 MB, just once/.test(await p.text('#card')), await p.text('#card'));
    await p.click('[data-a="reply-get"]'); await p.w(() => { W.emit('ears', { state: 'get', have: 245e6 }); W.emit('words-en', { state: 'get', pct: 50 }); }); await p.waitForTimeout(200); await seen(p, 'get');
    p = await world(); await p.show('talk'); await seen(p, 'ready');
    for (const [state, more] of [['on', { page: true, free: true }], ['english', {}], ['done', { why: 'words', text: 'Hi', error: 'timeout' }]]) { await say(p, state, more); await p.waitForTimeout(200); await seen(p, 'page-' + state); }
    await p.w(() => setMode('compact')); await p.waitForTimeout(400);
    const fits = () => p.w(() => { const t = $('#compact .c-label'); return !t || t.scrollWidth <= t.clientWidth + 1; });
    for (const [state, more] of [['on', { free: false, page: false }], ['text', { text: 'One more' }], ['english', {}], ['done', { why: 'words', text: 'Hi', error: 'timeout' }]]) { await say(p, state, more); await p.waitForTimeout(300); await seen(p, 'cap-' + state); check('помещается: ' + state, await fits(), await p.text('#compact')); }
    await p.show('home'); const kinds = await p.w(() => ['in english', 'reply in english', 'type in english'].map((t) => (quickTry(t) || {}).kind).join()); check('в строке', kinds === 'reply,reply,reply', kinds);
  },
  async commands() {
    const p = await open({ region: REGION }, { file: EN, saved: { filesOn: true, rates: { USD: 1, EUR: 0.9, GBP: 0.8 }, ratesAt: Date.now() } });
    await p.show('home');
    const said = await p.w(() => QUICK_HELP.map(([, ex]) => { const q = quickTry(ex + (/ $/.test(ex) ? 'why is the sky blue' : '')); return [ex, q && q.kind]; }));
    check('каждый пример из «?» понятен', said.every(([ex, kind]) => kind || ex === 'telegram'), said.filter(([, kind]) => !kind));
    const kinds = {
      timer: ['timer 25', 'timer 90 sec', '10 min', '1.5 hours', 'timer 1 hour bread', '30 seconds', 'timer for 5 minutes'], focus: ['focus', 'focus 50', 'focus for 25 min', 'work 90'],
      rem: ['remind me at 18:00 to call mom', 'remind me in 20 min', 'remind me at 6 pm to run', 'remind tomorrow at 9 send the letter'], rest: ['break', 'break 10 min'], bri: ['brightness 40'], vol: ['volume 30'],
      trscreen: ['translate', 'translate screen', 'translate from the screen', 'translation'], tr: ['translate bonjour', 'translate hello to french'], live: ['live', 'live translation', 'subtitles', 'translate subtitles'],
      claude: ['claude why is the sky blue', 'ask claude what to cook'], askscreen: ['claude screen', 'ask claude about my screen'], mark: ['markup', 'mark up', 'annotate'], snip: ['screenshot', 'snip'],
      free: ['free games', 'giveaways', 'free'], phone: ['phone', 'from my phone', 'iphone'], checkup: ['pc check', 'check my pc', 'game tips', 'fps'], play: ['game report', 'last game'], report: ['report for claude', 'bug report'],
      files: ['files', 'recent files', 'file contract', 'find budget', 'folder photos'], places: ['places', 'workspaces'], placenew: ['save place study', 'remember windows as work', 'remember place study'], placeback: ['restore windows', 'put my windows back'],
      calc: ['15% of 2400', '1,200 + 20%', '100 usd to eur', '50 pounds in dollars'], help: ['?', 'help'],
    };
    for (const [kind, list] of Object.entries(kinds)) { const wrong = await p.w((l) => l.map((t) => { const q = quickTry(t); return [t, q && q.kind]; }), list); check(kind, wrong.every(([, k]) => k === kind), wrong.filter(([, k]) => k !== kind)); }
    const text = (t) => p.w((x) => { const q = quickTry(x); return q && q.text; }, t);
    check('тысячи и доли', (await text('1,200 + 20%')) === '= 1,440' && (await text('10 / 4')) === '= 2.5' && (await text('100 usd to eur')) === '100 USD = 90 EUR', [await text('1,200 + 20%'), await text('10 / 4'), await text('100 usd to eur')]);
    check('час — это час', (await p.w(() => ['timer 1 hour bread', '30 seconds', 'timer for 5 minutes tea'].map((t) => { const q = quickTry(t); return [q.min, q.name]; }))).join('|') === '60,bread|0.5,|5,tea', await p.w(() => ['timer 1 hour bread', '30 seconds', 'timer for 5 minutes tea'].map((t) => { const q = quickTry(t); return [q.min, q.name]; })));
    const rem = await p.w(() => ['remind me at 6 pm to run', 'remind me in 20 min to call mom', 'remind me tomorrow at 9:30 send the letter'].map((t) => { const r = quickTry(t).r, d = new Date(r.at); return [r.text, d.getHours(), d.getMinutes(), Math.round((r.at - Date.now()) / 60e3)]; }));
    check('напоминания', rem[0][0] === 'Run' && rem[0][1] === 18 && rem[1][0] === 'Call mom' && rem[1][3] === 20 && rem[2][0] === 'Send the letter' && rem[2][1] === 9 && rem[2][2] === 30, rem);
  },
  async units() {
    // Градусы, ветер и часы — как в «Регионе» Windows: в США одни, в Британии другие, в Европе третьи.
    const at = async (region) => {
      const p = await open({ region }, { file: EN, saved: { city: { name: 'London', lat: 51.5, lon: 0 } } }); await weather(p);
      await p.w(() => { S.weather = null; loadWeather(true); }); await p.waitForTimeout(500); await p.show('weather');
      const text = await p.text('#card'), five = await p.w(() => clock(new Date(2026, 0, 1, 17, 5))); await p.shot('en-weather-' + region.country); return text + ' | ' + five;
    };
    const us = await at(REGION), gb = await at({ country: 'GB', hours12: false, inches: false }), de = await at({ country: 'DE', hours12: false, inches: false });
    check('США', /50°/.test(us) && /22 mph/.test(us) && /5:05 PM$/.test(us) && /8:05–3:50/.test(us) && /0\.08 in/.test(us), us);
    check('Британия', /\+10°/.test(gb) && /22 mph/.test(gb) && /17:05$/.test(gb) && /08:05–15:50/.test(gb), gb);
    check('Германия', /\+10°/.test(de) && /10 m\/s/.test(de) && /17:05$/.test(de), de);
  },
  async translate() {
    // Чужое — на английский, английское — на второй язык: по стране, а назвал другой — на него и дальше.
    const p = await open({ region: { country: 'DE' } }, { file: EN }), asked = [];
    await p.route(/mymemory/, (r) => { const u = new URL(r.request().url()), pair = u.searchParams.get('langpair'), q = u.searchParams.get('q'); asked.push(pair);
      const same = pair === 'autodetect|en' && q === 'Sunshine';
      r.fulfill({ contentType: 'application/json', headers: { 'access-control-allow-origin': '*' }, body: JSON.stringify(same ? { responseStatus: '403', responseDetails: 'PLEASE SELECT TWO DISTINCT LANGUAGES', responseData: { translatedText: 'PLEASE SELECT TWO DISTINCT LANGUAGES' } } : { responseStatus: 200, responseData: { translatedText: 'ok ' + pair } }) }); });
    const say = async (text, ...more) => { asked.length = 0; const r = await p.w(([t, m]) => translate(t, ...m).catch((e) => ['error', trWhy(e)]), [text, more]); return [...asked, r[1]].join(' '); };
    check('с русского', (await say('Добрый вечер')) === 'ru|en en', asked);
    check('с испанского', (await say('Me gusta mucho la comida de mi madre')) === 'autodetect|en en', asked);
    check('с английского — на язык страны', (await say('How are you doing today?')) === 'en|de de', asked);
    check('короткое английское слово', (await say('Sunshine')) === 'autodetect|en en|de de', asked);
    await p.show('home');
    const typed = async (t) => { asked.length = 0; await p.fill('#ask', t); await p.waitForTimeout(150); await p.press('#ask', 'Enter'); await p.waitForTimeout(400); return [asked.join(), await p.text('[data-b="calc"] b')]; };
    const fr = await typed('translate good morning to french'), next = await typed('translate how are you');
    check('назвал язык', fr[0] === 'en|fr' && fr[1] === 'ok en|fr', fr); check('и он запомнился', next[0] === 'en|fr', next);
    check('на самом ПК не предлагает', !/on the PC itself|31 MB/i.test(await p.w(() => { go('settings'); setMode('open'); return document.querySelector('#card').innerText; })), '');
    const foreign = await p.w(() => ['Las entradas para el concierto ya están a la venta', 'The meeting has been moved to Friday at noon', 'Сегодня вечером будет сильный дождь', 'Quarterly budget review draft'].map(foreignText));
    check('предлагает перевести только чужое', foreign.join() === 'true,false,true,false', foreign);
  },
  async windows() {
    // Остальные окна: выделение, живой перевод, пометки, мини-окно, закреплённый снимок, страница телефона.
    const s = await open({ region: REGION }, { file: 'en/snip.html', size: [1280, 720] });
    await s.route(/mymemory/, (r) => r.fulfill({ contentType: 'application/json', headers: { 'access-control-allow-origin': '*' }, body: JSON.stringify({ responseStatus: 200, responseData: { translatedText: 'Good evening' } }) }));
    for (const mode of ['area', 'text', 'qr', 'color', 'ask', 'live', 'tr']) { await s.w((m) => W.emit('snip-mode', m), mode); await s.waitForTimeout(60); const bad = await s.w(look); check('выделение: ' + mode, !bad.length, bad); }
    await s.drag(300, 200, 500, 90); await s.w(() => { W.emit('snip-shot'); W.emit('snip', { kind: 'tr', ok: true, text: 'Buenas noches a todos los que están aquí', lang: 'es' }); }); await s.waitForTimeout(500);
    const bad = await s.w(look), text = await s.w(() => document.body.innerText); check('перевод с экрана', !bad.length && /Translation to English/.test(text.replace(/\s+/g, " ")) && /Good evening/.test(text), [bad, text.slice(0, 300)]);
    await s.shot('en-snip-tr');
    await s.w(() => { W.calls.length = 0; document.querySelector('[data-a="live"]').click(); }); await s.waitForTimeout(300);
    check('следить — сразу, скачивать нечего', await s.w(() => W.calls.some(([c]) => c === 'live_here')), await s.w(() => W.calls));
    for (const file of ['live', 'mark', 'shell', 'pin', 'salute', 'phone']) { const q = await open({ region: REGION }, { file: `en/${file}.html`, size: [900, 600] }); const ru = await q.w(look); check(file, !ru.length, ru); await q.shot('en-' + file); q.errors.length = 0; }
    const l = await open({ region: REGION }, { file: 'en/live.html', size: [900, 200] }), asked = [];
    await l.route(/mymemory/, (r) => { asked.push(new URL(r.request().url()).searchParams.get('langpair')); r.fulfill({ contentType: 'application/json', headers: { 'access-control-allow-origin': '*' }, body: JSON.stringify({ responseStatus: 200, responseData: { translatedText: 'We must hurry' } }) }); });
    await l.w(() => W.emit('live-text', { n: 1, text: 'Tenemos que darnos prisa', size: 24 })); await l.waitForTimeout(400);
    check('реплика по-английски', (await l.text('#txt')) === 'We must hurry' && asked.join() === 'autodetect|en', [await l.text('#txt'), asked]);
    await l.w(() => W.emit('live-text', { n: 2, text: 'We have to go before it is dark', size: 24 })); await l.waitForTimeout(400);
    check('английскую не трогает', asked.length === 1 && (await l.w(() => W.sent.some(([n, x]) => n === 'live-said' && x.n === 2 && x.own))), asked);
  },
});
