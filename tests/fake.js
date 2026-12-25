// Поддельная Windows: настоящие страницы из src/ в Chromium, а вместо программы — window.W. Он отвечает на вызовы Rust (W.invoke),
// запоминает их (W.calls — важные, W.all — все, W.notes — журнал) и сам шлёт события: W.emit('game', { on: true, exe: 'cs2.exe' }).
const http = require('http'), fs = require('fs'), os = require('os'), path = require('path');
const root = path.join(__dirname, '..', 'src'), model = process.env.SAAR_MODEL || '', shots = path.join(os.tmpdir(), 'saar-pages') + path.sep, site = path.join(os.tmpdir(), 'saar-site');
const TYPES = { '.js': 'text/javascript', '.css': 'text/css', '.html': 'text/html', '.wasm': 'application/wasm', '.svg': 'image/svg+xml', '.woff2': 'font/woff2', '.png': 'image/png', '.jpg': 'image/jpeg' };
// ПК, у которого есть что исправить: монитор на 60 Гц из 165, медленная память, запись в фоне.
const PC = { win11: true, windows: 'Windows 11 24H2 (26100.1742)', cpu: 'AMD Ryzen 5 5600X 6-Core Processor', laptop: false, name: 'B550M DS3H',
  ram: [1, 2].map(() => ({ gb: 8, kind: 'DDR4', part: 'CMK16GX4M2B3200C16', now: 2133, rated: 3200 })),
  rates: [{ device: '\\\\.\\DISPLAY1', main: true, w: 2560, h: 1440, hz: 60, best: 165 }, { device: '\\\\.\\DISPLAY2', main: false, w: 1920, h: 1080, hz: 60, best: 60 }],
  cards: [{ name: 'NVIDIA GeForce RTX 3060', maker: 'nvidia', vram_mb: 12288, outputs: 2, date: '2026-12-02', driver: '32.0.15.9144', rebar: true }],
  game_mode: true, recording: true, windowed: false, plan: '381b4222-f694-41f0-9685-ff5bb260df2e', pointer: true, disk_free: 212, disk_total: 931, days: 3 };

// Выполняется в странице до её собственных скриптов.
function pretend([world, saved, base]) {
  // Режим один и тот же в любое время суток, и в нём Saar ни о чём не молчит.
  const quiet = { helloOn: false, hintsOn: false, breakOn: false, freeOn: false, motion: true, md: { id: 'game', how: 'auto', at: 0 }, mdOn: false, ver: '0.37.0' };
  for (const [k, v] of Object.entries({ ...quiet, ...saved })) if (localStorage.getItem('saar.' + k) == null) localStorage.setItem('saar.' + k, JSON.stringify(v));
  const W = window.W = Object.assign({ notes: [], calls: [], all: [], sent: [], handlers: {}, ok: true, words: true }, world);
  W.emit = (name, payload) => (W.handlers[name] || []).forEach((fn) => fn({ payload }));
  const answers = {
    // W.version — какая версия запущена (прежняя — saved.ver: сменилась, и Saar расскажет, что нового)
    boot: () => ({ version: W.version || '0.37.0', region: W.region, firstRun: !!W.first }),
    note: (a) => { W.notes.push(a.text); },
    copy_text: () => W.ok,
    // смена языка: W.busy — почему сейчас нельзя
    set_lang: () => { if (W.busy) throw W.busy; },
    // файлы в строке: W.files — что лежит на ПК, W.reading — имена ещё читаются, W.slow — сколько мс искать
    files_find: async ({ query }) => { await new Promise((r) => setTimeout(r, W.slow || 0)); return { done: !W.reading, hits: (W.files || []).filter((f) => query.toLowerCase().split(' ').every((w) => f.name.toLowerCase().includes(w))).slice(0, 5) }; },
    shelf_thumb: () => W.thumb || null,
    // W.seen — какой текст Windows прочитает на скопированной картинке
    clip_image_text: () => W.seen || '',
    // рабочие места: W.windows и W.screens — что открыто и на каких мониторах
    places_look: () => (W.windows ? JSON.parse(JSON.stringify({ spots: W.windows, screens: W.screens })) : null),
    day_get: () => ({ today: '', off: false, days: [] }),
    app_sounds: () => ({ list: [], player: null }),
    perf_access: () => ({ access: W.access || 'ok', tool: true }),
    is_game: (a) => !/^(saar|explorer)/.test(a.exe),
    top_apps: () => W.procs || [{ name: 'chrome.exe', cpu: 7, ram_mb: 1890, count: 24, keep: false }],
    tr_hotkeys: (a) => W.keys || [a.on, a.on],
    // уведомления других программ: W.toasts — пускает ли к ним Windows
    toasts_enable: (a) => (a.on || a.claude ? W.toasts || 'allowed' : ''),
    // советы для игр
    checkup: () => JSON.parse(JSON.stringify(W.pc)),
    checkup_set: (a) => { if (W.ok) W.pc[{ gamemode: 'game_mode' }[a.what] || a.what] = a.on; return W.ok; },
    rate_try: (a) => { W.trial = a; return W.ok; },
    rate_keep: (a) => { if (a.on) W.pc.rates.find((r) => r.device === W.trial.device).hz = W.trial.hz; return true; },
    power_set: (a) => { W.pc.plan = a.guid; return true; },
    about: () => ({ pc: W.pc, processes: 7, memory: 104, webview: '143.0.3650.96', up: 192, access: 'ok', trail: ['19:41 bar on=true side=right room=220x32', '19:41 thrift on=true processes=6/6'], faults: ['2026-12-22 17-02-11 0.37.0 rest.rs:88 test'] }),
    // сколько Saar занимает: сейчас, без дела и в игре (W.own — чего уже намерил)
    own_size: () => ({ now: 115, idle: null, game: null, ...W.own }),
    // переводчик на самом ПК: на русский (W.words — скачан ли) и на английский (W.wordsEn)
    words_state: (a) => (a.to === 'en' ? { ready: !!W.wordsEn, busy: false, size: 36340042 } : { ready: W.words, busy: false, size: 31117736 }),
    // диктовка: W.ears — скачан ли слух и сколько уже есть, W.taken — клавишу держит другая программа
    talk_state: () => ({ ready: false, busy: false, size: 490944928, have: 0, able: true, ...W.ears }),
    talk_key: (a) => !!a.key && !W.taken,
    mic_toggle: () => false,
    // вопрос голосом: W.put — куда лёг (typed — в поле чата, new — чат пуст, clip — в буфер)
    ask_put: () => W.put || 'typed',
    // конспекты: W.gists — что лежит на диске (карточка и текст), W.gistBad — почему файл не сохранился
    gist_list: () => (W.gists || []).map((g) => ({ ...g.card })),
    gist_read: (a) => { const g = (W.gists || []).find((x) => x.card.id === a.id); return g ? JSON.parse(JSON.stringify(g)) : null; },
    gist_remove: (a) => { W.gists = (W.gists || []).filter((x) => x.card.id !== a.id); return true; },
    gist_save: () => { if (W.gistBad) throw W.gistBad; return 'C:\\Users\\me\\Documents\\Saar\\1.txt'; },
    // матчи CS2: W.cs — что знает cs.rs, W.csBad — почему не подключилось, W.csRuns — игра уже запущена, W.csLost — её окна нет
    cs_state: () => JSON.parse(JSON.stringify({ found: false, on: false, restart: false, play: { on: false }, matches: [], ...W.cs })),
    cs_connect: () => { if (W.csBad) return W.csBad; W.cs = { ...W.cs, on: true, restart: !!W.csRuns }; return ''; },
    cs_off: () => { W.cs = { ...W.cs, on: false, restart: false, play: { on: false } }; },
    cs_forget: () => { W.cs = { ...W.cs, matches: [] }; },
    cs_open: () => !W.csLost,
    words_piece: async (a) => (await fetch(base + 'model/' + (a.to === 'en' ? ['model.ruen.intgemm.alphas.bin.gz', 'vocab.ruen.spm.gz', 'model.uken.intgemm.alphas.bin.gz', 'vocab.uken.spm.gz'] : ['model.enru.intgemm.alphas.bin.gz', 'vocab.enru.spm.gz'])[a.index])).arrayBuffer(),
    read_state: () => W.read || null,
    live_again: () => W.again || null,
    live_info: () => W.live || { last: null, over: false, key: true },
  };
  W.invoke = async (cmd, a = {}) => {
    W.all.push([cmd, a]);
    if (/^(checkup_set|rate_|power_set|copy_text|launch_app|mini_|live_|snip_|toasts?_|files_|places_(go|back)|shelf_(reveal|drag)|words_(get|remove)|talk_(start|stop|get|hold|remove|ask|said)|ask_put|claude_with_clip|hear_start|mic_toggle|cs_(connect|off|open|forget)|gist_(start|stop|remove|save)|media_|peek)/.test(cmd)) W.calls.push([cmd, JSON.parse(JSON.stringify(a))]);
    const said = answers[cmd] ? await answers[cmd](a) : null;
    return said === undefined ? null : said;
  };
  window.__TAURI__ = { core: { invoke: W.invoke }, event: {
    listen: async (n, fn) => { (W.handlers[n] = W.handlers[n] || []).push(fn); return () => {}; },
    emit: (n, p) => {
      W.sent.push([n, p]); W.emit(n, p);
      if (n === 'words-ask' && W.said) setTimeout(() => W.emit('words-said', { id: p.id, out: p.lines.map((l) => (W.dict && W.dict[l]) || W.said) }), W.slow || 40); // отвечает «островок»
    } } };
}

async function start(chromium, options) {
  fs.mkdirSync(shots, { recursive: true });
  const server = http.createServer((q, r) => {
    const u = decodeURIComponent(q.url.split('?')[0]), file = u.startsWith('/model/') ? path.join(model, path.basename(u)) : u.startsWith('/site/') ? path.join(site, u.slice(6)) : path.join(root, u);
    if (!fs.existsSync(file) || fs.statSync(file).isDirectory()) { r.statusCode = 404; return r.end(); }
    r.setHeader('content-type', TYPES[path.extname(file)] || 'application/octet-stream'); fs.createReadStream(file).pipe(r);
  });
  await new Promise((ready) => server.listen(0, '127.0.0.1', ready));
  const base = `http://127.0.0.1:${server.address().port}/`, browser = await chromium.launch(options);
  // Открыть страницу: чистый островок 760×740, интернета нет (что нужно — проверка подставит сама), случайных приветов тоже нет.
  async function open(world = {}, { scale = 1, saved = {}, file = 'index.html', size = [760, 740], bare = false } = {}) {
    const ctx = await browser.newContext({ viewport: { width: size[0], height: size[1] }, timezoneId: 'Europe/Kiev', locale: 'ru-RU', deviceScaleFactor: scale });
    const page = await ctx.newPage(); page.errors = []; page.asked = [];
    page.on('pageerror', (e) => page.errors.push(String(e)));
    await page.route(/^https:/, (r) => { page.asked.push(r.request().url()); return r.abort(); });
    if (!bare) await page.addInitScript(pretend, [{ pc: JSON.parse(JSON.stringify(PC)), ...world }, saved, base]);      // bare — у страницы своя «Windows»
    await page.goto(base + file); await page.waitForTimeout(700);
    page.w = (fn, arg) => page.evaluate(fn, arg);
    // Дождаться, пока движение кончится: занятая машина начинает его позже, и замер через «столько-то мс» попадает на полпути.
    page.calm = (sel = '#island') => page.w(async (s) => {
      const moving = () => document.querySelector(s).getAnimations().filter((a) => a.playState === 'running' && a.effect.getTiming().iterations !== Infinity);
      for (let i = 0; i < 5 && moving().length; i++) await Promise.all(moving().map((a) => a.finished.catch(() => {})));
      const r = document.querySelector(s).getBoundingClientRect(); return [Math.round(r.width), +r.height.toFixed(1)];
    }, sel);
    page.text = (sel) => page.evaluate((s) => { const e = document.querySelector(s); return e ? e.innerText.replace(/\s+/g, ' ').trim() : null; }, sel);
    page.show = async (name) => { await page.w((n) => { go(n); setMode('open'); }, name); await page.waitForTimeout(800); };
    page.drag = async (x, y, w, h) => { await page.mouse.move(x, y); await page.mouse.down(); await page.mouse.move(x + w / 2, y + h / 2); await page.mouse.move(x + w, y + h); await page.mouse.up(); await page.waitForTimeout(250); };
    page.shot = (name, clip) => page.screenshot({ path: `${shots}${name}.png`, ...(clip ? { clip: { x: clip[0], y: clip[1], width: clip[2], height: clip[3] } } : {}) });
    return page;
  }
  return { open, stop: async () => { await browser.close(); server.close(); } };
}
module.exports = { start, PC, shots, site, hasModel: !!model && fs.existsSync(path.join(root, 'tr', 'bergamot.wasm')) };
