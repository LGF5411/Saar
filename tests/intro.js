// Знакомство при первом запуске: раскрывается само, видит, что человек сделал, продолжает после смены языка и больше не мешает.
module.exports = ({ open, check }) => {
  const first = (more = {}, opts = {}) => open({ first: true, ...more }, { saved: { city: { name: 'Киев', lat: 50, lon: 30 }, freeOn: true }, ...opts });
  const step = (p) => p.w(() => (S.intro ? S.intro.step : null)), did = (p) => p.w(() => Object.keys((S.intro || { did: {} }).did).join());
  const card = (p) => p.text('#card'), cap = (p) => p.text('#compact'), mode = (p) => p.w(() => S.mode), wait = (p, ms) => p.waitForTimeout(ms);
  const wheel = async (p, y, dy) => { await p.mouse.move(380, y); await p.mouse.wheel(0, dy); await wait(p, 450); };
  const asked = (p, cmd) => p.w((c) => W.all.filter((x) => x[0] === c).map((x) => x[1]), cmd);
  return {
    async first() {
      const p = await first();
      check('сначала островок виден свёрнутым', (await mode(p)) === 'compact');
      await wait(p, 1900);
      check('потом раскрылся сам', (await mode(p)) === 'open' && /Привет, это Saar/.test(await card(p)), await card(p));
      check('вкладок и нижней строки нет', await p.w(() => !document.querySelector('#card .nav, #card .foot')));
      await p.click('[data-a="intro-step"]'); await wait(p, 300); check('чем займёшься: три занятия', /Чем займёшься сейчас/.test(await card(p)) && (await p.w(() => document.querySelectorAll('.in-mode').length)) === 3, await card(p));
      await p.click('[data-a="intro-mode"][data-v="game"]'); await wait(p, 200); check('выбрал — отмечено, и режим включён', (await p.w(() => [S.md.id, S.md.how, document.querySelector('.in-mode.on').dataset.v].join())) === 'game,start,game'); await p.shot('intro-modes');
      await p.click('[data-a="intro-step"][data-v="2"]'); await wait(p, 300); check('три движения', /Три движения/.test(await card(p)) && (await did(p)) === '');
      await p.mouse.move(380, 300); await p.mouse.move(380, 735); await wait(p, 1300); check('мышь ушла — не свернулось', (await mode(p)) === 'open');
      await p.click('[data-a="collapse"]'); await wait(p, 700); check('капсула зовёт', (await cap(p)) === 'Нажми на меня', await cap(p));
      await p.shot('intro-capsule', [180, 0, 400, 60]);
      await p.click('#compact .c-main'); await wait(p, 600); check('раскрыл — галочка', (await did(p)) === 'open' && /Три движения/.test(await card(p)), await did(p));
      await p.click('[data-a="collapse"]'); await wait(p, 600);
      await wheel(p, 25, -120); check('колесо вверх — спрятался', (await mode(p)) === 'hidden');
      await wheel(p, 6, 120); check('колесо вниз — вернулся, галочка', (await mode(p)) === 'compact' && (await did(p)) === 'open,hide' && /А вот и я/.test(await cap(p)), [await did(p), await cap(p)]);
      await p.w(() => W.emit('quick')); await wait(p, 500); check('строка открылась', (await p.w(() => S.page)) === 'home');
      await p.fill('#ask', '15% от 2400'); await wait(p, 200); check('и считает', /360/.test(await p.text('.calc.on')), await p.text('.calc.on'));
      await p.keyboard.press('Escape'); await wait(p, 1200); check('закрыл строку — снова знакомство, всё сделано', (await did(p)) === 'open,hide,line' && /Вот и всё управление/.test(await card(p)), [await did(p), await card(p)]);
      check('«Дальше» стало главным', await p.w(() => document.querySelector('[data-a="intro-step"]').classList.contains('fill')));
      await p.shot('intro-did');
      await p.click('[data-a="intro-step"]'); await wait(p, 300); check('что включить', /Погода: Киев/.test(await card(p)) && (await step(p)) === 3);
      await p.click('[data-a="auto"]'); await p.click('[data-a="free-on"]'); await wait(p, 200);
      check('выключатели настоящие', (await asked(p, 'autostart')).some((a) => a.on === true || a.on === false) && (await p.w(() => S.freeOn)) === false);
      await p.route(/geocoding-api\.open-meteo/, (r) => r.fulfill({ contentType: 'application/json', headers: { 'access-control-allow-origin': '*' }, body: JSON.stringify({ results: [{ name: 'Львов', latitude: 49.8, longitude: 24 }] }) }));
      await p.click('[data-v="city"]'); await wait(p, 300); await p.fill('#city', 'Львов'); await p.click('[data-a="city-save"]'); await wait(p, 500);
      check('выбрал город — снова здесь', /Погода: Львов/.test(await card(p)) && !/угадан/.test(await card(p)), await card(p));
      await p.click('[data-a="intro-done"]'); await wait(p, 500); check('готово — «Главная» выбранного режима', (await p.w(() => S.page)) === 'home' && /Разбор игры/.test(await card(p)) && (await step(p)) === null && (await p.w(() => !S.notices.length)));
      await p.reload(); await wait(p, 2800); check('больше не появляется', (await mode(p)) === 'compact' && (await step(p)) === null);
    },
    async tiles() {
      // Нажал на саму плитку — островок показывает движение сам. И спрятанный без спроса не теряется.
      const p = await first({}, { saved: { intro: { step: 2, did: {}, shows: 1, go: true } } }); await wait(p, 700);
      await p.click('[data-v="hide"]'); await wait(p, 600); check('спрятался', (await mode(p)) === 'hidden'); await wait(p, 1700); check('и вернулся на ту же страницу', (await mode(p)) === 'open' && (await did(p)) === 'hide', [await mode(p), await did(p)]);
      await p.click('[data-v="line"]'); await wait(p, 600); check('строка с примером', /360/.test(await p.text('.calc.on')), await p.text('.calc.on'));
      await p.keyboard.press('Escape'); await wait(p, 1100); check('вернулась карточка', (await did(p)) === 'hide,line' && (await mode(p)) === 'open', [await did(p), await mode(p)]);
      await p.click('[data-v="open"]'); await wait(p, 600); await wheel(p, 25, -120); check('спрятал', (await mode(p)) === 'hidden');
      await wait(p, 9000); check('сам не вернул — вернулся островок', (await mode(p)) === 'compact');
    },
    async later() {
      const p = await first(); await wait(p, 2200);
      await p.click('[data-a="intro-later"]'); await wait(p, 300); check('не сейчас — сказано, где искать', (await mode(p)) === 'compact' && /Настройках/.test(await cap(p)), await cap(p));
      await p.reload(); await wait(p, 2800); check('само больше не придёт', (await mode(p)) === 'compact');
      await p.show('settings'); await p.click('[data-a="intro-start"]'); await wait(p, 400); check('а из «Настроек» — да', /Привет, это Saar/.test(await card(p)));
    },
    async twice() {
      const p = await first(); await wait(p, 2200); check('первый раз', (await step(p)) === 0);
      await p.reload(); await wait(p, 2800); check('бросил — второй', (await mode(p)) === 'open' && (await step(p)) === 0);
      await p.reload(); await wait(p, 2800); check('третьего нет', (await mode(p)) === 'compact' && (await step(p)) === null);
      const old = await open({}, {}); await wait(old, 2400); check('у кого Saar уже был — не приходит', (await mode(old)) === 'compact' && (await step(old)) === null);
      const game = await first(); await game.w(() => W.emit('game', { on: true, exe: 'cs2.exe' })); await wait(game, 2400); check('в игре ждёт', (await mode(game)) !== 'open');
      await game.w(() => W.emit('game', { on: false, exe: '' })); await wait(game, 5200); check('после игры — раскрылось', (await mode(game)) === 'open', await mode(game));
    },
    async language() {
      const p = await first(); await wait(p, 2200); await p.click('[data-a="intro-step"]'); await wait(p, 200); await p.w(() => actions['intro-step']('0')); await wait(p, 200);
      await p.click('[data-a="lang"][data-v="ru"]'); check('тот же язык — ничего', !(await asked(p, 'set_lang')).length);
      await p.click('[data-a="lang"][data-v="en"]'); await wait(p, 200); check('английский — программа меняет язык', (await asked(p, 'set_lang')).map((a) => a.lang).join() === 'en');
      await p.goto(p.url().replace('index.html', 'en/index.html')); await wait(p, 1700);
      check('открылся заново и продолжил', (await mode(p)) === 'open' && /Hi, this is Saar/.test(await card(p)) && (await p.w(() => S.intro.shows)) === 1, [await mode(p), await card(p)]);
      const s = await open({}, {}); await s.show('settings'); check('переключатель в «Настройках»', /Язык · Language/.test(await card(s))); await s.shot('settings-language');
      await s.click('[data-a="lang"][data-v="en"]'); await wait(s, 200); await s.goto(s.url().replace('index.html', 'en/index.html')); await wait(s, 1700);
      check('вернулся в «Настройки»', (await s.w(() => S.page)) === 'settings' && /Language/.test(await card(s))); await s.reload(); await wait(s, 1700); check('но только один раз', (await mode(s)) === 'compact');
      const r = await open({ busy: 'сначала останови запись экрана' }, {}); await r.show('settings'); await r.click('[data-a="lang"][data-v="en"]'); await wait(r, 200);
      check('идёт запись — сказано почему', /останови запись экрана/.test(await card(r)));
    },
    async words() {
      const p = await open({}, {}); await p.show('home');
      const kinds = await p.w(() => ['знакомство', 'tour', 'язык', 'language', 'языковой'].map((t) => (quickTry(t) || {}).kind)); check('слова в строке', kinds.join() === 'intro,intro,lang,lang,', kinds);
      await p.fill('#ask', 'язык'); await wait(p, 150); await p.press('#ask', 'Enter'); await wait(p, 300); check('«язык» — «Настройки»', (await p.w(() => S.page)) === 'settings');
      await p.show('home'); await p.fill('#ask', 'знакомство'); await wait(p, 150); await p.press('#ask', 'Enter'); await wait(p, 400); check('«знакомство» — оно самое', /Привет, это Saar/.test(await card(p)) && (await mode(p)) === 'open', await card(p));
    },
  };
};
