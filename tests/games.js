// «Проверка ПК», «Разбор игры», «Отчёт для Claude», вкладка «Игра».
const { PC } = require('./fake.js');
const PLAY = { exe: 'cyberpunk2077.exe', name: 'Cyberpunk 2077', mins: 74, hz: 165, fps: 87, low: 52, limit: 'gpu', cpu: 46, gpu: 98, temp: 74, vram: 97, ram: 71, ping: 24, spikes: 0.4, lost: 0, composed: false, hdd: false };
module.exports = ({ open, check }) => ({
  async procs() {
    const procs = [{ name: 'chrome.exe', cpu: 12.4, ram_mb: 1890, count: 24, keep: false }, { name: 'steam.exe', cpu: 0.4, ram_mb: 640, count: 7, keep: true }, { name: 'Discord.exe', cpu: 0, ram_mb: 412, count: 6, keep: false }];
    const p = await open({ procs }, { saved: { lastGame: 'cs2.exe' } });
    await p.show('game'); await p.waitForTimeout(400);
    const xs = await p.w(() => [...document.querySelectorAll('.proc')].map((r) => [...r.querySelectorAll('.p-val')].map((v) => Math.round(v.getBoundingClientRect().left))));
    check('столбцы стоят ровно', xs.length === 3 && xs.every((x) => x.join() === xs[0].join()), xs);
    const t = await p.text('#card .scroll');
    check('доли процента видны', /12%/.test(t) && /0,4%/.test(t) && / 0%/.test(t), t);
    check('последняя игра на месте', /Counter-Strike 2|cs2/i.test(await p.text('#card .body')));
    await p.w(() => document.querySelector('.proc').scrollIntoView({ block: 'center' })); await p.waitForTimeout(200);
    await p.shot('games-procs');
  },
  // Строка в игре: цифры меняются на месте, а сама строка собирается заново, только когда в ней что-то появилось или пропало.
  async bar() {
    const p = await open({}, { size: [620, 80] });
    await p.w(() => {
      window.fps = (n, more) => ({ state: 'ok', fps: n, low: n * 0.7, frame_ms: 1000 / n, latency_ms: 9, latency: 'pc', mode: 'Hardware: Independent Flip', frames: 200, total: n, ...more });
      window.load = (cpu, more) => ({ cpu, core: 80, ram: 61, ram_used_gb: 19.4, ram_total_gb: 32, gpu: { name: 'RTX 4070', load: 90, temp: 61, vram: 44 }, down: 41000, up: 900, ...more });
      W.emit('game', { on: true, exe: 'cs2.exe', pid: 7 }); W.emit('stats', load(41)); W.emit('ping', { ms: 21 }); W.emit('fps', fps(243));
    });
    const kept = await p.w(() => {
      const icon = gamebar.querySelector('svg'), number = gamebar.querySelector('b'), before = gamebar.innerText;
      W.emit('stats', load(47)); W.emit('ping', { ms: 34 }); W.emit('fps', fps(251));
      return [icon.isConnected && icon === gamebar.querySelector('svg') && number === gamebar.querySelector('b'), before.replace(/\s+/g, ' '), gamebar.innerText.replace(/\s+/g, ' ')];
    });
    check('цифры новые, а строка та же', kept[0] && /^243/.test(kept[1]) && /^251/.test(kept[2]) && /47%/.test(kept[2]) && /34/.test(kept[2]), kept);
    const red = await p.w(() => { W.emit('fps', fps(24)); return [...gamebar.querySelectorAll('.hot')].map((e) => e.innerText.trim()); });
    check('мало кадров — цифра краснеет', red.length === 1 && /^24/.test(red[0]), red);
    // Кадры идут — остальное показывается вместе с ними; замолчали — само. Диктовка не ждёт никогда.
    const waits = await p.w(() => {
      const now = () => gamebar.innerText.replace(/\s+/g, ' '), seen = [];
      W.emit('fps', fps(200)); W.emit('ping', { ms: 77 }); W.emit('stats', load(52)); seen.push(now());
      S.talkBar = { ic: 'clip', text: 'вставлено', until: Date.now() + 4500 }; render(); seen.push(now());
      S.talkBar = null; W.emit('ping', { ms: 78 }); W.emit('fps', fps(201)); seen.push(now());
      W.emit('fps', { state: 'wait' }); W.emit('ping', { ms: 79 }); seen.push(now());
      W.emit('fps', fps(202)); fpsAt -= 1000; W.emit('ping', { ms: 80 }); seen.push(now());
      return seen;
    });
    check('пинг и нагрузка ждут цифр счётчика', /^200/.test(waits[0]) && !/77|52%/.test(waits[0]) && /^201/.test(waits[2]) && /78/.test(waits[2]) && /52%/.test(waits[2]), waits);
    check('диктовка видна сразу', /вставлено/.test(waits[1]) && !/вставлено/.test(waits[2]), waits);
    check('счётчик молчит — пинг рисуется сам', /79/.test(waits[3]) && /^202/.test(waits[4]) && /80/.test(waits[4]), waits);
    // Что бы ни пришло и в каком порядке, строка такая же, как собранная с нуля.
    const wrong = await p.w(() => {
      const pick = (...of) => of[Math.floor(Math.random() * of.length)], clean = document.createElement('div'), bad = [];
      for (let i = 0; i < 600; i++) {
        pick(() => W.emit('fps', pick(fps(20 + Math.random() * 300), fps(144, { latency_ms: null }), fps(60, { low: 0 }), { state: 'wait' })),
          () => W.emit('stats', load(Math.round(Math.random() * 100), pick({}, { gpu: null }, { down: null }, { ram: 95 }))),
          () => W.emit('ping', { ms: pick(null, 12, 140) }), () => { S.power = pick(null, { has_battery: true, percent: 11, plugged: false }, { has_battery: true, percent: 80, plugged: true }); gameBar(); },
          () => { if (Math.random() < 0.2) setBarMode(pick('modest', 'standard', 'info')); })();
        gameBar();
        clean.innerHTML = barHTML(S.barMode, { stats: S.stats, fps: S.fps, ping: S.ping, periph: S.periph, power: S.power, talk: talkBar() });
        if (clean.innerHTML !== gamebar.innerHTML) bad.push([i, clean.innerText, gamebar.innerText]);
      }
      return bad.slice(0, 3);
    });
    check('600 перемен подряд — строка всегда верная', !wrong.length, wrong);
    await p.w(() => { S.power = null; setBarMode('info'); W.emit('stats', load(41)); W.emit('ping', { ms: 21 }); W.emit('fps', fps(243)); }); await p.waitForTimeout(200);
    await p.shot('games-bar');
  },
  async last() {
    let p = await open({}, { saved: { lastGame: 'saar.exe' } });
    check('Saar из последней игры убран', (await p.w(() => [S.gameExe, store.get('lastGame', '-')])).join('|') === '|', await p.w(() => [S.gameExe, store.get('lastGame', '-')]));
    await p.w(() => W.emit('game', { on: true, exe: 'cs2.exe', pid: 7 })); await p.waitForTimeout(200);
    check('в игре её имя известно сразу', (await p.w(() => S.gameExe)) === 'cs2.exe');
    check('но ещё не запомнено', (await p.w(() => store.get('lastGame', '-'))) === '');
    await p.w(() => W.emit('game', { on: false })); await p.waitForTimeout(200);
    check('мелькнула — забыта', (await p.w(() => S.gameExe)) === '');
    await p.w(() => { W.emit('game', { on: true, exe: 'cs2.exe', pid: 7 }); W.emit('game-sure', 'cs2.exe'); }); await p.waitForTimeout(200);
    await p.w(() => W.emit('game', { on: false })); await p.waitForTimeout(200);
    check('минута — запомнена', (await p.w(() => [S.gameExe, store.get('lastGame', '-')])).join('|') === 'cs2.exe|cs2.exe');
    p = await open({}, { saved: { lastGame: 'cs2.exe' } });
    check('настоящая игра остаётся', (await p.w(() => S.gameExe)) === 'cs2.exe');
  },
  async checkup() {
    const p = await open();
    await p.show('checkup');
    let t = await p.text('#card .body');
    check('четыре важных совета', /4 совета для игр/.test(t), t);
    check('монитор первым', /^4 совета.*?Главный монитор, 2560×1440, работает на 60 Гц, а умеет 165/.test(t), t.slice(0, 400));
    check('память, запись, окно', /2133 МГц, а рассчитана на 3200/.test(t) && /пишет экран в фоне/.test(t) && /Оптимизация игр в окне/.test(t));
    check('мышь — по желанию', /По желанию Ускорение мыши/.test(t), t);
    check('в порядке', /игровой режим/.test(t) && /драйвер свежий/.test(t) && /Resizable BAR/.test(t));
    await p.shot('games-checkup');
    await p.click('[data-a="ck-fix"][data-v="recording"]'); await p.waitForTimeout(500);
    t = await p.text('#card .body');
    check('запись выключена', JSON.stringify(await p.w(() => W.calls.filter((c) => c[0] === 'checkup_set'))) === '[["checkup_set",{"what":"recording","on":false}]]', await p.w(() => W.calls));
    check('осталось три, можно вернуть', /3 совета/.test(t) && /Уже поменяно отсюда Запись в фоне выключена Вернуть/.test(t), t);
    await p.click('[data-a="ck-undo"]'); await p.waitForTimeout(400);
    check('вернул', (await p.w(() => W.pc.recording)) === true && /4 совета/.test(await p.text('#card .body')), await p.w(() => W.calls));
    await p.click('[data-a="ck-fix"][data-v^="rate"]'); await p.waitForTimeout(400);
    check('частота на пробу', /Сейчас 165 Гц\. Картинка на месте\? если не ответить, через 1[45] с вернётся 60 Гц/.test(await p.text('#card .body')), await p.text('#card .body'));
    await p.shot('games-rate');
    await p.waitForTimeout(1100);
    check('отсчёт идёт', /через 1[34] с/.test(await p.text('#card .body')), (await p.text('#card .body')).slice(0, 200));
    await p.click('[data-a="ck-rate"][data-v="1"]'); await p.waitForTimeout(500);
    check('оставил 165', (await p.w(() => W.pc.rates[0].hz)) === 165 && /Монитор работает на 165 Гц/.test(await p.text('#card .body')), await p.text('#card .body'));
    await p.w(() => W.emit('rate-back')); await p.waitForTimeout(200);
    await p.click('[data-a="ck-ask"]'); await p.waitForTimeout(400);
    const mini = await p.w(() => W.calls.find((c) => c[0] === 'mini_open')), url = mini && decodeURIComponent(mini[1].url || '');
    check('вопрос Claude с платой', /B550M DS3H/.test(url) && /2133 МГц, рассчитана на 3200/.test(url), mini);
  },
  async good() {
    const pc = JSON.parse(JSON.stringify(PC)); Object.assign(pc, { recording: false, windowed: true, pointer: false }); pc.rates[0].hz = 165; pc.ram.forEach((s) => { s.now = 3200; });
    const p = await open({ pc }); await p.show('checkup');
    check('всё настроено', /Для игр всё настроено/.test(await p.text('#card .body')), await p.text('#card .body'));
    await p.shot('games-good');
    await p.show('game'); check('на «Игре» — всё хорошо', /Проверка ПК всё хорошо/.test(await p.text('.duo')), await p.text('.duo'));
    // Отказ Windows и ноутбук от батареи.
    const l = JSON.parse(JSON.stringify(PC)); l.laptop = true;
    const q = await open({ pc: l, ok: false }); await q.w(() => W.emit('power', { value: { has_battery: true, plugged: false, percent: 60 }, initial: true })); await q.show('checkup');
    const t = await q.text('#card .body');
    check('ноутбук от батареи: ни частоты, ни памяти', !/Гц, а умеет/.test(t) && !/МГц, а/.test(t), t);
    await q.click('[data-a="ck-fix"][data-v="recording"]'); await q.waitForTimeout(300);
    check('Windows не дала', /Windows не дала это поменять/.test(await q.text('#card .body')), await q.text('#card .body'));
    // Виртуальная машина: почти ничего не известно — без выдумок.
    const v = await open({ pc: { win11: false, windows: 'Windows Server 2022 Datacenter 21H2 (20348.1)', cpu: 'AMD EPYC', laptop: false, name: '', ram: [], rates: [{ device: 'D', main: true, w: 1024, h: 768, hz: 64, best: 64 }], cards: [], game_mode: true, recording: false, windowed: null, plan: '381b4222-f694-41f0-9685-ff5bb260df2e', pointer: false, disk_free: 90, disk_total: 150, days: 0 } });
    await v.show('checkup'); check('на виртуальной машине спокойно', /Для игр всё настроено/.test(await v.text('#card .body')), await v.text('#card .body'));
  },
  async play() {
    const p = await open(); await p.show('play');
    check('пусто — объяснение', /Поиграй хотя бы пять минут/.test(await p.text('#card .body')), await p.text('#card .body'));
    await p.w(() => setMode('compact')); await p.show('checkup'); await p.w(() => { go('home'); setMode('compact'); }); await p.waitForTimeout(300);
    await p.w((x) => W.emit('played', x), PLAY); await p.waitForTimeout(700);
    check('капсула: разбор', /Разбор · Cyberpunk 2077 87 FPS/.test(await p.text('#compact')), await p.text('#compact'));
    await p.shot('games-capsule', [160, 0, 440, 70]);
    await p.w(() => { S.page = null; setMode('open'); }); await p.waitForTimeout(800);
    let t = await p.text('#card .body');
    check('упиралась в видеокарту', /^Упиралась в видеокарту Cyberpunk 2077 · 1 ч 14 мин/.test(t), t.slice(0, 200));
    check('совет про монитор, текстуры и тени', /умеет 165/.test(t) && /качество текстур/.test(t) && /объёмный туман/.test(t), t);
    await p.shot('games-play');
    await p.w((x) => W.emit('played', { ...x, fps: 96, low: 60 }), PLAY); await p.waitForTimeout(400);
    check('второй раз то же — молчит', (await p.w(() => W.notes.filter((n) => /^play got/.test(n)).pop())).endsWith('fresh=0'), await p.w(() => W.notes.filter((n) => /^play/.test(n))));
    check('сравнение с прошлым', /в прошлый раз 87/.test(await p.text('#card .body')), await p.text('#card .body'));
    await p.w((x) => W.emit('played', { ...x, exe: 'cs2.exe', name: 'Counter-Strike 2', fps: 243, low: 118, limit: 'cpu', gpu: 58, vram: 44, lost: 1.6, spikes: 4.2, mins: 52 }), PLAY); await p.waitForTimeout(500);
    t = await p.text('#card .body');
    check('процессор и сеть', /^Упиралась в процессор/.test(t) && /Подводил интернет/.test(t) && /занята лишь на 58 %/.test(t), t);
    check('прошлые игры кнопками', /Раньше Cyberpunk 2077 · 96/.test(t), t);
    await p.shot('games-play-cpu');
    await p.click('[data-a="play-ask"]'); await p.waitForTimeout(300);
    const mini = await p.w(() => W.calls.find((c) => c[0] === 'mini_open'));
    check('вопрос Claude про игру', /Counter-Strike 2/.test(decodeURIComponent(mini[1].url)) && /RTX 3060/.test(decodeURIComponent(mini[1].url)), mini);
    // Без FPS: есть только загрузка.
    const q = await open({ access: 'none' }); await q.show('checkup');
    await q.w((x) => W.emit('played', { ...x, fps: null, low: null, vram: null, temp: null, ping: null, limit: '' }), PLAY); await q.show('play');
    check('без разрешения — кнопка «Разрешить»', /FPS и рывки Saar увидит с разрешения/.test(await q.text('#card .body')), await q.text('#card .body'));
  },
  async report() {
    const p = await open({ own: { idle: [35, 0.42], game: [51, 0.8] } }, { saved: { faults: [{ at: Date.now(), text: 'x is not a function', place: 'app.js:12', n: 3 }] } }); await p.show('report');
    const v = await p.w(() => document.querySelector('#report').value);
    check('отчёт собран', /^Что случилось: \n\nSaar 0\.37\.0 · Windows 11 24H2/.test(v) && /RTX 3060 12 ГБ/.test(v) && /2133 из 3200/.test(v) && /60 Гц из 165/.test(v), v);
    check('сбои и события', /rest\.rs:88/.test(v) && /app\.js:12 x is not a function ×3/.test(v) && /thrift on=true/.test(v), v);
    check('сколько Saar занимает без дела', /Память Saar: 104 МБ.*; без дела 35 МБ и 0,4 % ядра; в игре 51 МБ и 0,8 % ядра; FPS/.test(v), v);
    await p.shot('games-report');
    await p.w(() => { const e = document.querySelector('#report'); e.focus(); }); await p.keyboard.type('перевод пропал');
    check('курсор в первой строке', /^Что случилось: перевод пропал\n/.test(await p.w(() => document.querySelector('#report').value)), (await p.w(() => document.querySelector('#report').value)).slice(0, 60));
    await p.click('[data-a="report-copy"]'); await p.waitForTimeout(300);
    check('скопирован с его словами', /^Что случилось: перевод пропал\n/.test((await p.w(() => W.calls.find((c) => c[0] === 'copy_text')))[1].text), await p.w(() => W.calls));
    check('кнопка: скопировано', /Скопировано/.test(await p.text('[data-a="report-copy"]')));
    // «Настройки»: открытые, они и сами занимают память, поэтому рядом — сколько без дела. Помнится и после перезапуска.
    await p.w(() => { W.own = { now: 118 }; }); await p.show('settings');
    check('в «Настройках» — и сейчас, и без дела', /занимает 118 МБ памяти, а без дела 35/.test(await p.text('#card .body')), (await p.text('#card .body')).slice(0, 160));
    check('замер запомнился', await p.w(() => JSON.stringify(store.get('idle'))) === '{"v":"0.37.0","calm":[35,0.42],"game":[51,0.8]}', await p.w(() => JSON.stringify(store.get('idle'))));
  },
  async rest() {
    const p = await open(); await p.show('game');
    check('две кнопки вверху', /Проверка ПК 4 совета Разбор игры после игры/.test(await p.text('.duo')), await p.text('.duo'));
    await p.shot('games-game');
    await p.show('settings'); await p.w(() => { document.querySelector('#card .body').scrollTop = 9999; }); await p.waitForTimeout(300);
    check('настройки: советы и отчёт', /Советы для игр: сказать, что нашлось/.test(await p.text('#card .body')) && /Отчёт для Claude/.test(await p.text('#card .body')));
    await p.shot('games-settings');
    for (const [word, kind] of [['проверка пк', 'checkup'], ['оптимизация', 'checkup'], ['fps', 'checkup'], ['ghjdthrf', 'checkup'], ['разбор', 'play'], ['отчёт', 'report'], ['отчет', 'report'], ['отчёт за год', ''], ['fps drops cs2', '']]) {
      const q = await p.w((t) => { const r = quickTry(t); return r ? r.kind : ''; }, word); check(`строка: ${word}`, q === kind, q);
    }
    // Сам говорит: один раз, потом молчит; пропало и вернулось — снова.
    await p.w(() => { go('home'); setMode('compact'); ckNextAt = 0; ckTick(); }); await p.waitForTimeout(500);
    check('сказал тихо', /Для игр: 4 совета/.test(await p.text('#compact')), [await p.text('#compact'), await p.w(() => W.notes.slice(-5))]);
    await p.shot('games-said', [100, 0, 560, 70]);
    await p.w(() => { ckDrop('checkup'); S.drop = null; ckNextAt = 0; ckTick(); }); await p.waitForTimeout(300);
    check('второй раз молчит', !(await p.w(() => S.notices.some((n) => n.key === 'checkup'))));
    await p.w(() => { W.pc.rates[0].hz = 165; ckNextAt = 0; ckTick(); }); await p.waitForTimeout(300);
    await p.w(() => { W.pc.rates[0].hz = 60; ckNextAt = 0; ckTick(); }); await p.waitForTimeout(400);
    check('частота снова упала — сказал снова', (await p.w(() => (S.notices.find((n) => n.key === 'checkup') || {}).title || '')).includes('60 Гц'), await p.w(() => W.notes.slice(-4)));
  },
  async windows10() {
    // ПК с Windows 10, памятью на 2400 из 3200 и своей схемой питания: только то, что правда можно исправить.
    const pc = { win11: false, windows: 'Windows 10 22H2 (19045.7725)', cpu: 'Intel Core i7', laptop: false, name: 'PC',
      ram: [1, 2, 3, 4].map(() => ({ gb: 8, kind: 'DDR4', part: 'KF3200C16D4/8GX', now: 2400, rated: 3200 })),
      rates: [{ device: '\\\\.\\DISPLAY1', main: true, w: 1920, h: 1080, hz: 180, best: 180 }],
      cards: [{ name: 'NVIDIA GeForce RTX 4070', maker: 'nvidia', vram_mb: 12282, outputs: 1, date: '2026-12-02', driver: '32.0.16.1088', rebar: true }],
      game_mode: true, recording: false, windowed: null, plan: '57696e68-616e-6365-506f-776572000000', pointer: false, disk_free: 23, disk_total: 232, days: 7 };
    const p = await open({ pc }); await p.show('checkup');
    const t = await p.text('#card .body');
    check('память — да', /2400 МГц, а рассчитана на 3200/.test(t), t);
    check('монитор, игры в окне и мышь — нет', !/Гц, а умеет/.test(t) && !/Оптимизация игр в окне/.test(t) && !/Ускорение мыши/.test(t), t);
    await p.shot('games-windows10');
  },
});
