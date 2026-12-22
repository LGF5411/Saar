// Файлы в строке: поиск по мере набора, стрелки и Enter, слова «файл», «папка», «файлы», список вместо «Главной», забыть после закрытия.
const now = Math.floor(Date.now() / 1000), at = (name, place, size, days, folder) => ({ path: `C:\\Users\\me\\${place}\\${name}`, name, place, size, folder: !!folder, changed: now - days * 86400 });
const FILES = [
  at('Договор аренды.docx', 'Документы', 86000, 0), at('Договор аренды квартиры на Садовой, подписанный обеими сторонами, скан.pdf', 'Загрузки', 1240000, 1), at('договоры', 'Документы', 0, 40, true),
  at('Дача, вид с озера.jpg', 'Изображения', 3400000, 41), at('Договор 2024.lnk', 'Рабочий стол', 1100, 700), at('Отпуск <2026> & всё.mp4', 'Видео', 912000000, 160),
];
module.exports = ({ open, check }) => {
  const found = (p) => p.w(() => (S.files ? S.files.list.map((f) => f.name) : null));
  const calls = (p, cmd) => p.w((c) => W.calls.filter((x) => x[0] === c).map((x) => x[1]), cmd);
  const type = async (p, text) => { await p.fill('#ask', text); await p.waitForTimeout(320); };
  const home = async (world, more) => { const p = await open({ files: FILES, ...world }, more); await p.show('home'); return p; };
  return {
    async list() {
      const p = await home();
      const before = await p.w(() => $('#card').getBoundingClientRect().height);
      await type(p, 'договор');
      check('нашлось четыре', (await found(p)).length === 4, await found(p));
      check('«Главная» уступила место', await p.w(() => ['.qfiles', '.ask'].every((s) => document.querySelector('.body ' + s).offsetHeight) && !document.querySelector('.body .dock, .body .tile').offsetHeight));
      check('имя, место, дата и размер', /^Договор аренды\.docx ?Документы · сегодня в \d+:\d\d · 84,0 КБ/.test(await p.text('#qf0')), await p.text('#qf0'));
      check('ярлык без хвоста', /^Договор 2024 ?Рабочий стол/.test(await p.text('#qf3')), await p.text('#qf3'));
      check('найденные буквы ярче', (await p.w(() => document.querySelector('#qf0 mark').textContent)) === 'Договор');
      check('длинное имя не ломает строку', await p.w(() => { const b = document.querySelector('#qf1 b'), r = document.querySelector('#qf1').getBoundingClientRect(); return b.scrollWidth > b.clientWidth && document.querySelector('#qf1').offsetHeight === 56 && r.right <= document.querySelector('#card').getBoundingClientRect().right; }));
      check('карточка не выше окна', (await p.w(() => $('#card').getBoundingClientRect().height)) <= 708, before);
      await p.shot('files-list');
      await type(p, ''); check('стёр — «Главная» вернулась', (await found(p)) === null && (await p.w(() => !document.querySelector('.body.finding') && document.querySelector('.body .tile').offsetHeight > 0)));
    },
    async keys() {
      const p = await home();
      await type(p, 'договор');
      check('Enter без выбора — как раньше', (await p.w(() => S.files.sel)) === -1);
      await p.keyboard.press('ArrowDown'); await p.keyboard.press('ArrowDown'); await p.waitForTimeout(150);
      check('вниз — второй файл', (await p.w(() => [S.files.sel, $('#ask').getAttribute('aria-activedescendant'), document.querySelector('.qf.on').id].join())) === '1,qf1,qf1');
      check('курсор остался в строке', await p.w(() => document.activeElement === $('#ask')));
      await p.shot('files-picked');
      await p.keyboard.press('ArrowUp'); await p.keyboard.press('ArrowUp'); await p.waitForTimeout(100); check('вверх — снова строка', (await p.w(() => S.files.sel)) === -1);
      await p.keyboard.press('ArrowDown'); await p.keyboard.press('Enter'); await p.waitForTimeout(300);
      check('Enter открыл файл', JSON.stringify(await calls(p, 'launch_app')) === JSON.stringify([{ path: FILES[0].path }]), await calls(p, 'launch_app'));
      check('карточка закрылась, имена забыты', (await p.w(() => S.mode !== 'open' && !S.files)) && (await calls(p, 'files_close')).length === 1, await p.w(() => [S.mode, S.files]));
    },
    async folder() {
      const p = await home();
      await type(p, 'дача'); await p.keyboard.press('ArrowDown'); await p.keyboard.press('Shift+Enter'); await p.waitForTimeout(300);
      check('Shift+Enter — показать в папке', JSON.stringify(await calls(p, 'shelf_reveal')) === JSON.stringify([{ path: FILES[3].path }]) && !(await calls(p, 'launch_app')).length);
    },
    async words() {
      const p = await home();
      const kind = (t) => p.w((x) => { const q = quickTry(x); return q ? `${q.kind} ${q.find === undefined ? '' : q.find}`.trim() : ''; }, t);
      for (const [t, want] of [['файл договор', 'files договор'], ['Найди фото дача', 'files фото дача'], ['знайди договір', 'files договір'], ['папка сериалы', 'files папка сериалы'], ['файлы', 'files'], ['последние файлы', 'files'], ['find report', 'files report'], ['таймер 25', 'timer'], ['найди', '']]) check(`строка: ${t}`, (await kind(t)) === want, await kind(t));
      await type(p, 'файл договор');
      check('«файл …»: первый уже выбран', await p.w(() => S.files.sel === 0 && !!document.querySelector('#qf0.on') && !document.querySelector('.calc.on')));
      await p.shot('files-word');
      await p.keyboard.press('Enter'); await p.waitForTimeout(300); check('и Enter открывает его', (await calls(p, 'launch_app')).length === 1);
      await p.show('home'); await type(p, 'файл абракадабра'); check('нет такого — так и сказано', /Такого файла нет/.test(await p.text('.calc.on')) && !(await p.w(() => document.querySelector('.qf'))), await p.text('.calc'));
    },
    async commands() {
      const p = await home();
      for (const t of ['таймер 25', '100 usd в eur', 'перевод good morning', 'музыка 40', 'фокус 50', '?']) await type(p, t);
      check('командам файлы не нужны', !(await calls(p, 'files_find')).length, await calls(p, 'files_find'));
      await p.w(() => { S.filesOn = false; }); await type(p, 'договор');
      check('выключено — не ищет', !(await calls(p, 'files_find')).length && !(await p.w(() => quickTry('файл договор'))));
    },
    async more() {
      const p = await home({ reading: true });
      await type(p, 'договор'); await p.keyboard.press('ArrowDown'); await p.keyboard.press('ArrowDown'); await p.waitForTimeout(100);
      await p.w(() => { W.files.unshift({ path: 'C:\\новый.docx', name: 'Договор новый.docx', place: 'C:', size: 10, folder: false, changed: 1766400000 }); W.reading = false; W.emit('files-more'); }); await p.waitForTimeout(250);
      check('дочитал — выбранный остался выбранным', (await p.w(() => S.files.list[S.files.sel].name)) === FILES[1].name && (await p.w(() => S.files.sel)) === 2 && (await p.w(() => S.files.done)));
      const asked = (await calls(p, 'files_find')).length; await p.w(() => W.emit('files-more')); await p.waitForTimeout(150); check('дочитано — больше не спрашивает', (await calls(p, 'files_find')).length === asked);
      check('первый вопрос после открытия — «прочитай заново»', (await calls(p, 'files_find')).map((c) => c.fresh).join().startsWith('true,false'), (await calls(p, 'files_find')).map((c) => c.fresh));
    },
    async race() {
      const p = await home({ reading: true, slow: 200 });
      await p.fill('#ask', 'догов'); await p.waitForTimeout(400); await p.fill('#ask', 'договор а'); await p.waitForTimeout(120);
      await p.w(() => { W.emit('files-more'); W.reading = false; }); await p.waitForTimeout(60); await p.w(() => W.emit('files-more')); await p.waitForTimeout(900);
      check('имён прибавилось, пока ждал ответа, — ответ на новое слово не потерян', await p.w(() => S.files && S.files.q === 'договор а' && S.files.done && S.files.list.length === 2), await p.w(() => S.files && [S.files.q, S.files.done, S.files.list.length]));
      await p.fill('#ask', 'д'); await p.waitForTimeout(400); check('одной буквы мало', !(await p.w(() => S.files)) && !(await calls(p, 'files_find')).some((c) => c.query === 'д'));
      const n = (await calls(p, 'files_find')).length; 
      // Буквы идут из самой страницы: на медленной машине промежуток между ними иначе растягивается и команда уже не «быстрая».
      await p.w(async () => { const el = document.querySelector('#ask'); for (const t of ['та', 'тайм', 'таймер', 'таймер 25']) { el.value = t; el.dispatchEvent(new Event('input', { bubbles: true })); await new Promise((go) => setTimeout(go, 60)); } }); await p.waitForTimeout(400);
      check('быстро набранная команда имён не читает', (await calls(p, 'files_find')).length === n, (await calls(p, 'files_find')).slice(n));
    },
    async mouse() {
      const p = await home({ thumb: 'data:image/gif;base64,R0lGODlhAQABAIAAAP///wAAACH5BAEAAAAALAAAAAABAAEAAAICRAEAOw==' });
      await type(p, 'договор');
      check('миниатюры пришли', await p.w(() => document.querySelectorAll('.qf-ic img').length === 4));
      await p.hover('#qf1'); await p.waitForTimeout(150);
      check('под мышью — кнопки', await p.w(() => document.querySelector('#qf1 .qf-acts').offsetWidth >= 88 && !document.querySelector('#qf0 .qf-acts').offsetWidth));
      await p.shot('files-hover');
      await p.click('#qf1 [data-a="file-shelf"]'); await p.waitForTimeout(250); check('«На полку»', (await p.w(() => S.shelf.map((f) => f.path).join())) === FILES[1].path && (await p.w(() => S.mode)) === 'open', await p.w(() => S.shelf));
      const box = await p.w(() => { const r = document.querySelector('#qf0').getBoundingClientRect(); return [r.x + 160, r.y + 20]; });
      await p.mouse.move(...box); await p.mouse.down(); await p.mouse.move(box[0] + 4, box[1] + 30); await p.mouse.move(box[0], box[1] + 90); await p.waitForTimeout(200);
      check('потянул — файл уходит сам', JSON.stringify(await calls(p, 'shelf_drag')) === JSON.stringify([{ paths: [FILES[0].path] }]), await calls(p, 'shelf_drag'));
      await p.mouse.up(); await p.waitForTimeout(100); check('и не открывается', !(await calls(p, 'launch_app')).length);
    },
    async setting() {
      const p = await open({ files: FILES }); await p.show('settings');
      check('строка в «Настройках»', /Файлы в быстрой строке/.test(await p.text('.body')));
      await p.click('[data-a="files-on"]'); await p.waitForTimeout(200); check('выключается', (await p.w(() => [S.filesOn, localStorage.getItem('saar.filesOn'), document.querySelector('[data-a="files-on"]').getAttribute('aria-checked')].join())) === 'false,false,false');
    },
  };
};
