// Ответ по-английски: переводчик скачивается по нажатию, клавиша диктовки с Shift, перевод просит talk.rs, капсула говорит, что происходит.
const fs = require('fs'), path = require('path'), { hasModel } = require('./fake.js');
const READY = { ready: true, have: 490944928 };
module.exports = ({ open, check }) => {
  const wait = (p, ms) => p.waitForTimeout(ms), card = (p) => p.text('#card'), cap = (p) => p.text('#compact');
  const world = (more, saved, opts) => open({ ears: READY, wordsEn: true, ...more }, { saved: { ny: false, coachOn: false, ...saved }, ...opts });
  const calls = (p, cmd) => p.w((c) => W.calls.filter((x) => x[0] === c).map((x) => x[1]), cmd);
  // Клавиша с Shift: чем её занимали и отпускали.
  const keys = (p) => p.w(() => W.all.filter((x) => x[0] === 'talk_key' && x[1].english).map((x) => x[1].key || '-').join());
  const row = (p) => p.w(() => [...document.querySelectorAll('.set')].map((e) => e.innerText.replace(/\s+/g, ' ').trim()).find((t) => t.startsWith('Ответ по-английски')) || '');
  let n = 0;
  const say = (p, state, more) => p.w(([id, s, m]) => W.emit('talk', { id, state: s, english: true, ...m }), [n, state, more || {}]);
  const start = async (p, more) => { n++; await say(p, 'on', { free: false, page: false, ...more }); await wait(p, 250); };
  // Просьба talk.rs перевести — и что ему ответили.
  const ask = async (p, text) => { await p.w(([id, text]) => W.emit('talk-en', { id, text }), [++n, text]); await p.waitForFunction((id) => W.calls.some((c) => c[0] === 'talk_said' && c[1].id === id), n, { timeout: 15000 }); return p.w((id) => W.calls.find((c) => c[0] === 'talk_said' && c[1].id === id)[1], n); };
  return {
    async get() {
      const p = await world({ wordsEn: false }); await p.show('talk');
      check('диктовка есть, переводчика нет: что даст и сколько весит', /говоришь по-русски или по-украински, а в чат печатается по-английски Скачать · 36 МБ$/.test(await row(p)), await row(p));
      check('клавиша с Shift свободна', (await keys(p)) === '', await keys(p)); await p.shot('reply-get');
      await p.click('[data-a="reply-get"]'); check('качает только переводчик на английский', JSON.stringify(await calls(p, 'words_get')) === '[{"to":"en"}]' && !(await calls(p, 'talk_get')).length, await calls(p, 'words_get'));
      await p.w(() => W.emit('words-en', { state: 'get', pct: 40 })); await wait(p, 200); check('сколько скачано', /скачиваю переводчик: 40 %$/.test(await row(p)), await row(p));
      await p.w(() => W.emit('words-en', { state: 'error', error: 'нет интернета <1>' })); await wait(p, 200); check('не вышло: почему и ещё раз', /не скачался: нет интернета <1> Ещё раз$/.test(await row(p)), await row(p));
      await p.click('[data-a="reply-get"]'); await p.w(() => W.emit('words-en', { state: 'ready' })); await wait(p, 300);
      check('готов: клавиша занята и названа', (await keys(p)) === 'ctrl+alt+d' && /держи и говори по-русски или по-украински Ctrl Alt Shift D Попробовать$/.test(await row(p)), [await keys(p), await row(p)]); await p.shot('reply-ready');
      check('страница открыта — сообщения нет', !(await p.w(() => S.notices.some((x) => x.key === 'reply'))));
      check('русский переводчик не тронут', await p.w(() => S.words.ready));
    },
    async both() {
      // Ни диктовки, ни переводчика: одна кнопка на всё.
      const p = await world({ ears: { ready: false }, wordsEn: false }); await p.w(() => replyFirst()); await wait(p, 800);
      check('рассказ про ответ и общий вес', /Отвечай по-английски голосом/.test(await card(p)) && /Ctrl \+ Alt \+ Shift \+ D/.test(await card(p)) && /Скачать · 527 МБ, один раз/.test(await card(p)), await card(p)); await p.shot('reply-first');
      await p.click('[data-a="reply-get"]'); await wait(p, 100); check('качает и то и другое', (await calls(p, 'talk_get')).length === 1 && JSON.stringify(await calls(p, 'words_get')) === '[{"to":"en"}]');
      await p.w(() => { W.emit('ears', { state: 'get', have: 245e6 }); W.emit('words-en', { state: 'get', pct: 50 }); }); await wait(p, 200); check('общий счёт', /Скачиваю: 263 из 527 МБ/.test(await card(p)) && /Остановить/.test(await card(p)), await card(p));
      await p.w(() => W.emit('words-en', { state: 'ready' })); await wait(p, 200); check('готов только переводчик — ещё качаю', /Скачиваю: 281 из 527 МБ/.test(await card(p)) && (await keys(p)) === '', await card(p));
      await p.w(() => setMode('compact')); await wait(p, 400); await p.w(() => W.emit('ears', { state: 'ready' })); await wait(p, 500);
      check('скачалось всё — сказал один раз и про ответ', /Ответ по-английски готов/.test(await cap(p)) && (await p.w(() => S.notices.filter((x) => /^(talk|reply)$/.test(x.key)).map((x) => x.key).join())) === 'reply' && (await keys(p)) === 'ctrl+alt+d', [await cap(p), await keys(p)]);
      const old = await world({ ears: { ready: false, able: false }, wordsEn: false }); await old.w(() => replyFirst()); await wait(old, 500); check('старый процессор: честно и без кнопки', /не хватает команд AVX2/.test(await card(old)) && !(await old.$('[data-a="reply-get"]')), await card(old));
      const half = await world({ ears: { ready: false, have: 200e6 }, wordsEn: false }); await half.w(() => replyFirst()); await wait(half, 500); check('часть уже есть — докачать', /Докачать · осталось 327 МБ/.test(await card(half)), await card(half));
      await half.click('[data-a="reply-get"]'); await wait(half, 100); await half.w(() => W.emit('words-en', { state: 'ready' })); await half.click('[data-a="talk-hold"]'); await half.w(() => W.emit('ears', { state: 'stop' })); await wait(half, 200); check('остановил — осталось распознавание', /Докачать · осталось 291 МБ/.test(await card(half)), await card(half));
    },
    async keys() {
      const p = await world(); await p.show('talk'); check('с запуска', (await keys(p)) === 'ctrl+alt+d', await keys(p));
      await p.click('[data-a="talk-key"][data-v="f8"]'); await wait(p, 200); check('F8 — и с Shift тоже', (await keys(p)).endsWith(',f8') && /Shift F8 Попробовать/.test(await row(p)), [await keys(p), await row(p)]);
      await p.click('[data-a="talk-key"][data-v=""]'); await wait(p, 200); check('без клавиши — отпущена, кнопка осталась', (await keys(p)).endsWith(',-') && /по-украински Попробовать$/.test(await row(p)), [await keys(p), await row(p)]);
      const busy = await world({ taken: true }); await busy.show('talk'); check('занята — так и сказано', /клавиша занята другой программой, выбери другую Попробовать$/.test(await row(busy)), await row(busy));
      const q = await world(); await q.show('talk'); await q.click('[data-a="reply-remove"]'); check('удалить: сначала переспрашивает', !(await calls(q, 'words_remove')).length && /по-украински Точно удалить\?$/.test(await row(q)), await row(q)); await q.shot('reply-remove');
      await q.click('[data-a="reply-remove"]'); await q.w(() => W.emit('words-en', { state: 'none' })); await wait(q, 300); check('удалён: клавиша свободна, русский на месте', JSON.stringify(await calls(q, 'words_remove')) === '[{"to":"en"}]' && (await keys(q)).endsWith(',-') && /Скачать · 36 МБ$/.test(await row(q)) && await q.w(() => S.words.ready), [await keys(q), await row(q)]);
    },
    async hold() {
      const p = await world(), w = () => p.w(() => Math.round($('#island').getBoundingClientRect().width)); await start(p); await p.calm();
      check('держишь — видно, что по-английски', /Слушаю · напишу по-английски/.test(await cap(p)) && (await w()) === 320, [await cap(p), await w()]); await p.shot('reply-listen', [130, 0, 500, 70]);
      check('слова помещаются', await p.w(() => { const t = $('#compact .c-label'); return t.scrollWidth <= t.clientWidth + 1; }));
      await say(p, 'text', { text: 'Го ещё одну катку' }); await say(p, 'write'); await wait(p, 200); check('пишет', /Го ещё одну катку пишу/.test((await cap(p)).replace(/\s+/g, ' ')), await cap(p));
      await say(p, 'english'); await wait(p, 200); check('переводит', /перевожу/.test(await cap(p)), await cap(p)); await p.calm(); await p.shot('reply-write', [130, 0, 500, 70]);
      await say(p, 'done', { text: 'One more game', from: 'Го ещё одну катку', why: '' }); await wait(p, 400); check('напечатано', /Напечатано/.test(await cap(p)), await cap(p));
      await p.show('talk'); check('в списке — английский и то, что сказано', (await p.text('.tk-row')).startsWith('One more game Го ещё одну катку') && /напечатано/.test(await p.text('.tk-row')), await p.text('.tk-row'));
      await p.click('[data-a="talk-copy"]'); check('копирует английский', (await calls(p, 'copy_text')).pop().text === 'One more game');
      await p.w(() => setMode('compact')); await wait(p, 400); await start(p); await say(p, 'done', { text: 'Перезайди', why: 'words', error: 'движок остановился' }); await wait(p, 400);
      check('перевод не вышел: сказанное в буфере', /Перевод не вышел · сказанное в буфере/.test((await cap(p)).replace(/\s+/g, ' ')), await cap(p)); await p.calm(); check('помещается', await p.w(() => { const t = $('#compact .c-label'); return t.scrollWidth <= t.clientWidth + 1; })); await p.shot('reply-why', [130, 0, 560, 70]);
      await p.show('talk'); await start(p); await say(p, 'done', { text: 'Перезайди', why: 'words', error: '' }); await wait(p, 300); check('на странице — что делать', /Перевод не вышел Сказанное лежит в буфере обмена как есть/.test(await card(p)), await card(p));
      await p.w(() => { S.game = { exe: 'cs2.exe' }; }); const bar = async (state, more) => { await say(p, state, more); return p.w(() => talkBar().replace(/<[^>]+>/g, '')); };
      n++; check('в игре — строкой', [await bar('on'), await bar('english'), await bar('done', { text: 'One down', from: 'Минус один', why: 'game' })].join() === 'слушаю · EN,перевожу,в буфере, Ctrl+V', await p.w(() => talkBar()));
      n++; await bar('on'); check('и перевод не вышел', (await bar('done', { text: 'Минус', why: 'words' })) === 'перевод не вышел', await p.w(() => talkBar()));
    },
    async page() {
      const p = await world(); await p.show('talk'); await p.click('[data-a="reply-try"]'); check('«Попробовать» записывает сюда, по-английски', JSON.stringify(await calls(p, 'talk_start')) === '[{"page":true,"english":true}]', await calls(p, 'talk_start'));
      await start(p, { free: true, page: true }); check('слушает', /Слушаю, говори по-русски/.test(await card(p)) && /перевод останется здесь/.test(await card(p)), await card(p));
      await say(p, 'text', { text: 'Привет, как дела?' }); await say(p, 'english'); await wait(p, 200); check('переводит', /Привет, как дела\? Перевожу на английский/.test(await card(p)), await card(p)); await p.shot('reply-page');
      await say(p, 'done', { text: 'Hi, how are you?', from: 'Привет, как дела?', why: 'page' }); await wait(p, 300); check('перевод в списке', /^Hi, how are you\? Привет, как дела\?/.test(await p.text('.tk-row')), await p.text('.tk-row')); await p.shot('reply-said');
      await start(p, { free: false }); check('держат клавишу при открытой странице', /напечатаю по-английски там, где курсор/.test(await card(p)), await card(p)); await say(p, 'off', { why: 'silence' });
      for (let i = 0; i < 24; i++) { n++; await say(p, 'done', { text: 'Reply ' + i, from: 'Ответ ' + i, why: '' }); } await wait(p, 300);
      const full = await p.w(() => { const c = $('#card'), box = [...c.querySelectorAll('*')].find((e) => e.scrollHeight > e.clientHeight + 2 && /auto|scroll/.test(getComputedStyle(e).overflowY) && !e.matches('.tk-list')); return [Math.round(c.getBoundingClientRect().bottom), box ? box.className || box.id : '']; }); check('полный список: всё помещается, прокручиваются только фразы', full[0] < 720 && !full[1], full); await p.shot('reply-full');
      check('на диск не пишет', !(await p.w(() => JSON.stringify(localStorage))).includes('Reply'));
    },
    // Готовые ответы — без движка; не проснулся — talk.rs честно узнаёт, что перевода не будет.
    async said() {
      const p = await world({ wordsEn: true });
      check('знакомое — сразу', (await ask(p, 'Привет! Как дела?')).text === 'Hi! How are you?' && (await ask(p, 'Го ещё одну катку')).text === 'One more game');
      check('сказано по-английски — как есть', (await ask(p, 'Good luck!')).text === 'Good luck!');
      await p.route(/\/model\//, (r) => r.abort()); const no = await ask(p, 'Я построил ферму возле озера'); check('перевести нечем — так и отвечает', no.text === undefined && !!no.error, no);
    },
    async line() {
      const p = await world(), kind = (t) => p.w((x) => { const q = quickTry(x); return q ? q.kind + (q.src ? ':' + q.src : '') : ''; }, t);
      for (const t of ['ответ по-английски', 'по-английски', 'ответить по-английски', 'пиши по-английски', 'англійською', 'reply in english']) check(t, (await kind(t)) === 'reply', await kind(t));
      check('с текстом — просто перевод', (await kind('по-английски го ещё катку')) === 'tr:го ещё катку' && (await kind('как сказать по-английски договорились')) === 'tr:договорились', await kind('по-английски го ещё катку'));
      await p.w(() => quickFill('ответ по-английски')); await wait(p, 300); await p.w(() => quickRun()); await wait(p, 500); check('Enter: свернулась и слушает', (await p.w(() => S.mode)) === 'compact' && JSON.stringify(await calls(p, 'talk_start')) === '[{"page":false,"english":true}]', await calls(p, 'talk_start'));
      const q = await world({ wordsEn: false }); await q.w(() => quickFill('по-английски')); await wait(q, 300); await q.w(() => quickRun()); await wait(q, 500); check('не скачано — страница', (await q.w(() => S.page)) === 'talk' && !(await calls(q, 'talk_start')).length);
      await p.w(() => { S.tip = { kind: 'tr', src: 'Do you want to trade your knife with me?', out: 'Хочешь обменять свой нож?' }; notify('clip-tip', 'translate', 'Перевести на русский?', '', 7000, true); S.current = S.notices[0].id; S.page = null; setMode('open'); }); await wait(p, 600);
      check('под переводом — «Ответить»', !!(await p.$('#card [data-a="reply-go"]')) && /Ответить/.test(await card(p)), await card(p)); await p.shot('reply-tip');
      await p.click('#card [data-a="reply-go"]'); await wait(p, 500); check('нажал — слушает', (await calls(p, 'talk_start')).length === 2 && (await p.w(() => S.mode)) === 'compact');
      check('подсказка жучка ведёт на страницу', await p.w(() => { const h = HINTS.find((x) => x.id === 'reply'); return h.when() && !!h.run; }));
    },
    async lost() {
      // Файл переводчика пропал с диска: сказать об этом и дать кнопку, клавишу не отнимать.
      const p = await world(); await p.route('**/model/**', (r) => r.abort()); await p.w(() => { W.wordsEn = false; });
      const a = await ask(p, 'Построим дом'); check('ответ — ошибка', !!a.error && !a.text, a);
      await p.show('talk'); await start(p, { page: true, free: true }); await say(p, 'done', { text: 'Построим дом', why: 'words', error: a.error }); await wait(p, 300);
      check('на странице — что случилось и кнопка', /переводчик пропал с диска, скачай его ещё раз Ещё раз$/.test(await row(p)) && /Файл переводчика пропал с диска/.test(await card(p)), [await row(p), await card(p)]);
      check('клавиша осталась', !(await keys(p)).endsWith('-') && (await p.w(() => S.replyHot)) === true, await keys(p)); await p.shot('reply-lost');
      await p.click('[data-a="reply-get"]'); await p.w(() => { W.wordsEn = true; W.emit('words-en', { state: 'ready' }); }); await wait(p, 300); check('скачан — всё как было', /держи и говори/.test(await row(p)), await row(p));
    },
    // Язык чатов: что достаётся движку вместо «го ещё катку». Сам движок здесь — эхо.
    async slang() {
      const p = await world(), to = (t) => p.w((t) => toEnglish(t, async (lines, pair) => lines.map((l) => `${pair}:${l}`)), t);
      for (const [ru, en] of [['Го в кс вечером', 'Ruen:Давай сыграем в CS2 вечером'], ['Скинь скрин', 'Ruen:Отправь мне скриншот'], ['Они пофиксили баг', 'Ruen:Они исправили баг'], ['Спокойной ночи, до завтра!', 'Good night, see you tomorrow!'], ['щас', 'Just a second'],
        ['Дякую, зараз повернуся', "Thanks, I'll be right back"], ['Дуже дякую за допомогу', 'Uken:Дуже дякую за допомогу'], ["Я буду за п'ять хвилин", "Uken:Я буду за п'ять хвилин"], ['Меня зовут Андрей', 'Ruen:Меня зовут Andrey'], ['У меня лагает интернет', 'Ruen:Мой интернет лагает'], ['Минус два', 'Two down'], ['Всё нормально', 'Everything is fine']]) check(ru, (await to(ru)) === en, await to(ru));
      // По-украински — свой переводчик, свои слова чатов и свои готовые ответы. Узнаётся и без букв «і», «ї», «є».
      for (const [uk, en] of [['Го ще одну катку', 'One more game'], ['Мене викинуло з гри', 'Uken:Мене відключило від гри'], ['Прикрий мене', 'Cover me'], ['Дорого, давай за двадцять', 'Uken:Це занадто дорого, давай за двадцять'], ['Він читер, кидай репорт', "He's a cheater, report him"],
        ['У мене лагає інтернет', 'Uken:Мій інтернет повільний'], ['Граємо в доту сьогодні?', 'Uken:Граємо в Dota сьогодні?'], ['Зайди в діскорд', 'Uken:Зайди в Discord'], ['Гра закрилася сама', 'Uken:Ця гра закрилася сама'], ['Кинь скрін', 'Send me a screenshot'], ['Не чую тебе', "I can't hear you"]]) check(uk, (await to(uk)) === en, await to(uk));
      check('русское с украинским не путает', (await to('Ты где? Шкода Октавия во дворе')) === 'Where are you? Ruen:Шкода Октавия во дворе' && (await to('Кинь флешку')) === 'Throw a flash', await to('Ты где? Шкода Октавия во дворе'));
      check('каждое предложение само', (await to('Привет! Построим дом. Спасибо!')) === 'Hi! Ruen:Построим дом. Thanks!', await to('Привет! Построим дом. Спасибо!'));
    },
    // Настоящий движок: SAAR_MODEL — папка с файлами words-2 (и words-1), src/tr/bergamot.* скачивает сборка.
    ...(hasModel && fs.existsSync(path.join(process.env.SAAR_MODEL, 'model.ruen.intgemm.alphas.bin.gz')) ? { async engine() {
      const p = await world(); await start(p); await p.waitForFunction(() => W.notes.some((t) => /^words-en loaded ruen/.test(t)), null, { timeout: 20000 }); check('проснулся, пока говорят', true);
      const t0 = Date.now(), a = await ask(p, 'У меня лагает интернет, сейчас перезайду.'); check(`перевёл сам ПК за ${Date.now() - t0} мс`, /^My Internet is lagging/i.test(a.text) && Date.now() - t0 < 1500, a);
      const uk = await ask(p, "Я буду за п'ять хвилин"); check('украинский — своей моделью', /five minutes/.test(uk.text) && (await p.w(() => store.get('replyPair'))) === 'uken', uk);
      p.asked.length = 0; const line = await p.w(() => translate('Я построил дом у озера', false)); check('и обычный перевод на английский — без интернета', /house/.test(line[0]) && line[1] === 'en' && !p.asked.some((u) => /mymemory/.test(u)), [line, p.asked]);
      check('просьба другого окна', await p.w(() => new Promise((ok) => { __TAURI__.event.listen('words-said', (e) => { if (e.payload.id === 'x-2') ok(/bridge,.*road/i.test(String(e.payload.out))); }); W.emit('words-ask', { id: 'x-2', lines: ['Старый мост', 'Новая дорога'], to: 'en' }); })));
    } } : {}),
  };
};
