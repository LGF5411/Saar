// Скажи жучку (0.47): держишь жучка или Ctrl+Alt+Пробел и говоришь — вопрос встаёт в чат Claude. Слушает и печатает talk.rs,
// здесь — островок: нажатие от удержания отличается, жучок слушает и остаётся под пальцем, ответ на то, чем кончилось.
const READY = { ready: true, have: 490944928 };
module.exports = ({ open, check }) => {
  const wait = (p, ms) => p.waitForTimeout(ms), cap = (p) => p.text('#compact'), card = (p) => p.text('#card');
  const world = (more, saved) => open({ ears: READY, ...more }, { saved: { ny: false, coachOn: false, ...saved } });
  const calls = (p, cmd) => p.w((c) => W.calls.filter((x) => x[0] === c).map((x) => x[1]), cmd);
  const last = async (p, cmd) => (await calls(p, cmd)).pop();
  const mini = (p, id) => p.w((i) => W.emit('mini', { id: i, title: i ? 'Claude' : null, full: false }), id);
  let n = 500;
  const say = (p, state, more) => p.w(([id, s, m]) => W.emit('talk', { id, state: s, ask: true, ...m }), [n, state, more || {}]);
  const at = (p, css) => p.w((c) => { const r = document.querySelector(c).getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]; }, css);
  const down = async (p, css = '#buddy') => { const [x, y] = await at(p, css); await p.mouse.move(x, y); await p.mouse.down(); };
  // Зажать жучка и дождаться, пока Saar начнёт слушать; отпустить и сказать, чем кончилось.
  const hold = async (p, css) => { n++; await down(p, css); await wait(p, 380); await say(p, 'on', { free: false, page: false }); await wait(p, 200); };
  const finish = async (p, state, more) => { await p.mouse.up(); await say(p, 'write'); await say(p, state, more); await wait(p, 350); };
  const mood = (p) => p.w(() => document.querySelector('#buddy .bug').dataset.mood);
  // Середина всего, что видно в свёрнутом виде: от жучка до правого края капсулы.
  const middle = async (p) => { await p.calm(); await p.calm('#buddy'); return p.w(() => ($('#buddy').getBoundingClientRect().left + $('#island').getBoundingClientRect().right) / 2); };
  return {
    async hold() {
      const p = await world(); await wait(p, 300);
      await down(p); await wait(p, 120); await p.mouse.up(); await wait(p, 200);
      check('нажал — открылся Claude, как всегда', (await calls(p, 'mini_toggle')).length === 1 && !(await calls(p, 'talk_ask')).length, await p.w(() => W.calls));
      const was = await at(p, '#buddy');
      n++; await down(p); await wait(p, 380);
      check('держит — Saar слушает', JSON.stringify(await calls(p, 'talk_ask')) === '[{"down":true,"mouse":true}]' && (await mood(p)) === 'listen', [await calls(p, 'talk_ask'), await mood(p)]);
      await say(p, 'on', { free: false, page: false }); await wait(p, 900);
      check('видно, что будет', /Слушаю · отпусти, и спрошу Claude/.test(await cap(p)), await cap(p));
      // Капсула ещё тянется под слова: мерить, когда ширина перестала меняться.
      await p.w(async () => { for (let last = -1, n = 0; n < 40; n++) { const now = $('#island').getBoundingClientRect().width; if (now === last) return; last = now; await new Promise((r) => setTimeout(r, 120)); } });
      const fits = await p.w(() => { const t = $('#compact .c-label'); return [t.scrollWidth, t.clientWidth]; }); check('слова помещаются', fits[0] <= fits[1] + 1, fits);
      let now = await at(p, '#buddy'); check('жучок остался под пальцем', Math.abs(now[0] - was[0]) < 1 && Math.abs(now[1] - was[1]) < 1, [was, now]);
      await p.shot('ask-listen', [130, 0, 560, 70]);
      await say(p, 'text', { text: 'Придумай название для кафе' }); await wait(p, 900); now = await at(p, '#buddy');
      check('капсула шире, а он там же', Math.abs(now[0] - was[0]) < 1 && (await p.w(() => $('#island').getBoundingClientRect().right)) < 760, [was, now]); await p.shot('ask-words', [130, 0, 560, 70]);
      await p.mouse.up(); await wait(p, 100); check('отпустил — Saar узнал', JSON.stringify(await last(p, 'talk_ask')) === '{"down":false,"mouse":false}');
      await say(p, 'write'); await wait(p, 100); check('думает, пока разбирает слова', (await mood(p)) === 'think');
      await say(p, 'done', { text: 'Придумай название для кафе', why: 'claude' }); await wait(p, 400);
      const go = await last(p, 'mini_open'); check('открылся новый чат с готовым вопросом', !!go && go.id === 'claude' && go.url === 'https://claude.ai/new?q=' + encodeURIComponent('Придумай название для кафе'), go);
      check('осталось отправить', /Вопрос в чате, Enter отправит/.test(await cap(p)), await cap(p)); await p.shot('ask-done', [130, 0, 560, 70]);
      check('отпускание — не нажатие', (await calls(p, 'mini_toggle')).length === 1, await p.w(() => W.calls));
      await wait(p, 300); await p.calm(); await p.calm('#buddy'); const back = await at(p, '#buddy'); check('островок снова по центру', Math.abs((back[0] - 18 + (await p.w(() => $('#island').getBoundingClientRect().right))) / 2 - 380) < 1.5, back);
      await p.show('talk'); check('вопрос — в списке последних фраз', /Придумай название для кафе .*вопрос Claude/.test(await card(p)), await card(p)); await p.shot('ask-page');
    },
    async ears() {
      const p = await world(); await hold(p); const face = () => p.w(() => document.querySelector('#buddy .bug').innerHTML), seen = [];
      for (const v of [0, 0.3, 0.9]) { await p.w((x) => W.emit('level', x), v); await wait(p, 60); seen.push(await face()); await p.shot('ask-ears-' + seen.length, [130, 0, 560, 70]); }
      check('усики — вместе с голосом', new Set(seen).size === 3);
      const drawn = await p.w(async () => { let count = 0; const eye = new MutationObserver(() => count++); eye.observe(buddy, { childList: true }); for (let i = 0; i < 30; i++) { W.emit('level', 0.8 + (i % 3) / 20); await new Promise((r) => setTimeout(r, 10)); } eye.disconnect(); return count; });
      check('голос ровный — жучок не перерисовывается', drawn === 0, drawn);
      check('окну Claude — та же поза', JSON.stringify(await p.w(() => W.sent.filter((x) => x[0] === 'mood').map((x) => x[1]).slice(-3))) === '["listen0","listen1","listen2"]', await p.w(() => W.sent.filter((x) => x[0] === 'mood')));
      await finish(p, 'off', { why: 'silence' });
      const ny = await world({}, { ny: true }); await hold(ny); await ny.w(() => W.emit('level', 0.9)); await wait(ny, 100); await ny.shot('ask-ears-ny', [130, 0, 560, 70]); check('в новогодней шапке — без усиков, но слышно', await ny.w(() => /ffb340/i.test(document.querySelector('#buddy .bug').innerHTML)) || !(await ny.w(() => NY.on()))); await finish(ny, 'off', { why: 'silence' });
    },
    async open() {
      const p = await world(); await mini(p, 'claude'); await wait(p, 200); await hold(p); await finish(p, 'done', { text: 'А теперь короче', why: 'claude' });
      check('чат открыт — вопрос ложится в него', JSON.stringify(await calls(p, 'ask_put')) === '[{"text":"А теперь короче"}]' && !(await calls(p, 'mini_open')).length, await p.w(() => W.calls));
      check('и сказано, что дальше', /Вопрос в чате, Enter отправит/.test(await cap(p)), await cap(p));
      await p.w(() => { W.put = 'new'; }); await hold(p); await finish(p, 'done', { text: 'Новый вопрос', why: 'claude' }); check('чат пуст — новый с готовым вопросом', /q=%D0%9D%D0%BE%D0%B2/.test((await last(p, 'mini_open') || {}).url), await p.w(() => W.calls));
      await p.w(() => { W.put = 'clip'; S.toast = null; }); await hold(p); await finish(p, 'done', { text: 'Ещё вопрос', why: 'claude' }); check('курсора в поле нет — буфер и подсказка Ctrl+V', JSON.stringify(await last(p, 'claude_with_clip')) === '{"text":true}' && !/Enter/.test(await cap(p)), await cap(p));
      const long = await world(); await hold(long); await finish(long, 'done', { text: 'слово '.repeat(700), why: 'claude' }); check('очень длинный — через буфер', (await calls(long, 'claude_with_clip')).length === 1 && !(await calls(long, 'mini_open')).length);
    },
    async slip() {
      const p = await world(); await hold(p); await finish(p, 'off', { why: 'silence' });
      check('нажал не спеша и промолчал — просто открылся Claude', (await calls(p, 'mini_toggle')).length === 1 && !/Не расслышал/.test(await cap(p)), [await p.w(() => W.calls), await cap(p)]);
      await hold(p); await wait(p, 1000); await finish(p, 'off', { why: 'silence' }); check('держал долго и молчал — «Не расслышал»', (await calls(p, 'mini_toggle')).length === 1 && /Не расслышал/.test(await cap(p)), await cap(p));
      n++; await say(p, 'off', { why: 'muted' }); await wait(p, 350); check('микрофон выключен — сказано и кнопка', /Микрофон выключен/.test(await cap(p)) && (await p.w(() => S.drop.acts.map((a) => a.label).join())) === 'Включить', await cap(p));
      // Мышь отпустили мимо островка: страница этого не увидела, а следующее нажатие — обычное.
      const q = await world(); await hold(q); await q.w(() => { window.dispatchEvent(new Event('blur')); }); await say(q, 'off', { why: 'silence' }); await wait(q, 500); const seen = (await calls(q, 'mini_toggle')).length;
      await q.mouse.up(); await wait(q, 500); await down(q); await wait(q, 80); await q.mouse.up(); await wait(q, 200); check('после этого жучок нажимается', (await calls(q, 'mini_toggle')).length === seen + 1, [seen, await q.w(() => W.calls)]);
    },
    async first() {
      const p = await world({ ears: { ready: false } }); await down(p); await wait(p, 500); await p.mouse.up(); await wait(p, 200);
      check('слушать нечем: неспешное нажатие — просто Claude', (await calls(p, 'mini_toggle')).length === 1 && !(await calls(p, 'talk_ask')).length);
      await down(p); await wait(p, 900); check('держат явно', (await calls(p, 'talk_ask')).length === 1); await p.w(() => W.emit('talk', { state: 'first' })); await p.mouse.up(); await wait(p, 900);
      check('показывает, что скачать', (await p.w(() => S.page + S.mode)) === 'talkopen' && /Спроси меня голосом/.test(await card(p)) && /Скачать · 491 МБ/.test(await card(p)) && (await calls(p, 'mini_toggle')).length === 1, await card(p)); await p.shot('ask-first');
      await p.w(() => { setMode('compact'); W.emit('ears', { state: 'ready' }); }); await wait(p, 400); check('скачалось — жучок слушает', /Жучок слушает/.test(await cap(p)), await cap(p));
      const mid = await middle(p); check('и островок снова по центру', Math.abs(mid - 380) < 1.5, mid);
    },
    async dock() {
      const p = await world(); await p.show('home'); const bug = '#card .app.spark'; await hold(p, bug); check('жучок в карточке — тоже', JSON.stringify(await last(p, 'talk_ask')) === '{"down":true,"mouse":true}' && /Слушаю/.test(await p.text('.tk-foot') || ''), [await calls(p, 'talk_ask'), await p.text('.tk-foot')]);
      await p.shot('ask-dock'); await finish(p, 'done', { text: 'Что посмотреть вечером', why: 'claude' }); check('карточка свернулась, вопрос в чате', (await p.w(() => S.mode)) === 'compact' && !!(await last(p, 'mini_open')) && /Enter отправит/.test(await cap(p)) && !(await calls(p, 'mini_toggle')).length, [await cap(p), await p.w(() => W.calls)]);
    },
    async keys() {
      const p = await world(); await p.w(() => setMode('hidden')); await wait(p, 400); n++; await say(p, 'on', { free: false, page: false }); await wait(p, 500); check('с клавиатуры — из спрятанного', (await p.w(() => S.mode)) === 'compact' && /спрошу Claude/.test(await cap(p)), await cap(p));
      const mid = await middle(p); check('по центру', Math.abs(mid - 380) < 1.5, mid);
      await say(p, 'off', { why: 'error', error: 'программа закрылась' }); await wait(p, 400); check('не вышло — почему', /Распознавание не ответило: программа закрылась/.test(await cap(p)), await cap(p));
      const g = await world({}, { gameOn: true }); await g.w(() => { S.game = { exe: 'cs2.exe' }; talkEvent({ id: 900, state: 'on', ask: true }); talkEvent({ id: 900, state: 'done', text: 'Какой смок на B', why: 'claude', ask: true }); }); await wait(g, 300); check('в игре — тоже к Claude', !!(await last(g, 'mini_open')), await g.w(() => W.calls));
      const s = await world(); await s.show('settings'); check('в «Настройках» сказано', /держи и говори, и вопрос сам встанет в чат/.test(await card(s)), await card(s));
      const no = await world({ ears: { ready: false } }), when = (x) => x.w(() => HINTS.find((h) => h.id === 'ask').when()); check('подсказка — только когда есть чем слушать', (await when(s)) === true && (await when(no)) === false);
    },
    async shell() {
      const p = await open({ ears: READY }, { file: 'shell.html', size: [440, 640] }); await p.w(() => W.emit('mini', { id: 'claude', title: 'Claude', full: false })); await wait(p, 1200);
      await down(p, '#bug'); await wait(p, 100); await p.mouse.up(); await wait(p, 400); check('нажатие на жучка окна — ничего', !(await calls(p, 'talk_ask')).length);
      await down(p, '#bug'); await wait(p, 380); check('держат — слушает', JSON.stringify(await last(p, 'talk_ask')) === '{"down":true,"mouse":true}'); await p.w(() => W.emit('mood', 'listen2')); await wait(p, 100);
      check('и поднимает усики', await p.w(() => { const b = document.querySelector('#bug .bug'); return b.dataset.mood === 'listen' && /ffb340/i.test(b.innerHTML); })); await p.shot('ask-shell', [0, 0, 440, 90]);
      await p.mouse.up(); await wait(p, 60); check('отпустили — узнал', JSON.stringify(await last(p, 'talk_ask')) === '{"down":false,"mouse":false}'); await p.w(() => W.emit('mood', 'love')); check('и снова как у островка', await p.w(() => document.querySelector('#bug .bug').dataset.mood === 'love'));
    },
  };
};
