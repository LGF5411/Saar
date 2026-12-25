// «Что нового»: после обновления — сразу за все пропущенные версии, тихо и один раз; потом — в «Настройках» и словом в строке.
const fs = require('fs'), path = require('path');
const own = JSON.parse(fs.readFileSync(path.join(__dirname, '..', 'src-tauri', 'tauri.conf.json'), 'utf8')).version;
module.exports = ({ open, check }) => {
  const from = (was, more = {}, opts = {}) => open({ version: '0.48.0', ...more }, { ...opts, saved: { ver: was, ...opts.saved } });
  const wait = (p, ms) => p.waitForTimeout(ms), card = (p) => p.text('#card'), cap = (p) => p.text('#compact');
  const names = (p) => p.w(() => [...document.querySelectorAll('.nw')].map((b) => b.dataset.v).join()), kept = (p) => p.w(() => [store.get('ver', null), store.get('newsShows', 0)].join());
  const told = (p) => p.w(() => S.notices.filter((n) => n.key === 'news').map((n) => n.ids.join())[0] || '');
  return {
    async many() {
      // До 0.47 версию никто не запоминал: новое — всё, чем ещё не пользовались.
      const p = await from(null, {}, { saved: { used: { modes: 1 } } });
      await wait(p, 1500); check('сразу после запуска молчит', !(await told(p)));
      await wait(p, 2200); check('сказал в капсуле, карточка сама не раскрылась', /Saar обновился · 6 новинок/.test((await cap(p)).replace(/\s+/g, ' ')) && (await p.w(() => S.mode)) === 'compact', await cap(p));
      check('пока не открыли — помнит, что ещё не показал', (await kept(p)) === ',1', await kept(p));
      await p.shot('news-capsule', [180, 0, 400, 60]);
      await p.click('#compact .c-main'); await wait(p, 700);
      check('все пропущенные, новое сверху, знакомого нет', (await names(p)) === 'reply,ask,cs,hear,talk,calls' && /Saar обновился до 0\.48(?!\.)/.test(await card(p)), [await names(p), await card(p)]);
      check('открыли — больше не напомнит', (await kept(p)) === '0.48.0,0', await kept(p));
      await p.shot('news-card');
      await p.click('[data-a="news-go"][data-v="hear"]'); await wait(p, 500);
      check('нажал на новинку — открылась она', (await p.w(() => [S.mode, S.page].join())) === 'open,subs' && !(await told(p)), await p.w(() => [S.mode, S.page].join()));
      await p.reload(); await wait(p, 3800); check('второй раз не рассказывает', !(await told(p)));
    },
    async since() {
      const p = await from('0.46.0'); await wait(p, 3600); check('с 0.46 — две новинки', (await told(p)) === 'reply,ask' && /2 новинки/.test(await cap(p)), [await told(p), await cap(p)]);
      const one = await from('0.47.0'); await wait(one, 3600); check('одна новинка — сразу её имя', /Новое · Ответ по-английски/.test((await cap(one)).replace(/\s+/g, ' ')), await cap(one));
      await one.click('#compact .c-main'); await wait(one, 300); await one.calm(); await one.calm('#card'); check('и плитка на всю ширину', await one.w(() => document.querySelector('.nw').getBoundingClientRect().width > 560)); await one.shot('news-one');
      await one.click('[data-a="dismiss"]'); await wait(one, 400); check('«Понятно» — свернулся, сообщения нет', (await one.w(() => S.mode)) === 'compact' && !(await told(one)));
      const fix = await from('0.48.0', { version: '0.48.1' }); await wait(fix, 3600); check('исправление — без разговоров', !(await told(fix)) && (await kept(fix)) === '0.48.1,0', await kept(fix));
      const back = await from('0.49.0'); await wait(back, 3600); check('вернули прежнюю — тоже', !(await told(back)) && (await kept(back)) === '0.48.0,0', await kept(back));
    },
    async first() {
      const p = await from(null, { first: true }); await wait(p, 3600); check('новому человеку рассказывает знакомство', !(await told(p)) && (await kept(p)) === '0.48.0,0' && (await p.w(() => !!S.intro)), await kept(p));
    },
    async quiet() {
      const p = await from('0.47.0', {}, { saved: { hintDay: '' } }); await p.w(() => W.emit('game', { on: true, exe: 'cs2.exe' })); await wait(p, 4200); check('в игре молчит', !(await told(p)));
      await p.w(() => W.emit('game', { on: false, exe: '' })); await wait(p, 5000); check('после игры — рассказал', (await told(p)) === 'reply', await told(p));
      check('подсказка жучка в этот день не придёт', await p.w(() => store.get('hintDay', '') === dayKey()));
      for (const n of [2, 3]) { await p.reload(); await wait(p, 3800); check('не открыли — напомнит, запуск ' + n, (await told(p)) === 'reply'); }
      await p.reload(); await wait(p, 3800); check('три раза — и хватит', !(await told(p)) && (await kept(p)) === '0.48.0,0', await kept(p));
    },
    async hello() {
      // Утром сначала привет, потом новости: друг друга не перебивают.
      const p = await from('0.47.0', {}, { saved: { helloOn: true, helloDay: '' } });
      const at = await p.w(async () => { const seen = []; const t0 = Date.now(), was = notify; const names = new Set(); while (Date.now() - t0 < 26e3 && !names.has('news')) { for (const n of S.notices) if (!names.has(n.key)) { names.add(n.key); seen.push([n.key, Date.now() - t0]); } await new Promise((r) => setTimeout(r, 100)); } return seen; });
      const night = await p.w(() => { const h = new Date().getHours(); return h < 5 || h >= 23; }), order = at.map((x) => x[0]).join();
      check('порядок', night ? /news/.test(order) : /^hello,(?:.*,)?news$/.test(order), at);
      if (!night) check('привет побыл впереди', at.find((x) => x[0] === 'news')[1] - at.find((x) => x[0] === 'hello')[1] > 11e3, at);
    },
    async page() {
      const p = await from('0.48.0'); await p.show('settings'); await p.shot('news-settings');
      await p.click('.set.upd [data-v="news"]'); await wait(p, 400);
      check('из «Настроек»: последнее из всего, шестерёнка горит', (await names(p)).startsWith('reply,ask,cs') && /Что нового в Saar 0\.48/.test(await card(p)) && (await p.w(() => !!document.querySelector('.nt.gear.on'))), [await names(p), await card(p)]);
      await p.w(() => { S.ears = { ready: false }; }); await p.click('[data-a="news-go"][data-v="ask"]'); await wait(p, 400); check('«Вопрос голосом» без распознавания — страница про жучка', /Спроси меня голосом/.test(await card(p)) && /Скачать · 491 МБ/.test(await card(p)), await card(p));
      await p.show('home'); const kinds = await p.w(() => ['что нового', 'Что нового?', 'новинки', 'новое', "what's new", 'whats new', 'новое видео', 'news today'].map((t) => (quickTry(t) || {}).kind || '')); check('слова в строке', kinds.join() === 'news,news,news,news,news,news,,', kinds);
      await p.fill('#ask', 'что нового'); await wait(p, 150); await p.press('#ask', 'Enter'); await wait(p, 400); check('Enter — открылось', (await p.w(() => S.page)) === 'news');
      const bad = [];
      for (const id of (await names(p)).split(',')) { await p.show('news'); await p.click(`[data-a="news-go"][data-v="${id}"]`); await wait(p, 300); if ((await p.w(() => S.page)) === 'news') bad.push(id); }
      check('каждая плитка куда-то ведёт', !bad.length, bad);
    },
    async fresh() {
      const p = await open({}, {}), list = await p.w(() => NEWS.map((x) => [newsNum(x.v), x.id])), now = await p.w((v) => newsNum(v), own);
      check(`у версии ${own} есть строка в NEWS (src/news.js)`, list[0][0] === now, [own, list[0]]);
      check('новое сверху, без повторов', list.every((x, i) => !i || x[0] <= list[i - 1][0]) && new Set(list.map((x) => x[1])).size === list.length, list);
    },
  };
};
