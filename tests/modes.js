// Режимы: Saar узнаёт занятие сам, где не ясно — спрашивает один раз, у каждого режима своя «Главная» и свои темы.
module.exports = ({ open, check }) => {
  const wait = (p, ms) => p.waitForTimeout(ms), card = (p) => p.text('#card'), cap = (p) => p.text('#compact');
  // Режим выбран давно и сам: дальше Saar волен его менять.
  const world = (id = 'rest', saved = {}) => open({}, { saved: { md: { id, how: 'auto', at: 0 }, mdOn: true, nyOn: false, coachOn: false, ...saved } });
  const doing = (p, kind, name = 'Figma') => p.w(([k, n]) => W.emit('doing', { what: 'now', kind: k, name: n }), [kind, name]);
  const strange = (p, exe, name, game = false) => p.w(([e, n, g]) => W.emit('doing', { what: 'new', exe: e, name: n, game: g }), [exe, name, game]);
  const now = (p) => p.w(() => `${S.md.id} ${S.md.how}`), drop = (p) => p.w(() => (S.drop ? (S.drop.key === 'mode' ? '' : S.drop.key + ':') + S.drop.acts.map((a) => a.text).join() : ''));
  // Прошло столько минут: прежние вопросы и сообщения за это время уходят сами.
  const later = (p, min) => p.w((m) => { const was = Date.now.bind(Date), add = m * 60e3; Date.now = () => was() + add; dropOff(); S.toast = null; render(); }, min);
  // Ответить и убрать курсор: под ним капсула называла бы кнопку вместо следующего вопроса.
  const tap = async (p, id) => { await p.click(`[data-a="drop"][data-v="${id}"]`); await p.mouse.move(740, 700); };
  const known = (p) => p.w(() => W.all.filter((x) => x[0] === 'doing_know').map((x) => x[1].apps));
  return {
    async asks() {
      const p = await world('rest'); await wait(p, 600);
      await doing(p, 'work'); await wait(p, 300);
      check('в первый раз спрашивает, а не решает', (await cap(p)).includes('Работаешь?') && (await drop(p)) === 'Да,Нет' && (await now(p)) === 'rest auto', [await cap(p), await drop(p), await now(p)]);
      await p.shot('mode-ask', [130, 0, 560, 70]);
      await tap(p, 'yes'); await wait(p, 300);
      check('«Да» — режим сменился', (await now(p)) === 'work answer' && /Режим «Работа»/.test(await cap(p)), [await now(p), await cap(p)]);
      await later(p, 200); await doing(p, 'rest', 'YouTube'); await wait(p, 300); check('про отдых — тоже один раз', /Включить «Отдых»/.test(await cap(p)), await cap(p));
      await tap(p, 'yes'); await wait(p, 200);
      await later(p, 60); await doing(p, 'work'); await wait(p, 300);
      check('дальше сам, без вопросов', (await now(p)) === 'work auto' && (await drop(p)) === '' && /Figma/.test(await cap(p)), [await now(p), await drop(p), await cap(p)]);
      await p.w(() => startFocus(25)); await later(p, 5); await doing(p, 'rest', 'YouTube'); await wait(p, 300); check('идёт фокус — видео остаётся работой', (await now(p)) === 'work auto');
      check('по какой программе понял — на диск не пишет', !(await p.w(() => localStorage.getItem('saar.md'))).includes('Figma'));
    },
    async no() {
      const p = await world('rest'); await wait(p, 600);
      await doing(p, 'work'); await wait(p, 200); await tap(p, 'no'); await wait(p, 200);
      await later(p, 200); await doing(p, 'work'); await wait(p, 300); check('«Нет» — сегодня больше не спрашивает', (await drop(p)) === '' && (await now(p)) === 'rest auto', [await drop(p), await now(p)]);
      await later(p, 600); await doing(p, 'work'); await wait(p, 300); check('завтра — можно', (await drop(p)) === 'Да,Нет', [await drop(p), await now(p)]);
      await p.w(() => dropOff()); await later(p, 60); await doing(p, 'work'); await wait(p, 300); check('не ответили — через час не пристаёт', (await drop(p)) === '', [await drop(p), await now(p)]);
    },
    async hand() {
      const p = await world('work', { mdAuto: { work: true, rest: true, game: true } }); await wait(p, 600);
      await p.show('home'); await p.click('[data-a="mode"][data-v="rest"]'); await wait(p, 200); check('выбран руками', (await now(p)) === 'rest hand' && /Живой перевод/.test(await card(p)));
      check('палочка погасла: пока не меняет сам', await p.w(() => !document.querySelector('.md-self').classList.contains('on')));
      await p.w(() => setMode('compact')); await wait(p, 300);
      await doing(p, 'work'); await wait(p, 200); check('сразу после выбора молчит', (await drop(p)) === '' && (await now(p)) === 'rest hand');
      await later(p, 50); await doing(p, 'work'); await wait(p, 200); check('расходится с делом — спрашивает', /Работаешь/.test(await cap(p)) && (await now(p)) === 'rest hand', await cap(p));
      await p.w(() => dropOff()); await later(p, 120); await doing(p, 'work'); await wait(p, 200); check('через два часа снова сам', (await now(p)) === 'work auto');
      await p.show('home'); await doing(p, 'rest', 'YouTube'); await wait(p, 300); check('раскрытую «Главную» под рукой не перестраивает', (await now(p)) === 'work auto');
      await p.w(() => setMode('compact')); await wait(p, 1300); check('свернули — сменил', (await now(p)) === 'rest auto', await now(p));
      await p.show('home'); await p.click('[data-a="mode-self"]'); await wait(p, 200); check('палочка: только по нажатию', await p.w(() => !S.mdOn));
      await p.w(() => setMode('compact')); await doing(p, 'work'); await wait(p, 1300); check('и правда не меняет', (await now(p)) === 'rest auto');
    },
    async game() {
      const p = await world('work'); await wait(p, 600);
      await p.w(() => { S.md = { ...S.md, how: 'hand', at: Date.now() }; W.emit('game', { on: true, exe: 'cs2.exe' }); }); await wait(p, 200);
      await doing(p, 'game', 'Counter-Strike 2'); await wait(p, 200);
      check('игра на весь экран — сразу, без вопроса', (await now(p)) === 'game auto' && (await drop(p)) === '', await now(p));
      await p.w(() => W.emit('game', { on: false, exe: '' })); await wait(p, 300); await doing(p, 'work'); await wait(p, 300);
      check('после игры про работу спросит', /Работаешь/.test(await cap(p)), await cap(p));
    },
    async stranger() {
      const p = await world('rest'); await wait(p, 600);
      await strange(p, 'lightburn.exe', 'LightBurn <1.7>'); await wait(p, 200); check('про незнакомую — по имени', /LightBurn <1\.7>: это для работы\?/.test(await cap(p)), await cap(p));
      await tap(p, 'yes'); await wait(p, 200);
      check('запомнил и сказал программе', (await now(p)) === 'work answer' && JSON.stringify((await known(p)).pop()) === '{"lightburn.exe":"work"}', await known(p));
      await strange(p, 'lightburn.exe', 'LightBurn'); await later(p, 3000); await strange(p, 'lightburn.exe', 'LightBurn'); await wait(p, 200); check('второй раз не спросит никогда', (await drop(p)) === '');
      await strange(p, 'godot-game.exe', 'Пещера', true); await wait(p, 200); check('похожа на игру — вопрос про игру', /Пещера: это игра\?/.test(await cap(p)), await cap(p));
      await tap(p, 'no'); await wait(p, 200); check('«Нет» — ни то ни другое', (await known(p)).pop()['godot-game.exe'] === 'no' && (await now(p)) === 'work answer');
      await p.show('settings'); check('ответы видны в «Настройках»', /LightBurn <1\.7> · работа/.test(await card(p)) && /Пещера · ни то ни другое/.test(await card(p)));
      await p.click('[data-a="mode-forget"][data-v="lightburn.exe"]'); await wait(p, 200); check('можно забыть', !(await known(p)).pop()['lightburn.exe'] && !/LightBurn/.test(await card(p)));
      const q = await world('rest'); await wait(q, 600);
      await strange(q, 'a.exe', 'Один'); await wait(q, 200); await q.w(() => dropOff()); await strange(q, 'b.exe', 'Два'); await wait(q, 200); check('два вопроса подряд не задаёт', (await drop(q)) === '');
      await later(q, 1500); await strange(q, 'a.exe', 'Один'); await wait(q, 200); check('не ответили — ещё один раз', (await drop(q)) === 'Да,Нет'); await q.w(() => dropOff());
      await later(q, 3000); await strange(q, 'a.exe', 'Один'); await wait(q, 200); check('и всё', (await drop(q)) === '');
      const off = await world('rest', { mdOn: false }); await wait(off, 600); await strange(off, 'a.exe', 'Один'); await doing(off, 'work'); await wait(off, 200); check('выключено — ни вопросов, ни смены', (await drop(off)) === '' && (await now(off)) === 'rest auto');
    },
    async topics() {
      const p = await world('work', { freeOn: true, breakOn: true });
      const says = () => p.w(() => ['free', 'coach', 'break'].map((x) => (mdSays(x) ? x : '-')).join());
      check('работа', (await says()) === '-,-,break'); await p.w(() => mdSet('rest', 'hand')); check('отдых', (await says()) === 'free,coach,-'); await p.w(() => mdSet('game', 'hand')); check('игра', (await says()) === 'free,coach,break');
      const free = (id, hours) => p.w(([i, h]) => { S.drop = null; S.toast = null; S.notices = []; S.current = null; S.freeSeen = []; S.freeLook = []; S.free = { at: Date.now(), errors: {}, list: [{ store: 'epic', id: i, title: 'Игра ' + i, url: '', app: '', image: '', from: 0, to: Date.now() + h * 3600e3, was: '', secret: false }] }; freeCheck(); return S.freeSeen.join(); }, [id, hours]);
      await p.w(() => mdSet('work', 'hand')); check('раздача за работой ждёт', (await free('a', 50)) === ''); check('а кончается через час — скажет', (await free('b', 1)) === 'b', await free('b', 1));
      await p.w(() => mdSet('rest', 'hand')); check('в отдыхе — сразу', (await free('c', 50)) === 'c');
      const hint = (id) => p.w((m) => { mdSet(m, 'hand'); return HINTS.filter((h) => !h.md || h.md === m).map((h) => h.id).join(); }, id);
      const work = await hint('work'), game = await hint('game'); check('подсказки — каждая в своём режиме', /places/.test(work) && !/checkup|live/.test(work) && /checkup/.test(game) && !/places|focus/.test(game), [work, game]);
    },
    async home() {
      const p = await world('work'); await p.show('home'); const has = async (what, ...words) => { const t = await card(p); check(what, words.every((w) => t.includes(w)), t); };
      await has('работа без ничего', 'Фокус', 'Записать дела', 'Печатать голосом', 'Область экрана', 'Запомнить окна', 'Зову только по делу');
      await p.click('[data-a="focus-min"][data-v="50"]'); await wait(p, 150); await p.click('[data-a="focus-start"]'); await wait(p, 300); check('фокус в одно нажатие', await p.w(() => focusNow() && Math.round(focusNow().total / 60e3) === 50 && S.mode === 'compact'));
      await p.show('home'); await wait(p, 700); check('идёт — видно, сколько осталось', /Фокус идёт/.test(await card(p)) && /^49:5\d$/.test(await p.text('[data-b="mdfocus"]')), await p.text('[data-b="mdfocus"]'));
      await p.click('[data-a="md-list"]'); await wait(p, 300); check('дела: новый список', (await p.w(() => S.page)) === 'note' && (await p.w(() => S.notes.some((n) => n.kind === 'list' && n.id === S.noteCur))));
      await p.w(() => { S.notes = [{ id: 'n0', kind: 'text', title: '', text: 'а', items: [] }, { id: 'n1', kind: 'list', title: 'Сайт', text: '', items: [{ id: 1, text: 'Корзина', done: false }, { id: 2, text: 'Шапка', done: true }] }]; S.noteCur = 'n0'; const l = plDemo(); S.places = [{ id: 'p1', name: 'Дизайн', clear: false, spots: l.spots, screens: l.screens }]; S.clips = ['<b>текст</b>']; });
      await p.show('home'); await has('работа со своим', 'Сайт', '1 из 2', 'Корзина', 'Дизайн', 'открыть');
      await p.click('[data-a="md-list"]'); await wait(p, 200); check('дела открывают этот список', (await p.w(() => S.noteCur)) === 'n1');
      await p.show('home'); await p.click('[data-a="place-go"]'); await wait(p, 200); check('место — в одно нажатие', await p.w(() => W.calls.some((c) => c[0] === 'places_go' && c[1].name === 'Дизайн')));
      await p.show('home'); await p.click('[data-a="snip"]'); await wait(p, 200); check('снимок — в одно нажатие', await p.w(() => W.calls.some((c) => c[0] === 'snip_start' && c[1].mode === 'area')));
      await p.w(() => { S.timers = []; mdSet('game', 'hand'); }); await p.show('home'); await has('игра без ничего', 'Сыграй, и я разберу', 'ПК', 'FPS, нагрузка, пинг', 'Пока ничего', 'Раздачи игр');
      await p.w(() => { S.gameExe = 'cs2.exe'; S.gameClose = { 'cs2.exe': ['chrome.exe', 'figma.exe'] }; S.plays = [{ exe: 'cs2.exe', name: 'Counter-Strike 2', at: Date.now(), mins: 72, hz: 180, fps: 243, low: 118, limit: 'cpu', cpu: 61, gpu: 58, vram: 44, ram: 68 }]; });
      await p.show('home'); await has('игра со своим', '243', '118', 'упиралась в процессор', 'Chrome и ещё 1', 'Counter-Strike 2, потом верну');
      await p.click('[data-a="md-play"]'); await wait(p, 200); check('разбор открылся', (await p.w(() => S.page)) === 'play');
      await p.w(() => { S.weather = { stamp: 1, t: -3, feels: -8, code: 71, day: 1, rainIn: null, hours: [1, 2, 3, 4, 5, 6].map((h) => ({ h, t: -h, code: 3, day: 1, pp: 0 })), days: [{ d: Date.now(), code: 71, min: -5, max: -1 }] }; S.city = { name: 'Киев', lat: 50, lon: 30 }; mdSet('rest', 'hand'); });
      await p.show('home'); await has('отдых без музыки — погода', 'Киев', '−3°', 'Снег', 'Субтитры по-русски', 'Сегодня', 'Вечер');
      await p.w(() => { S.media = { title: 'Песня', artist: 'Группа', playing: true, position_ms: 30e3, duration_ms: 120e3 }; }); await p.show('home'); await wait(p, 600);
      await has('с музыкой — плеер', 'Песня', 'Группа'); check('и место в песне', (await p.w(() => document.querySelector('[data-b="mdsong"]').style.width)) === '25%');
      await p.click('[data-a="live-move"]'); await wait(p, 250); check('субтитры — в одно нажатие', await p.w(() => W.calls.some((c) => c[0] === 'snip_start' && c[1].mode === 'live')));
      const tall = await p.w(async () => { const h = [], now = () => document.querySelector('#card').getBoundingClientRect().height; for (const id of ['work', 'game', 'rest']) { mdSet(id, 'hand'); setMode('open'); go('home'); render(); let was = -1; for (let i = 0, same = 0; i < 60 && same < 4; i++) { same = was === now() ? same + 1 : 0; was = now(); await new Promise((r) => setTimeout(r, 100)); } h.push(Math.round(now())); } return [...h, CARD_MAX]; });
      check('карточка у всех трёх одной высоты с окном', Math.max(...tall.slice(0, 3)) - Math.min(...tall.slice(0, 3)) < 14 && Math.max(...tall) === tall[3], tall);
    },
    async together() {
      const p = await world('rest', { places: [{ id: 'p1', name: 'Дизайн', clear: false, spots: [{ exe: 'a.exe', name: 'A', at: { x: 0, y: 0, w: 1, h: 1 } }], screens: [] }] });
      await p.show('settings'); await p.click('[data-a="mode-focus"]'); await wait(p, 100); await p.click('[data-a="mode-place"]'); await wait(p, 100);
      check('видно, что включится вместе', await p.w(() => S.mdWith.focus && S.mdWith.place === 'p1' && /Дизайн/.test(document.querySelector('[data-a="mode-place"]').textContent)));
      await p.show('home'); await p.click('[data-a="mode"][data-v="work"]'); await wait(p, 400); check('выбрали «Работу» — место и фокус', await p.w(() => !!focusNow() && W.calls.some((c) => c[0] === 'places_go')));
      await p.w(() => { S.timers = []; W.calls.length = 0; mdSet('rest', 'hand'); mdSet('work', 'auto', 'Figma'); }); await wait(p, 200); check('сменился сам — окна не трогает', await p.w(() => !focusNow() && !W.calls.some((c) => c[0] === 'places_go')));
    },
    async words() {
      const p = await world('work'); await p.show('home');
      const kinds = await p.w(() => ['режим отдых', 'режим работы', 'играю', 'game mode', 'режим гри', 'ht;bv jnls[', 'работа 50', 'режим'].map((t) => { const q = quickTry(t) || {}; return q.id || q.kind || '-'; }));
      check('слова в строке', kinds.join() === 'rest,work,game,game,game,rest,focus,-', kinds);
      await p.fill('#ask', 'режим отдых'); await wait(p, 150); await p.press('#ask', 'Enter'); await wait(p, 300); check('Enter включает', (await now(p)) === 'rest hand' && /Режим «Отдых»/.test(await cap(p)), [await now(p), await cap(p)]);
    },
    async english() {
      const p = await open({ region: { country: 'US' } }, { file: 'en/index.html', saved: { md: { id: 'rest', how: 'auto', at: 0 }, mdOn: true, nyOn: false, coachOn: false } }); await wait(p, 600);
      const kinds = await p.w(() => ['relax mode', 'work mode', 'game mode'].map((t) => (quickTry(t) || {}).id)); check('слова в строке', kinds.join() === 'rest,work,game', kinds);
      await strange(p, 'lightburn.exe', 'LightBurn'); await wait(p, 300); check('вопрос', /LightBurn: is it for work\?/.test(await cap(p)) && (await drop(p)) === 'Yes,No', [await cap(p), await drop(p)]);
      await tap(p, 'yes'); await wait(p, 200); check('ответ', /Work mode/.test(await cap(p)) && (await now(p)) === 'work answer', await cap(p));
      check('ни слова по-русски', !(await p.w(() => /[А-Яа-я]/.test(document.body.innerText))));
    },
    async first() {
      const p = await open({}, { saved: { nyOn: false } });
      const at = (iso) => p.w((x) => { const D = Date; const t = new D(x).getTime(); const F = function (...a) { return a.length ? new D(...a) : new D(t); }; F.now = () => t; F.prototype = D.prototype; const was = window.Date; window.Date = F; const id = mdFirst().id; window.Date = was; return id; }, iso);
      check('в первый раз — по часам', [await at('2026-12-23T11:00'), await at('2026-12-23T20:00'), await at('2026-12-26T11:00')].join() === 'work,rest,rest');
      const g = await world('rest', { mdAuto: { work: true } }); await g.w(() => { S.intro = { step: 0, did: {}, shows: 1 }; }); await doing(g, 'work'); await wait(g, 200); check('во время знакомства режим не скачет', (await now(g)) === 'rest auto');
    },
  };
};
