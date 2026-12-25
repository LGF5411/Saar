// Диктовка: капсула слушает и показывает сказанное, текст печатает talk.rs; не вышло — островок говорит почему и что сделать.
const READY = { ready: true, have: 490944928 };
module.exports = ({ open, check }) => {
  const wait = (p, ms) => p.waitForTimeout(ms), card = (p) => p.text('#card'), cap = (p) => p.text('#compact');
  const world = (more, saved, opts) => open({ ears: READY, ...more }, { saved: { ny: false, coachOn: false, ...saved }, ...opts });
  const calls = (p, cmd) => p.w((c) => W.calls.filter((x) => x[0] === c).map((x) => x[1]), cmd);
  let n = 0;
  const say = (p, state, more) => p.w(([id, s, m]) => W.emit('talk', { id, state: s, ...m }), [n, state, more || {}]);
  // Новая диктовка: на странице (page), без рук (free) или пока держат клавишу.
  const start = async (p, more) => { n++; await say(p, 'on', { free: false, page: false, ...more }); await wait(p, 250); };
  // Микрофон не открылся: talk.rs не говорит «слушаю», сразу «не вышло».
  const deaf = async (p, why) => { n++; await say(p, 'off', { why }); await wait(p, 350); };
  const end = async (p, state, more) => { await say(p, 'write'); await say(p, state, more); await wait(p, 350); };
  const drop = (p) => p.w(() => (S.drop ? S.drop.acts.map((a) => a.label || a.text).join() : ''));
  // Середина кнопки, когда капля доехала до места: на занятой машине это дольше, чем обычно.
  const still = (p, css) => p.w(async (css) => {
    const at = () => { const e = $(css).getBoundingClientRect(); return [e.x + e.width / 2, e.y + e.height / 2]; };
    for (let was = at(), same = 0, n = 0; n < 100; n++) {
      await new Promise((go) => setTimeout(go, 40));
      const now = at(); same = now.every((v, i) => Math.abs(v - was[i]) < 0.2) ? same + 1 : 0; was = now;
      if (same >= 5) break;
    }
    return at();
  }, css);
  const said = (p) => p.w(() => S.said.map((s) => s.text + '|' + s.why).join('; '));
  return {
    async get() {
      const p = await world({ ears: { ready: false } }); await p.show('talk');
      check('не скачано: что даст и сколько весит', /Говори, а текст появится там, где курсор/.test(await card(p)) && /Скачать · 491 МБ/.test(await card(p)), await card(p));
      check('клавиша у Windows пока не занята', (await p.w(() => W.all.filter((x) => x[0] === 'talk_key').map((x) => x[1].key).join())) === '');
      await p.shot('talk-first');
      await p.click('[data-a="talk-get"]'); check('скачивается только по нажатию', (await calls(p, 'talk_get')).length === 1);
      await p.w(() => W.emit('ears', { state: 'get', have: 214e6 })); await wait(p, 200);
      check('видно, сколько скачано', /214 из 491 МБ/.test(await card(p)) && /Остановить/.test(await card(p)), await card(p));
      await p.click('[data-a="talk-hold"]'); await p.w(() => W.emit('ears', { state: 'stop' })); await wait(p, 200);
      check('остановил — докачает с этого места', (await calls(p, 'talk_hold')).length === 1 && /Докачать · осталось 277 МБ/.test(await card(p)), await card(p));
      await p.w(() => W.emit('ears', { state: 'error', error: 'нет интернета <1>' })); await wait(p, 200); check('не вышло — почему', /Не скачалось: нет интернета <1>/.test(await card(p)), await card(p));
      await p.w(() => W.emit('ears', { state: 'ready' })); await wait(p, 200);
      check('скачалось — страница готова, клавиша занята', /Держи Ctrl \+ Alt \+ D и говори/.test(await card(p)) && (await p.w(() => W.all.filter((x) => x[0] === 'talk_key').pop()[1].key)) === 'ctrl+alt+d', await card(p));
      const q = await world({ ears: { ready: false } }); await q.w(() => W.emit('ears', { state: 'ready' })); await wait(q, 300);
      check('скачалось в фоне — говорит тихо', /Диктовка готова/.test(await cap(q)) && (await q.w(() => S.mode)) === 'compact', await cap(q));
      const old = await world({ ears: { ready: false, able: false } }); await old.show('talk'); check('старый процессор: честно и без кнопки', /не хватает команд AVX2/.test(await card(old)) && !(await old.$('[data-a="talk-get"]')), await card(old));
    },
    async hold() {
      const p = await world(), w = () => p.w(() => Math.round($('#island').getBoundingClientRect().width));
      await start(p); check('держишь — слушает', /Слушаю · отпусти, и напечатаю/.test(await cap(p)), await cap(p));
      await wait(p, 700); const before = await w(); await p.shot('talk-listen', [130, 0, 500, 70]);
      await say(p, 'text', { text: 'Привет!' }); await wait(p, 900); const after = await w();
      check('сказанное видно, капсула шире', /Привет!/.test(await cap(p)) && before === 320 && after === 416, [before, after, await cap(p)]);
      const long = 'Встречаемся завтра в шесть у входа, я возьму билеты заранее, а ты захвати, пожалуйста, наушники и зарядку.';
      await say(p, 'text', { text: long }); await wait(p, 300);
      check('длинное: виден конец, край мягкий', await p.w(() => { const box = document.querySelector('.tk-now'), b = box.firstChild; return box.classList.contains('long') && Math.abs(b.getBoundingClientRect().right - box.getBoundingClientRect().right) < 2; }));
      check('слова не вылезают из капсулы', await p.w(() => $('.tk-now').getBoundingClientRect().right <= $('#island').getBoundingClientRect().right - 40)); await p.shot('talk-long', [130, 0, 500, 70]);
      await say(p, 'write'); await wait(p, 200); check('отпустил — пишет', /пишу/.test(await cap(p)), await cap(p));
      await say(p, 'done', { text: long, why: '' }); await wait(p, 400); check('напечатано', /Напечатано/.test(await cap(p)) && (await said(p)) === long + '|', [await cap(p), await said(p)]);
      await wait(p, 1500); check('и сразу уходит', !/Напечатано/.test(await cap(p)) && !(await p.w(() => S.talk)), await cap(p));
    },
    async free() {
      const p = await world(); await start(p); await say(p, 'free'); await wait(p, 200);
      check('без рук: как закончить', /нажми ещё раз, и закончу/.test(await cap(p)), await cap(p));
      await p.click('#compact .c-main'); check('нажал на островок — договорил, а не раскрыл', (await calls(p, 'talk_stop')).length === 1 && (await p.w(() => S.mode)) === 'compact');
      await end(p, 'off', { why: 'said', text: 'Одна фраза. Вторая.' }); check('напечатанное по ходу — тоже в списке', (await said(p)) === 'Одна фраза. Вторая.|' && /Напечатано/.test(await cap(p)), await said(p));
      const off = await world({}, { talkKey: '' }); await start(off, { free: true }); check('без клавиши — нажать на островок', !/ещё раз/.test(await cap(off)) && /нажми/.test(await cap(off)), await cap(off));
    },
    async why() {
      const p = await world(), at = async (why) => { await start(p); await end(p, 'done', { text: 'Перезапусти сервер', why }); return [await cap(p), await drop(p)]; };
      for (const [why, text] of [['moved', 'Окно сменилось'], ['admin', 'Сюда печатать нельзя'], ['desktop', 'Некуда печатать'], ['button', 'Некуда печатать'], ['field', 'Курсор не в поле'], ['keys', 'Клавиши зажаты']]) {
        const [face, acts] = await at(why); check(`${why}: почему и что делать`, face.includes(text) && /вставь Ctrl\+V/.test(face) && acts === 'Спросить Claude,В заметку', [face, acts]);
        // Капсула ещё тянется под слова: занятой машине мало полсекунды — мерить, когда ширина перестала меняться.
        await p.w(async () => { for (let last = -1, n = 0; n < 40; n++) { const now = $('#island').getBoundingClientRect().width; if (now === last) return; last = now; await new Promise((r) => setTimeout(r, 120)); } });
        const fits = await p.w(() => { const t = $('#compact .c-label'); return [t.scrollWidth, t.clientWidth]; }); check(`${why}: слова помещаются`, fits[0] <= fits[1] + 1, fits);
      }
      await p.shot('talk-why', [130, 0, 560, 70]);
      await p.click('#drop button:nth-child(2)'); await wait(p, 300); check('в заметку', (await p.w(() => S.notes.map((x) => x.text).join())) === 'Перезапусти сервер' && /В заметке/.test(await cap(p)), await cap(p));
      await at('moved'); await p.click('#drop button'); await wait(p, 200); check('Claude получает сказанное', JSON.stringify(await p.w(() => W.calls.filter((x) => /^mini_/.test(x[0])).pop())).includes(encodeURIComponent('Перезапусти сервер')) || /Перезапусти сервер/.test(JSON.stringify(await p.w(() => W.calls.filter((x) => /^mini_/.test(x[0])).pop()))), await p.w(() => W.calls.slice(-3)));
      const plain = await world({}, { tips: false }); await start(plain); await end(plain, 'done', { text: 'Да', why: 'moved' }); check('капля выключена — просто скажет', /вставь Ctrl\+V/.test(await cap(plain)) && !(await drop(plain)), await cap(plain));
    },
    async mic() {
      const p = await world(), off = async (why, more) => { await p.w(() => { dropOff(); S.toast = null; }); if (/lost|silence|error/.test(why)) { await start(p); await say(p, 'off', { why, ...more }); await wait(p, 350); } else await deaf(p, why); return cap(p); };
      check('выключен', /Микрофон выключен/.test(await off('muted')) && (await drop(p)) === 'Включить', await drop(p)); await p.shot('talk-muted', [130, 0, 560, 70]);
      await p.click('#drop button'); await p.mouse.move(740, 700); await wait(p, 300); check('включает по нажатию', (await calls(p, 'mic_toggle')).length === 1 && !/выключен/.test(await cap(p)), await cap(p));
      check('Windows не даёт', /Windows не даёт микрофон/.test(await off('denied')) && (await drop(p)) === 'Параметры'); await p.click('#drop button'); await wait(p, 100);
      check('открывает нужные «Параметры»', (await calls(p, 'launch_app')).pop().path === 'ms-settings:privacy-microphone');
      for (const [why, text] of [['none', 'Микрофон не найден'], ['busy', 'Микрофон занят другой программой'], ['lost', 'Микрофон отключился'], ['0x88890008', 'Микрофон не открылся (0x88890008)'], ['silence', 'Не расслышал']]) check(why, (await off(why)).includes(text), await cap(p));
      check('почему не ответило', /Распознавание не ответило: программа закрылась/.test(await off('error', { error: 'программа закрылась' })), await cap(p)); check('ничего не сказано — в списке пусто', (await said(p)) === '');
      const q = await world(); await q.w(() => setMode('hidden')); await wait(q, 400); await deaf(q, 'denied'); check('спрятан — покажется и скажет', (await q.w(() => S.mode)) === 'compact' && /Windows не даёт микрофон/.test(await cap(q)), await cap(q));
      await q.w(() => { dropOff(); S.toast = null; }); await wait(q, 1300); check('и спрячется снова', (await q.w(() => S.mode)) === 'hidden', await q.w(() => S.mode));
      // Каплю закрыли нажатием, курсор ушёл в другое окно, а страница об этом не узнала: новая капля говорит своё, а не имя кнопки под прежним местом курсора.
      const r = await world(); await deaf(r, 'muted'); const b = await still(r, '#drop button'); await r.w(() => W.emit('hit', true)); await r.mouse.move(b[0] - 3, b[1]); await r.mouse.move(...b); await wait(r, 200);
      check('навёл — капсула называет кнопку', /^Включить$/.test((await r.text('#compact')).trim()), await r.text('#compact')); await r.w(() => { W.emit('hit', false); dropOff(); S.toast = null; render(); }); await wait(r, 200);
      await deaf(r, 'muted'); check('курсора там уже нет — говорит, что случилось', /Микрофон выключен/.test(await cap(r)), await cap(r));
      await r.w(() => W.emit('hit', true)); await wait(r, 200); check('курсор и правда на кнопке — называет', /^Включить$/.test((await r.text('#compact')).trim()), await r.text('#compact'));
      await start(q); await say(q, 'write'); await start(q); n--; await say(q, 'off', { why: 'silence' }); n++; await wait(q, 200); check('прошлая фраза не перебивает новую', !!(await q.w(() => S.talk)) && !/Не расслышал/.test(await cap(q)), await cap(q));
    },
    async page() {
      const p = await world(); await p.show('talk'); check('клавиша и подсказка', /Держи Ctrl \+ Alt \+ D и говори/.test(await card(p)) && /только в памяти/.test(await card(p)), await card(p));
      await p.click('.tk-mic'); check('большая кнопка записывает сюда', JSON.stringify(await calls(p, 'talk_start')) === '[{"page":true}]');
      await start(p, { free: true, page: true }); check('слушает', /Слушаю, говори/.test(await card(p)) && /текст останется здесь/.test(await card(p)), await card(p));
      await say(p, 'text', { text: 'Купить молоко, хлеб <b>и</b> батарейки' }); await wait(p, 300); check('слова видно, чужая разметка — просто текст', (await p.text('.tk-text')) === 'Купить молоко, хлеб <b>и</b> батарейки', await p.text('.tk-text'));
      await p.shot('talk-page'); await p.click('.tk-mic'); check('ещё раз — закончить', (await calls(p, 'talk_stop')).length === 1);
      await end(p, 'done', { text: 'Купить молоко, хлеб <b>и</b> батарейки', why: 'page' });
      check('фраза в списке, жалоб нет', (await p.w(() => document.querySelectorAll('.tk-row').length)) === 1 && !/буфер/.test(await p.text('.tk-row')) && !(await p.w(() => S.talkBad)), await p.text('.tk-row'));
      await p.click('[data-a="talk-copy"]'); check('копирует', (await calls(p, 'copy_text')).pop().text === 'Купить молоко, хлеб <b>и</b> батарейки');
      await p.click('[data-a="talk-note"]'); await wait(p, 500); check('кладёт в заметку и показывает её', (await p.w(() => S.page)) === 'note' && (await p.w(() => S.notes[0].text)) === 'Купить молоко, хлеб <b>и</b> батарейки');
      await p.show('talk'); await start(p); await end(p, 'done', { text: 'Перезапусти', why: 'admin' }); check('администратор: объясняет подробно', /запущена от администратора/.test(await card(p)) && /Ctrl\+V/.test(await card(p)), await card(p));
      await deaf(p, 'muted'); check('микрофон выключен — кнопка тут же', !!(await p.$('.tk-hero [data-a="talk-fix"]')) && /Микрофон выключен/.test(await card(p)));
      for (let i = 0; i < 24; i++) { n++; await say(p, 'done', { text: 'Фраза ' + i, why: '' }); } await wait(p, 300); check('помнит двадцать, список прокручивается', (await p.w(() => S.said.length)) === 20 && await p.w(() => $('.tk-list').scrollHeight > $('.tk-list').clientHeight));
      check('карточка не выше окна', await p.w(() => $('#card').getBoundingClientRect().bottom < 720)); check('на диск не пишет', !(await p.w(() => JSON.stringify(localStorage))).includes('Фраза'));
      await p.click('[data-a="talk-remove"]'); check('сначала переспрашивает', !(await calls(p, 'talk_remove')).length && /Точно удалить/.test(await card(p)));
      await p.w(() => { W.ears = { ready: false, have: 0 }; }); await p.click('[data-a="talk-remove"]'); await wait(p, 400); check('удалил — снова «Скачать», клавиша свободна', (await calls(p, 'talk_remove')).length === 1 && /Скачать · 491 МБ/.test(await card(p)) && (await p.w(() => W.all.filter((x) => x[0] === 'talk_key').pop()[1].key)) === '', await card(p));
    },
    async keys() {
      const p = await world(), key = () => p.w(() => W.all.filter((x) => x[0] === 'talk_key').pop()[1].key); await p.show('talk'); check('с запуска', (await key()) === 'ctrl+alt+d');
      await p.click('[data-a="talk-key"][data-v="f8"]'); await wait(p, 200); check('F8', (await key()) === 'f8' && /Держи F8 и говори/.test(await card(p)) && (await p.w(() => store.get('talkKey'))) === 'f8', await card(p));
      await p.click('[data-a="talk-key"][data-v=""]'); await wait(p, 200); check('без клавиши', (await key()) === '' && /Нажми и говори/.test(await card(p)) && /с «Главной»/.test(await card(p)), await card(p));
      const busy = await world({ taken: true }); await busy.show('talk'); check('занята — так и сказано', /занята другой программой/.test(await card(busy)), await card(busy)); await busy.show('settings'); check('и в «Настройках»', /клавиша занята другой программой/.test(await card(busy)));
    },
    async foot() {
      const p = await world(); await p.show('note'); const foot = () => p.text('.tk-foot');
      await start(p); check('на другой странице — внизу', (await foot()) === 'Слушаю…' && (await p.w(() => S.page)) === 'note', await foot());
      await say(p, 'text', { text: 'Добрый день! Высылаю договор' }); await wait(p, 200); check('слова там же', (await foot()) === 'Добрый день! Высылаю договор', await foot());
      await end(p, 'done', { text: 'Добрый день! Высылаю договор', why: '' }); check('напечатано — внизу пусто', (await foot()) === null);
      await deaf(p, 'muted'); check('не вышло — почему и кнопка', /Микрофон выключен/.test(await foot()) && !!(await p.$('.tk-foot [data-a="talk-fix"]')), await foot()); await p.click('.tk-foot [data-a="talk-fix"]'); await wait(p, 200); check('кнопка работает', (await calls(p, 'mic_toggle')).length === 1 && (await foot()) === null);
      await start(p); await end(p, 'done', { text: 'Да', why: 'admin' }); check('в буфере', /Сюда печатать нельзя · вставь Ctrl\+V/.test(await foot()), await foot()); await p.w(() => { S.talkBad.until = 0; }); await wait(p, 1300); check('потом уходит сама', (await foot()) === null, await foot());
    },
    async game() {
      const p = await world({}, { gameOn: true }); await p.w(() => { S.game = { exe: 'cs2.exe' }; talkEvent({ id: 900, state: 'on' }); }); check('в игре говорит строка', /слушаю/.test(await p.w(() => talkBar())), await p.w(() => talkBar()));
      await p.w(() => talkEvent({ id: 900, state: 'done', text: 'Я на B', why: 'game' })); check('и где текст', /в буфере, Ctrl\+V/.test(await p.w(() => talkBar())) && !(await drop(p)), await p.w(() => talkBar()));
      await p.w(() => talkEvent({ id: 901, state: 'off', why: 'denied' })); check('микрофон не открылся — тоже в строке', /микрофона нет/.test(await p.w(() => talkBar())), await p.w(() => talkBar()));
    },
    async ask() {
      const p = await world(), type = async (t) => { await p.w((x) => quickFill(x), t); await wait(p, 300); return p.w(() => (S.quick ? S.quick.kind + ':' + S.quick.text : '')); };
      for (const t of ['диктовка', 'голосом', 'печатать голосом', 'диктуй', 'dictation']) check(t, /^talk:Диктовка: говори/.test(await type(t)), await type(t));
      check('обычные слова — не диктовка', !/^talk/.test(await type('голосование')) && !/^talk/.test(await type('диктовка урок 5')));
      await type('диктовка'); await p.w(() => quickRun()); await wait(p, 500); check('Enter: карточка сворачивается, слушает без рук', (await p.w(() => S.mode)) === 'compact' && JSON.stringify(await calls(p, 'talk_start')) === '[{"page":false}]', await calls(p, 'talk_start'));
      const q = await world({ ears: { ready: false } }); await q.w(() => quickFill('диктовка')); await wait(q, 300); await q.w(() => quickRun()); await wait(q, 500); check('не скачано — откроет страницу', (await q.w(() => S.page)) === 'talk' && !(await calls(q, 'talk_start')).length);
      const ex = await world(); await ex.w(() => quickFill('напомни в 18:00 позвонить')); await wait(ex, 300); check('подсказка «Попробовать» ставит пример в строку', (await ex.w(() => $('#ask').value)) === 'напомни в 18:00 позвонить');
    },
    async home() {
      const p = await world({}, { md: { id: 'work', how: 'hand', at: Date.now() }, mdOn: true }); await p.show('home'); check('плитка в «Работе»', /Диктовка Сказать, не печатать или держи Ctrl \+ Alt \+ D/.test(await card(p)), await card(p)); await p.shot('talk-home');
      await p.click('[data-a="talk-go"]'); await wait(p, 500); check('нажал — свернулась и слушает', (await p.w(() => S.mode)) === 'compact' && (await calls(p, 'talk_start')).length === 1);
      const q = await world({ ears: { ready: false } }, { md: { id: 'work', how: 'hand', at: Date.now() }, mdOn: true }); await q.show('home'); check('не скачано — ведёт на страницу', /Диктовка Печатать голосом без интернета/.test(await card(q)), await card(q)); await q.click('[data-a="page"][data-v="talk"]'); await wait(q, 300); check('страница', (await q.w(() => S.page)) === 'talk');
      check('подсказка — только пока не скачано', (await q.w(() => HINTS.find((h) => h.id === 'talk').when())) === true && (await p.w(() => HINTS.find((h) => h.id === 'talk').when())) === false);
      await p.show('settings'); check('строка в «Настройках»', /Диктовка: говоришь, а текст появляется там, где курсор/.test(await card(p)));
    },
    async film() {
      const p = await world(); await p.w(() => W.emit('unseen', true)); await wait(p, 200); await start(p); const peeks = async () => JSON.stringify(await calls(p, 'peek'));
      check('фильм на весь экран — «Слушаю» видно поверх него', (await peeks()) === '[{"on":true}]' && /Слушаю/.test(await cap(p)), await peeks());
      await p.w(() => W.emit('unseen', false)); await end(p, 'done', { text: 'Да', why: 'field' }); await wait(p, 1500);
      check('пока не прочли, что делать, — не уходит', (await peeks()) === '[{"on":true}]' && /Курсор не в поле/.test(await cap(p)), await cap(p));
      await p.w(() => { S.drop.until = S.toast.until = Date.now() - 1; }); await wait(p, 1500);
      check('и прячется снова', (await peeks()) === '[{"on":true},{"on":false}]', await peeks());
    },
    async life() {
      const p = await world(); await p.w(() => setMode('hidden')); await start(p); check('спрятанный островок показывается, пока слушает', (await p.w(() => S.mode)) === 'compact' && /Слушаю/.test(await cap(p)));
      await end(p, 'done', { text: 'Да', why: '' }); await wait(p, 2600); check('и прячется снова', (await p.w(() => S.mode)) === 'hidden', await p.w(() => S.mode));
      await p.w(() => setMode('compact')); await start(p); const first = n; await say(p, 'write'); await start(p);
      await p.w((id) => W.emit('talk', { id, state: 'text', text: 'старое' }), first); await wait(p, 200); check('прошлая фраза новую не трогает', /Слушаю/.test(await cap(p)) && !/старое/.test(await cap(p)), await cap(p));
      await p.w((id) => W.emit('talk', { id, state: 'done', text: 'Первая', why: '' }), first); await wait(p, 200); check('дописалась — в список, а капсула слушает дальше', (await said(p)).startsWith('Первая|') && /Слушаю/.test(await cap(p)), await cap(p));
      await p.w(() => offer('copy', [{ id: 'x', label: 'x', text: 'x', run() {} }], { ic: 'copy', html: 'Скопировано' })); check('пока слушает — чужих капель нет', !(await drop(p)));
      const m = await world(); await m.w(() => W.emit('media', { title: 'Midnight City', artist: 'M83', playing: true, pos: 10, dur: 240 })); await wait(m, 400); await start(m); check('музыка уступает и ждёт кружком', /Слушаю/.test(await cap(m))); await end(m, 'done', { text: 'Да', why: '' }); await wait(m, 1700); check('потом снова музыка', /Midnight City/.test(await cap(m)), await cap(m));
      await m.w(() => W.emit('level', 0.8)); check('волна капсулы не ломается', await m.w(() => D.level === 0.8));
    },
  };
};
