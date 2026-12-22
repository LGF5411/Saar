// Перевод с экрана и живой перевод: карточка, строка, окно выделения, окно поверх игры.
const { hasModel } = require('./fake.js');
module.exports = ({ open, check }) => {
  const snip = (world) => open(world, { file: 'snip.html', scale: 2, size: [1280, 720] });
  return {
  async card() {
    const p = await open();
    await p.w(() => W.emit('live-on', { app: 'Google Chrome' })); await p.waitForTimeout(500);
    check('капсула: перевожу', /Перевожу · Google Chrome/.test(await p.text('#compact')), await p.text('#compact'));
    await p.shot('live-capsule', [160, 0, 440, 70]);
    await p.w(() => setMode('open')); await p.waitForTimeout(700);
    await p.shot('live-card-empty');
    const said = [['Who told you that?', 'Кто тебе это сказал?'], ['The bridge is gone. We have to find\nanother way before the sun goes down.', 'Моста больше нет. Мы должны найти другой путь, пока не зашло солнце.'], ["Listen to me carefully. If something happens, run and don't look back.", 'Послушай меня внимательно. Если что-то случится, беги и не оглядывайся.'], ["We're out of time!", 'У нас нет времени!']];
    await p.w((said) => said.forEach(([src, out], i) => W.emit('live-said', { n: i + 1, src, out })), said); await p.waitForTimeout(500);
    check('последняя реплика сверху', /^У нас нет времени!/.test(await p.text('.lv')), await p.text('.lv'));
    check('четыре реплики', /4 реплики/.test(await p.text('#card .sub')), await p.text('#card .sub'));
    await p.shot('live-card');
    await p.click('.lv >> nth=1'); await p.waitForTimeout(200);
    check('реплика скопирована', (await p.w(() => W.calls.find((c) => c[0] === 'copy_text')))[1].text === said[2][1], await p.w(() => W.calls));
    await p.click('[data-a="live-pause"]'); check('пауза', JSON.stringify(await p.w(() => W.calls.find((c) => c[0] === 'live_pause'))) === '["live_pause",{"on":true}]', await p.w(() => W.calls));
    await p.w(() => W.emit('live-paused', true)); await p.waitForTimeout(300);
    check('на паузе', /на паузе/.test(await p.text('#card .title')) && /Дальше/.test(await p.text('#card')), await p.text('#card'));
    await p.shot('live-paused');
    await p.click('[data-a="live-zoom"][data-v="1"]'); check('крупнее', JSON.stringify(await p.w(() => W.sent.find((c) => c[0] === 'live-size'))) === '["live-size",1.15]', await p.w(() => W.sent));
    await p.w(() => W.emit('media', { app: 'Spotify.exe', title: 'Song', artist: 'Band', playing: true, position_ms: 1000, duration_ms: 200000 }));
    await p.click('[data-a="live-stop"]'); check('убрать', await p.w(() => W.calls.some((c) => c[0] === 'live_stop')));
    await p.w(() => W.emit('live-off')); await p.waitForTimeout(500);
    check('после «Убрать» — музыка', /Song/.test(await p.text('#compact')), await p.text('#compact'));
    await p.w(() => W.emit('live-on', { app: 'Google Chrome' })); await p.waitForTimeout(600);
    check('музыка впереди, перевод кружком', /Song/.test(await p.text('#compact')) && /Живой перевод/.test(await p.w(() => document.querySelector('#bubble').getAttribute('aria-label'))), await p.text('#compact'));
    await p.shot('live-beside-music', [160, 0, 440, 70]);
  },
  async read() {
    const p = await open({ read: { en: false, busy: false } });
    await p.w(() => W.emit('live-on', { app: 'Google Chrome' })); await p.waitForTimeout(400);
    await p.w(() => { W.emit('live-said', { n: 1, src: 'Who told you that?', out: 'Кто тебе это сказал?' }); setMode('open'); }); await p.waitForTimeout(700);
    const row = () => p.w(() => { const e = [...document.querySelectorAll('.set')].find((x) => /Читать английский точнее/.test(x.innerText)); return e ? e.innerText.replace(/\s+/g, ' ') : null; });
    check('в карточке предложено английское', /путаются/.test(await row() || '') && /Добавить/.test(await row() || ''), await row());
    await p.shot('live-read');
    await p.click('[data-a="read-add"]'); await p.waitForTimeout(200);
    check('попросили Windows', await p.w(() => W.all.some((c) => c[0] === 'read_add')));
    check('скачивает', /Windows скачивает/.test(await row() || '') && !/Добавить/.test(await row() || ''), await row());
    await p.w(() => W.emit('read', { en: false, busy: false, error: 'ты нажал «Нет», можно попробовать ещё раз' })); await p.waitForTimeout(200);
    check('отказался — можно ещё раз', /ещё раз/.test(await row() || '') && /Добавить/.test(await row() || ''), await row());
    await p.w(() => W.emit('read', { en: true, busy: false, error: '' })); await p.waitForTimeout(200);
    check('готово', /готово/.test(await row() || '') && !/Добавить/.test(await row() || ''), await row());
    await p.w(() => { W.read = { en: false, busy: false }; go('settings'); }); await p.waitForTimeout(500);
    check('в «Настройках»', /Добавить/.test(await row() || ''), await row());
    const q = await open({ read: { en: true, busy: false } });
    await q.w(() => { W.emit('live-on', { app: 'VLC' }); setMode('open'); }); await q.waitForTimeout(500);
    check('английское есть — ничего не предлагаем', await q.w(() => ![...document.querySelectorAll('.set')].some((x) => /Читать английский точнее/.test(x.innerText))));
    await q.w(() => go('settings')); await q.waitForTimeout(400);
    check('и в «Настройках»', await q.w(() => ![...document.querySelectorAll('.set')].some((x) => /Читать английский точнее/.test(x.innerText))));
  },
  async quick() {
    const p = await open();
    for (const t of ['живой перевод', 'Субтитры', 'следи за текстом', 'живий переклад', 'live translate', 'subtitles']) check(`строка: ${t}`, (await p.w((t) => (quickTry(t) || {}).kind, t)) === 'live');
    for (const [t, kind] of [['перевод good morning', 'tr'], ['перевод', 'trscreen'], ['live music', undefined]]) check(`не перепутать: ${t}`, (await p.w((t) => (quickTry(t) || {}).kind, t)) === kind, await p.w((t) => quickTry(t), t));
    for (const [t, kind, v] of [['дшму', 'live'], ['ыгиешедуы', 'live'], [';bdjq gthtdjl', 'live'], ['uhjvrjcnm 30', 'vol', 30], ['yfgjvyb xthtp 20 vby xfq', 'rem'], ['ghbdtn', undefined], ['сдфгву привет', undefined], ['дшму ьгышс', undefined], ['gthtdjl ghbdtn', undefined], ['курс доллара', undefined], ['how to', undefined]])
      check(`другая раскладка: ${t}`, await p.w(([t, kind, v]) => { const q = quickTry(t) || {}; return q.kind === kind && (v === undefined || q.v === v); }, [t, kind, v]), await p.w((t) => quickTry(t), t));
    // Как в настоящей Windows 11: у программ бывают имена, похожие на наши команды.
    const kept = await p.w(() => { const was = S.apps; S.apps = ['Live captions', 'Notepad', 'Steam', 'Yuzu', 'Phone Link', 'Mark Text', 'Focus To-Do', 'Free Download Manager', 'Claude', 'Калькулятор', 'Телефон', 'Звукозапись', 'Таймер Про'].map((name) => ({ id: name, name })); return !!was; });
    for (const [t, want] of [['live', 'live'], ['дшму', 'live'], ['Дшму', 'live'], ['дшму сфз', 'app Live captions'], ['live cap', 'app Live captions'], ['captions', 'app Live captions'], ['ащсгы', 'focus'], ['акуу', 'free'], ['ьфкл', 'mark'], ['зрщту', 'phone'],
      ['ntktajy', 'phone'], ['nfqvth 5', 'timer'], ['yu', 'app Yuzu'], ['ыеуфь', 'app Steam'], ['тщеу', 'app Notepad'], ['rfkmrek', 'app Калькулятор'], ['сдфгву', 'app Claude'], ['claude', 'app Claude'], ['pderj', 'app Звукозапись'], ['ghbdtn', ''], ['купить хлеб', '']]) {
      const got = await p.w((t) => { const q = quickTry(t); return !q ? '' : q.kind === 'app' ? 'app ' + q.app.name : q.kind; }, t);
      check(`рядом программы: ${t} → ${want || 'поиск'}`, got === want, got);
    }
    await p.w(() => { S.apps = null; });
    await p.w(() => { S.quick = quickTry('живой перевод'); quickRun(); }); await p.waitForTimeout(300);
    check('открылось выделение', JSON.stringify(await p.w(() => W.calls.filter((c) => c[0] === 'snip_start'))) === '[["snip_start",{"mode":"live"}]]', await p.w(() => W.calls));
    await p.w(() => W.emit('live-on', { app: 'VLC' }));
    check('идёт — строка предлагает убрать', (await p.w(() => quickTry('живой перевод').text)) === 'Убрать живой перевод');
    await p.w(() => { S.quick = quickTry('живой перевод'); quickRun(); }); check('и убирает', await p.w(() => W.calls.some((c) => c[0] === 'live_stop')));
  },
  // Окно выделения: «Следить» у перевода и отдельный режим «Живой перевод», предложение скачать переводчик.
  async snip() {
    const here = (p) => p.w(() => W.calls.filter((c) => c[0] === 'live_here').map((c) => c[1]));
    let p = await snip({ words: false });
    await p.w(() => W.emit('snip-mode', 'live')); await p.waitForTimeout(500);
    check('подсказка', /Живой перевод обведи место/.test(await p.text('#tip')), await p.text('#tip'));
    await p.drag(300, 560, 640, 90);
    check('переводчика нет — предложение', /из Firefox.*никуда не отправляется.*Скачать и следить · 31 МБ/.test(await p.text('#trp')), await p.text('#trp'));
    check('пока не следит', !(await here(p)).length);
    await p.shot('live-offer');
    await p.keyboard.press('Enter'); await p.waitForTimeout(100);
    check('Enter — скачать', await p.w(() => W.calls.some((c) => c[0] === 'words_get')));
    await p.w(() => W.emit('words', { state: 'get', pct: 42 })); await p.waitForTimeout(300);
    check('идёт загрузка', /Скачиваю переводчик 42 %/.test(await p.text('#trp')), await p.text('#trp'));
    await p.shot('live-getting');
    await p.w(() => W.emit('words', { state: 'error', error: 'GitHub не ответил' })); await p.waitForTimeout(100);
    check('не скачалось — ещё раз', /не скачался.*GitHub не ответил.*Ещё раз/.test(await p.text('#trp')), await p.text('#trp'));
    await p.click('[data-a="words-get"]'); await p.w(() => W.emit('words', { state: 'ready' })); await p.waitForTimeout(100);
    check('скачалось — следит за тем же местом', JSON.stringify(await here(p)) === '[{"x":600,"y":1120,"w":1280,"h":180}]', await here(p));
    check('окно снова пустое', (await p.text('#trp')) === '' && !(await p.w(() => document.body.classList.contains('result'))));
    // Перевод уже есть — слежение сразу; «через интернет» — без загрузки.
    p = await snip({ words: true });
    await p.w(() => W.emit('snip-mode', 'live')); await p.drag(200, 500, 300, 60);
    check('переводчик есть — сразу', (await here(p)).length === 1, await p.w(() => W.calls));
    p = await snip({ words: false });
    await p.w(() => W.emit('snip-mode', 'live')); await p.drag(200, 500, 300, 60); await p.click('[data-a="words-net"]');
    check('через интернет', (await here(p)).length === 1 && !(await p.w(() => W.calls.some((c) => c[0] === 'words_get'))));
    // Обычный перевод → «Следить»
    p = await snip({ words: true });
    await p.route(/mymemory/, (r) => r.fulfill({ json: { responseStatus: 200, responseData: { translatedText: 'Кто тебе это сказал?' } } }));
    await p.w(() => { W.said = 'Кто тебе это сказал?'; W.emit('snip-mode', 'tr'); });
    await p.drag(300, 300, 500, 70); await p.waitForTimeout(400);
    await p.w(() => { W.emit('snip-shot'); W.emit('snip', { kind: 'tr', ok: true, text: 'Who told you that?', lang: 'en-US' }); }); await p.waitForTimeout(400);
    check('перевод показан', /Кто тебе это сказал\?.*Следить/.test(await p.text('#trp')), await p.text('#trp'));
    await p.shot('live-follow');
    await p.click('[data-a="live"]'); await p.waitForTimeout(150);
    check('«Следить» — за тем же местом', JSON.stringify(await here(p)) === '[{"x":600,"y":600,"w":1000,"h":140}]', await here(p));
  },
  // Кончился дневной лимит сервиса: английский текст можно переводить самим ПК — скачать и тут же перевести этот же текст.
  async limit() {
    const run = async (p, text) => { await p.w(() => W.emit('snip-mode', 'tr')); await p.drag(300, 300, 500, 70); await p.waitForTimeout(300); await p.w((text) => { W.emit('snip-shot'); W.emit('snip', { kind: 'tr', ok: true, text, lang: 'en-US' }); }, text); await p.waitForTimeout(400); };
    const world = async (words, over) => { const p = await snip({ words });
      await p.route(/mymemory/, (r) => over ? r.fulfill({ json: { responseStatus: 429, responseDetails: 'MYMEMORY WARNING: YOU USED ALL AVAILABLE FREE TRANSLATIONS FOR TODAY.' } }) : r.abort()); return p; };
    let p = await world(false, true); await run(p, 'Who told you that?');
    check('лимит — предложение', /на сегодня бесплатный перевод закончился.*Who told you that\?.*Переводить на самом ПК · 31 МБ Google Текст/.test(await p.text('#trp')), await p.text('#trp'));
    await p.shot('live-limit');
    await p.click('[data-a="words-tr"]'); await p.w(() => W.emit('words', { state: 'get', pct: 61 })); await p.waitForTimeout(150);
    check('скачивает', /Скачиваю переводчик 61 %.*текст переведётся сам/.test(await p.text('#trp')) && await p.w(() => W.calls.some((c) => c[0] === 'words_get')), await p.text('#trp'));
    await p.w(() => W.emit('words', { state: 'error', error: 'GitHub не ответил' })); await p.waitForTimeout(150);
    check('не скачался', /GitHub не ответил.*Ещё раз Google Переводчик/.test(await p.text('#trp')), await p.text('#trp'));
    await p.keyboard.press('Enter'); await p.waitForTimeout(100); check('Enter — ещё раз', await p.w(() => W.calls.filter((c) => c[0] === 'words_get').length) === 2);
    await p.w(() => { W.said = 'Кто тебе это сказал?'; W.emit('words', { state: 'ready' }); }); await p.waitForTimeout(400);
    check('скачался — перевёл', /^Перевод на русский Кто тебе это сказал\?/.test(await p.text('#trp')), await p.text('#trp'));
    check('следить само не началось', !(await p.w(() => W.calls.some((c) => c[0] === 'live_here'))));
    p = await world(false, true); await run(p, 'Wer hat dir das gesagt und warum ist das so?');
    check('немецкий — как раньше', /Ещё раз Google Переводчик Скопировать текст/.test(await p.text('#trp')), await p.text('#trp'));
    p = await world(false, false); await run(p, 'Who told you that?');
    check('нет сети — ещё раз', /нет связи с сервисом перевода.*Ещё раз Google Переводчик/.test(await p.text('#trp')), await p.text('#trp'));
  },
  async again() {
    const p = await snip({ words: true });
    const here = () => p.w(() => W.calls.filter((c) => c[0] === 'live_here').map((c) => c[1]));
    await p.w(() => W.emit('snip-mode', 'live')); await p.waitForTimeout(400);
    check('первый раз — без рамки', !(await p.w(() => document.body.classList.contains('again'))));
    await p.w(() => { W.again = [600, 1100, 1200, 160]; W.emit('snip-mode', 'live'); }); await p.waitForTimeout(600);
    check('прежнее место рамкой', /Enter следить там же/.test(await p.text('#tip')) && (await p.w(() => getComputedStyle(document.querySelector('#box')).display)) === 'block', await p.text('#tip'));
    await p.shot('live-again');
    await p.keyboard.press('Enter'); await p.waitForTimeout(150);
    check('Enter — там же', JSON.stringify(await here()) === '[{"x":600,"y":1100,"w":1200,"h":160}]', await here());
    await p.w(() => W.emit('snip-mode', 'live')); await p.waitForTimeout(300);
    await p.mouse.move(100, 100); await p.mouse.down(); await p.mouse.move(300, 160); await p.mouse.up(); await p.waitForTimeout(200);
    check('обвёл другое — другое', (await here())[1].x === 200, await here());
    await p.w(() => W.emit('snip-mode', 'tr')); await p.waitForTimeout(200); check('в обычном переводе рамки нет', !(await p.w(() => document.body.classList.contains('again'))));
    const q = await open();
    await q.w(() => { W.emit('live-on', { app: 'Dota 2' }); W.emit('live-black', true); setMode('open'); }); await q.waitForTimeout(400);
    check('игра не даёт себя снимать', /Вижу только чёрный экран.*окно без рамки/.test(await q.text('#card')), await q.text('#card'));
    await q.w(() => W.emit('live-black', false)); await q.waitForTimeout(200); check('фильм с защитой', /Субтитры уже идут|субтитры уже идут/.test(await q.text('#card')), await q.text('#card'));
  },
  async bar() {
    const p = await open();
    const box = () => p.w(() => { const c = W.all.filter((c) => c[0] === 'set_bar_rect').pop(); return c ? Object.values(c[1]) : null; });
    check('вне игры — ничего', (await box()) === null, await box());
    await p.w(() => W.emit('game', { on: true, exe: 'witcher3.exe', pid: 7 })); await p.waitForTimeout(400);
    await p.w(() => W.emit('stats', { cpu: 24, ram: 51, ram_used_gb: 16, ram_total_gb: 32, down: 0, up: 0, gpu: { load: 80, temp: 71, vram: 40, power: 200 } })); await p.waitForTimeout(300);
    const b = await box(); check('строка в игре: справа, целиком в окне', b && b[0] + b[2] === 752 && b[1] === 4 && b[2] > 150 && b[3] >= 24 && b[3] < 60, b);
    await p.w(() => W.emit('game', { on: false })); await p.waitForTimeout(400); check('игра кончилась — нули', String(await box()) === '0,0,0,0', await box());
  },
  async pages() {
    const p = await open({ words: false });
    await p.w(() => { setMode('open'); go('screen'); }); await p.waitForTimeout(600);
    check('строка на «Экране»', /Живой перевод субтитры и реплики в играх/.test(await p.text('#card')), await p.text('#card'));
    await p.shot('live-screen');
    await p.click('[data-a="live-move"]'); await p.waitForTimeout(300);
    check('«Выделить»', JSON.stringify(await p.w(() => W.calls.filter((c) => c[0] === 'snip_start'))) === '[["snip_start",{"mode":"live"}]]', await p.w(() => W.calls));
    await p.w(() => { W.emit('live-on', { app: 'Terraria' }); setMode('open'); go('screen'); }); await p.waitForTimeout(400);
    check('идёт — «Открыть»', /Слежу за текстом · Terraria/.test(await p.text('#card')), await p.text('#card'));
    await p.click('[data-a="live-open"]'); await p.waitForTimeout(300); check('открылась карточка слежения', /Слежу за текстом/.test(await p.text('#card .title')), await p.text('#card'));
    await p.w(() => go('settings')); await p.waitForTimeout(400);
    const hot = () => p.w(() => { const b = [...document.querySelectorAll('.set')].find((e) => /Живой перевод/.test(e.textContent)); return b ? b.innerText.replace(/\s+/g, ' ').trim() : null; });
    check('в «Настройках» — клавиша', /не уходя из неё · в первый раз выдели место Ctrl Alt Shift T/.test(await hot()), await hot());
    await p.w(() => { document.querySelector('[data-a="tr-key"]').scrollIntoView({ block: 'center' }); }); await p.waitForTimeout(200); await p.shot('live-settings-key');
    await p.click('[data-a="tr-key"]'); await p.waitForTimeout(200); check('клавиша выключена', /выключена вместе с Ctrl \+ Alt \+ T/.test(await hot()), await hot());
    await p.w(() => { W.keys = [true, false]; }); await p.click('[data-a="tr-key"]'); await p.waitForTimeout(200); check('клавиша занята', /занята другой программой/.test(await hot()), await hot());
    const row = () => p.w(() => { const b = [...document.querySelectorAll('.set')].find((e) => /Переводчик на самом ПК/.test(e.textContent)); return b ? b.innerText.replace(/\s+/g, ' ').trim() : null; });
    check('в «Настройках» — скачать', /из Firefox, открытый Скачать · 31 МБ/.test(await row()), await row());
    await p.w(() => document.querySelector('[data-a="words-get"]').scrollIntoView({ block: 'center' })); await p.click('[data-a="words-get"]'); await p.w(() => W.emit('words', { state: 'get', pct: 55 })); await p.waitForTimeout(200);
    check('загрузка', /скачиваю: 55 %/.test(await row()), await row());
    await p.shot('live-settings');
    await p.w(() => W.emit('words', { state: 'ready' })); await p.waitForTimeout(200); check('готово', /31 МБ на диске Удалить/.test(await row()), await row());
    await p.click('[data-a="words-remove"]'); check('удалить', await p.w(() => W.calls.some((c) => c[0] === 'words_remove')));
    await p.w(() => W.emit('words', { state: 'none' })); await p.waitForTimeout(200); check('удалён', /Скачать · 31 МБ/.test(await row()), await row());
  },
  // Настоящий движок Firefox: нужны модель (SAAR_MODEL=папка с двумя файлами .gz) и src/tr/bergamot.*, их скачивает сборка.
  ...(hasModel ? { async engine() {
    const p = await open();
    const t0 = Date.now(); const out = await p.w(() => translate("Who told you that?\nI figured it out myself.\n12:40")); const first = Date.now() - t0;
    check(`перевёл сам ПК (${first} мс вместе с загрузкой)`, out[1] === 'ru' && /[а-я]/.test(out[0]) && /12:40$/.test(out[0]) && out[0].split('\n').length === 3, out);
    check('в сеть не ходил', p.asked.filter((u) => /mymemory/.test(u)).length === 0, p.asked);
    check('просьба другого окна', await p.w(() => new Promise((ok) => { __TAURI__.event.listen('words-said', (e) => { if (e.payload.id === 'x-1') ok(/[а-я]/.test(e.payload.out[0])); }); W.emit('words-ask', { id: 'x-1', lines: ['Good morning'] }); })));
    await p.w(() => translate('Ich weiß nicht, was das ist und wo du bist').catch(() => 0)); check('немецкий — через сервис, не движком', p.asked.some((u) => /mymemory/.test(u)), p.asked);
    await p.w(() => wordsStop()); const again = await p.w(() => translate('Hello there')); check('после отдыха движок просыпается сам', /[а-я]/i.test(again[0]), again);
  } } : {}),
  // Окно поверх игры: что видно в первые секунды, пока текста нет, и когда место сменили.
  async hello() {
    const over = (live) => open({ live, said: 'Кто тебе это сказал?' }, { file: 'live.html', size: [560, 170] });
    const say = (p) => p.w(() => [document.getElementById('say').classList.contains('on'), document.getElementById('txt').textContent, document.getElementById('say').classList.contains('note')]);
    const text = { n: 1, text: 'Who told you that?', lang: 'en-US', size: 24 };
    let p = await over({ last: null, side: 'under', key: true });
    check('сразу видно, что следит', (await say(p)).join() === 'true,Слежу за этим местом · Ctrl + Alt + Shift + T — выключить,true', await say(p));
    await p.w((t) => W.emit('live-text', t), text); await p.waitForTimeout(250);
    check('реплика важнее', (await say(p)).join() === 'true,Кто тебе это сказал?,false', await say(p));
    await p.waitForTimeout(2700); check('реплику подсказка не прячет', (await say(p))[0], await say(p));
    await p.w(() => W.emit('live-on', {})); await p.waitForTimeout(100); check('другое место — снова подсказка', /^Слежу за этим местом/.test((await say(p))[1]), await say(p));
    await p.waitForTimeout(2700); check('и сама уходит', !(await say(p))[0], await say(p));
    p = await over({ last: null, side: 'under', key: false }); check('клавиши нет — без неё', (await say(p))[1] === 'Слежу за этим местом', await say(p));
    p = await over({ last: { ...text, n: 3 }, side: 'over', key: true }); await p.waitForTimeout(200); check('текст уже есть — сразу перевод', (await say(p))[1] === 'Кто тебе это сказал?', await say(p));
    await p.w(() => W.emit('live-moved', false)); await p.waitForTimeout(3300); check('нашёл сам — молчит', !(await say(p))[0], await say(p));
    await p.w(() => W.emit('live-moved', true)); await p.waitForTimeout(300); check('окно изменилось: старое убрано', !(await say(p))[0], await say(p));
    await p.waitForTimeout(3000); check('окно изменилось: подсказка', (await say(p)).join() === 'true,Окно изменилось, а текста здесь нет\nCtrl + Alt + Shift + T — обвести заново,true', await say(p));
    await p.w((t) => { W.emit('live-moved', true); W.emit('live-text', t); }, text); await p.waitForTimeout(3300); check('текст нашёлся — подсказки нет', (await say(p))[1] === 'Кто тебе это сказал?', await say(p));
    for (const [side, at] of [['under', 'ct'], ['over', 'cb'], ['left', 'rb'], ['right', 'lb'], ['in', 'ct']]) {
      await p.w((s) => W.emit('live-side', s), side); await p.waitForTimeout(350);
      const got = await p.w(() => { const r = document.getElementById('say').getBoundingClientRect(); return [r.left < 20 ? 'l' : r.right > innerWidth - 20 ? 'r' : 'c', r.top < 20 ? 't' : r.bottom > innerHeight - 20 ? 'b' : 'm'].join(''); });
      check('сторона: ' + side, got === at, got);
    }
  },
  // Что считать английским, а что русским — и кого просить о переводе.
  async langs() {
    const p = await open({ words: false });
    await p.route(/mymemory/, (r) => { p.asked.push(r.request().url()); return r.fulfill({ json: { responseStatus: 200, responseData: { translatedText: 'ок' } }, headers: { 'access-control-allow-origin': '*' } }); });
    for (const [s, en] of [['Who told уои that?', true], ['Аппа, wait for me please', true], ['Hello there', true], ['Die!', true], ['Stormwind', true], ["I'm late.", true], ['No тоге.', false], ['Привет', false], ['на YouTube', false],
      ['Смотреть на YouTube', false], ['Die Brücke ist weg, und wir sind nicht da', false], ['No sé qué quieres de mí', false], ['2:39 дм', false], ['', false], ['Ma ei tea, mis see on', false]]) check(`английский ${en}: ${s}`, (await p.w((s) => isEnglish(s), s)) === en);
    for (const [s, home, pair] of [['Привет, как дела', false, 'ru|en'], ['Привіт, як справи, друже її', false, 'uk|en'], ['Аппа, wait for me', false, 'autodetect|ru'], ['на YouTube', false, 'ru|en'], ['Обновить Steam сейчас', false, 'ru|en'], ['No тоге.', true, 'autodetect|ru'], ['Ich habe keine Ahnung', false, 'autodetect|ru']]) {
      p.asked.length = 0; await p.w(([s, home]) => translate(s, home), [s, home]);
      check(`${pair}: ${s}`, p.asked.length === 1 && decodeURIComponent(p.asked[0]).endsWith('langpair=' + pair), p.asked);
    }
  },
  };
};
