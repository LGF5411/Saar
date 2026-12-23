// Claude зовёт сам: программа Claude прислала уведомление или окно Claude в островке дописало ответ — жучок машет, рядом первые слова и «Открыть».
const APP = 'com.squirrel.AnthropicClaude.claude';
const toast = (id, title, body, more) => ({ id, claude: true, app: 'Claude', aumid: APP, title, body, logo: null, ...more });
const ONE = toast(7, 'Сделать островок Saar для ПК', 'Готово: проверил на двух Windows. Выпускать?'), TWO = toast(8, 'Собрать сайт', 'Страница открывается за секунду, осталось выбрать обложку.');
const FRIEND = { id: 9, claude: false, app: 'Telegram', aumid: 'Telegram.Desktop', title: 'Оля', body: 'ты где?', logo: null };
module.exports = ({ open, check }) => {
  const calls = (p, cmd) => p.w((c) => W.calls.filter((x) => x[0] === c).map((x) => x[1]), cmd);
  const send = async (p, m) => { await p.w((x) => W.emit('toast', { ...x, at: Date.now() }), m); await p.waitForTimeout(500); };
  const on = (more, world, opts) => open(world || {}, { saved: { callsOn: true, ...more }, ...opts });
  const dot = (p) => p.w(() => [$('#buddy').classList.contains('calls'), $('#buddy').dataset.calls].join());
  const face = (p) => p.text('#compact');
  return {
    async app() {
      const p = await on();
      check('Windows спросили только про Claude', JSON.stringify(await calls(p, 'toasts_enable')) === '[{"on":false,"claude":true}]', await calls(p, 'toasts_enable'));
      await send(p, ONE);
      check('в капсуле — чат и первые слова', /Сделать островок/.test(await face(p)) && /Готово: проверил/.test(await face(p)), await face(p));
      check('первым словам хватает места', await p.w(() => { const who = $('.c-who').getBoundingClientRect(), all = $('.c-label').getBoundingClientRect(); return all.right - who.right > 150; }));
      check('жучок машет, у него точка', (await dot(p)) === 'true,' && await p.w(() => /hello/.test($('#buddy').innerHTML)), await dot(p));
      check('рядом «Открыть»', /Открыть/.test(await p.text('#drop')) && await p.w(() => $('#drop').classList.contains('on')));
      check('карточка сама не раскрылась', (await p.w(() => S.mode)) === 'compact');
      await p.shot('calls-app', [90, 0, 580, 70]);
      await p.click('#drop button'); await p.waitForTimeout(300);
      check('«Открыть» ведёт в программу Claude', JSON.stringify(await calls(p, 'toast_open')) === JSON.stringify([{ aumid: APP }]), await calls(p, 'toast_open'));
      check('открыл — прочитано', (await dot(p)) === 'false,' && !/Сделать островок/.test(await face(p)) && !(await p.w(() => S.drop)), await face(p));
    },
    async bug() {
      const p = await on();
      await p.click('#buddy'); await p.waitForTimeout(200);
      check('жучок без зова открывает окно Claude', (await calls(p, 'mini_toggle')).length === 1 && !(await calls(p, 'toast_open')).length);
      await send(p, ONE); await send(p, TWO);
      check('зовут двое: число у жучка и «+1»', (await dot(p)) === 'true,2' && /\+1/.test(await face(p)), await face(p));
      await p.click('#buddy'); await p.waitForTimeout(300);
      check('жучок ведёт туда, откуда зовут', (await calls(p, 'toast_open')).length === 1 && (await calls(p, 'mini_toggle')).length === 1);
      check('программа открыта — прочитаны оба', (await dot(p)) === 'false,', await dot(p));
    },
    async wide() {
      const p = await on(), w = () => p.w(() => Math.round($('#island').getBoundingClientRect().width));
      await send(p, ONE); await p.waitForTimeout(400); const fresh = await w();
      await p.w(() => { S.notices[0].at -= 12e3; dropOff(); layout(); }); await p.waitForTimeout(900); const later = await w();
      check('свежий зов шире, потом капсула обычная', fresh > 400 && later < 330 && later > 300, [fresh, later]);
      check('точка у жучка остаётся', (await dot(p)) === 'true,');
      await p.shot('calls-later', [90, 0, 580, 70]);
    },
    async apart() {
      // Мессенджеры выключены — их не видно; включены — Claude всё равно идёт своей дорогой, а не в «Сообщения».
      const p = await on({ msgOn: true });
      check('Windows спросили и про Claude, и про остальных', JSON.stringify(await calls(p, 'toasts_enable')) === '[{"on":true,"claude":true}]');
      await send(p, FRIEND); await send(p, ONE);
      check('зов — у Claude, письмо — в сообщениях', (await p.w(() => [S.calls.length, S.msgs.length, S.msgs[0].app].join())) === '1,1,Telegram', await p.w(() => [S.calls.length, S.msgs.length].join()));
      await p.w(() => callsEnable(false)); await p.waitForTimeout(200);
      check('выключил — зовов нет', (await dot(p)) === 'false,' && !/Готово/.test(await face(p)));
      await send(p, TWO);
      check('дальше Claude — обычное сообщение', (await p.w(() => [S.calls.length, S.msgs.length].join())) === '0,2');
    },
    async seen() {
      const p = await on();
      await send(p, ONE); await send(p, TWO);
      await p.w(() => W.emit('toast-gone', [8])); await p.waitForTimeout(300);
      check('уведомление убрали — остался второй зов', (await dot(p)) === 'true,' && /Сделать островок/.test(await face(p)), await face(p));
      await p.w(() => W.emit('claude-done', { title: 'Рецепт', body: 'Сначала разогрей духовку.', asks: false })); await p.waitForTimeout(300);
      check('и зовёт своё окно', (await dot(p)) === 'true,2' && /Рецепт/.test(await face(p)), await face(p));
      await p.w(() => W.emit('claude-seen')); await p.waitForTimeout(300);
      check('вышел в программу Claude — её зовы прочитаны', (await p.w(() => S.calls.map((c) => c.from).join())) === 'mini');
      await p.w(() => W.emit('mini', { id: 'claude', title: 'Claude', full: false })); await p.waitForTimeout(300);
      check('открыл своё окно — и этот тоже', (await dot(p)) === 'false,' && !(await p.w(() => S.notices.some((n) => n.key === 'claude'))));
      await p.w(() => W.emit('claude-done', { title: 'Рецепт', body: 'Теперь тесто.', asks: false })); await p.waitForTimeout(300);
      check('окно открыто — звать незачем', (await dot(p)) === 'false,');
    },
    async mini() {
      const p = await on();
      await p.w(() => W.emit('claude-done', { title: 'Claude', body: 'Сначала разогрей духовку до 180°.\nПотом тесто.', asks: false })); await p.waitForTimeout(400);
      check('без названия чата — «Claude ответил»', /Claude ответил · Сначала разогрей/.test(await face(p)), await face(p));
      await p.click('#drop button'); await p.waitForTimeout(300);
      check('«Открыть» — своё окно', (await calls(p, 'mini_toggle')).map((x) => x.id).join() === 'claude' && !(await calls(p, 'toast_open')).length);
      const q = await on();
      await q.w(() => W.emit('claude-done', { title: '', body: '', asks: true })); await q.waitForTimeout(400);
      check('ждёт разрешения — так и сказано', /Claude спрашивает · ждёт твоего разрешения/.test(await face(q)), await face(q));
    },
    async hold() {
      const p = await on();
      await p.w(() => W.emit('game', { on: true, exe: 'cs2.exe', pid: 7 })); await p.waitForTimeout(400);
      await send(p, ONE); await send(p, TWO);
      check('в игре молчит', !(await p.w(() => S.drop)) && !(await p.w(() => S.notices.length)) && /claude call .* held=game/.test((await p.w(() => W.notes)).join('\n')));
      await p.w(() => W.emit('game', { on: false, exe: '' })); await p.waitForTimeout(1900);
      check('после игры — одной строкой', /Claude звал 2 раза за игру/.test(await face(p)), await face(p));
      check('и «Открыть» рядом', (await p.w(() => S.drop && S.drop.key)) === 'claude');
      await p.shot('calls-after-game', [90, 0, 580, 70]);
    },
    async card() {
      const p = await on();
      await send(p, ONE); await send(p, { ...TWO, body: 'Длинный ответ. '.repeat(60) }); await p.w(() => W.emit('claude-done', { title: 'Рецепт', body: 'Сначала разогрей духовку.', asks: false }));
      await p.w(() => openCard('test')); await p.waitForTimeout(900);
      check('первым — последний зов, ниже остальные', /^Рецепт/.test(await p.text('.call-row .grow')) && await p.w(() => document.querySelectorAll('.msgs .msg').length === 2), await p.text('.call-row'));
      check('видно, откуда', /окно Claude в островке · сейчас/.test(await p.text('.call-from')) && /программа Claude/.test(await p.text('.msgs')), await p.text('.call-from'));
      check('карточка помещается', await p.w(() => $('#card').getBoundingClientRect().height <= 708 && !$('.body.tall')));
      await p.shot('calls-card');
      await p.click('.msgs .msg'); await p.waitForTimeout(300);
      check('строка открывает свой чат', (await calls(p, 'toast_open')).length === 1 && (await p.w(() => S.calls.map((c) => c.from).join())) === 'mini');
      check('карточка свернулась', (await p.w(() => S.mode)) === 'compact');
      await p.w(() => openCard('test')); await p.waitForTimeout(500);
      await p.click('[data-a="call-read"]'); await p.waitForTimeout(300);
      check('«Прочитано» убирает зов', (await dot(p)) === 'false,' && !(await calls(p, 'mini_toggle')).length);
    },
    async offer() {
      const p = await open({}, { saved: {} });
      await p.w(() => W.emit('claude-writing')); await p.waitForTimeout(400);
      check('закрыл окно, а Claude пишет — «Позови»', /Claude ещё пишет/.test(await face(p)) && /Позови/.test(await p.text('#drop')), await face(p));
      await p.shot('calls-offer', [90, 0, 580, 70]);
      await p.click('#drop button'); await p.waitForTimeout(300);
      check('одно нажатие включает', JSON.stringify((await calls(p, 'toasts_enable')).pop()) === '{"on":false,"claude":true}' && /Позову ?когда Claude ответит/.test(await face(p)), await face(p));
      const q = await open({}, { saved: {} });
      await q.w(() => { W.emit('claude-writing'); dropOff(); S.toast = null; W.emit('claude-writing'); }); await q.waitForTimeout(200);
      check('дважды за день не предлагает', !(await q.w(() => S.drop)));
      await q.w(() => { store.set('callsAsked', ['2026-01-01', '2026-01-02']); W.emit('claude-writing'); }); await q.waitForTimeout(200);
      check('и не больше двух раз всего', !(await q.w(() => S.drop)));
    },
    async settings() {
      const p = await open({ toasts: 'denied' }, { saved: {} });
      const row = () => p.w(() => { const b = $('[data-a="calls-on"]'); return b ? b.closest('.set').innerText.replace(/\s+/g, ' ').trim() : ''; });
      await p.show('settings');
      check('понятно, что это', /Claude зовёт сам ?ответил или ждёт тебя/.test(await row()), await row());
      await p.click('[data-a="calls-on"]'); await p.waitForTimeout(300);
      check('Windows не пускает — сказано и есть кнопка', /Windows закрыла уведомления/.test(await row()) && /Параметры/.test(await row()), await row());
      await p.w(() => W.emit('toasts-access', 'allowed')); await p.waitForTimeout(300);
      check('пустила — включено', /включено · из уведомлений Windows беру только его/.test(await row()) && !/Параметры/.test(await row()), await row());
      await p.w(() => { S.msgOn = true; render(); }); check('при включённых сообщениях не обещает «только его»', /включено · в игре/.test(await row()), await row()); await p.w(() => { S.msgOn = false; render(); });
      await p.click('[data-a="calls-on"]'); await p.waitForTimeout(300);
      check('выключил — Saar больше не слушает', JSON.stringify((await calls(p, 'toasts_enable')).pop()) === '{"on":false,"claude":false}');
    },
    async hint() {
      const p = await open({}, { saved: {} });
      const first = () => p.w(() => { const h = HINTS.find((x) => !x.when || x.when()); return h && h.id; });
      check('Claude здесь не бывает — не подсказываем', (await first()) !== 'calls', await first());
      await p.w(() => { S.days = [{ date: '2026-12-22', apps: { Claude: 900 } }]; });
      check('бывает — подскажем', (await first()) === 'calls', await first());
      await p.w(() => HINTS.find((x) => x.id === 'calls').run()); await p.waitForTimeout(200);
      check('«Включить» включает, второй раз не подсказываем', (await first()) !== 'calls' && (await p.w(() => S.callsOn)));
    },
    async english() {
      const p = await on({}, {}, { file: 'en/index.html' });
      await send(p, toast(7, 'Claude', 'Done: checked on both Windows.'));
      check('английская капсула', /Claude replied · Done: checked/.test(await face(p)) && /Open/.test(await p.text('#drop')), await face(p));
      await p.w(() => W.emit('claude-done', { title: '', body: '', asks: true })); await p.waitForTimeout(300);
      check('и вопрос', !/[а-яё]/i.test(await face(p)), await face(p));
      await p.w(() => openCard('test')); await p.waitForTimeout(700);
      check('карточка без русских слов', !/[а-яё]/i.test(await p.text('.body')), await p.text('.body'));
      await p.shot('calls-english');
    },
  };
};
