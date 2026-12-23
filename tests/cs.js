// Матчи CS2: свернул игру — счёт в капсуле, раунд начинается — островок зовёт; что рассказала игра, считает cs.rs (его проверяет cargo test).
const M = (at, map, own, foe, kills, deaths, more) => ({ at, secs: 2100, map, mode: 'competitive', own, foe, kills, assists: 4, deaths, mvps: 2, rounds: '', ...more });
const DAY = 864e5, NOW = Date.now();
// Двадцать три матча, последний — вчера: победы, поражения, одна ничья.
const PAST = Array.from({ length: 23 }, (_, i) => M(NOW - (23 - i) * DAY, ['de_mirage', 'de_dust2', 'de_inferno', 'de_mirage'][i % 4], i % 5 === 4 ? 12 : i % 3 === 1 ? 7 + i % 4 : 13, i % 5 === 4 ? 12 : i % 3 === 1 ? 13 : 4 + i % 7, 14 + i % 9, 12 + i % 5));
PAST[22] = M(NOW - DAY, 'de_mirage', 13, 10, 21, 15, { rounds: '++-+-++--+-+' + '-++-+--++-+', mvps: 3 });
// Матч посреди закупки: 4:3, восьмой раунд.
const LIVE = { on: true, front: true, stage: 'live', step: 'freeze', freeze: 15, m: M(NOW, 'de_mirage', 4, 3, 6, 4, { secs: 720, rounds: '+-++--+' }) };
const ON = { found: true, on: true };
module.exports = ({ open, check }) => {
  const wait = (p, ms) => p.waitForTimeout(ms), card = (p) => p.text('#card'), cap = (p) => p.text('#compact');
  const world = (cs, saved, more, opts) => open({ cs, ...more }, { saved: { nyOn: false, coachOn: false, ...saved }, ...opts });
  const calls = (p, cmd) => p.w((c) => W.calls.filter((x) => x[0] === c).map((x) => x[1]), cmd);
  // Что прислала игра: событие и новое состояние матча.
  const send = async (p, more, ...events) => { await p.w(([play, events]) => W.emit('cs', { play, events }), [{ ...LIVE, ...more, m: { ...LIVE.m, ...(more || {}).m } }, events]); await wait(p, 350); };
  const drop = (p) => p.w(() => (S.drop ? [S.drop.key, ...S.drop.acts.map((a) => a.text || a.label)].join() : ''));
  return {
    async join() {
      const no = await world({}); await no.show('game');
      check('игры нет — строки «Матчи CS2» нет', !/Матчи CS2/.test(await card(no)));
      await no.show('cs'); check('игры нет: сказано и без «Подключить»', /на этом ПК не нашёл/.test(await card(no)) && !(await no.$('[data-a="cs-on"]')), await card(no));
      await no.w(() => { W.cs = { found: true }; }); await no.click('[data-a="cs-look"]'); await wait(no, 300);
      check('поставил игру, поискал ещё раз — можно подключить', !!(await no.$('[data-a="cs-on"]')), await card(no));
      const p = await world({ found: true }); await p.show('game');
      check('в «Игре» — строка с «подключить»', /Матчи CS2 подключить/.test(await card(p)), await card(p));
      await p.click('[data-a="page"][data-v="cs"]'); await wait(p, 800); await p.shot('cs-join');
      check('сразу видно, что даст, и чего не будет', /Зову к началу раунда/.test(await card(p)) && /способ самой Valve/.test(await card(p)) && /Урон и попадания в голову CS2 никому не рассказывает/.test(await card(p)), await card(p));
      await p.w(() => { W.csBad = 'game'; }); await p.click('[data-a="cs-on"]'); await wait(p, 300);
      check('папки нет — почему', /Папку игры не нашёл/.test(await card(p)) && !!(await p.$('[data-a="cs-on"]')), await card(p));
      await p.w(() => { W.csBad = 'нет доступа к папке'; }); await p.click('[data-a="cs-on"]'); await wait(p, 300);
      check('другая ошибка видна как есть', /нет доступа к папке/.test(await card(p)), await card(p));
      await p.w(() => { W.csBad = ''; W.csRuns = true; }); await p.click('[data-a="cs-on"]'); await wait(p, 300);
      check('подключил при запущенной игре — попросит перезапустить', /Перезапусти CS2/.test(await card(p)) && !/не нашёл/.test(await card(p)), await card(p));
      await p.shot('cs-restart');
    },
    async wait() {
      const p = await world(ON); await p.show('cs');
      check('подключена, матча нет', /Жду матч/.test(await card(p)) && /Сыгранные матчи появятся здесь/.test(await card(p)), await card(p));
      check('в капсуле ничего не прибавилось', await p.w(() => !stack().some((x) => x.kind === 'cs')));
      await p.shot('cs-wait');
      await p.w(() => setMode('compact')); await p.w(() => W.emit('cs', { play: { on: false, front: false, stage: 'live', step: '', freeze: 0, m: {} }, events: ['left'] })); await wait(p, 200);
      check('игра закрылась — тихо', !(await drop(p)) && (await p.w(() => S.mode)) === 'compact');
    },
    async away() {
      const p = await world(ON); await send(p, {}, 'map');
      check('игра перед глазами — островок молчит', !(await drop(p)) && await p.w(() => !stack().some((x) => x.kind === 'cs')), await drop(p));
      await send(p, { front: false, step: 'live' }); await wait(p, 900);
      check('свернул — в капсуле карта, раунд и счёт', /Mirage · раунд 8 4:3/.test(await cap(p)), await cap(p));
      check('и ширина по ним', await p.w(() => Math.round($('#island').getBoundingClientRect().width)) === 316, await p.w(() => $('#island').getBoundingClientRect().width));
      await p.shot('cs-away', [130, 0, 500, 70]);
      await p.click('#compact'); await wait(p, 800);
      check('нажал — страница матча', /Mirage · раунд 8/.test(await card(p)) && /6 убийств/.test(await card(p)) && !!(await p.$('[data-a="cs-open"]')), await card(p)); await p.shot('cs-live');
      await p.click('[data-a="cs-open"]'); await wait(p, 500);
      check('«Открыть CS2» — в игру, карточка свёрнута', (await calls(p, 'cs_open')).length === 1 && (await p.w(() => S.mode)) === 'compact');
      await send(p, { front: true, step: 'live' }); check('в игре — снова ничего', await p.w(() => !stack().some((x) => x.kind === 'cs')), await cap(p));
      for (const [more, want] of [[{ stage: 'warmup', step: '' }, 'разминка'], [{ stage: 'break', step: '' }, 'перерыв'], [{ step: 'over' }, 'раунд окончен']]) {
        await send(p, { front: false, ...more }); check(want, (await cap(p)).includes(`Mirage · ${want}`), await cap(p));
      }
    },
    async call() {
      const p = await world(ON); await send(p, { front: false, step: 'over' }); await wait(p, 600);
      await send(p, { front: false }, 'round'); await wait(p, 700);
      check('раунд начинается — зовёт', /Раунд 8 начинается · 4:3/.test(await cap(p)) && (await drop(p)) === 'cs,Открыть', [await cap(p), await drop(p)]);
      check('карточка сама не раскрылась', (await p.w(() => S.mode)) === 'compact'); await p.shot('cs-call', [130, 0, 500, 70]);
      const ring = () => p.w(() => parseFloat($('#ring rect').style.strokeDasharray)); await wait(p, 600); const early = await ring(); await wait(p, 2100); const later = await ring();
      check('по кольцу видно, сколько закупки прошло', early > 3 && later > early + 8 && later < 60 && (await p.w(() => $('#island').dataset.kind)) === 'cs', [early, later]);
      check('жучок удивлён', (await p.w(() => bugMood())) === 'surprised');
      await send(p, { front: false, step: 'live' }, 'go');
      check('раунд пошёл — говорит и это', /Раунд 8 уже идёт · 4:3/.test(await cap(p)), await cap(p));
      await p.w(() => { S.drop.until = S.toast.until = Date.now() - 1; }); await wait(p, 1300);
      check('и уходит, счёт остаётся', !(await drop(p)) && /Mirage · раунд 8/.test(await cap(p)), await cap(p));
      await send(p, { front: false, m: { own: 5, rounds: '+-++--++' } }, 'round'); await p.click('#drop button'); await wait(p, 300);
      check('«Открыть» — в игру', (await calls(p, 'cs_open')).length === 1 && !(await drop(p)));
      await send(p, { front: false, m: { own: 6 } }, 'round'); await send(p, { front: true, step: 'freeze', m: { own: 6 } });
      check('вернулся сам — зов убран', !(await drop(p)) && !/начинается/.test(await cap(p)), await cap(p));
      // Матч кончился — для программы он больше не идёт (on: false), и это сообщение последнее.
      await send(p, { front: false, m: { own: 12, foe: 9 } }, 'round'); await send(p, { on: false, front: false, stage: 'over', step: '', m: { own: 13, foe: 9 } }, 'done');
      check('матч окончен', /Матч окончен 13:9 · победа/.test(await cap(p)) && (await drop(p)) === 'cs,Открыть', await cap(p));
      await send(p, { on: false, front: false, stage: 'over', step: '', m: { own: 13, foe: 9 } }, 'left'); check('вышла в меню — итог ещё на месте', /Матч окончен 13:9/.test(await cap(p)), await cap(p));
      await p.w(() => { W.csLost = true; }); await p.click('#drop button'); await wait(p, 300); check('окна уже нет — честно', /Окно CS2 не нашёл/.test(await cap(p)), await cap(p));
      const q = await world(ON); await send(q, { front: false, stage: 'warmup', step: '', m: { own: 0, foe: 0 } }, 'map'); check('карта загрузилась', /Mirage загрузилась · разминка/.test(await cap(q)), await cap(q));
    },
    async off() {
      const p = await world(ON, { csCall: false }); await send(p, { front: false }, 'round');
      check('звать выключено — только счёт', !(await drop(p)) && /Mirage · раунд 8/.test(await cap(p)), await cap(p));
      const q = await world(ON); await q.w(() => W.emit('game', { on: true, exe: 'dota2.exe', name: 'Dota 2' })); await wait(q, 300); await send(q, { front: false }, 'round');
      check('в другой игре молчит', !(await drop(q)), await drop(q));
      await q.w(() => W.emit('game', { on: false })); await wait(q, 300);
      check('вышел из неё — счёт на месте', /Mirage/.test(await cap(q)), await cap(q));
    },
    async hidden() {
      const p = await world(ON); await p.w(() => setMode('hidden')); await wait(p, 300); await send(p, { front: false }, 'round');
      check('спрятанный показался и зовёт', (await p.w(() => S.mode)) === 'compact' && (await drop(p)) === 'cs,Открыть', await drop(p));
      await p.w(() => { S.drop.until = S.toast.until = Date.now() - 1; }); await wait(p, 1400);
      check('и спрятался снова', (await p.w(() => S.mode)) === 'hidden', await p.w(() => S.mode));
      const q = await world(ON); await q.w(() => setMode('hidden')); await send(q, { front: false }, 'round'); await q.w(() => setMode('open')); await wait(q, 400);
      await q.w(() => setMode('compact')); await wait(q, 1300); check('раскрыл сам — потом снова спрятан: так было', (await q.w(() => S.mode)) === 'hidden', await q.w(() => S.mode));
    },
    async film() {
      const p = await world(ON); await p.w(() => W.emit('unseen', true)); await wait(p, 200); await send(p, { front: false }, 'round');
      check('фильм на весь экран — показывается поверх', JSON.stringify(await calls(p, 'peek')) === '[{"on":true}]' && (await drop(p)) === 'cs,Открыть', await calls(p, 'peek'));
      await p.w(() => W.emit('unseen', false)); await p.w(() => { S.drop.until = S.toast.until = Date.now() - 1; }); await wait(p, 1400);
      check('договорил — уходит', JSON.stringify(await calls(p, 'peek')) === '[{"on":true},{"on":false}]', await calls(p, 'peek'));
    },
    async open() {
      const p = await world(ON); await p.show('calc'); await p.show('weather'); await send(p, { front: false }, 'round');
      check('открыта другая страница — зов внизу карточки', /Раунд 8 начинается · 4:3/.test(await p.text('#card')) && !!(await p.$('.tk-foot [data-a="cs-open"]')), await p.text('#card')); await p.shot('cs-foot');
      await send(p, { front: false, step: 'live' }, 'go'); check('пошёл — там же', /Раунд 8 уже идёт/.test(await card(p)), await card(p));
      await p.click('.tk-foot [data-a="cs-open"]'); await wait(p, 400); check('«Открыть» сворачивает карточку', (await calls(p, 'cs_open')).length === 1 && (await p.w(() => S.mode)) === 'compact');
      const q = await world(ON); await q.w(() => W.emit('mini', { id: 'claude', title: 'Claude', full: false })); await wait(q, 400); await send(q, { front: false }, 'round'); await wait(q, 500);
      check('с открытым мини-окном зовёт так же', /Раунд 8 начинается · 4:3/.test(await cap(q)) && (await q.text('#drop')) === 'Открыть', [await q.text('#drop'), await cap(q)]); await q.shot('cs-mini', [60, 0, 640, 70]);
    },
    async past() {
      const p = await world({ ...ON, matches: PAST }); await p.show('cs');
      check('сводка по последним двадцати', /Последние 20 матчей/.test(await card(p)) && (await p.$$('.cs-bar')).length === 20, await card(p));
      const want = await p.w((all) => { const l = all.slice(-20), s = (k) => l.reduce((v, m) => v + m[k], 0); return [l.filter((m) => m.own > m.foe).length, (s('kills') / s('deaths')).toFixed(2).replace('.', ','), (s('kills') / 20).toFixed(1).replace('.', ',')]; }, PAST);
      check('побед, убийств на смерть и за матч — верно', new RegExp(`${want[0]} побед.* · ${want[0] * 5} %`).test(await card(p)) && (await card(p)).includes(want[1]) && (await card(p)).includes(want[2]), [want, await card(p)]);
      check('последний матч подробно', /Mirage 13:10, победа/.test(await card(p)) && /21 убийство/.test(await card(p)) && (await p.$$('.cs-rounds i')).length === 23, await card(p));
      check('смена сторон отделена', await p.w(() => [...document.querySelectorAll('.cs-rounds i')].map((x, i) => (x.classList.contains('turn') ? i : '')).join('')) === '12');
      check('лучшая карта есть', /Лучшая карта/.test(await card(p)) && !/нужно три матча/.test(await card(p)), await card(p)); await p.shot('cs-past');
      await p.click('.cs-bar:nth-child(3)'); await wait(p, 300); const third = PAST[5];
      check('нажал столбик — тот матч', (await card(p)).includes(`${third.own}:${third.foe}`) && await p.w(() => document.querySelectorAll('.cs-bar')[2].classList.contains('on')), await card(p));
      await p.click('.cs-bar:last-child'); await wait(p, 200); await p.click('[data-a="cs-ask"]'); await wait(p, 300);
      const ask = JSON.stringify(await p.w(() => W.all.filter((x) => /mini|claude/.test(x[0]))));
      check('Claude получает только цифры матча', /Разбери мой матч в CS2/.test(decodeURIComponent(ask.replace(/\+/g, ' '))) && /13:10/.test(decodeURIComponent(ask)), ask);
      const one = await world({ ...ON, matches: PAST.slice(-1) }); await one.show('cs'); check('один матч — без столбиков', /Последний матч/.test(await card(one)) && !(await one.$('.cs-bar')) && /нужно три матча/.test(await card(one)), await card(one)); await one.shot('cs-one');
    },
    async sets() {
      const p = await world({ ...ON, matches: PAST.slice(-3) }); await p.show('cs');
      await p.click('[data-a="cs-call"]'); await wait(p, 200); check('выключил зов — звука не предлагаю', !(await p.$('[data-a="cs-sound"]')) && await p.w(() => store.get('csCall')) === false);
      await p.click('[data-a="cs-call"]'); await wait(p, 200); await p.click('[data-a="cs-sound"]'); await wait(p, 200); check('звук включается', await p.w(() => store.get('csSound')) === true);
      await p.click('[data-a="cs-clear"]'); await wait(p, 200); check('стереть — со второго нажатия', /Стереть все матчи\?/.test(await card(p)) && !(await calls(p, 'cs_forget')).length, await card(p));
      await p.click('[data-a="cs-clear"]'); await wait(p, 300); check('стёрто', (await calls(p, 'cs_forget')).length === 1 && /Сыгранные матчи появятся/.test(await card(p)), await card(p));
      await p.click('[data-a="cs-off"]'); await wait(p, 200); check('отключить — тоже спросит', /Убрать файл из игры\?/.test(await card(p)) && !(await calls(p, 'cs_off')).length, await card(p));
      await wait(p, 4200); check('не подтвердил — вопрос ушёл', !/Убрать файл из игры\?/.test(await card(p)));
      await p.click('[data-a="cs-off"]'); await p.click('[data-a="cs-off"]'); await wait(p, 300); check('отключено', (await calls(p, 'cs_off')).length === 1 && !!(await p.$('[data-a="cs-on"]')), await card(p));
      // Матчей много, страница длинная: «Отключить» внизу, а «Подключить» снова вверху.
      const long = await world({ ...ON, matches: PAST }); await long.show('cs');
      const down = await long.w(() => { const body = $('#card .body'); body.scrollTop = 9999; return body.scrollTop; });
      await long.click('[data-a="cs-off"]'); await long.click('[data-a="cs-off"]'); await wait(long, 300);
      const top = await long.w(() => $('#card .body').scrollTop); check('отключил — видно начало страницы', down > 40 && top === 0 && !!(await long.$('[data-a="cs-on"]')), [down, top]); await long.shot('cs-off');
    },
    async home() {
      const p = await world({ ...ON, matches: PAST }); await p.show('home');
      check('плитка в режиме «Игра»', /Матчи CS2 Mirage 13:10/.test(await card(p)), await card(p)); await p.shot('cs-home');
      await p.click('[data-a="page"][data-v="cs"]'); await wait(p, 700); check('ведёт на страницу', /Последние 20/.test(await card(p)));
      const none = await world({}); await none.show('home'); check('нет игры — плитки нет', !/CS2/.test(await card(none)), await card(none));
      const q = await world({ ...ON, matches: PAST }); check('«матчи» в строке', await q.w(() => [csQuick('матчи'), csQuick('история матчей'), csQuick('cs2 матчи'), csQuick('кс 2 матчи'), csQuick('match history')].every(Boolean) && !csQuick('матч') && !csQuick('матчи зенита')));
      const run = await world({ ...ON, matches: PAST }); await run.show('home'); await run.fill('#ask', 'матчи'); await wait(run, 300); await run.press('#ask', 'Enter'); await wait(run, 700);
      check('Enter открывает матчи', /Последние 20/.test(await card(run)), await card(run));
    },
    async english() {
      // Ни одного русского слова и ничего за краем: до подключения, посреди матча, зов, история.
      const en = (cs, saved, more) => world(cs, saved, { region: { country: 'US', hours12: true }, ...more }, { file: 'en/index.html' });
      const bad = (p) => p.w(() => { const r = $('#card').getBoundingClientRect(), RU = /[А-Яа-яЁё]/, out = [];
        document.querySelectorAll('body *').forEach((e) => { for (const n of e.childNodes) if (n.nodeType === 3 && RU.test(n.data) && !e.closest('script,style')) out.push(n.data.trim());
          for (const a of ['title', 'aria-label']) if (RU.test(e.getAttribute(a) || '')) out.push(e.getAttribute(a)); });
        if (S.mode === 'open') $('#card').querySelectorAll('*').forEach((e) => { const q = e.getBoundingClientRect(); if (q.width && q.right > r.right + 1) out.push('за краем: ' + e.className); });
        return [...new Set(out)]; });
      const p = await en({ found: true }); await p.show('cs'); check('до подключения', !(await bad(p)).length, await bad(p)); await p.shot('cs-en-join');
      await p.w(() => { W.csBad = 'game'; }); await p.click('[data-a="cs-on"]'); await wait(p, 300); check('не нашёл папку', !(await bad(p)).length && /folder/.test(await card(p)), await bad(p));
      const q = await en({ ...ON, matches: PAST }); await q.show('cs'); check('история', !(await bad(q)).length && /Last 20 matches/.test(await card(q)) && /12 wins · 60\s?%/.test(await card(q)), [await bad(q), await card(q)]); await q.shot('cs-en-past');
      await q.w(() => setMode('compact')); await send(q, { front: false }, 'round'); await wait(q, 300); check('зов', !(await bad(q)).length && /Round 8 is starting · 4:3/.test(await cap(q)) && (await q.text('#drop')) === 'Open', [await bad(q), await cap(q)]);
      await q.w(() => setMode('open')); await wait(q, 700); check('матч идёт', !(await bad(q)).length && /Mirage · round 8/.test(await card(q)), [await bad(q), await card(q)]);
      check('строка понимает английский', await q.w(() => !!csQuick('matches') && !!csQuick('cs2 matches') && !!csQuick('match history')));
      await q.w(() => actions['cs-ask']()); await wait(q, 300); const ask = decodeURIComponent(JSON.stringify(await q.w(() => W.all.filter((x) => /mini|claude/.test(x[0])))).replace(/\+/g, ' ')); check('вопрос Claude — по-английски', /Review my CS2 match/.test(ask) && !/[А-Яа-я]/.test(ask), ask);
    },
    async names() {
      const p = await world(ON);
      check('имена карт', (await p.w(() => ['de_dust2', 'de_mirage', 'cs_office', 'workshop/3070284539/de_cache', 'ar_shoots', '', 'de_train_night'].map(csMap).join())) === 'Dust II,Mirage,Office,Cache,Shoots,CS2,Train night', await p.w(() => ['de_dust2', 'workshop/3070284539/de_cache', ''].map(csMap).join()));
      const all = (n, own, foe, mode) => p.w(([n, own, foe, mode]) => [...csRounds({ rounds: '+'.repeat(own) + '-'.repeat(foe), own, foe, mode }).matchAll(/class="\w+( turn)?"/g)].map((x, i) => (x[1] ? i : '')).filter((x) => x !== '').join(), [n, own, foe, mode]);
      check('стороны: после 12, а в дополнительных через 3', (await all(0, 16, 14, 'competitive')) === '12,24,27', await all(0, 16, 14, 'competitive'));
      check('«Напарники»: после восьми', (await all(0, 9, 4, 'scrimcomp2v2')) === '8', await all(0, 9, 4, 'scrimcomp2v2'));
    },
  };
};
