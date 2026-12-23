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
  return `${same ? (ram.length > 1 ? `${ram.length} × ` : '') + ram[0].gb : ram.map((s) => s.gb).join(' + ')} ГБ${ram[0].kind ? ' ' + ram[0].kind : ''}`;
}
function ckMonths(date) {
  const at = Date.parse(date);
  return at ? Math.floor((Date.now() - at) / (30.44 * 864e5)) : 0;
}
const ckRateId = (r) => 'rate:' + r.device;
const ckScreen = (r, ck) => (ck.rates.length > 1 ? `${r.main ? 'Главный монитор' : 'Второй монитор'}, ${r.w}×${r.h},` : 'Монитор');
// От батареи ноутбук сам убавляет частоту экрана и скорость — это не ошибка.
const ckPlugged = (ck) => !ck.laptop || !S.power || !S.power.has_battery || S.power.plugged;

// Что мешает играм, от важного к мелочам. sure: 3 — заметно сразу, 2 — стоит сделать, 1 — по желанию.
function ckTips(ck = S.ck) {
  if (!ck) return [];
  const tips = [], add = (sure, id, ic, title, why, more = {}) => tips.push({ sure, id, ic, title, why, ...more });
  const card = ckCard(ck), idle = card && !card.outputs && card.vram_mb >= 2000 ? (ck.cards || []).find((c) => c !== card && c.outputs) : null;
  if (idle && !ck.laptop) add(3, 'port', 'monitor', 'Монитор включён мимо видеокарты', `Картинка идёт через встроенную ${ckName(idle.name)}, а ${ckName(card.name)} отдыхает. Переставь кабель монитора из разъёма материнской платы в разъём видеокарты`);
  if (ckPlugged(ck)) {
    (ck.rates || []).filter((r) => r.best - r.hz >= 5).forEach((r) => add(r.main ? 3 : 2, ckRateId(r), 'monitor', `${ckScreen(r, ck)} работает на ${r.hz} Гц, а умеет ${r.best}`,
      'Самая заметная перемена для игр: движение плавнее, отклик быстрее', { fix: `Включить ${r.best} Гц`, run: () => ckRate(r, r.best) }));
  }
  if (ck.plan === CK_SAVER) add(3, 'plan', 'bolt', 'Включена схема «Экономия энергии»', 'Процессору не дают разогнаться, и FPS в играх ниже', { fix: 'Поставить обычную', run: () => ckPlan(CK_BALANCED) });
  const ram = ck.ram || [], slow = !ck.laptop && ram.find((s) => s.now && s.rated > s.now + 100);
  if (slow) add(2, 'ram', 'ram', `Память работает на ${slow.now} МГц, а рассчитана на ${slow.rated}`, 'Это прибавляет FPS там, где игра упирается в процессор. Включается один раз в BIOS: профиль XMP или EXPO', { ask: true });
  if (!ck.laptop && ram.length === 1 && ram[0].gb >= 4) add(2, 'stick', 'ram', 'Память стоит одной планкой', 'Две одинаковые работают вдвое шире: в играх меньше рывков и больше FPS. Подойдёт такая же вторая');
  if (ck.recording) add(2, 'recording', 'rec', 'Windows всё время пишет экран в фоне', 'Это «Запись того, что было» в Xbox Game Bar: в игре постоянно заняты кодировщик и диск. Понадобятся клипы — включишь обратно', { fix: 'Выключить', run: () => ckSet('recording', false) });
  if (ck.disk_total && ck.disk_free < Math.max(20, ck.disk_total * 0.06)) add(2, 'disk', 'drive', `На диске Windows осталось ${ck.disk_free} ГБ`, 'Там подкачка и кэш шейдеров: когда место кончается, игры начинают дёргаться', { fix: 'Освободить место', run: () => go('pc') });
  if (!ck.game_mode) add(2, 'gamemode', 'gamepad', 'Игровой режим Windows выключен', 'В игре он придерживает фоновые дела, например установку обновлений', { fix: 'Включить', run: () => ckSet('gamemode', true) });
  if (ck.windowed === false) add(2, 'windowed', 'expand', 'Оптимизация игр в окне выключена', 'С ней игры в окне и без рамки идут на экран напрямую, задержка меньше. Подействует после перезапуска игры', { fix: 'Включить', run: () => ckSet('windowed', true) });
  if (card && card.rebar === false && /RTX [345]0/.test(card.name)) add(1, 'rebar', 'gpu', 'Resizable BAR выключен', 'Процессор видит память видеокарты маленькими кусками. С ним в части игр на несколько процентов больше FPS; включается в BIOS', { ask: true });
  const months = card ? ckMonths(card.date) : 0;
  if (months >= 4 && CK_SITES[card.maker]) add(1, 'driver', 'download', `Драйверу видеокарты ${months} ${plural(months, ['месяц', 'месяца', 'месяцев'])}`, 'Под новые игры драйвер настраивают отдельно. Если всё идёт гладко, можно не спешить', { fix: `Сайт ${CK_SITES[card.maker][0]}`, run: () => ckOpen(CK_SITES[card.maker][1]) });
  if (ck.pointer) add(1, 'pointer', 'mouse', 'Ускорение мыши включено', 'Одно и то же движение руки поворачивает на разный угол. Для шутеров его обычно выключают; курсор на рабочем столе станет ощущаться иначе', { fix: 'Выключить', run: () => ckSet('pointer', false) });
  if (ck.days >= 14) add(1, 'days', 'restart', `ПК не перезагружался ${ck.days} ${plural(ck.days, ['день', 'дня', 'дней'])}`, 'Помогает именно «Перезагрузка»: обычное выключение в Windows сохраняет систему и потом продолжает с того же места');
  return tips.sort((a, b) => b.sure - a.sure);
}
// Что проверено и в порядке — коротко.
function ckGood(ck) {
  const bad = new Set(ckTips(ck).map((t) => t.id)), good = [], card = ckCard(ck), main = (ck.rates || []).find((r) => r.main), ram = ck.ram || [];
  if (main && !bad.has(ckRateId(main)) && main.hz) good.push(`монитор ${main.hz} Гц`);
  if (ram.length && ram[0].now && !bad.has('ram')) good.push(`память ${ram[0].now} МГц`);
  if (ram.length > 1) good.push(`${ram.length} планки памяти`);
  if (!bad.has('gamemode')) good.push('игровой режим');
  if (!bad.has('recording')) good.push('без записи в фоне');
  if (ck.windowed) good.push('игры в окне');
  if (!bad.has('plan')) good.push('питание');
  if (card && card.date && !bad.has('driver')) good.push('драйвер свежий');
  if (card && card.rebar) good.push('Resizable BAR');
  if (ck.disk_total && !bad.has('disk')) good.push('место на диске');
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
const CK_DONE = { recording: 'Запись в фоне выключена', gamemode: 'Игровой режим включён', windowed: 'Оптимизация игр в окне включена', pointer: 'Ускорение мыши выключено', plan: 'Схема питания обычная' };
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
  if (on) ckKeep(t.id, `Монитор работает на ${t.hz} Гц`, t.was);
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
  const pc = `Плата: ${ck.name || 'не знаю какая'}. Процессор: ${ckName(ck.cpu)}.${card ? ` Видеокарта: ${ckName(card.name)}.` : ''}`;
  const tail = 'Расскажи по шагам для новичка: какую клавишу нажать при включении, где этот пункт на такой плате и что делать, если ПК после этого не включится.';
  tellClaude(id === 'rebar' ? `Помоги включить Resizable BAR в BIOS. ${pc} ${tail}`
    : `Помоги включить профиль памяти (XMP или EXPO) в BIOS. ${pc} Память: ${ckMemory(ck)}${ram[0] && ram[0].part ? ` (${ram[0].part})` : ''}, сейчас ${ram[0].now} МГц, рассчитана на ${ram[0].rated}. ${tail}`, 'checkup');
}

/* ---------- страница «Проверка ПК» ---------- */
function ckRow(t) {
  if (S.ckTrial && S.ckTrial.id === t.id) {
    return `<div class="set ck" data-sure="3">${icon(t.ic, 18)}<span class="grow">Сейчас ${S.ckTrial.hz} Гц. Картинка на месте?<small>если не ответить, через <span data-b="ckleft">${ckLeft()}</span> с вернётся ${S.ckTrial.was} Гц</small></span><button class="cap small" data-a="ck-rate" data-v="">Вернуть</button><button class="cap small fill" data-a="ck-rate" data-v="1">${icon('check', 14)}Оставить</button></div>`;
  }
  const act = t.fix ? `<button class="cap small ${t.sure > 1 ? 'fill' : ''}" data-a="ck-fix" data-v="${esc(t.id)}">${esc(t.fix)}</button>`
    : t.ask ? `<button class="cap small claude" data-a="ck-ask" data-v="${esc(t.id)}">${bugIcon(15)}Как включить</button>` : '';
  return `<div class="set ck" data-sure="${t.sure}">${icon(t.ic, 18)}<span class="grow">${esc(t.title)}<small>${S.ckMsg === t.id ? 'Windows не дала это поменять' : esc(t.why)}</small></span>${act}</div>`;
}
const ckLeft = () => (S.ckTrial ? Math.max(0, Math.ceil((S.ckTrial.until - Date.now()) / 1000)) : 0);
function pageCheckup() {
  const ck = S.ck;
  if (!ck) return `<div class="row"><div class="art">${icon('gauge', 26)}</div><div class="grow"><div class="title">Проверка ПК для игр</div><div class="sub">Смотрю на монитор, память, видеокарту и настройки Windows…</div></div></div>`;
  const tips = ckTips(ck), main = tips.filter((t) => t.sure > 1), extra = tips.filter((t) => t.sure === 1), good = ckGood(ck), card = ckCard(ck), done = Object.entries(S.ckDone);
  const pc = [card && ckName(card.name), ckName(ck.cpu), ckMemory(ck), ck.windows.replace(/ \(.*$/, '')].filter(Boolean);
  const title = main.length ? `${main.length} ${plural(main.length, ['совет', 'совета', 'советов'])} для игр` : 'Для игр всё настроено';
  return `
    <div class="row">
      <div class="art ${main.length ? '' : 'ok'}">${icon(main.length ? 'gauge' : 'check', 26)}</div>
      <div class="grow"><div class="title">${title}</div><div class="sub wrap">${pc.map(esc).join(' · ')}</div></div>
      <button class="tab" data-a="ck-again" aria-label="Проверить ещё раз" title="Проверить ещё раз" ${ckBusy ? 'disabled' : ''}>${icon('restart', 18)}</button>
    </div>
    <div class="ck-list">${main.map(ckRow).join('')}</div>
    ${extra.length ? `<div class="sect">${icon('sliders', 13)}По желанию</div>${extra.map(ckRow).join('')}` : ''}
    ${done.length ? `<div class="sect">${icon('check', 13)}Уже поменяно отсюда</div>${done.map(([id, d]) => `<div class="set ck done">${icon('check', 18)}<span class="grow">${esc(d.title)}</span><button class="cap small" data-a="ck-undo" data-v="${esc(id)}">${icon('restart', 14)}Вернуть</button></div>`).join('')}` : ''}
    ${good.length ? `<div class="ck-good">${good.map((g) => `<span>${icon('check', 13)}${esc(g)}</span>`).join('')}</div>` : ''}
    <div class="hint pad">${icon('info', 13)}Здесь только то, что правда помогает. «Очистка памяти», «ускорители» и правки реестра из видео FPS не прибавляют, а защиту Windows ради пары кадров выключать не стоит.</div>`;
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
  notify('checkup', 'gauge', fresh.length > 1 ? `Для игр: ${fresh.length} ${plural(fresh.length, ['совет', 'совета', 'советов'])}` : fresh[0].title, '', 30 * 60e3, true);
  offer('checkup', [{ id: 'look', ic: 'gauge', label: 'Проверка ПК: посмотреть', run: () => { go('checkup'); setMode('open'); } },
    { id: 'off', ic: 'x', label: 'Больше не советовать', run: () => { S.coachOn = false; store.set('coachOn', false); ckDrop('checkup'); } }], null, 9000);
  invoke('note', { text: `checkup said ${fresh.map((t) => t.id.split(':')[0]).join(',')}` });
}
function ckDrop(key) {
  const n = S.notices.find((x) => x.key === key);
  if (n) { S.notices = S.notices.filter((x) => x !== n); if (S.current === n.id) S.current = null; }
  render();
}

/* ---------- «Разбор игры» ---------- */
const PLAY_WHO = {
  gpu: ['gpu', 'Упиралась в видеокарту'], cpu: ['cpu', 'Упиралась в процессор'], cap: ['lock', 'Держало ограничение кадров'],
  mix: ['sliders', 'Процессор и видеокарта по очереди'], '': ['gauge', 'Во что упиралась — не видно'],
};
const pct = (v) => String(v).replace('.', ',') + ' %';
// Советы по одной игре: что тормозило и что убавить. Сначала то, что даст больше.
function playTips(p) {
  const tips = [], add = (id, ic, title, why, more = {}) => tips.push({ sure: 2, id, ic, title, why, ...more });
  const ck = S.ck, card = ck ? ckCard(ck) : null, slowMon = ck && ckTips(ck).find((t) => t.id.startsWith('rate:') && t.sure === 3);
  const up = !card || card.maker === 'nvidia' ? 'DLSS' : card.maker === 'amd' ? 'FSR' : 'XeSS', full = p.fps && p.hz && p.fps >= p.hz * 0.97;
  const jerky = p.fps >= 40 && p.low && p.low < p.fps * 0.5;
  if (slowMon) add('rate', 'monitor', slowMon.title, 'Больше кадров, чем умеет показать монитор, просто не видно', { fix: 'Открыть проверку', run: () => go('checkup') });
  if (p.lost >= 1 || p.spikes >= 3) add('net', 'wifi', 'Подводил интернет, а не ПК', `${[p.lost >= 1 && `пропало ${pct(p.lost)} ответов`, p.spikes >= 3 && `в ${pct(p.spikes)} случаев пинг подскакивал`].filter(Boolean).join(', ')}. Лучше кабель, чем Wi-Fi, и никаких загрузок во время игры`);
  if (p.vram >= 96) add('vram', 'gpu', `Память видеокарты занята на ${p.vram} %`, 'Убавь качество текстур на одну ступень: FPS почти не изменится, а рывков станет меньше');
  if (p.ram >= 92) add('ram', 'ram', `Память ПК занята на ${p.ram} %`, 'Закрой перед игрой браузер. Сценарий «Игра» умеет делать это сам и потом вернёт вкладки', { fix: 'Выбрать, что закрывать', run: () => go('game') });
  if (p.temp >= 85) add('temp', 'temp', `Видеокарта грелась до ${p.temp}°`, 'На такой температуре она сама сбавляет скорость. Проверь пыль, вентиляторы и чтобы корпусу было чем дышать');
  if (p.limit === 'cap' && p.hz && p.fps < p.hz * 0.9) add('cap', 'lock', `Кадры держало ограничение около ${p.fps}, а монитор показывает ${p.hz}`, 'Подними его в настройках игры или выключи V-Sync. Бывает ещё ограничение в панели видеокарты');
  if (p.limit === 'gpu' && !full) add('gpu', 'gpu', 'Кадры ждали видеокарту', `Больше всего прибавят тени, объёмный туман и отражения на ступень ниже, а ещё ${up} в режиме «Качество», если он в игре есть`);
  if (p.limit === 'gpu' && full) add('calm', 'gpu', `Кадров больше, чем показывает монитор: ${p.fps} при ${p.hz} Гц`, `Поставь в игре ограничение ${p.hz - 3}: видеокарта станет тише и холоднее, а отклик — быстрее`);
  if (p.limit === 'cpu') {
    add('cpu', 'cpu', `Кадры ждали процессор${p.gpu ? `, видеокарта занята лишь на ${p.gpu} %` : ''}`, `${p.cpu < 75 ? 'Она держится за одно-два ядра, поэтому общая загрузка невысокая. ' : ''}Убавь дальность прорисовки, толпу и физику, а разрешение и текстуры тут не помогут. Мышь чаще 1000 Гц тоже занимает процессор`, { fix: 'Кто мешает в фоне', run: () => go('game') });
    const ram = ck && ckTips(ck).find((t) => t.id === 'ram' || t.id === 'stick');
    if (ram) add('ramspeed', 'ram', ram.title, 'Когда игра упирается в процессор, это заметнее всего', { fix: 'Открыть проверку', run: () => go('checkup') });
  }
  if (p.composed) add('composed', 'expand', 'Игра шла через рабочий стол Windows', 'Так бывает в окне, и задержка больше. Поставь в игре полный экран' + (ck && ck.windowed === false ? ' или включи оптимизацию игр в окне' : ''), ck && ck.windowed === false ? { fix: 'Включить', run: () => ckSet('windowed', true) } : {});
  if (jerky && !tips.some((t) => ['vram', 'ram', 'temp'].includes(t.id))) add('low', 'chart', `Рывки: в среднем ${p.fps}, а в худшие моменты ${p.low}`, p.hdd ? 'Игра лежит на жёстком диске и не успевает подгружать мир. Перенеси её на SSD' : `После обновления игры или драйвера она заново собирает шейдеры, и это проходит само. Если нет — поставь ограничение чуть ниже среднего, например ${Math.floor((p.fps * 0.9) / 5) * 5}`);
  else if (p.hdd) add('hdd', 'drive', 'Игра лежит на жёстком диске', 'На SSD она загружается в разы быстрее и меньше дёргается в открытом мире');
  return tips.slice(0, 4);
}
const playPrev = (p) => S.plays.find((x) => x.exe === p.exe && x.at < p.at && x.fps) || null;
const playDay = (at) => new Date(at).toLocaleDateString('ru-RU', { day: 'numeric', month: 'short' }).replace('.', '');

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
  notify('play', 'gamepad', `Разбор игры · ${p.name}`, '', 30 * 60e3, true);
}
function playAsk(p) {
  const ck = S.ck, card = ck && ckCard(ck), seen = [
    p.fps && `средний FPS ${p.fps}`, p.low && `1 % low ${p.low}`, p.gpu != null && `видеокарта ${p.gpu} %`, `процессор ${p.cpu} %`,
    p.vram != null && `память видеокарты ${p.vram} %`, `память ${p.ram} %`, p.temp && `температура ${p.temp}°`, p.ping && `пинг ${p.ping} мс`,
  ].filter(Boolean).join(', ');
  const pc = ck ? [card && ckName(card.name), ckName(ck.cpu), ckMemory(ck)].filter(Boolean).join(', ') : 'не знаю';
  tellClaude(`Помоги настроить игру ${p.name} под мой ПК. ПК: ${pc}, монитор ${p.hz || '?'} Гц. За ${p.mins} мин игры: ${seen}. ${PLAY_WHO[p.limit][1]}. Скажи, какие настройки именно в этой игре убавить в первую очередь и что почти не портит картинку.`, 'play');
}
const playNow = () => S.plays.find((x) => x.at === S.play) || S.plays[0] || null;
function pagePlay() {
  const p = playNow();
  if (!p) {
    return `<div class="row"><div class="art">${icon('chart', 26)}</div><div class="grow"><div class="title">Разбор игры</div><div class="sub wrap">Поиграй хотя бы пять минут на весь экран. Когда игра закроется, здесь будет, во что она упиралась и что в ней убавить. Всё считается и остаётся только на этом ПК.</div></div></div>${playPerf()}`;
  }
  const tips = playTips(p), prev = playPrev(p), [ic, who] = PLAY_WHO[p.limit] || PLAY_WHO[''];
  const tile = (i, name, big, sub) => `<div class="tile still"><div class="t-top">${icon(i, 22)}<span class="t-mid">${big}</span></div><div class="t-name">${name}</div><div class="t-sub">${sub}</div></div>`;
  const bar = (i, name, v, max = 100, unit = ' %') => (v == null ? '' : `<div class="da"><span class="da-n">${icon(i, 13)}${name}</span><span class="da-bar ${v / max >= 0.94 ? 'hot' : ''}"><i style="width:${Math.min(100, (v / max) * 100).toFixed(0)}%"></i></span><b>${v}${unit}</b></div>`);
  const others = S.plays.filter((x) => x !== p).slice(0, 4), calm = p.fps && (!p.low || p.low >= p.fps * 0.6);
  return `
    <div class="row">
      <div class="art">${icon(ic, 26)}</div>
      <div class="grow"><div class="title">${who}</div><div class="sub">${esc(p.name)} · ${hm(p.mins * 60)} · ${playDay(p.at)}</div></div>
      <button class="cap small claude" data-a="play-ask" title="Подставить цифры в чат Claude — отправка за тобой">${bugIcon(15)}Спросить Claude</button>
    </div>
    <div class="tiles three">
      ${tile('gauge', 'Средний FPS', p.fps || '—', prev && p.fps ? `в прошлый раз ${prev.fps}` : p.fps ? `монитор показывает ${p.hz || '?'}` : 'нужно разрешение Windows')}
      ${tile('chart', 'Худшие моменты', p.low || '—', '1 % самых медленных кадров')}
      ${tile('wifi', 'Пинг', p.ping != null ? `${p.ping}<small>мс</small>` : '—', p.lost >= 0.1 ? `пропало ${pct(p.lost)}` : p.ping != null ? 'без потерь' : 'сеть не ответила')}
    </div>
    <div class="pl-load">${bar('gpu', 'Видеокарта', p.gpu)}${bar('cpu', 'Процессор', p.cpu)}${bar('gpu', 'Память видеокарты', p.vram)}${bar('ram', 'Память ПК', p.ram)}${bar('temp', 'Температура', p.temp, 90, '°')}</div>
    <div class="ck-list">${tips.length ? tips.map((t) => ckRow(t)).join('') : `<div class="set ck ${calm ? 'done' : ''}">${icon(calm ? 'check' : 'info', 18)}<span class="grow">${calm ? 'Убавлять нечего<small>игра шла ровно, и ничто её не тормозило' : p.fps ? 'Что мешало, не видно<small>кадры временами падали, но ни видеокарта, ни процессор, ни память до предела не доходили' : 'Явного тормоза не видно<small>ни видеокарта, ни процессор, ни память до предела не доходили'}</small></span></div>`}</div>
    ${p.fps ? '' : playPerf()}
    ${csPlayed(p)}
    ${others.length ? `<div class="sect">${icon('clock', 13)}Раньше</div><div class="chips">${others.map((x) => `<button class="cap small" data-a="play-open" data-v="${x.at}">${esc(cut(x.name, 22))}${x.fps ? ` · ${x.fps}` : ''}<small>${playDay(x.at)}</small></button>`).join('')}</div>` : ''}`;
}
// Без разрешения Windows FPS не видно — здесь это важнее всего.
function playPerf() {
  if (S.pmAccess === 'none') return `<div class="set">${icon('gauge', 18)}<span class="grow">FPS и рывки Saar увидит с разрешения Windows<small>${S.pmMsg || 'один раз нажми и подтверди в окне Windows, как для FPS в Xbox Game Bar'}</small></span><button class="cap small fill" data-a="perf-grant" ${S.pmBusy ? 'disabled' : ''}>${S.pmBusy ? 'Жду окно Windows…' : 'Разрешить'}</button></div>`;
  if (S.pmAccess === 'relogin') return `<div class="set">${icon('gauge', 18)}<span class="grow">FPS появится после перезагрузки<small>разрешение дано, Windows применит его при следующем входе</small></span></div>`;
  return '';
}
// Две кнопки вверху страницы «Игра».
function coachTop() {
  const n = S.ck ? ckCount() : 0, p = S.plays[0];
  return `<div class="duo">
    <button class="devrow ${n ? 'has' : ''}" data-a="page" data-v="checkup">${icon(S.ck && !n ? 'check' : 'gauge', 16)}<span class="grow">Проверка ПК</span><small>${!S.ck ? '…' : n ? `${n} ${plural(n, ['совет', 'совета', 'советов'])}` : 'всё хорошо'}</small>${icon('chev', 14)}</button>
    <button class="devrow" data-a="page" data-v="play">${icon('chart', 16)}<span class="grow">Разбор игры</span><small>${p ? esc(cut(p.name, 16)) : 'после игры'}</small>${icon('chev', 14)}</button>
  </div>${csRow()}`;
}
// Строка в карточке «Игра закрыта · вернуть программы?».
function playLine() {
  const p = S.plays[0];
  if (!p || Date.now() - p.at > 30 * 60e3) return '';
  return `<button class="devrow" data-a="page" data-v="play">${icon('chart', 16)}<span class="grow">Разбор: ${PLAY_WHO[p.limit][1].toLowerCase()}${p.fps ? ` <span>· ${p.fps} FPS</span>` : ''}</span>${icon('chev', 14)}</button>`;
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
addEventListener('unhandledrejection', (e) => fault((e.reason && e.reason.message) || e.reason || 'обещание не выполнено', String((e.reason && e.reason.stack) || '').split('\n')[1]?.trim().split('/').pop() || ''));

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
const idleText = () => [['calm', 'без дела'], ['game', 'в игре']].filter(([k]) => S.idle[k]).map(([k, name]) => `; ${name} ${S.idle[k][0]} МБ и ${String(Math.round(S.idle[k][1] * 10) / 10).replace('.', ',')} % ядра${S.idle.v === S.version ? '' : ` (${S.idle.v})`}`).join('');
function reportText(a) {
  const ck = (a && a.pc) || S.ck || {}, p = S.plays[0], on = (v, name) => v && name;
  const faults = [...((a && a.faults) || []), ...store.get('faults', []).map((f) => `${when(f.at)} ${f.place} ${f.text}${f.n > 1 ? ` ×${f.n}` : ''}`)];
  const ram = (ck.ram || []).map((s) => [`${s.gb} ГБ`, s.kind, s.now && `${s.now}${s.rated > s.now ? ` из ${s.rated}` : ''} МГц`].filter(Boolean).join(' ')).join(' + ');
  const cards = (ck.cards || []).map((c) => [c.vram_mb ? `${c.name} ${ckGb(c.vram_mb)} ГБ` : c.name, c.driver && `драйвер ${c.driver}${c.date ? ` от ${c.date}` : ''}`, `мониторов ${c.outputs}`].filter(Boolean).join(', ')).join('; ');
  const screens = (ck.rates || []).map((r) => `${r.w}×${r.h} ${r.hz} Гц${r.best > r.hz ? ` из ${r.best}` : ''}${r.main ? ', главный' : ''}`).join('; ');
  const uses = [on(S.sc.game, 'игра'), on(S.sc.evening, 'вечер'), on(S.sc.focus, 'фокус'), on(S.sc.call, 'созвон'), on(S.msgOn, 'сообщения'), on(S.callsOn, 'зов Claude'), on(S.tips, 'капля'), on(S.breakOn, 'перерывы'), on(S.gameOn, 'игровой режим'), on(S.fpsOn, 'FPS'), on(S.live, 'живой перевод идёт')].filter(Boolean).join(', ');
  return [
    `Saar ${S.version} · ${ck.windows || '?'} · WebView2 ${(a && a.webview) || '?'}`,
    `ПК: ${ck.cpu || '?'}${ck.laptop ? ' (ноутбук)' : ''}; ${cards || 'видеокарту не видно'}; ${ram || 'память не видно'}; плата ${ck.name || '?'}`,
    `Экран: ${screens || '?'}; масштаб ${Math.round(devicePixelRatio * 100)} %; движение ${Motion.on() ? 'включено' : 'выключено'}`,
    a && a.processes ? `Память Saar: ${a.memory} МБ, процессов ${a.processes}, работает ${hm(a.up * 60)}${idleText()}; FPS в играх: ${a.access}` : '',
    `Включено: ${uses || 'ничего'}`,
    ck.windows ? `Проверка ПК: ${ckTips(ck).map((t) => t.title).join('; ') || 'всё в порядке'}` : '',
    p ? `Последняя игра: ${p.mins} мин, FPS ${p.fps || '?'}, 1 % low ${p.low || '?'}, предел ${p.limit || '?'}, ${p.gpu != null ? `видеокарта ${p.gpu} %, ` : ''}процессор ${p.cpu} %` : '',
    `Сбои: ${faults.length ? '\n' + faults.map((f) => '  ' + f).join('\n') : 'не было'}`,
    a && a.trail && a.trail.length ? `События:\n${a.trail.slice(-16).map((t) => '  ' + t).join('\n')}` : '',
  ].filter(Boolean).join('\n');
}
function reportLoad() {
  S.report = null; S.reportDone = false; render();
  (T ? invoke('own_size').then(ownSize).catch(() => {}).then(() => invoke('about')) : Promise.resolve({ pc: CK_DEMO(), processes: 7, memory: 104, webview: '143.0.3650.96', up: 192, access: 'ok', trail: ['19:41 bar on=true side=right', '19:41 thrift on=true processes=6/6'], faults: [] }))
    .catch(() => null).then((a) => { S.report = `Что случилось: \n\n${reportText(a)}`; render(); const el = $('#report'); if (el && S.mode === 'open') { typing(true); el.focus(); el.setSelectionRange(15, 15); el.scrollTop = 0; } });
}
function pageReport() {
  return `
    <textarea class="field area report" id="report" spellcheck="false" aria-label="Отчёт для Claude" ${S.report == null ? 'disabled' : ''}>${esc(S.report == null ? 'Собираю…' : S.report)}</textarea>
    <div class="hint pad">${icon('info', 13)}Допиши в первой строке, что случилось или чего хочется, скопируй и вставь в наш чат. Имён, файлов и твоих текстов здесь нет, и сам Saar этот отчёт никуда не отправляет.</div>
    <div class="buttons"><button class="cap fill grow" data-a="report-copy" ${S.report == null ? 'disabled' : ''}>${icon(S.reportDone ? 'check' : 'copy', 16)}${S.reportDone ? 'Скопировано' : 'Скопировать отчёт'}</button><button class="cap" data-a="report-again">${icon('restart', 16)}Собрать заново</button></div>`;
}
const reportSet = () => `<div class="set">${bugIcon(20)}<span class="grow">Отчёт для Claude: что за ПК и что пошло не так<small>одно нажатие вместо расспросов — вставишь в наш чат, и чинить можно сразу</small></span><button class="cap small" data-a="page" data-v="report">${icon('chev', 14)}Собрать</button></div>`;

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
const coachSet = () => `<div class="set">${icon('gauge', 18)}<span class="grow">Советы для игр: сказать, что нашлось<small>проверка ПК и разбор игры · тихо, один раз про каждую находку</small></span><button class="cap small" data-a="page" data-v="checkup">${icon('chev', 14)}Открыть</button><button class="switch ${S.coachOn ? 'on' : ''}" data-a="coach-on" role="switch" aria-checked="${S.coachOn}" aria-label="Советы для игр"><i></i></button></div>`;
const coachSig = () => [ckBusy, S.ck && ckTips().map((t) => t.id + t.title), S.ckTrial && S.ckTrial.id, S.ckMsg, Object.keys(S.ckDone), S.plays.length, S.play, S.coachOn, S.report == null, S.reportDone, S.ownMb, S.idle.calm];
// Слова в быстрой строке.
function coachQuick(t) {
  if (/^(?:проверка(?:\s+пк)?|проверить\s+пк|оптимизаци[яию]|советы(?:\s+для\s+игр)?|фпс|fps|перевірка(?:\s+пк)?|оптимізаці[яії]|(?:pc\s+)?check\s?up|pc\s+check|check\s+(?:my\s+)?pc|game\s+tips|optimi[sz](?:e|ation))$/i.test(t)) { const n = S.ck ? ckCount() : 0; return { kind: 'checkup', ic: 'gauge', text: n ? `Проверка ПК: ${n} ${plural(n, ['совет', 'совета', 'советов'])} для игр` : 'Проверка ПК: что мешает играм', hint: 'Enter — открыть' }; }
  if (/^(?:разбор(?:\s+игры)?|розбір(?:\s+гри)?|game\s+re(?:port|view)|last\s+game)$/i.test(t)) return { kind: 'play', ic: 'chart', text: 'Разбор игры: что тормозило и что убавить', hint: 'Enter — открыть' };
  if (/^(?:отч[её]т(?:\s+для\s+claude)?|звіт|(?:bug\s+)?report(?:\s+for\s+claude)?|баг|сбой|bug)$/i.test(t)) return { kind: 'report', bug: 1, text: 'Отчёт для Claude: ПК, версия и последние сбои', hint: 'Enter — собрать' };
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
