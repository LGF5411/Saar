// Конспект видео: начать со страницы, из плеера и строкой; пока пишется — слова в капсуле; кончилось видео — «Спросить у Claude главное».
// События такие, какие шлёт src-tauri/src/gist.rs: on, rest (end, pause), write, done и none с причиной.
const READY = { ready: true, have: 490944928 }, TITLE = 'Как устроена память', DAY = 864e5;
const PARAS = [['12:01', 'Кривая падает быстро, но каждое повторение делает её более пологой.'], ['12:40', 'Отсюда простое правило: повторять через день, через неделю и через месяц.']];
const LONG = Array.from({ length: 40 }, (_, i) => `[${i}:07] Когда мы что-то узнаём, между нейронами появляются новые связи, и если к ним не возвращаться, уже через сутки остаётся треть.`).join('\n\n');
module.exports = ({ open, check }) => {
  const wait = (p, ms) => p.waitForTimeout(ms), card = (p) => p.text('#card'), cap = (p) => p.text('#compact'), now = Date.now();
  const saved = (id, title, who, secs, words, text) => ({ card: { id, title, who, secs, words }, text });
  const GISTS = () => [saved(now - 60e3, TITLE, 'Наука просто', 2460, 5120, LONG), saved(now - DAY, 'Короткий рассказ', '', 300, 60, '[0:05] Доброе утро.\n\n[1:02:09] И это всё.'), saved(now - 5 * DAY, '', '', 40, 20, '[0:01] Раз, два, три.')];
  const world = (more, sv, opts) => open({ ears: READY, gists: GISTS(), ...more }, { saved: { ny: false, coachOn: false, ...sv }, ...opts });
  const calls = (p, cmd) => p.w((c) => W.calls.filter((x) => x[0] === c).map((x) => x[1]), cmd);
  const video = (p, more) => p.w((m) => W.emit('media', m), { app: 'Chrome', title: TITLE, artist: 'Наука просто', playing: true, position_ms: 754000, duration_ms: 2520000, ...more });
  const say = (p, state, why, words, more) => p.w((x) => W.emit('gist', x), { state, why: why || '', error: '', card: { id: now - 60e3, title: TITLE, who: 'Наука просто', secs: 754, words }, tail: words ? PARAS : [], ...more });
  const begin = async (p) => { await video(p); await p.w(() => gistGo()); await wait(p, 400); await say(p, 'on', '', 1240); await wait(p, 300); };
  const fits = (p) => p.w(() => { const t = $('#compact .c-label'); return !t || t.scrollWidth <= t.clientWidth + 1; });
  const notes = (p) => p.w(() => S.notices.filter((n) => n.key === 'gist').length);
  const url = async (p) => { const m = (await calls(p, 'mini_open')).pop(); return m ? { q: decodeURIComponent(m.url.split('?q=')[1] || ''), clip: !!m.gist, id: m.id } : null; };
  return {
    async first() {
      const p = await world({ ears: { ready: false } }); await p.show('gist');
      check('что даст и сколько весит', /Смотри лекцию, а конспект напишу я/.test(await card(p)) && /Скачать · 491 МБ, один раз/.test(await card(p)), await card(p));
      await p.click('[data-a="gist-get"]'); check('качает распознавание', (await calls(p, 'talk_get')).length === 1);
      await p.w(() => W.emit('ears', { state: 'get', have: 245e6 })); await wait(p, 200); check('сколько скачано', /Скачиваю распознавание речи: 245 из 491 МБ/.test(await card(p)), await card(p));
      await p.w(() => setMode('compact')); await wait(p, 400); await p.w(() => W.emit('ears', { state: 'ready' })); await wait(p, 400); check('готово — сказал про конспект', /Можно писать конспекты/.test(await cap(p)), await cap(p));
      const q = await world({ ears: { ready: false } }); await q.show('gist'); await q.w(() => W.emit('ears', { state: 'ready' })); await wait(q, 300); check('страница открыта — стала готовой без сообщения', /Включи видео и нажми/.test(await card(q)) && !(await q.w(() => S.notices.length)), await card(q));
      const old = await world({ ears: { ready: false, able: false } }); await old.show('gist'); check('старый процессор: честно и без кнопки', /не хватает команд AVX2/.test(await card(old)) && !(await old.w(() => !!document.querySelector('[data-a="gist-get"]'))));
    },
    async start() {
      const p = await world(); await p.show('gist'); check('ничего не играет', /Включи видео и нажми/.test(await card(p)), await card(p)); await p.calm(); await p.shot('gist-ready');
      await video(p); await wait(p, 200); check('видно, что будет писать', /Как устроена память Нажми, и начну писать с этого места/.test(await card(p)), await card(p));
      await p.click('[data-a="gist-go"]'); await wait(p, 500); check('слушает, островок свернулся', (await calls(p, 'gist_start')).length === 1 && (await p.w(() => S.mode)) === 'compact' && /Конспект · слушаю/.test(await cap(p)), await cap(p));
      await say(p, 'on', '', 0); await say(p, 'on', '', 1240); await p.calm(); check('слова и минуты, музыка — кружком', /Конспект · 1.240 слов 13 мин/.test(await cap(p)) && (await p.w(() => nextOf(stack(), topOf()).kind)) === 'media' && await fits(p), await cap(p)); await p.shot('gist-cap', [130, 0, 500, 70]);
      await p.w(() => W.emit('media', { app: 'Chrome', title: 'Как устроена память', playing: false, position_ms: 1, duration_ms: 2520000 })); await video(p); await wait(p, 200); check('пауза и снова видео — капсула та же', /Конспект/.test(await cap(p)), await cap(p));
      await p.click('#compact .c-main'); await wait(p, 700); check('нажал — страница с последними словами', /Пишу: 13 мин, 1.240 слов\. Скажу, когда видео кончится/.test(await card(p)) && /12:40/.test(await card(p)) && /через месяц/.test(await card(p)), await card(p)); await p.calm(); await p.shot('gist-now');
      const y = await p.w(() => { const box = $('.gs-live').getBoundingClientRect(), last = [...document.querySelectorAll('.gs-live p')].pop().getBoundingClientRect(); return [box.bottom, last.bottom]; }); check('видно конец, а не начало', y[1] <= y[0] + 1, y);
      const start = await calls(p, 'gist_start'); await p.w(() => gistGo()); check('второй раз не начинает', (await calls(p, 'gist_start')).length === start.length);
      const few = await world(); await few.w(() => gistGo()); await few.show('gist'); check('слов ещё нет — спрашивать нечего', await few.w(() => document.querySelector('[data-a="gist-end"]').disabled) && /Первые слова появятся/.test(await card(few)), await card(few));
    },
    async player() {
      const p = await world(), button = () => p.text('[data-a="gist-go"]'), media = () => p.w(() => { S.current = 'media'; go('act'); setMode('open'); });
      await video(p); await media(); await wait(p, 600); check('в плеере — «Конспект»', (await button()) === 'Конспект', await button()); await p.shot('gist-player');
      await video(p, { title: 'Midnight City', artist: 'M83', duration_ms: 243000 }); await wait(p, 200); check('у песни в браузере — нет', !(await button()), await button());
      await video(p, { app: 'Spotify.exe', duration_ms: 420000 }); await wait(p, 200); check('у песни в плеере — нет', !(await button()));
      await video(p, { app: 'Spotify.exe', duration_ms: 3000000 }); await wait(p, 200); check('у подкаста — есть', (await button()) === 'Конспект');
      await video(p, { app: '', duration_ms: 243000 }); await wait(p, 200); check('песня без имени плеера — нет', !(await button()));
      await video(p, { app: '', duration_ms: 420000 }); await wait(p, 200); check('Windows 10 не сказала, чей плеер, — как в браузере', (await button()) === 'Конспект');
      await video(p, { app: '308046B0AF4A39CB', duration_ms: 0 }); await wait(p, 200); check('прямой эфир в Firefox — есть', (await button()) === 'Конспект');
      await p.click('[data-a="gist-go"]'); await wait(p, 400); await say(p, 'on', '', 88); await media(); await wait(p, 500); check('пишется — слова и дорога к странице', /88 слов/.test(await p.text('[data-a="page"][data-v="gist"].on')), await card(p));
      const n = await world({ ears: { ready: false } }); await video(n); await n.w(() => { S.current = 'media'; go('act'); setMode('open'); }); await wait(n, 500); await n.click('[data-a="gist-go"]'); await wait(n, 400); check('слушать нечем — рассказ, что скачать', /конспект напишу я/.test(await card(n)) && !(await calls(n, 'gist_start')).length);
    },
    async stop() {
      const p = await world(); await begin(p); await p.show('gist'); await p.click('.buttons [data-a="gist-stop"]'); await wait(p, 200);
      check('дописывает, кнопки ждут', /Дописываю последние слова/.test(await card(p)) && (await calls(p, 'gist_stop')).length === 1 && await p.w(() => [...document.querySelectorAll('.tk-mic, .buttons button')].every((b) => b.disabled)), await card(p));
      await say(p, 'on', '', 1244); check('опоздавшие слова не отменяют', (await p.w(() => S.gist.state)) === 'write');
      await say(p, 'write', 'stop', 1244); await say(p, 'done', 'stop', 1250); await wait(p, 400); check('готово — текст сразу перед глазами, без сообщения', /Как устроена память Наука просто · сегодня в/.test(await card(p)) && /между нейронами/.test(await card(p)) && !(await notes(p)), await card(p));
      await p.click('[data-a="gist-back"]'); await wait(p, 300); check('назад — ко всем', /Короткий рассказ/.test(await card(p)), await card(p));
      const q = await world(); await begin(q); await q.show('gist'); await q.click('[data-a="gist-end"]'); await say(q, 'done', 'stop', 1250); await wait(q, 500); const u = await url(q);
      check('«Закончить и спросить» — вопрос в чате, текст в буфере', !!u && u.id === 'claude' && u.clip && /^Расскажи главное из видео: «Как устроена память», Наука просто, 41 мин\./.test(u.q) && (await calls(q, 'copy_text')).pop().text === LONG && (await q.w(() => S.mode)) === 'compact', u);
      check('и больше ничего не говорит', !(await notes(q)) && !(await q.w(() => S.gist)));
    },
    async end() {
      const p = await world(); await begin(p); await video(p, { playing: false }); await say(p, 'rest', 'end', 1260); await p.calm(); check('видео кончилось: готов, с кнопками', /Конспект готов · 13 мин/.test(await cap(p)) && (await p.text('#drop')) === 'Главное', [await cap(p), await p.text('#drop')]); await p.shot('gist-ready-cap', [130, 0, 500, 70]);
      check('одним кружком, а не двумя', (await p.w(() => stack().filter((a) => a.kind === 'gist').length)) === 0 && await fits(p));
      await p.click('#drop [data-v="main"]'); await wait(p, 400); const u = await url(p); check('«Главное» — вопрос в чате, ждать дальше незачем', !!u && u.clip && /5–7 главных мыслей/.test(u.q) && (await calls(p, 'gist_stop')).length === 1, u);
      await say(p, 'done', 'stop', 1260); await wait(p, 300); check('второй раз не говорит', !(await notes(p)) && !/Конспект/.test(await cap(p)), await cap(p));
      const q = await world(); await begin(q); await say(q, 'rest', 'end', 1260); await wait(q, 300); await say(q, 'done', 'end', 1260); await wait(q, 300); check('никто не нажал — сообщение ждёт одно', (await notes(q)) === 1);
      await q.w(() => { S.drop = null; S.toast = null; setMode('open'); }); await wait(q, 700); check('раскрыл — название и что можно', /Как устроена память Конспект готов: 13 мин, 1.260 слов Спросить у Claude главное Открыть текст Понятно/.test(await card(q)), await card(q)); await q.calm(); await q.shot('gist-done');
      await q.click('[data-a="gist-text"]'); await wait(q, 500); check('открыл текст — сообщение убрано', /между нейронами/.test(await card(q)) && !(await notes(q)));
      const o = await world(); await begin(o); await say(o, 'rest', 'end', 1260); await wait(o, 400); await o.click('#drop [data-v="open"]'); await wait(o, 600); check('«Открыть текст» сразу после видео — весь текст', /между нейронами/.test(await card(o)) && !(await notes(o)), (await card(o)).slice(0, 200)); await say(o, 'done', 'end', 1260); await wait(o, 200); check('и остаётся перед глазами', /между нейронами/.test(await card(o)) && !(await notes(o)));
      const s = await world(); await begin(s); await say(s, 'done', 'end', 1260); await wait(s, 300); check('сразу «готово» — тоже говорит', (await notes(s)) === 1 && /Конспект готов/.test(await cap(s)), await cap(s));
      const game = await world({}, { gameOn: true }); await begin(game); await game.w(() => { S.game = { exe: 'cs2.exe' }; }); await say(game, 'done', 'end', 1260); await wait(game, 200); check('в игре — без капли', !(await game.w(() => !!S.drop)));
    },
    async film() {
      const p = await world(); await begin(p); await p.w(() => W.emit('unseen', true)); await say(p, 'rest', 'end', 1260); await wait(p, 300); check('на весь экран — кнопки ждут', !(await p.w(() => !!S.drop)) && (await notes(p)) === 1);
      await p.w(() => W.emit('unseen', false)); await wait(p, 1100); check('свернули видео — вот они', /Конспект готов · 13 мин/.test(await cap(p)) && (await p.text('#drop')) === 'Главное', [await cap(p), await p.text('#drop')]);
      const q = await world(); await begin(q); await q.w(() => W.emit('unseen', true)); await say(q, 'rest', 'pause', 1260); await say(q, 'on', '', 1270); await q.w(() => W.emit('unseen', false)); await wait(q, 1100); check('уже смотрят дальше — и говорить нечего', !(await q.w(() => !!S.drop)) && /Конспект · 1.270 слов/.test(await cap(q)), await cap(q));
    },
    async pause() {
      const p = await world(); await begin(p); await say(p, 'rest', 'pause', 1260); await wait(p, 300); check('на паузе — текст уже есть', /Видео на паузе · текст уже есть/.test(await cap(p)) && await fits(p), await cap(p));
      await say(p, 'on', '', 1270); await wait(p, 400); check('включил снова — сообщение убрано, пишет дальше', !(await notes(p)) && !(await p.w(() => !!S.drop)) && /Конспект · 1.270 слов/.test(await cap(p)), await cap(p));
      await say(p, 'rest', 'end', 1290); await wait(p, 300); check('кончилось — говорит снова', /Конспект готов/.test(await cap(p)), await cap(p));
      const q = await world(); await begin(q); await say(q, 'rest', 'pause', 3); await wait(q, 300); check('почти ничего не слышно — и говорить не о чем', !(await notes(q)) && /видео на паузе/.test(await cap(q)), await cap(q));
      await q.show('gist'); check('страница — тоже', /Видео на паузе: 13 мин, 3 слова\. Включишь, и продолжу/.test(await card(q)), await card(q));
    },
    async next() {
      const p = await world(); await begin(p); await say(p, 'done', 'next', 1260); await say(p, 'on', '', 20, { card: { id: now, title: 'Лекция 5', who: '', secs: 12, words: 20 } }); await wait(p, 300);
      check('следующее видео: прежний готов, новый пишется', (await notes(p)) === 1 && (await p.w(() => S.gist.card.title)) === 'Лекция 5' && (await p.w(() => S.notices.find((n) => n.key === 'gist').gist.title)) === TITLE);
      await p.w(() => { S.toast = S.drop = null; S.current = 'gist'; render(); }); await wait(p, 200); check('в капсуле — новый', /Конспект · 20 слов 1 мин/.test(await cap(p)), await cap(p));
      const o = await world(); await begin(o); await say(o, 'done', 'next', 1260); await say(o, 'on', '', 20, { card: { id: now, title: 'Лекция 5', who: '', secs: 12, words: 20 } }); await wait(o, 400); await o.click('#drop [data-v="open"]'); await wait(o, 600); check('«Открыть текст» — прежнего видео, а не нового', /Как устроена память/.test(await card(o)) && /между нейронами/.test(await card(o)), (await card(o)).slice(0, 200));
      await o.click('[data-a="gist-back"]'); await wait(o, 300); check('назад — к тому, что пишется', /Лекция 5 Пишу: 1 мин, 20 слов/.test(await card(o)), (await card(o)).slice(0, 200)); await o.w((id) => gistShown(id), now - 60e3); await wait(o, 400); await o.w(() => setMode('compact')); await wait(o, 500); await o.click('#compact .c-main'); await wait(o, 600); check('свернул и нажал на капсулу — то, что пишется', /Лекция 5 Пишу/.test(await card(o)), (await card(o)).slice(0, 200));
      const q = await world(); await begin(q); await say(q, 'none', 'next', 4); await wait(q, 200); check('прежний пуст — молча дальше', !(await notes(q)) && !!(await q.w(() => S.gist)) && !/Речи/.test(await cap(q)), await cap(q));
      await q.show('gist'); await say(q, 'none', 'next', 4); await wait(q, 200); check('и на странице — молча', !/Речи/.test(await card(q)) && /Пишу/.test(await card(q)), (await card(q)).slice(0, 200));
      // Видео кончилось, и само включилось другое: прежний готов сразу, а новый начнётся, когда станет ясно, что это не реклама.
      const five = { card: { id: now, title: 'Лекция 5', who: '', secs: 12, words: 20 } }, r = await world(); await begin(r); await video(r, { title: 'Лекция 5', position_ms: 9e3 }); await say(r, 'rest', 'end', 1260); await wait(r, 300); await say(r, 'done', 'next', 1260); await say(r, 'on', '', 20, five); await wait(r, 400);
      check('начался новый — кнопки прежнего на месте', (await notes(r)) === 1 && (await r.text('#drop')) === 'Главное' && (await r.w(() => S.gist.card.title)) === 'Лекция 5' && (await r.w(() => S.notices.find((n) => n.key === 'gist').gist.title)) === TITLE, [await notes(r), await r.text('#drop')]);
      const a = await world(); await begin(a); await video(a, { title: 'Лекция 5', position_ms: 9e3 }); await say(a, 'rest', 'end', 1260); await wait(a, 300); await a.click('#drop [data-v="main"]'); await wait(a, 400); check('спросили о прежнем — новое всё равно слушает', !!(await url(a)) && !(await calls(a, 'gist_stop')).length);
    },
    async nothing() {
      for (const [why, text] of [['sound', /Звука нет: ни колонок/], ['stop', /Речи не было слышно/], ['quiet', /долго не было речи/], ['end', /речи в нём не слышно/], ['error', /Распознавание не ответило: движок <1>/]]) {
        const p = await world(); await begin(p); await say(p, 'none', why, 2, { error: 'движок <1>' }); await p.calm(); check('почему ничего нет: ' + why, text.test(await cap(p)) && await fits(p) && !(await p.w(() => S.gist)), await cap(p));
        await p.show('gist'); await p.w(() => gistGo()); await p.show('gist'); await say(p, 'none', why, 2, { error: 'движок <1>' }); await wait(p, 300); check('на странице — тоже: ' + why, text.test(await card(p)), await card(p));
      }
    },
    async list() {
      const p = await world(); await p.show('gist'); await wait(p, 200); const rows = () => p.w(() => [...document.querySelectorAll('.gs-list .tk-row')].map((e) => e.innerText.replace(/\s+/g, ' ').trim()));
      const r = await rows(); check('новые сверху, без названия — по времени', r.length === 3 && /^Как устроена память Наука просто · сегодня в \d+:\d\d · 41 мин Главное$/.test(r[0]) && /^Короткий рассказ вчера · 5 мин/.test(r[1]) && /^Конспект, \d+:\d\d \d+ \S+ · 1 мин/.test(r[2]), r);
      const tall = () => p.w(() => [...document.querySelectorAll('.gs-list .tk-row')].map((e) => Math.round(e.getBoundingClientRect().height)).join()), was = await tall();
      await p.click(`[data-a="gist-del"][data-v="${now - DAY}"]`); await wait(p, 100); check('удалить: сначала переспрашивает, и строка не прыгает', !(await calls(p, 'gist_remove')).length && !!(await p.w(() => document.querySelector('.tk-row .tab.ask'))) && (await tall()) === was, [was, await tall()]); await p.shot('gist-del');
      await p.click(`[data-a="gist-del"][data-v="${now - DAY}"]`); await wait(p, 200); check('удалён', JSON.stringify(await calls(p, 'gist_remove')) === JSON.stringify([{ id: now - DAY }]) && (await rows()).length === 2, await calls(p, 'gist_remove'));
      await p.click('.gs-open'); await wait(p, 400); check('текст с временем', /0:07 Когда мы/.test(await card(p)) && /5.120 слов/.test(await card(p)), (await card(p)).slice(0, 200)); await p.calm(); await p.shot('gist-view');
      check('карточка не выше окна', await p.w(() => $('#island').getBoundingClientRect().bottom <= 740 - 20)); check('видео другое — время не нажимается', !(await p.w(() => document.querySelector('[data-a="gist-seek"]'))));
      await p.click('[data-a="gist-copy"]'); const c = (await calls(p, 'copy_text')).pop().text; check('копирует с названием', /^Как устроена память\nНаука просто · \d+ \S+ 2026 г\. · 41 мин\n\n\[0:07\] Когда/.test(c), c.slice(0, 90));
      await p.click('[data-a="gist-file"]'); await wait(p, 300); const f = (await calls(p, 'gist_save'))[0]; check('файлом', f.name === TITLE && f.text === c && (await p.w(() => S.mode)) === 'compact', f && f.name);
      const b = await world({ gistBad: 'нет места' }); await b.show('gist'); await b.click('.gs-open'); await wait(b, 300); await b.click('[data-a="gist-file"]'); await wait(b, 300); check('файл не вышел — почему', /Файл не сохранился: нет места/.test(await card(b)), await card(b));
      const e = await world({ gists: [] }); await e.show('gist'); check('пусто', /Здесь будут конспекты/.test(await card(e))); await e.w(() => { S.gists = [{ id: 5, title: 'Был', who: '', secs: 60, words: 20 }]; render(); }); await e.click('.gs-open'); await wait(e, 300); check('файла уже нет — список обновился', /Здесь будут конспекты/.test(await card(e)), await card(e));
    },
    async seek() {
      const p = await world(); await video(p, { playing: false }); await p.show('gist'); await p.click('.gs-open'); await wait(p, 400); await p.click('[data-a="gist-seek"][data-v="127"]'); await wait(p, 200);
      check('нажал время — видео встало на место и пошло', JSON.stringify(await calls(p, 'media_seek')) === '[{"ms":127000}]' && JSON.stringify(await calls(p, 'media_control')) === '[{"action":"toggle"}]', [await calls(p, 'media_seek'), await calls(p, 'media_control')]);
      check('часы тоже считает', (await p.w(() => gistSecs('1:02:09'))) === 3729);
    },
    async ask() {
      const p = await world(); await p.show('gist'); await p.click(`[data-a="gist-main"][data-v="${now - DAY}"]`); await wait(p, 400); let u = await url(p);
      check('короткий — весь в вопросе, буфер не тронут', !!u && !u.clip && /\n\n\[0:05\] Доброе утро\./.test(u.q) && !(await calls(p, 'copy_text')).length, u);
      for (const [kind, text] of [['more', /^Сделай подробный конспект видео/], ['quiz', /^Проверь меня по видео[^]*Задай семь вопросов/]]) { await p.show('gist'); await p.w(() => { S.gistView = null; render(); }); await p.click('.gs-open'); await wait(p, 300); await p.click(`[data-a="gist-ask"][data-v^="${kind}"]`); await wait(p, 300); u = await url(p); check('вопрос: ' + kind, text.test(u.q) && u.clip && /Расшифровку прилагаю/.test(u.q), u); }
      check('адрес не длиннее обычного', (await p.w(() => ['main', 'more', 'quiz'].map((k) => gistPrompt(k, { title: 'я'.repeat(100), who: 'я'.repeat(40), secs: 9000 }).length))).every((n) => n < 700));
      check('в список скопированного не попадает второй раз', (await p.w(() => ownCopy)) === LONG);
      const b = await world({}, { aiOut: 'browser' }); await b.show('gist'); await b.click('[data-a="gist-main"]'); await wait(b, 400); check('Claude в браузере — подсказка на островке', /Расшифровка в буфере, вставь её Ctrl\+V/.test(await cap(b)) && /claude\.ai/.test((await calls(b, 'launch_app'))[0].path) && await fits(b), await cap(b));
    },
    async quick() {
      const p = await world(), kinds = (list) => p.w((l) => l.map((t) => (quickTry(t) || {}).kind).join(), list);
      check('слова в строке', (await kinds(['конспект', 'конспект видео', 'Конспект лекции', 'законспектируй видео', 'расшифровка', 'запиши лекцию текстом', 'конспекты', 'законспектуй лекцію', 'video notes', 'transcribe video'])) === Array(10).fill('gist').join(), await kinds(['конспект', 'законспектируй видео', 'расшифровка', 'запиши лекцию текстом', 'конспекты', 'законспектуй лекцію', 'video notes', 'transcribe video']));
      check('чужое не трогает', !/gist/.test(await kinds(['конспект по истории.docx', 'расшифровка днк', 'notes', 'видео'])), await kinds(['конспект по истории.docx', 'расшифровка днк', 'notes', 'видео']));
      await video(p); await wait(p, 200); check('назвал видео', (await p.w(() => quickTry('конспект').text)) === 'Конспект: ' + TITLE);
      await p.w(() => { S.quick = quickTry('конспект'); quickRun(); }); await wait(p, 300); check('Enter — начал', (await calls(p, 'gist_start')).length === 1); await say(p, 'on', '', 300); check('пишется', /300 слов/.test(await p.w(() => quickTry('конспект').text)));
      await p.show('home'); await p.w(() => { S.quick = quickTry('конспект'); quickRun(); }); await wait(p, 600); check('ещё раз — открыл', /Пишу: /.test(await card(p)) && (await calls(p, 'gist_start')).length === 1, await card(p));
    },
  };
};
