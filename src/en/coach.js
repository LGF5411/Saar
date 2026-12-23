// Сделано из src/coach.js (lang/build.js) — править там.
/* Советы для игр (0.37). «Проверка ПК» — что в железе и в настройках Windows мешает играм, рядом кнопка «Исправить»
   и дорога назад. «Разбор игры» — во что упиралась игра и что в ней убавить. «Отчёт для Claude» — ПК, версия и последние
   сбои одним текстом. Факты собирает программа (sys/src/checkup.rs, session.rs), здесь — что из них следует.
   Советы только честные: «очистки памяти», правок реестра наугад и «ускорителей» нет — FPS они не прибавляют. */
const CK_SITES = {
  nvidia: ['NVIDIA', 'https://www.nvidia.com/en-us/drivers/'],
  amd: ['AMD', 'https://www.amd.com/en/support/download/drivers.html'],
  intel: ['Intel', 'https://www.intel.com/content/www/us/en/support/detect.html'],
};
const CK_SAVER = 'a1841308-3541-4fab-bc81-f71556f20b4a', CK_BALANCED = '381b4222-f694-41f0-9685-ff5bb260df2e';
const CK_EVERY = 12 * 3600e3;
let ckBusy = false, ckAt = 0, ckTest = false, ckSoon = false, ckNextAt = Infinity, ckWaits = false;

/* ---------- что за ПК ---------- */
const ckName = (name) => (name || '').replace(/\((?:R|TM|C)\)/gi, '').replace(/^NVIDIA |^AMD |^Intel /i, '').replace(/ (?:CPU|Processor|\d+-Core Processor).*$/i, '').replace(/\s+/g, ' ').trim();
// Главная видеокарта — та, у которой больше своей памяти.
const ckCard = (ck) => [...(ck.cards || [])].sort((a, b) => b.vram_mb - a.vram_mb)[0] || null;
const ckGb = (mb) => Math.round(mb / 1024);
function ckMemory(ck) {
  const ram = ck.ram || [];
  if (!ram.length) return '';
  const same = ram.every((s) => s.gb === ram[0].gb);
  return `${same ? (ram.length > 1 ? `${ram.length} × ` : '') + ram[0].gb : ram.map((s) => s.gb).join(' + ')} GB${ram[0].kind ? ' ' + ram[0].kind : ''}`;
}
function ckMonths(date) {
  const at = Date.parse(date);
  return at ? Math.floor((Date.now() - at) / (30.44 * 864e5)) : 0;
}
const ckRateId = (r) => 'rate:' + r.device;
const ckScreen = (r, ck) => (ck.rates.length > 1 ? `${r.main ? 'Main monitor' : 'Second monitor'}, ${r.w}×${r.h},` : 'Monitor');
// От батареи ноутбук сам убавляет частоту экрана и скорость — это не ошибка.
const ckPlugged = (ck) => !ck.laptop || !S.power || !S.power.has_battery || S.power.plugged;

// Что мешает играм, от важного к мелочам. sure: 3 — заметно сразу, 2 — стоит сделать, 1 — по желанию.
function ckTips(ck = S.ck) {
  if (!ck) return [];
  const tips = [], add = (sure, id, ic, title, why, more = {}) => tips.push({ sure, id, ic, title, why, ...more });
  const card = ckCard(ck), idle = card && !card.outputs && card.vram_mb >= 2000 ? (ck.cards || []).find((c) => c !== card && c.outputs) : null;
  if (idle && !ck.laptop) add(3, 'port', 'monitor', 'The monitor is plugged in past the graphics card', `The picture goes through the built-in ${ckName(idle.name)} while ${ckName(card.name)} sits idle. Move the monitor cable from the motherboard port to the graphics card`);
  if (ckPlugged(ck)) {
    (ck.rates || []).filter((r) => r.best - r.hz >= 5).forEach((r) => add(r.main ? 3 : 2, ckRateId(r), 'monitor', `${ckScreen(r, ck)} runs at ${r.hz} Hz but can do ${r.best}`,
      'The most noticeable change for games: smoother motion, faster response', { fix: `Turn on ${r.best} Hz`, run: () => ckRate(r, r.best) }));
  }
  if (ck.plan === CK_SAVER) add(3, 'plan', 'bolt', 'The “Power saver” plan is on', 'The processor isn\'t allowed to speed up, so FPS in games is lower', { fix: 'Set to Balanced', run: () => ckPlan(CK_BALANCED) });
  const ram = ck.ram || [], slow = !ck.laptop && ram.find((s) => s.now && s.rated > s.now + 100);
  if (slow) add(2, 'ram', 'ram', `Memory runs at ${slow.now} MHz but is rated for ${slow.rated}`, 'This adds FPS where a game is held back by the processor. You turn it on once in BIOS: the XMP or EXPO profile', { ask: true });
  if (!ck.laptop && ram.length === 1 && ram[0].gb >= 4) add(2, 'stick', 'ram', 'Memory is a single stick', 'Two identical sticks work twice as wide: fewer stutters and more FPS in games. A second one just like it will do');
  if (ck.recording) add(2, 'recording', 'rec', 'Windows keeps recording the screen in the background', 'This is “Record what happened” in Xbox Game Bar: the encoder and the drive stay busy all through the game. If you need clips, you can turn it back on', { fix: 'Turn off', run: () => ckSet('recording', false) });
  if (ck.disk_total && ck.disk_free < Math.max(20, ck.disk_total * 0.06)) add(2, 'disk', 'drive', `${ck.disk_free} GB left on the Windows drive`, 'The page file and shader cache live there: when space runs out, games start to stutter', { fix: 'Free up space', run: () => go('pc') });
  if (!ck.game_mode) add(2, 'gamemode', 'gamepad', 'Windows Game Mode is off', 'During a game it holds back background work, such as installing updates', { fix: 'Turn on', run: () => ckSet('gamemode', true) });
  if (ck.windowed === false) add(2, 'windowed', 'expand', 'Optimizations for windowed games are off', 'With them, windowed and borderless games go straight to the screen with less lag. Takes effect after the game restarts', { fix: 'Turn on', run: () => ckSet('windowed', true) });
  if (card && card.rebar === false && /RTX [345]0/.test(card.name)) add(1, 'rebar', 'gpu', 'Resizable BAR is off', 'The processor sees video memory in small pieces. With it on, some games get a few percent more FPS; you turn it on in BIOS', { ask: true });
  const months = card ? ckMonths(card.date) : 0;
  if (months >= 4 && CK_SITES[card.maker]) add(1, 'driver', 'download', `The graphics driver is ${months} ${plural(months, ['month', 'months', 'months'])} old`, 'Drivers are tuned for new games. If everything runs smoothly, there\'s no rush', { fix: `${CK_SITES[card.maker][0]} site`, run: () => ckOpen(CK_SITES[card.maker][1]) });
  if (ck.pointer) add(1, 'pointer', 'mouse', 'Mouse acceleration is on', 'The same hand movement turns you by a different angle each time. Shooter players usually turn it off; the desktop cursor will feel different', { fix: 'Turn off', run: () => ckSet('pointer', false) });
  if (ck.days >= 14) add(1, 'days', 'restart', `The PC hasn't been restarted for ${ck.days} ${plural(ck.days, ['day', 'day', 'days'])}`, '“Restart” is what helps: a normal shutdown in Windows saves the system and then continues from the same spot');
  return tips.sort((a, b) => b.sure - a.sure);
}
// Что проверено и в порядке — коротко.
function ckGood(ck) {
  const bad = new Set(ckTips(ck).map((t) => t.id)), good = [], card = ckCard(ck), main = (ck.rates || []).find((r) => r.main), ram = ck.ram || [];
  if (main && !bad.has(ckRateId(main)) && main.hz) good.push(`monitor ${main.hz} Hz`);
  if (ram.length && ram[0].now && !bad.has('ram')) good.push(`memory ${ram[0].now} MHz`);
  if (ram.length > 1) good.push(`${ram.length} memory sticks`);
  if (!bad.has('gamemode')) good.push('game mode');
  if (!bad.has('recording')) good.push('no background recording');
  if (ck.windowed) good.push('windowed games');
  if (!bad.has('plan')) good.push('power');
  if (card && card.date && !bad.has('driver')) good.push('driver is recent');
  if (card && card.rebar) good.push('Resizable BAR');
  if (ck.disk_total && !bad.has('disk')) good.push('drive space');
  return good;
}
const ckCount = () => ckTips().filter((t) => t.sure > 1).length;

function ckLoad(why) {
  if (ckBusy) return Promise.resolve();
  ckBusy = true; ckAt = Date.now();
  if (S.page === 'checkup') render();
  return (T && !ckTest ? invoke('checkup') : invoke('checkup').catch(() => null).then(() => CK_DEMO())).then((ck) => {
    S.ck = ck;
    // Поменял обратно сам, в Windows, — значит, и возвращать больше нечего.
    const back = new Set(ckTips(ck).map((t) => t.id));
    Object.keys(S.ckDone).forEach((id) => { if (back.has(id)) delete S.ckDone[id]; });
    store.set('ckDone', S.ckDone);
    invoke('note', { text: `checkup ${why} tips=${ckTips(ck).map((t) => t.id.split(':')[0]).join(',') || '-'} good=${ckGood(ck).length}` });
  }).catch(() => {}).then(() => { ckBusy = false; render(); });
}

/* ---------- исправить и вернуть ---------- */
const CK_DONE = { recording: 'Background recording is off', gamemode: 'Game Mode is on', windowed: 'Optimizations for windowed games are on', pointer: 'Mouse acceleration is off', plan: 'Power plan is Balanced' };
function ckKeep(id, title, back) { S.ckDone[id] = { title, back, at: Date.now() }; store.set('ckDone', S.ckDone); petMood = 'proud'; petUntil = Date.now() + 2400; showMood(); }
function ckFail(id) { S.ckMsg = id; render(); setTimeout(() => { if (S.ckMsg === id) { S.ckMsg = ''; render(); } }, 6000); }
function ckSet(what, on) {
  return invoke('checkup_set', { what, on }).then((ok) => {
    if (T && !ok) { ckFail(what); return; }
    ckKeep(what, CK_DONE[what], on ? 0 : 1);
    if (!T || ckTest) S.ck = { ...S.ck, [{ gamemode: 'game_mode' }[what] || what]: on };
    return T && !ckTest ? ckLoad('fixed') : render();
  });
}
function ckPlan(guid) {
  const was = S.ck.plan;
  return invoke('power_set', { guid }).then((ok) => {
    if (T && !ok && !ckTest) { ckFail('plan'); return; }
    ckKeep('plan', CK_DONE.plan, was);
    if (!T || ckTest) S.ck = { ...S.ck, plan: guid };
    return T && !ckTest ? ckLoad('fixed') : render();
  });
}
// Частота — сначала на пробу: не понравилась или экран погас — через 15 секунд Windows вернёт прежнюю сама.
function ckRate(r, hz) {
  const trial = { id: ckRateId(r), device: r.device, hz, was: r.hz, until: Date.now() + 15e3 };
  return (ckTest || !T ? Promise.resolve(true) : invoke('rate_try', { device: r.device, hz })).then((ok) => {
    if (!ok) { ckFail(trial.id); return; }
    S.ckTrial = trial; render();
    if (ckTest || !T) setTimeout(() => ckRateBack(trial), 15e3);
  });
}
function ckRateKeep(on) {
  const t = S.ckTrial;
  if (!t) return;
  S.ckTrial = null;
  if (on) ckKeep(t.id, `The monitor runs at ${t.hz} Hz`, t.was);
  if (ckTest || !T) { if (on) S.ck = { ...S.ck, rates: S.ck.rates.map((r) => (ckRateId(r) === t.id ? { ...r, hz: t.hz } : r)) }; render(); return; }
  render();
  invoke('rate_keep', { on }).then(() => ckLoad('rate'));
}
function ckRateBack(of) { if (!S.ckTrial || (of && of !== S.ckTrial)) return; S.ckTrial = null; if (T && !ckTest) ckLoad('rate'); else render(); }
function ckUndo(id) {
  const done = S.ckDone[id];
  if (!done) return;
  delete S.ckDone[id]; store.set('ckDone', S.ckDone);
  if (ckTest || !T) { S.ck = CK_DEMO(); render(); return; }
  const device = id.startsWith('rate:') ? id.slice(5) : '';
  (device ? invoke('rate_try', { device, hz: done.back }).then(() => invoke('rate_keep', { on: true }))
    : id === 'plan' ? invoke('power_set', { guid: done.back }) : invoke('checkup_set', { what: id, on: !!done.back })).then(() => ckLoad('undo'));
}
function ckOpen(url) { invoke('launch_app', { path: url }); if (S.mini.id) return; setMode('compact'); render(); }
// До чего кнопкой не дотянуться (BIOS) — подробный вопрос Claude: он видит плату и память и расскажет по шагам.
function ckAsk(id) {
  const ck = S.ck, card = ckCard(ck), ram = ck.ram || [];
  const pc = `Motherboard: ${ck.name || 'I don\'t know which'}. Processor: ${ckName(ck.cpu)}.${card ? ` Graphics card: ${ckName(card.name)}.` : ''}`;
  const tail = 'Explain it step by step for a beginner: which key to press at startup, where this setting is on a board like mine, and what to do if the PC doesn\'t start afterwards.';
  tellClaude(id === 'rebar' ? `Help me turn on Resizable BAR in BIOS. ${pc} ${tail}`
    : `Help me turn on the memory profile (XMP or EXPO) in BIOS. ${pc} Memory: ${ckMemory(ck)}${ram[0] && ram[0].part ? ` (${ram[0].part})` : ''}, now ${ram[0].now} MHz, rated for ${ram[0].rated}. ${tail}`, 'checkup');
}

/* ---------- страница «Проверка ПК» ---------- */
function ckRow(t) {
  if (S.ckTrial && S.ckTrial.id === t.id) {
    return `<div class="set ck" data-sure="3">${icon(t.ic, 18)}<span class="grow">It's ${S.ckTrial.hz} Hz now. Is the picture fine?<small>if you don't answer, in <span data-b="ckleft">${ckLeft()}</span> s it goes back to ${S.ckTrial.was} Hz</small></span><button class="cap small" data-a="ck-rate" data-v="">Bring back</button><button class="cap small fill" data-a="ck-rate" data-v="1">${icon('check', 14)}Keep</button></div>`;
  }
  const act = t.fix ? `<button class="cap small ${t.sure > 1 ? 'fill' : ''}" data-a="ck-fix" data-v="${esc(t.id)}">${esc(t.fix)}</button>`
    : t.ask ? `<button class="cap small claude" data-a="ck-ask" data-v="${esc(t.id)}">${bugIcon(15)}How to turn it on</button>` : '';
  return `<div class="set ck" data-sure="${t.sure}">${icon(t.ic, 18)}<span class="grow">${esc(t.title)}<small>${S.ckMsg === t.id ? 'Windows didn\'t let me change this' : esc(t.why)}</small></span>${act}</div>`;
}
const ckLeft = () => (S.ckTrial ? Math.max(0, Math.ceil((S.ckTrial.until - Date.now()) / 1000)) : 0);
function pageCheckup() {
  const ck = S.ck;
  if (!ck) return `<div class="row"><div class="art">${icon('gauge', 26)}</div><div class="grow"><div class="title">PC check for games</div><div class="sub">Looking at the monitor, memory, graphics card and Windows settings…</div></div></div>`;
  const tips = ckTips(ck), main = tips.filter((t) => t.sure > 1), extra = tips.filter((t) => t.sure === 1), good = ckGood(ck), card = ckCard(ck), done = Object.entries(S.ckDone);
  const pc = [card && ckName(card.name), ckName(ck.cpu), ckMemory(ck), ck.windows.replace(/ \(.*$/, '')].filter(Boolean);
  const title = main.length ? `${main.length} ${plural(main.length, ['tip', 'tips', 'tips'])} for games` : 'Everything is set for games';
  return `
    <div class="row">
      <div class="art ${main.length ? '' : 'ok'}">${icon(main.length ? 'gauge' : 'check', 26)}</div>
      <div class="grow"><div class="title">${title}</div><div class="sub wrap">${pc.map(esc).join(' · ')}</div></div>
      <button class="tab" data-a="ck-again" aria-label="Check again" title="Check again" ${ckBusy ? 'disabled' : ''}>${icon('restart', 18)}</button>
    </div>
    <div class="ck-list">${main.map(ckRow).join('')}</div>
    ${extra.length ? `<div class="sect">${icon('sliders', 13)}Optional</div>${extra.map(ckRow).join('')}` : ''}
    ${done.length ? `<div class="sect">${icon('check', 13)}Already changed from here</div>${done.map(([id, d]) => `<div class="set ck done">${icon('check', 18)}<span class="grow">${esc(d.title)}</span><button class="cap small" data-a="ck-undo" data-v="${esc(id)}">${icon('restart', 14)}Undo</button></div>`).join('')}` : ''}
    ${good.length ? `<div class="ck-good">${good.map((g) => `<span>${icon('check', 13)}${esc(g)}</span>`).join('')}</div>` : ''}
    <div class="hint pad">${icon('info', 13)}Only what really helps is here. “Memory cleaners”, “boosters” and registry tweaks from videos don't add FPS, and turning off Windows protection for a couple of frames isn't worth it.</div>`;
}

/* ---------- сама напоминает ---------- */
// Раз в полдня смотрит сама и говорит тихо, один раз про каждую находку. Нашлось, исправил, а оно вернулось
// (драйвер обновился — и монитор снова на 60 Гц) — скажет ещё раз.
function ckStart() {
  if (!T) { ckLoad('demo'); return; }
  if (!selftest || ckTest || ckSoon) ckNextAt = Date.now() + (selftest ? 6000 : 3 * 60e3);
}
const ckFree = () => mdSays('coach') && freeQuiet();
function ckTick() {
  if (S.game || ckBusy) return;
  if (ckWaits && ckFree()) ckSay();
  if (Date.now() < ckNextAt) return;
  ckNextAt = Date.now() + CK_EVERY;
  ckLoad('self').then(ckSay);
}
function ckSay() {
  ckWaits = false;
  if (!S.coachOn || !S.ck) return;
  const now = ckTips().filter((t) => t.sure > 1), ids = now.map((t) => t.id), fresh = now.filter((t) => !S.ckSaid.includes(t.id));
  ckWaits = !!fresh.length && !ckFree();      // занят или работает — скажу потом; сам ПК заново не проверяю
  if (ckWaits) return;
  S.ckSaid = ids; store.set('ckSaid', S.ckSaid);
  if (!fresh.length) return;
  notify('checkup', 'gauge', fresh.length > 1 ? `For games: ${fresh.length} ${plural(fresh.length, ['tip', 'tips', 'tips'])}` : fresh[0].title, '', 30 * 60e3, true);
  offer('checkup', [{ id: 'look', ic: 'gauge', label: 'PC check: take a look', run: () => { go('checkup'); setMode('open'); } },
    { id: 'off', ic: 'x', label: 'Don\'t suggest this again', run: () => { S.coachOn = false; store.set('coachOn', false); ckDrop('checkup'); } }], null, 9000);
  invoke('note', { text: `checkup said ${fresh.map((t) => t.id.split(':')[0]).join(',')}` });
}
function ckDrop(key) {
  const n = S.notices.find((x) => x.key === key);
  if (n) { S.notices = S.notices.filter((x) => x !== n); if (S.current === n.id) S.current = null; }
  render();
}

/* ---------- «Разбор игры» ---------- */
const PLAY_WHO = {
  gpu: ['gpu', 'Limited by the graphics card'], cpu: ['cpu', 'Limited by the processor'], cap: ['lock', 'Held by a frame limit'],
  mix: ['sliders', 'Processor and graphics card in turns'], '': ['gauge', 'The limit isn\'t clear'],
};
const pct = (v) => String(v) + '%';
// Советы по одной игре: что тормозило и что убавить. Сначала то, что даст больше.
function playTips(p) {
  const tips = [], add = (id, ic, title, why, more = {}) => tips.push({ sure: 2, id, ic, title, why, ...more });
  const ck = S.ck, card = ck ? ckCard(ck) : null, slowMon = ck && ckTips(ck).find((t) => t.id.startsWith('rate:') && t.sure === 3);
  const up = !card || card.maker === 'nvidia' ? 'DLSS' : card.maker === 'amd' ? 'FSR' : 'XeSS', full = p.fps && p.hz && p.fps >= p.hz * 0.97;
  const jerky = p.fps >= 40 && p.low && p.low < p.fps * 0.5;
  if (slowMon) add('rate', 'monitor', slowMon.title, 'More frames than the monitor can show simply can\'t be seen', { fix: 'Open the check', run: () => go('checkup') });
  if (p.lost >= 1 || p.spikes >= 3) add('net', 'wifi', 'It was the internet, not the PC', `${[p.lost >= 1 && `${pct(p.lost)} replies lost`, p.spikes >= 3 && `ping jumped in ${pct(p.spikes)} of cases`].filter(Boolean).join(', ')}. A cable is better than Wi-Fi, and no downloads while you play`);
  if (p.vram >= 96) add('vram', 'gpu', `Video memory is ${p.vram}% full`, 'Lower texture quality by one step: FPS will barely change, but there will be fewer stutters');
  if (p.ram >= 92) add('ram', 'ram', `PC memory is ${p.ram}% full`, 'Close the browser before the game. The “Game” scene can do it for you and bring the tabs back later', { fix: 'Choose what to close', run: () => go('game') });
  if (p.temp >= 85) add('temp', 'temp', `The graphics card got up to ${p.temp}°`, 'At this temperature it slows itself down. Check for dust, the fans, and that the case has room to breathe');
  if (p.limit === 'cap' && p.hz && p.fps < p.hz * 0.9) add('cap', 'lock', `Frames were held at about ${p.fps}, while the monitor shows ${p.hz}`, 'Raise the limit in the game settings or turn off V-Sync. There can also be a limit in the graphics card\'s panel');
  if (p.limit === 'gpu' && !full) add('gpu', 'gpu', 'Frames were waiting for the graphics card', `Shadows, volumetric fog and reflections one step lower help the most, plus ${up} in “Quality” mode if the game has it`);
  if (p.limit === 'gpu' && full) add('calm', 'gpu', `More frames than the monitor shows: ${p.fps} at ${p.hz} Hz`, `Set a limit of ${p.hz - 3} in the game: the graphics card gets quieter and cooler, and the response gets faster`);
  if (p.limit === 'cpu') {
    add('cpu', 'cpu', `Frames were waiting for the processor${p.gpu ? `, the graphics card is only ${p.gpu}% busy` : ''}`, `${p.cpu < 75 ? 'The game leans on one or two cores, so the overall load looks low. ' : ''}Lower draw distance, crowds and physics; resolution and textures won't help here. A mouse above 1000 Hz also keeps the processor busy`, { fix: 'Who gets in the way', run: () => go('game') });
    const ram = ck && ckTips(ck).find((t) => t.id === 'ram' || t.id === 'stick');
    if (ram) add('ramspeed', 'ram', ram.title, 'When a game is limited by the processor, this matters most', { fix: 'Open the check', run: () => go('checkup') });
  }
  if (p.composed) add('composed', 'expand', 'The game went through the Windows desktop', 'This happens in a window, and the lag is higher. Set the game to fullscreen' + (ck && ck.windowed === false ? ' or turn on optimizations for windowed games' : ''), ck && ck.windowed === false ? { fix: 'Turn on', run: () => ckSet('windowed', true) } : {});
  if (jerky && !tips.some((t) => ['vram', 'ram', 'temp'].includes(t.id))) add('low', 'chart', `Stutters: ${p.fps} on average, ${p.low} at the worst moments`, p.hdd ? 'The game is on a hard drive and can\'t load the world in time. Move it to an SSD' : `After a game or driver update it rebuilds its shaders, and that passes by itself. If not, set a limit just below the average, for example ${Math.floor((p.fps * 0.9) / 5) * 5}`);
  else if (p.hdd) add('hdd', 'drive', 'The game is on a hard drive', 'From an SSD it loads several times faster and stutters less in open worlds');
  return tips.slice(0, 4);
}
const playPrev = (p) => S.plays.find((x) => x.exe === p.exe && x.at < p.at && x.fps) || null;
const playDay = (at) => new Date(at).toLocaleDateString('en-US', { day: 'numeric', month: 'short' }).replace('.', '');

function playGot(p) {
  if (!p || !p.exe) return;
  p = { ...p, at: Date.now(), name: p.name || gameName(p.exe) };
  S.plays = [p, ...S.plays].slice(0, 20); store.set('plays', S.plays); S.play = p.at;
  const ids = playTips(p).map((t) => t.id), said = S.playSaid[p.exe] || [], fresh = ids.filter((id) => !said.includes(id));
  invoke('note', { text: `play got limit=${p.limit || '-'} fps=${p.fps || '-'} tips=${ids.join(',') || '-'} fresh=${fresh.length}` });
  render();
  // Говорю, только когда есть новое: одно и то же про одну игру каждый вечер не повторяю.
  if (!S.coachOn || !fresh.length || !mdSays('coach')) return;
  S.playSaid = { ...S.playSaid, [p.exe]: [...new Set([...said, ...ids])] }; store.set('playSaid', S.playSaid);
  // Предлагаю вернуть закрытое перед игрой — разбор там же, второй строкой, а не отдельным сообщением.
  if (S.notices.some((n) => n.key === 'game-over')) return;
  notify('play', 'gamepad', `Game report · ${p.name}`, '', 30 * 60e3, true);
}
function playAsk(p) {
  const ck = S.ck, card = ck && ckCard(ck), seen = [
    p.fps && `average FPS ${p.fps}`, p.low && `1 % low ${p.low}`, p.gpu != null && `graphics card ${p.gpu}%`, `processor ${p.cpu}%`,
    p.vram != null && `video memory ${p.vram}%`, `memory ${p.ram}%`, p.temp && `temperature ${p.temp}°`, p.ping && `ping ${p.ping} ms`,
  ].filter(Boolean).join(', ');
  const pc = ck ? [card && ckName(card.name), ckName(ck.cpu), ckMemory(ck)].filter(Boolean).join(', ') : 'not known';
  tellClaude(`Help me tune ${p.name} for my PC. PC: ${pc}, monitor ${p.hz || '?'} Hz. In ${p.mins} minutes of play: ${seen}. ${PLAY_WHO[p.limit][1]}. Tell me which settings in this particular game to lower first, and what barely affects the picture.`, 'play');
}
const playNow = () => S.plays.find((x) => x.at === S.play) || S.plays[0] || null;
function pagePlay() {
  const p = playNow();
  if (!p) {
    return `<div class="row"><div class="art">${icon('chart', 26)}</div><div class="grow"><div class="title">Game report</div><div class="sub wrap">Play full screen for at least five minutes. When the game closes, you'll see here what held it back and what to lower in it. Everything is counted and stays only on this PC.</div></div></div>${playPerf()}`;
  }
  const tips = playTips(p), prev = playPrev(p), [ic, who] = PLAY_WHO[p.limit] || PLAY_WHO[''];
  const tile = (i, name, big, sub) => `<div class="tile still"><div class="t-top">${icon(i, 22)}<span class="t-mid">${big}</span></div><div class="t-name">${name}</div><div class="t-sub">${sub}</div></div>`;
  const bar = (i, name, v, max = 100, unit = '%') => (v == null ? '' : `<div class="da"><span class="da-n">${icon(i, 13)}${name}</span><span class="da-bar ${v / max >= 0.94 ? 'hot' : ''}"><i style="width:${Math.min(100, (v / max) * 100).toFixed(0)}%"></i></span><b>${v}${unit}</b></div>`);
  const others = S.plays.filter((x) => x !== p).slice(0, 4), calm = p.fps && (!p.low || p.low >= p.fps * 0.6);
  return `
    <div class="row">
      <div class="art">${icon(ic, 26)}</div>
      <div class="grow"><div class="title">${who}</div><div class="sub">${esc(p.name)} · ${hm(p.mins * 60)} · ${playDay(p.at)}</div></div>
      <button class="cap small claude" data-a="play-ask" title="Puts the numbers into a Claude chat — you send it yourself">${bugIcon(15)}Ask Claude</button>
    </div>
    <div class="tiles three">
      ${tile('gauge', 'Average FPS', p.fps || '—', prev && p.fps ? `last time ${prev.fps}` : p.fps ? `the monitor shows ${p.hz || '?'}` : 'needs permission from Windows')}
      ${tile('chart', 'Worst moments', p.low || '—', 'the slowest 1% of frames')}
      ${tile('wifi', 'Ping', p.ping != null ? `${p.ping}<small>ms</small>` : '—', p.lost >= 0.1 ? `${pct(p.lost)} lost` : p.ping != null ? 'no losses' : 'the network didn\'t reply')}
    </div>
    <div class="pl-load">${bar('gpu', 'Graphics card', p.gpu)}${bar('cpu', 'Processor', p.cpu)}${bar('gpu', 'Video memory', p.vram)}${bar('ram', 'PC memory', p.ram)}${bar('temp', 'Temperature', p.temp, 90, '°')}</div>
    <div class="ck-list">${tips.length ? tips.map((t) => ckRow(t)).join('') : `<div class="set ck ${calm ? 'done' : ''}">${icon(calm ? 'check' : 'info', 18)}<span class="grow">${calm ? 'Nothing to lower<small>the game ran smoothly and nothing held it back' : p.fps ? 'Can\'t see what got in the way<small>frames dropped now and then, but the graphics card, processor and memory never hit their limits' : 'No clear bottleneck<small>the graphics card, processor and memory never hit their limits'}</small></span></div>`}</div>
    ${p.fps ? '' : playPerf()}
    ${csPlayed(p)}
    ${others.length ? `<div class="sect">${icon('clock', 13)}Earlier</div><div class="chips">${others.map((x) => `<button class="cap small" data-a="play-open" data-v="${x.at}">${esc(cut(x.name, 22))}${x.fps ? ` · ${x.fps}` : ''}<small>${playDay(x.at)}</small></button>`).join('')}</div>` : ''}`;
}
// Без разрешения Windows FPS не видно — здесь это важнее всего.
function playPerf() {
  if (S.pmAccess === 'none') return `<div class="set">${icon('gauge', 18)}<span class="grow">Saar can see FPS and stutters with permission from Windows<small>${S.pmMsg || 'click once and confirm in the Windows prompt, same as for FPS in Xbox Game Bar'}</small></span><button class="cap small fill" data-a="perf-grant" ${S.pmBusy ? 'disabled' : ''}>${S.pmBusy ? 'Waiting for the Windows prompt…' : 'Allow'}</button></div>`;
  if (S.pmAccess === 'relogin') return `<div class="set">${icon('gauge', 18)}<span class="grow">FPS will appear after a restart<small>permission is given; Windows applies it the next time you sign in</small></span></div>`;
  return '';
}
// Две кнопки вверху страницы «Игра».
function coachTop() {
  const n = S.ck ? ckCount() : 0, p = S.plays[0];
  return `<div class="duo">
    <button class="devrow ${n ? 'has' : ''}" data-a="page" data-v="checkup">${icon(S.ck && !n ? 'check' : 'gauge', 16)}<span class="grow">PC check</span><small>${!S.ck ? '…' : n ? `${n} ${plural(n, ['tip', 'tips', 'tips'])}` : 'all good'}</small>${icon('chev', 14)}</button>
    <button class="devrow" data-a="page" data-v="play">${icon('chart', 16)}<span class="grow">Game report</span><small>${p ? esc(cut(p.name, 16)) : 'after a game'}</small>${icon('chev', 14)}</button>
  </div>${csRow()}`;
}
// Строка в карточке «Игра закрыта · вернуть программы?».
function playLine() {
  const p = S.plays[0];
  if (!p || Date.now() - p.at > 30 * 60e3) return '';
  return `<button class="devrow" data-a="page" data-v="play">${icon('chart', 16)}<span class="grow">Report: ${PLAY_WHO[p.limit][1].toLowerCase()}${p.fps ? ` <span>· ${p.fps} FPS</span>` : ''}</span>${icon('chev', 14)}</button>`;
}

/* ---------- «Отчёт для Claude» ---------- */
// Ошибки самой страницы ждут отчёта: только место и текст ошибки, последние десять.
function fault(text, place) {
  try {
    const list = JSON.parse(localStorage.getItem('saar.faults') || '[]'), now = String(text).replace(/[A-Za-z]:\\.*/, '…').slice(0, 160);
    const same = list.find((f) => f.text === now && f.place === place);
    if (same) { same.n = (same.n || 1) + 1; same.at = Date.now(); } else list.push({ at: Date.now(), text: now, place });
    localStorage.setItem('saar.faults', JSON.stringify(list.slice(-10)));
  } catch {}
}
addEventListener('error', (e) => { if (e.message) fault(e.message, `${String(e.filename || '').split('/').pop()}:${e.lineno}`); });
addEventListener('unhandledrejection', (e) => fault((e.reason && e.reason.message) || e.reason || 'unhandled promise rejection', String((e.reason && e.reason.stack) || '').split('\n')[1]?.trim().split('/').pop() || ''));

const when = (at) => { const d = new Date(at); return `${pad(d.getDate())}.${pad(d.getMonth() + 1)} ${clock(d)}`; };
// Сколько Saar занимает сейчас, без дела и в игре. Без дела он меряет себя сам, раз за дремоту: последнее помним и после перезапуска.
function ownSize(own) {
  S.ownMb = own.now || 0;
  if (own.idle || own.game) {
    if (S.idle.v !== S.version) S.idle = { v: S.version };
    if (own.idle) S.idle.calm = own.idle;
    if (own.game) S.idle.game = own.game;
    store.set('idle', S.idle);
  }
  render();
}
const idleText = () => [['calm', 'idle'], ['game', 'in a game']].filter(([k]) => S.idle[k]).map(([k, name]) => `; ${name} ${S.idle[k][0]} MB and ${String(Math.round(S.idle[k][1] * 10) / 10)}% of a core${S.idle.v === S.version ? '' : ` (${S.idle.v})`}`).join('');
function reportText(a) {
  const ck = (a && a.pc) || S.ck || {}, p = S.plays[0], on = (v, name) => v && name;
  const faults = [...((a && a.faults) || []), ...store.get('faults', []).map((f) => `${when(f.at)} ${f.place} ${f.text}${f.n > 1 ? ` ×${f.n}` : ''}`)];
  const ram = (ck.ram || []).map((s) => [`${s.gb} GB`, s.kind, s.now && `${s.now}${s.rated > s.now ? ` of ${s.rated}` : ''} MHz`].filter(Boolean).join(' ')).join(' + ');
  const cards = (ck.cards || []).map((c) => [c.vram_mb ? `${c.name} ${ckGb(c.vram_mb)} GB` : c.name, c.driver && `driver ${c.driver}${c.date ? ` from ${c.date}` : ''}`, `${c.outputs} monitors`].filter(Boolean).join(', ')).join('; ');
  const screens = (ck.rates || []).map((r) => `${r.w}×${r.h} ${r.hz} Hz${r.best > r.hz ? ` of ${r.best}` : ''}${r.main ? ', main' : ''}`).join('; ');
  const uses = [on(S.sc.game, 'game'), on(S.sc.evening, 'evening'), on(S.sc.focus, 'focus session'), on(S.sc.call, 'call'), on(S.msgOn, 'messages'), on(S.callsOn, 'Claude calls'), on(S.tips, 'drop'), on(S.breakOn, 'breaks'), on(S.gameOn, 'game mode'), on(S.fpsOn, 'FPS'), on(S.live, 'live translation is running')].filter(Boolean).join(', ');
  return [
    `Saar ${S.version} · ${ck.windows || '?'} · WebView2 ${(a && a.webview) || '?'}`,
    `PC: ${ck.cpu || '?'}${ck.laptop ? ' (laptop)' : ''}; ${cards || 'graphics card not visible'}; ${ram || 'memory not visible'}; board ${ck.name || '?'}`,
    `Screen: ${screens || '?'}; scale ${Math.round(devicePixelRatio * 100)}%; motion ${Motion.on() ? 'on' : 'off'}`,
    a && a.processes ? `Saar memory: ${a.memory} MB, ${a.processes} processes, running for ${hm(a.up * 60)}${idleText()}; FPS in games: ${a.access}` : '',
    `Turned on: ${uses || 'nothing'}`,
    ck.windows ? `PC check: ${ckTips(ck).map((t) => t.title).join('; ') || 'everything is fine'}` : '',
    p ? `Last game: ${p.mins} min, FPS ${p.fps || '?'}, 1% low ${p.low || '?'}, limit ${p.limit || '?'}, ${p.gpu != null ? `graphics card ${p.gpu}%, ` : ''}processor ${p.cpu}%` : '',
    `Errors: ${faults.length ? '\n' + faults.map((f) => '  ' + f).join('\n') : 'none'}`,
    a && a.trail && a.trail.length ? `Events:\n${a.trail.slice(-16).map((t) => '  ' + t).join('\n')}` : '',
  ].filter(Boolean).join('\n');
}
function reportLoad() {
  S.report = null; S.reportDone = false; render();
  (T ? invoke('own_size').then(ownSize).catch(() => {}).then(() => invoke('about')) : Promise.resolve({ pc: CK_DEMO(), processes: 7, memory: 104, webview: '143.0.3650.96', up: 192, access: 'ok', trail: ['19:41 bar on=true side=right', '19:41 thrift on=true processes=6/6'], faults: [] }))
    .catch(() => null).then((a) => { S.report = `What happened: \n\n${reportText(a)}`; render(); const el = $('#report'); if (el && S.mode === 'open') { typing(true); el.focus(); el.setSelectionRange(15, 15); el.scrollTop = 0; } });
}
function pageReport() {
  return `
    <textarea class="field area report" id="report" spellcheck="false" aria-label="Report for Claude" ${S.report == null ? 'disabled' : ''}>${esc(S.report == null ? 'Gathering…' : S.report)}</textarea>
    <div class="hint pad">${icon('info', 13)}On the first line, add what happened or what you'd like, then copy it and paste it into a chat with Claude. There are no names, files or texts of yours in it, and Saar never sends this report anywhere by itself.</div>
    <div class="buttons"><button class="cap fill grow" data-a="report-copy" ${S.report == null ? 'disabled' : ''}>${icon(S.reportDone ? 'check' : 'copy', 16)}${S.reportDone ? 'Copied' : 'Copy report'}</button><button class="cap" data-a="report-again">${icon('restart', 16)}Gather again</button></div>`;
}
const reportSet = () => `<div class="set">${bugIcon(20)}<span class="grow">Report for Claude: what PC this is and what went wrong<small>one click instead of a long Q&A — paste it into a chat with Claude and start fixing</small></span><button class="cap small" data-a="page" data-v="report">${icon('chev', 14)}Gather</button></div>`;

const COACH_ACTS = {
  'ck-fix': (v) => { const t = [...ckTips(), ...(playNow() ? playTips(playNow()) : [])].find((x) => x.id === v); if (t && t.run) t.run(); },
  'ck-ask': (v) => ckAsk(v),
  'ck-rate': (v) => ckRateKeep(!!v),
  'ck-undo': (v) => ckUndo(v),
  'ck-again': () => ckLoad('again'),
  'coach-on': () => { S.coachOn = !S.coachOn; store.set('coachOn', S.coachOn); render(); },
  'play-open': (v) => { S.play = Number(v); render(); },
  'play-ask': () => playAsk(playNow()),
  'report-copy': () => { const el = $('#report'); if (el) S.report = el.value; copyOwn(S.report); S.reportDone = true; render(); setTimeout(() => { S.reportDone = false; render(); }, 2500); },
  'report-again': () => reportLoad(),
};
const coachSet = () => `<div class="set">${icon('gauge', 18)}<span class="grow">Tips for games: tell me what you find<small>PC check and game report · quietly, once for each finding</small></span><button class="cap small" data-a="page" data-v="checkup">${icon('chev', 14)}Open</button><button class="switch ${S.coachOn ? 'on' : ''}" data-a="coach-on" role="switch" aria-checked="${S.coachOn}" aria-label="Tips for games"><i></i></button></div>`;
const coachSig = () => [ckBusy, S.ck && ckTips().map((t) => t.id + t.title), S.ckTrial && S.ckTrial.id, S.ckMsg, Object.keys(S.ckDone), S.plays.length, S.play, S.coachOn, S.report == null, S.reportDone, S.ownMb, S.idle.calm];
// Слова в быстрой строке.
function coachQuick(t) {
  if (/^(?:проверка(?:\s+пк)?|проверить\s+пк|оптимизаци[яию]|советы(?:\s+для\s+игр)?|фпс|fps|перевірка(?:\s+пк)?|оптимізаці[яії]|(?:pc\s+)?check\s?up|pc\s+check|check\s+(?:my\s+)?pc|game\s+tips|optimi[sz](?:e|ation))$/i.test(t)) { const n = S.ck ? ckCount() : 0; return { kind: 'checkup', ic: 'gauge', text: n ? `PC check: ${n} ${plural(n, ['tip', 'tips', 'tips'])} for games` : 'PC check: what gets in the way of games', hint: 'Enter — open' }; }
  if (/^(?:разбор(?:\s+игры)?|розбір(?:\s+гри)?|game\s+re(?:port|view)|last\s+game)$/i.test(t)) return { kind: 'play', ic: 'chart', text: 'Game report: what held it back and what to lower', hint: 'Enter — open' };
  if (/^(?:отч[её]т(?:\s+для\s+claude)?|звіт|(?:bug\s+)?report(?:\s+for\s+claude)?|баг|сбой|bug)$/i.test(t)) return { kind: 'report', bug: 1, text: 'Report for Claude: PC, version and recent errors', hint: 'Enter — gather' };
  return null;
}
// Пример для браузера и проверки на GitHub: ПК, у которого есть что исправить.
const CK_DEMO = () => ({
  win11: true, windows: 'Windows 11 24H2 (26100.1742)', cpu: 'AMD Ryzen 5 5600X 6-Core Processor', laptop: false, name: 'B550M DS3H',
  ram: [1, 2].map(() => ({ gb: 8, kind: 'DDR4', part: 'CMK16GX4M2B3200C16', now: 2133, rated: 3200 })),
  rates: [{ device: '\\\\.\\DISPLAY1', main: true, w: 2560, h: 1440, hz: 60, best: 165 }, { device: '\\\\.\\DISPLAY2', main: false, w: 1920, h: 1080, hz: 60, best: 60 }],
  cards: [{ name: 'NVIDIA GeForce RTX 3060', maker: 'nvidia', vram_mb: 12288, outputs: 2, date: '2026-05-12', driver: '32.0.15.7283', rebar: true }],
  game_mode: true, recording: true, windowed: false, plan: CK_BALANCED, pointer: true, disk_free: 212, disk_total: 931, days: 3,
});
const PLAY_DEMO = () => [
  { exe: 'cyberpunk2077.exe', name: 'Cyberpunk 2077', at: Date.now() - 20 * 60e3, mins: 74, hz: 165, fps: 87, low: 52, limit: 'gpu', cpu: 46, gpu: 98, temp: 74, vram: 97, ram: 71, ping: 24, spikes: 0.4, lost: 0, composed: false, hdd: false },
  { exe: 'cs2.exe', name: 'Counter-Strike 2', at: Date.now() - 26 * 3600e3, mins: 52, hz: 165, fps: 243, low: 118, limit: 'cpu', cpu: 61, gpu: 58, temp: 66, vram: 44, ram: 68, ping: 31, spikes: 4.2, lost: 1.6, composed: false, hdd: false },
  { exe: 'cyberpunk2077.exe', name: 'Cyberpunk 2077', at: Date.now() - 50 * 3600e3, mins: 31, hz: 165, fps: 71, low: 40, limit: 'gpu', cpu: 44, gpu: 99, temp: 76, vram: 99, ram: 73, ping: 25, spikes: 0, lost: 0, composed: false, hdd: false },
];
