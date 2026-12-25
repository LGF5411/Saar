// Субтитры на слух: страница «Субтитры», скачивание одной кнопкой, капсула и карточка, окно внизу экрана.
const EARS = { ready: true, have: 490944928 }, SAYS = { 'Many people do not think': 'Многие люди не думают', 'Many people do not think about them as dinosaurs': 'Многие люди не думают о них как о динозаврах', 'They have feathers and can fly.': 'У них есть перья, и они умеют летать.', 'Yes, they can.': 'Да, умеют.' };
module.exports = ({ open, check }) => {
  const wait = (p, ms) => p.waitForTimeout(ms), card = (p) => p.text('#card'), cap = (p) => p.text('#compact');
  const world = (more, saved, opts) => open({ ears: EARS, ...more }, { saved: { ny: false, coachOn: false, ...saved }, ...opts });
  const calls = (p, cmd) => p.w((c) => W.calls.filter((x) => x[0] === c).map((x) => x[1]), cmd), last = (p) => p.w(() => W.all.filter((x) => x[0] === 'hear_set').pop()[1]);
  const on = async (p) => { await p.w(() => W.emit('live-on', { app: '', ear: true })); await wait(p, 400); };
  const said = (p, n, src, out) => p.w((x) => W.emit('live-said', x), { n, src, out });
  // Окно субтитров: слова слуха приходят событием hear-text, перевод отвечает «островок».
  const film = (more, opts) => open({ live: { last: null, side: 'ear', key: true }, said: '…', dict: SAYS, ...more }, { file: 'live.html', size: [1100, 320], ...opts });
  const heard = async (p, n, text, open, ms = 160) => { await p.w((x) => W.emit('hear-text', x), { n, text, open }); await wait(p, ms); };
  // Окно показывается в следующем кадре (requestAnimationFrame), а занятая машина рисует его с опозданием: сначала дождаться двух кадров.
  const frames = (p) => p.w(() => new Promise((ok) => requestAnimationFrame(() => requestAnimationFrame(ok))));
  const seen = async (p) => { await frames(p); return p.w(() => { const b = document.getElementById('say'); return { on: b.classList.contains('on'), wide: b.classList.contains('wide'), note: b.classList.contains('note'), was: document.getElementById('was').textContent, now: document.getElementById('txt').textContent }; }); };
  return {
    async page() {
      const p = await world(); await p.show('subs');
      check('два способа: на слух и с экрана', /На слух/.test(await card(p)) && /С экрана/.test(await card(p)) && /Включить/.test(await card(p)) && /Выделить место/.test(await card(p)), await card(p));
      check('честно про память и звук', /звук не сохраняется/.test(await card(p)) && /0,5 ГБ/.test(await card(p)), await card(p)); await p.shot('hear-page');
      check('во вкладке «Экран»', (await p.text('.nt.on')) === 'Экран' && (await p.text('.st.on')) === 'Субтитры', [await p.text('.nt.on'), await p.text('.st.on')]);
      check('на «Снимке» больше нет второй строки про то же', !(await p.w(() => { go('screen'); return /Живой перевод/.test(card.innerText); }))); await p.show('subs');
      await p.click('[data-a="hear-top"][data-v="1"]'); await wait(p, 200); check('вверху — помнит и говорит окну', JSON.stringify(await last(p)) === '{"last":false,"top":true}' && (await p.w(() => store.get('hearTop'))) === true, await last(p));
      await p.click('[data-a="live-move"]'); await wait(p, 400); check('с экрана — выделение, как раньше', JSON.stringify((await calls(p, 'snip_start')).pop()) === '{"mode":"live"}', await calls(p, 'snip_start'));
      await p.show('subs'); await p.click('[data-a="hear-go"]'); await wait(p, 400); check('включил — карточка сворачивается', (await calls(p, 'hear_start')).length === 1 && (await p.w(() => S.mode)) === 'compact');
    },
    async get() {
      const p = await world({ ears: { ready: false }, words: false }); await p.show('subs');
      check('не хватает обоих — одна кнопка на оба', /Скачать · 522 МБ, один раз/.test(await card(p)), await card(p)); await p.shot('hear-first');
      await p.click('[data-a="hear-get"]'); await wait(p, 100); check('качает и слух, и переводчик', (await calls(p, 'talk_get')).length === 1 && (await calls(p, 'words_get')).length === 1);
      await p.w(() => { W.emit('ears', { state: 'get', have: 245e6 }); W.emit('words', { state: 'get', pct: 50 }); }); await wait(p, 200); check('общий счёт', /Скачиваю: 261 из 522 МБ/.test(await card(p)) && /Остановить/.test(await card(p)), await card(p)); await p.shot('hear-get');
      await p.w(() => W.emit('words', { state: 'ready' })); await wait(p, 200); check('готов только переводчик — ещё качаю', /Скачиваю: 276 из 522 МБ/.test(await card(p)), await card(p));
      await p.click('[data-a="hear-hold"]'); await p.w(() => W.emit('ears', { state: 'stop' })); await wait(p, 200); check('остановил — докачает остаток', (await calls(p, 'talk_hold')).length === 1 && /Докачать · 246 МБ/.test(await card(p)), await card(p));
      await p.w(() => W.emit('ears', { state: 'error', error: 'нет интернета <1>' })); await wait(p, 200); check('не вышло — почему', /Не скачалось: нет интернета <1>/.test(await card(p)), await card(p));
      await p.click('[data-a="hear-get"]'); await p.w(() => setMode('compact')); await wait(p, 400); await p.w(() => W.emit('ears', { state: 'ready' })); await wait(p, 400);
      check('скачалось в фоне — говорит про субтитры, не про диктовку', /Субтитры на слух готовы/.test(await cap(p)) && !/Диктовка готова/.test(await cap(p)), await cap(p));
      const q = await world({ words: false }); await q.show('subs'); check('диктовка уже есть — только переводчик', /Скачать · 31 МБ/.test(await card(q)), await card(q)); await q.click('[data-a="hear-get"]'); await wait(q, 100); check('лишнего не качает', (await calls(q, 'talk_get')).length === 0 && (await calls(q, 'words_get')).length === 1);
      const old = await world({ ears: { ready: false, able: false } }); await old.show('subs'); check('старый процессор: честно и без кнопки', /не хватает команд AVX2/.test(await card(old)) && !(await old.$('[data-a="hear-get"]')) && !!(await old.$('[data-a="live-move"]')), await card(old));
    },
    async card() {
      const p = await world(); await on(p); check('капсула', /Перевожу · на слух/.test(await cap(p)), await cap(p)); await p.shot('hear-capsule', [160, 0, 440, 70]);
      check('в прошлый раз — на слух', JSON.stringify(await last(p)) !== undefined && (await p.w(() => store.get('hearLast'))) === true);
      await p.w(() => setMode('open')); await wait(p, 600); check('ещё никто не говорил', /Слушаю звук ПК/.test(await card(p)) && /как заговорят по-английски, субтитры встанут внизу экрана/.test(await card(p)), await card(p));
      await said(p, 1, 'Many people do not think about them as dinosaurs.', 'Многие люди не думают о них как о динозаврах.'); await said(p, 2, 'Yes, they can.', 'Да, умеют.'); await wait(p, 300);
      check('последние фразы', /Перевожу на слух/.test(await card(p)) && /2 реплики/.test(await p.text('#card .sub')) && /^Да, умеют\./.test(await p.text('.lv')), await card(p)); await p.shot('hear-card');
      check('читать экран не предлагаем', !/Читать английский точнее/.test(await card(p)));
      await p.click('[data-a="hear-top"]'); await wait(p, 200); check('вверх', JSON.stringify(await last(p)) === '{"last":true,"top":true}' && /Вниз/.test(await p.text('[data-a="hear-top"]')), await last(p));
      await p.w(() => W.emit('live-wait', 'foreign')); await wait(p, 200); check('говорят не по-английски', /Говорят не по-английски/.test(await card(p)) && /только с английского/.test(await card(p)), await card(p));
      await p.w(() => W.emit('live-wait', '')); await p.click('[data-a="live-pause"]'); await p.w(() => W.emit('live-paused', true)); await wait(p, 200); check('пауза', JSON.stringify(await calls(p, 'live_pause')) === '[{"on":true}]' && /на паузе/.test(await card(p)), await card(p));
      await p.click('[data-a="live-stop"]'); check('убрать', (await calls(p, 'live_stop')).length === 1); await p.w(() => W.emit('live-off')); await wait(p, 300); check('убрал — капсула обычная', !/слух/.test(await cap(p)), await cap(p));
      await p.w(() => W.emit('live-on', { app: 'VLC' })); await wait(p, 300); check('с экрана — фразы прошлого кино не остались', (await p.w(() => S.live.said.length)) === 0 && (await p.w(() => store.get('hearLast'))) === false);
    },
    async over() {
      const p = await world(); await on(p); await p.w(() => { W.emit('live-off'); W.emit('hear-over', { why: 'quiet' }); }); await wait(p, 400); check('давно тихо — сказал и выключился', /20 минут без английской речи/.test(await cap(p)), await cap(p));
      await p.w(() => { S.toast = null; setMode('open'); go('subs'); }); await wait(p, 400); await p.w(() => W.emit('hear-over', { why: 'none' })); await wait(p, 300); check('нет колонок — на странице', /ни колонок, ни наушников/.test(await card(p)), await card(p));
      await p.w(() => W.emit('hear-over', { why: 'error', error: 'программа закрылась <1>' })); await wait(p, 300); check('сломалось — почему', /Распознавание не ответило: программа закрылась <1>/.test(await card(p)), await card(p));
    },
    async ask() {
      const p = await world(), kind = (q, t) => q.w((x) => (quickTry(x) || {}).kind, t);
      for (const t of ['на слух', 'субтитры на слух', 'перевод на слух', 'переводи видео', 'слушай ютуб', 'субтитры', 'captions']) check(t, (await kind(p, t)) === 'hear', await p.w((x) => quickTry(x), t));
      for (const [t, k] of [['живой перевод', 'live'], ['перевод good morning', 'tr'], ['слушай', undefined]]) check(`не перепутать: ${t}`, (await kind(p, t)) === k, await kind(p, t));
      await p.w(() => { S.quick = quickTry('субтитры'); quickRun(); }); await wait(p, 300); check('Enter включает', (await calls(p, 'hear_start')).length === 1); await on(p);
      await p.w(() => { S.quick = quickTry('субтитры'); quickRun(); }); await wait(p, 200); check('ещё раз — убирает', (await calls(p, 'live_stop')).length === 1);
      const q = await world({ ears: { ready: false } }); check('не скачано: «субтитры» — выделить место', (await kind(q, 'субтитры')) === 'live'); await q.w(() => { S.quick = quickTry('на слух'); quickRun(); }); await wait(q, 500); check('а «на слух» — страница', (await q.w(() => S.page)) === 'subs' && !(await calls(q, 'hear_start')).length);
    },
    async home() {
      const md = { md: { id: 'rest', how: 'hand', at: Date.now() }, mdOn: true };
      const p = await world({}, md); await p.show('home'); check('плитка в «Отдыхе»', /Субтитры Речь — по-русски/.test((await card(p)).replace(/\s+/g, ' ')), await card(p)); await p.shot('hear-home'); await p.click('[data-a="hear-go"]'); await wait(p, 400); check('одно нажатие', (await calls(p, 'hear_start')).length === 1);
      await on(p); await p.w(() => { setMode('open'); go('home'); }); await wait(p, 500); check('уже идёт', /Субтитры на слух Уже переводит/.test((await card(p)).replace(/\s+/g, ' ')), await card(p));
      const q = await world({ ears: { ready: false } }, md); await q.show('home'); await q.click('.md-t[data-v="subs"]'); await wait(q, 400); check('не скачано — страница с обоими способами', (await q.w(() => S.page)) === 'subs');
    },
    async window() {
      const p = await film(); await wait(p, 300); check('сначала говорит, что слушает', /Слушаю звук ПК · Ctrl \+ Alt \+ Shift \+ T — выключить/.test((await seen(p)).now), await seen(p));
      await heard(p, 1, 'Many people', true); check('по двум словам не гадает', (await seen(p)).note, await seen(p));
      await heard(p, 1, 'Many people do not think', true); let s = await seen(p); check('растёт, пока говорят', s.now === 'Многие люди не думают' && s.wide && s.on && !s.note, s);
      await heard(p, 1, 'Many people do not think about them as dinosaurs', true, 60); check('новые слова проступают, прежние стоят', (await p.text('#txt i')) === 'о них как о динозаврах', await p.text('#txt i')); await wait(p, 200);
      await heard(p, 2, 'They have feathers and can fly.', false); s = await seen(p); check('прошлое предложение — выше', s.was === 'Многие люди не думают о них как о динозаврах' && s.now === 'У них есть перья, и они умеют летать.', s); await p.shot('hear-window');
      check('карточке — только договорённое', JSON.stringify(await p.w(() => W.sent.filter((x) => x[0] === 'live-said').map((x) => x[1].n))) === '[2]', await p.w(() => W.sent)); check('слева, без прыжков', (await p.w(() => getComputedStyle(document.getElementById('say')).textAlign)) === 'left');
      await wait(p, 3600); check('дочитали — убралось', !(await seen(p)).on, await seen(p)); await heard(p, 3, 'Yes, they can.', false); s = await seen(p); check('короткая реплика — маленькая, без прошлой', s.on && !s.wide && s.was === '' && s.now === 'Да, умеют.', s); await p.shot('hear-window-short');
      await heard(p, 4, 'Many people do not think', true); await heard(p, 4, '', false); check('показалось — убрать', !(await seen(p)).on);
      await p.w(() => { W.slow = 250; }); await p.w(() => { W.emit('hear-text', { n: 5, text: 'Many people do not think', open: true }); W.emit('live-paused', true); }); await wait(p, 600); check('пауза: опоздавший перевод не всплывает', !(await seen(p)).on, await seen(p));
      await p.w(() => { W.slow = 0; W.emit('live-wait', 'foreign'); }); await wait(p, 200); check('не по-английски — сказать', /перевожу я только с английского/.test((await seen(p)).now)); await wait(p, 200);
      await p.w(() => W.emit('live-side', 'ear-top')); await wait(p, 100); const top = await p.w(() => document.getElementById('say').getBoundingClientRect().top); check('вверху — у верхнего края окна', top < 24, top);
    },
    // Настоящий размер: длинные предложения не вылезают из окна ни на ноутбуке, ни на большом экране.
    async size() {
      const long = 'В то время как студенты часто начинают вести блог с небрежной грамматики и орфографии, присутствие аудитории обычно это меняет, и со временем они пишут всё лучше.';
      for (const [name, size, screen] of [['ноутбук', [847, 230], 768], ['обычный', [1100, 320], 1080], ['большой', [1100, 320], 1440]]) {
        const p = await film({ said: long }, { size }); await p.w((h) => Object.defineProperty(window.screen, 'height', { value: h }), screen);
        await heard(p, 1, 'One two three four', false); await heard(p, 2, 'Five six seven eight', true); await wait(p, 200);
        const box = await p.w(() => { const r = document.getElementById('say').getBoundingClientRect(); return { top: Math.round(r.top), bottom: Math.round(r.bottom), h: innerHeight, full: document.getElementById('say').scrollHeight - document.getElementById('say').clientHeight, font: getComputedStyle(document.body).fontSize }; });
        check(`${name}: два длинных предложения помещаются`, box.top >= 0 && box.bottom <= box.h && box.full <= 1, box); await p.shot(`hear-size-${screen}`);
      }
    },
  };
};
