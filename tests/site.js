// Страница для скачивания: день на ней играют настоящие страницы Saar, поэтому перемена в src/ может его сломать.
// Здесь каждый час дня — на двух языках: островок делает то, о чём говорят слова рядом, и нигде нет ошибок.
const { execFileSync } = require('child_process'), path = require('path'), { site } = require('./fake.js');
let built = false;
module.exports = ({ open, check }) => {
  const day = async (lang, say) => {
    if (!built) { built = true; execFileSync(process.execPath, [path.join(__dirname, '..', 'site', 'build.js'), site]); }
    const p = await open({}, { bare: true, file: 'site/index.html#' + lang, size: [1440, 900] });
    await p.waitForTimeout(1500);
    const saar = p.frames().find((f) => /demo/.test(f.url()));
    const text = (sel) => saar.evaluate((s) => [...document.querySelectorAll(s)].map((e) => e.innerText).join(' ').replace(/\s+/g, ' ').trim(), sel);
    const hour = async (id, ms) => { await p.w((n) => { document.documentElement.style.scrollBehavior = 'auto'; const e = document.getElementById(n); scrollTo(0, e.offsetTop + innerHeight * 0.06); }, id); await p.waitForTimeout(ms); };
    const sees = async (what, sel, re) => { const t = await text(sel); check(`${lang}: ${what}`, re.test(t), t.slice(0, 160)); };
    await sees('первый экран — музыка', '#compact', say.song);
    await hour('morning', 3200); await sees('утро — привет', '#card', say.hello);
    await hour('copy', 900); await p.click('#copy-it'); await p.waitForTimeout(900); await sees('скопировал — рядом кнопки', '#compact', say.copied);
    await hour('quick', 6500); await sees('слово — окна на местах', '#compact', say.placed);
    check(`${lang}: окна видны`, await p.w(() => [...document.querySelectorAll('.desk *')].some((e) => e.getBoundingClientRect().width > 150)));
    await hour('call', 5200); check(`${lang}: созвон — музыка тише`, await saar.evaluate(() => Windows.sounds.list[0].volume === 25));
    await hour('game', 1600); check(`${lang}: игра — строка вместо островка`, await saar.evaluate(() => !!S.game && /\d/.test(document.querySelector('#gamebar').innerText)));
    await hour('night', 3200); await sees('вечер — день в цифрах', '#card', say.day);
    await hour('tomorrow', 1400); await sees('завтра — снова музыка', '#compact', say.song);
    check(`${lang}: шире экрана ничего`, await p.w(() => document.documentElement.scrollWidth <= innerWidth));
    check(`${lang}: версия из программы`, await p.w((v) => document.body.innerText.includes(v), require('../src-tauri/tauri.conf.json').version));
  };
  return {
    russian: () => day('ru', { song: /Тихая вода/, hello: /Доброе утро/, copied: /Скопировано/, placed: /учёба: всё на местах/, day: /6 ч 18 м/ }),
    english: () => day('en', { song: /Quiet water/, hello: /Good morning/, copied: /Copied/, placed: /study: everything is in place/i, day: /6 h 18 m/ }),
  };
};
