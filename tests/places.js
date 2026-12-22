// Рабочие места: схема того, что открыто, запомнить, открыть словом или плиткой, что не открылось, вернуть как было, править и удалить.
const one = { x: 0, y: 0, w: 1920, h: 1040 }, two = { x: 1920, y: 0, w: 1920, h: 1080 };
const SCREENS = [{ name: 'A', work: one, main: true }, { name: 'B', work: two, main: false }];
const win = (name, exe, title, at, more) => ({ exe: `C:\\Apps\\${exe}`, id: '', open: '', name, title, screen: 'A', work: one, at: { x: at[0], y: at[1], w: at[2], h: at[3] }, max: false, min: false, full: false, ...more });
const CHROME = win('Google Chrome', 'chrome.exe', 'Лекции - Google Chrome', [-8, 0, 976, 1048]), CODE = win('Visual Studio Code', 'Code.exe', 'main.py - Visual Studio Code', [960, 0, 960, 1040]);
const DISCORD = win('Discord', 'Discord.exe', '#общий - Discord', [0, 0, 0, 0], { screen: 'B', work: two, max: true, at: { x: 100, y: 100, w: 900, h: 700 } }), STEAM = win('Steam', 'steam.exe', 'Steam', [300, 200, 900, 600], { min: true });
const STUDY = { id: 'p1', name: 'Учёба', clear: true, screens: SCREENS, spots: [CHROME, CODE] };
module.exports = ({ open, check }) => {
  const calls = (p, cmd) => p.w((c) => W.calls.filter((x) => x[0] === c).map((x) => x[1]), cmd);
  const page = async (world, saved, more) => { const p = await open({ windows: [CHROME, CODE, DISCORD, STEAM], screens: SCREENS, ...world }, { saved, ...more }); await p.show('places'); await p.waitForTimeout(200); return p; };
  const quick = (p, t) => p.w((x) => { const q = quickTry(x); return q ? `${q.kind} ${q.id || q.name || ''}`.trim() : ''; }, t);
  const kept = (p) => p.w(() => JSON.parse(localStorage.getItem('saar.places') || '[]'));
  const fits = (p) => p.w(() => { const c = $('#card').getBoundingClientRect(); return c.height <= 708 && [...document.querySelectorAll('.body *')].every((e) => { const r = e.getBoundingClientRect(); return !r.width || (r.left >= c.left - 1 && r.right <= c.right + 1); }); });
  return {
    async first() {
      const p = await page();
      check('понятно, зачем это', /Одно слово/.test(await p.text('.pl-lead')), await p.text('.pl-lead'));
      check('на схеме два монитора и три окна', await p.w(() => document.querySelectorAll('.pl-now .pl-mon').length === 2 && document.querySelectorAll('.pl-now .pl-win').length === 3));
      check('верхнее окно выше', await p.w(() => { const z = [...document.querySelectorAll('.pl-now .pl-win')].map((e) => +e.style.zIndex); return new Set(z).size === 3; }));
      check('свёрнутое само не берётся', (await p.w(() => [...document.querySelectorAll('.pl-chip')].map((e) => e.getAttribute('aria-pressed')).join())) === 'true,true,true,false');
      check('всё помещается', await fits(p));
      await p.shot('places-first');
      await p.click('[data-a="place-save"]'); await p.waitForTimeout(150); check('без имени не запомнит', /Назови место/.test(await p.text('.hint.bad')) && !(await kept(p)).length);
      await p.fill('#plnew', '  учёба '); await p.click('.pl-chip:nth-child(3)'); await p.waitForTimeout(150);
      check('имя не пропало, пока выбирал окна', (await p.w(() => $('#plnew').value)).trim() === 'учёба');
      await p.click('[data-a="place-save"]'); await p.waitForTimeout(250);
      const got = await kept(p);
      check('запомнено два окна, мониторы и имя', got.length === 1 && got[0].name === 'учёба' && got[0].spots.map((s) => s.name).join() === 'Google Chrome,Visual Studio Code' && got[0].screens.length === 2 && got[0].clear, got);
      check('плитка появилась, поле пустое', /учёба ?2 окна/.test(await p.text('.pl')) && (await p.w(() => $('#plnew').value)) === '' && !(await p.w(() => document.querySelector('.pl-lead'))), await p.text('.pl'));
      await p.shot('places-saved');
    },
    async icons() {
      // Развёрнутое окно позади остальных: его значок — там, где он виден, а у закрытого целиком значка нет.
      const back = win('Терминал', 'wt.exe', 'back', [0, 0, 0, 0], { max: true }), four = [[1000, 80, 860, 420], [900, 560, 700, 300], [60, 80, 860, 420], [40, 560, 820, 460]].map((at, i) => win('Окно' + i, `w${i}.exe`, 't' + i, at));
      const p = await page({ windows: [...four, back, win('Под ними', 'under.exe', 'under', [70, 90, 700, 300])], screens: [SCREENS[0]] });
      const got = await p.w(() => [...document.querySelectorAll('.pl-now .pl-win')].map((w) => {
        const q = w.querySelector('.qi'); if (!q) return 'нет';
        const r = q.getBoundingClientRect(), z = +w.style.zIndex;
        return [...document.querySelectorAll('.pl-now .pl-win')].some((o) => { const b = o.getBoundingClientRect(); return +o.style.zIndex > z && r.right > b.left + 1 && r.left < b.right - 1 && r.bottom > b.top + 1 && r.top < b.bottom - 1; }) ? 'закрыт' : 'виден';
      }));
      check('значки не под чужими окнами', got.join() === 'виден,виден,виден,виден,виден,нет', got);
      await p.shot('places-icons');
    },
    async word() {
      const p = await page({}, { places: [STUDY] });
      for (const [t, want] of [['учёба', 'place p1'], ['УЧЕБА', 'place p1'], ['учё', 'place p1'], ['у', ''], ['учитель', ''], ['места', 'places'], ['рабочие места', 'places'], ['запомни место работа', 'placenew работа'], ['запомни окна как игра', 'placenew игра'], ['верни окна', 'placeback'], ['верни как было', 'placeback'], ['таймер 25', 'timer']]) check(`строка: ${t}`, (await quick(p, t)) === want, await quick(p, t));
      for (const t of ['ex`,f', 'vtcnf']) check(`в другой раскладке: ${t}`, /^places?\b/.test(await quick(p, t)), await quick(p, t));
      await p.show('home'); await p.fill('#ask', 'учёба'); await p.waitForTimeout(200);
      check('видно, что откроется', /Учёба: Google Chrome, Visual Studio Code/.test(await p.text('.calc.on')), await p.text('.calc.on'));
      await p.shot('places-word');
      await p.keyboard.press('Enter'); await p.waitForTimeout(200);
      const [go] = await calls(p, 'places_go');
      check('Enter открыл место', go && go.name === 'Учёба' && go.spots.length === 2 && go.clear === true && go.spots[1].at.x === 960, go);
      check('карточка закрылась, в капсуле — имя', (await p.w(() => S.mode)) === 'compact' && /Учёба/.test(await p.text('#compact')), await p.text('#compact'));
      await p.w(() => W.emit('places', { name: 'Учёба', ready: 1, total: 2, done: false, lost: [] })); await p.waitForTimeout(100);
      check('ход открытия', /Учёба ?1 из 2/.test(await p.text('#compact')), await p.text('#compact'));
      await p.w(() => W.emit('places', { name: 'Учёба', ready: 2, total: 2, done: true, lost: [] })); await p.waitForTimeout(700);
      check('всё на местах, рядом «Вернуть»', /Учёба: всё на местах/.test(await p.text('#compact')) && /Вернуть как было/.test(await p.w(() => $('#drop').innerHTML)), await p.text('#compact'));
      await p.shot('places-done');
      await p.w(() => actions.drop('place-undo')); await p.waitForTimeout(150); check('«Вернуть» возвращает окна', (await calls(p, 'places_back')).length === 1);
      await p.w(() => W.emit('places', { back: true })); await p.waitForTimeout(100); check('второй раз возвращать нечего', (await p.w(() => S.pl.back)) === false);
    },
    async lost() {
      const p = await page({}, { places: [STUDY] });
      await p.click('.pl-go'); await p.waitForTimeout(100);
      await p.w(() => W.emit('places', { name: 'Учёба', ready: 1, total: 2, done: true, lost: ['Visual Studio Code'] })); await p.waitForTimeout(300);
      check('честно сказано, чего нет', /Учёба: нет Visual Studio Code/.test(await p.text('#compact')), await p.text('#compact'));
      await p.show('places'); check('на странице — «Вернуть окна»', /Вернуть окна, как стояли/.test(await p.text('.body')));
    },
    async edit() {
      const p = await page({}, { places: [STUDY, { ...STUDY, id: 'p2', name: 'Игра', spots: [DISCORD] }] });
      await p.click('[data-a="place-edit"][data-v="p1"]'); await p.waitForTimeout(200);
      check('правка помещается', await fits(p)); await p.shot('places-edit');
      await p.fill('#plsite', 'classroom.google.com'); await p.keyboard.press('Enter'); await p.waitForTimeout(200);
      let [a] = await kept(p); check('сайт добавлен', a.spots.length === 3 && a.spots[2].open === 'https://classroom.google.com/' && a.spots[2].name === 'classroom.google.com' && (await p.w(() => $('#plsite').value)) === '', a.spots[2]);
      await p.fill('#plsite', 'просто слова'); await p.click('[data-a="place-site"]'); await p.waitForTimeout(150); check('не адрес — не добавит', /не похоже на адрес/.test(await p.text('.hint.bad')) && (await kept(p))[0].spots.length === 3);
      await p.fill('#plname', 'Универ'); await p.keyboard.press('Enter'); await p.waitForTimeout(200); check('переименовал', (await kept(p))[0].name === 'Универ' && /Универ/.test(await p.text('.pl')));
      await p.fill('#plname', 'игра'); await p.keyboard.press('Enter'); await p.waitForTimeout(200); check('двух одинаковых имён нет', (await kept(p))[0].name === 'Универ' && /уже есть/.test(await p.text('.hint.bad')));
      await p.click('[data-a="place-clear"]'); await p.click('[data-a="place-drop"][data-v="p1:1"]'); await p.waitForTimeout(150);
      [a] = await kept(p); check('не сворачивать остальное, убрать программу', a.clear === false && a.spots.map((s) => s.name).join() === 'Google Chrome,classroom.google.com', a);
      await p.click('[data-a="place-again"]'); await p.waitForTimeout(200);
      [a] = await kept(p); check('«Запомнить, как сейчас»: окна новые, сайт остался', a.spots.map((s) => s.name).join() === 'Google Chrome,Visual Studio Code,Discord,classroom.google.com' && a.name === 'Универ', a.spots.map((s) => s.name));
      await p.click('[data-a="place-del"]'); await p.waitForTimeout(100); check('удаление — со второго раза', (await kept(p)).length === 2 && /Точно/.test(await p.text('[data-a="place-del"]')));
      await p.click('[data-a="place-del"]'); await p.waitForTimeout(150); check('удалено', (await kept(p)).map((x) => x.id).join() === 'p2');
    },
    async line() {
      const p = await page({}, {});
      await p.show('home'); await p.fill('#ask', 'запомни место работа'); await p.keyboard.press('Enter'); await p.waitForTimeout(300);
      const got = await kept(p); check('из строки: всё, кроме свёрнутого', got.length === 1 && got[0].name === 'работа' && got[0].spots.length === 3, got);
      check('в капсуле — что запомнил', /работа ?3 окна/.test(await p.text('#compact')), await p.text('#compact'));
      const q = await open({ windows: [], screens: SCREENS }); await q.show('home'); await q.fill('#ask', 'запомни место пусто'); await q.keyboard.press('Enter'); await q.waitForTimeout(300);
      check('нет окон — так и сказано', /Не запомнил/.test(await q.text('#compact')) && !(await kept(q)).length, await q.text('#compact'));
    },
    async many() {
      const p = await page({}, { places: Array.from({ length: 6 }, (_, i) => ({ ...STUDY, id: 'p' + i, name: ['Учёба', 'Работа', 'Игра', 'Очень длинное имя места', 'Музыка', 'Вечер'][i] })) }, { scale: 2 });
      check('шесть мест: ничего не вылезает', await fits(p)); await p.shot('places-many');
      const from = (await calls(p, 'places_go')).length; await p.w(() => setMode('compact')); await p.waitForTimeout(200);
      const n = await p.w(() => W.all.filter((x) => x[0] === 'places_look').length); await p.waitForTimeout(3000);
      check('закрыл карточку — больше не смотрит, что открыто', (await p.w(() => W.all.filter((x) => x[0] === 'places_look').length)) === n && from === 0);
    },
  };
};
