// Сделано из src/ny.js (lang/build.js) — править там.
/* Новогодний островок (0.32): снег на капсуле и в карточке, отсчёт, встреча Нового года.
   Когда и включён ли — season.js (NY), шапка жучка — bug.js, салют на весь экран — salute.html. */

/* ---------- снег ---------- */
// Один холст между чёрными формами и содержимым: снег лежит на капсуле и идёт в карточке под текстом.
// Клетка — 2 px, как у жучка в кружке. Рисуем, только пока что-то движется; лежащий снег стоит сам.
const Snow = (() => {
  const cv = document.getElementById('snow'), g = cv.getContext('2d');
  const C = 2;
  // Сугроб: высота снега над краем (up) и под ним (down) по клеткам — плавные бугры, у каждого запуска свои.
  const N = 200, up = [], down = [];
  let a = Math.random() * 9, b = Math.random() * 9;
  for (let i = 0; i < N; i++) {
    up.push(Math.max(1, Math.round(0.9 + Math.sin(i / 5.2 + a) * 0.9 + Math.sin(i / 2.1 + b) * 0.5)));
    down.push(Math.max(2, Math.round(2.1 + Math.sin(i / 3.4 + b) * 0.8 + Math.sin(i / 1.3 + a) * 0.6)));
  }
  let flakes = [], lie = 0, want = false, waitAt = 0, running = false, last = 0, box = null, drawn = '', kind = '', gone = 0, stirred = 0;
  const rnd = (x, y) => x + Math.random() * (y - x);

  function size() {
    if (cv.width === Math.ceil(innerWidth / C) && cv.height === Math.ceil(innerHeight / C)) return;
    cv.width = Math.ceil(innerWidth / C); cv.height = Math.ceil(innerHeight / C);
    cv.style.width = cv.width * C + 'px'; cv.style.height = cv.height * C + 'px';
    drawn = '';      // новый размер — холст пуст
  }
  // Где у капсулы край: по бокам она скруглена, на самом скруглении снег не лежит.
  function pile(draw) {
    const r = Math.min(box.r, box.h / 2), from = Math.ceil((box.x + r * 0.42) / C), to = Math.floor((box.x + box.w - r * 0.42) / C);
    const mid = (from + to) / 2, half = (to - from) / 2;
    for (let x = from; x <= to; x++) {
      const px = x * C + C / 2, dx = Math.max(0, box.x + r - px, px - (box.x + box.w - r));
      const edge = box.y + r - Math.sqrt(Math.max(0, r * r - dx * dx));
      const i = ((x - Math.round(mid)) % N + N) % N, side = Math.min(1, (half - Math.abs(x - mid)) / 5);      // к краям сходит на нет
      draw(x, Math.round(edge / C), Math.round(up[i] * side), Math.max(1, Math.round(down[i] * side)), i);
    }
  }
  function render() {
    g.clearRect(0, 0, cv.width, cv.height);
    if (!box) return;
    if (lie > 0 && kind === 'compact') pile((x, y, u, d, i) => {
      // Ложится как настоящий: сначала отдельные снежинки, потом они срастаются в сугроб.
      const from = ((i * 0.618) % 1) * 0.6, k = Math.min(1, (lie - from) / 0.4);
      if (k <= 0) return;
      const top = Math.round(u * k), low = Math.max(1, Math.round(d * k));
      g.fillStyle = '#fff'; g.fillRect(x, y - top, 1, top + low);
      if (top + low > 1) { g.fillStyle = '#b9cbe8'; g.fillRect(x, y + low - 1, 1, 1); }
    });
    if (!flakes.length) return;
    g.save();
    if (kind === 'open') { g.beginPath(); g.roundRect(box.x / C, box.y / C, box.w / C, box.h / C, box.r / C); g.clip(); }
    flakes.forEach((f) => { g.globalAlpha = f.a * Math.min(1, f.t * 1.6, f.life - f.t); g.fillStyle = '#e9f1ff'; g.fillRect(Math.round(f.x / C), Math.round(f.y / C), f.s, f.s); });
    g.restore();
  }
  function flake(o) { flakes.push({ x: 0, y: 0, vx: 0, vy: 20, p: rnd(0, 6), sway: rnd(4, 11), s: 1, a: 0.3, t: 0, life: 9e9, ...o }); }
  // Капсулу тронули — снег осыпается хлопьями.
  function shake() {
    if (!box || lie < 0.3) { lie = 0; return; }
    const n = Math.round(box.w / 11);
    for (let i = 0; i < n; i++) flake({ x: box.x + 14 + (box.w - 28) * ((i + Math.random()) / n), y: box.y + rnd(-3, 3), vx: rnd(-14, 14), vy: rnd(12, 40), g: 60, s: Math.random() < 0.35 ? 2 : 1, a: 0.95, life: rnd(1, 1.9), sway: 5 });
    lie = 0;
  }
  function tick(now) {
    const dt = Math.min(0.1, (now - last) / 1000);
    last = now;
    const open = kind === 'open' && box && NY.on() && Motion.on();
    if (open) {
      // Идёт лёгкий снег: хлопьев столько, чтобы не мешать читать.
      const need = lively() ? Math.min(46, Math.round(box.h / 13)) : 0;
      // Улетевшие сменяются новыми сверху, а пока карточка растёт — добавляются по всей её высоте.
      while (flakes.length < need) {
        const big = Math.random() < 0.3;
        flake({ x: box.x + rnd(0, box.w), y: box.y + (gone-- > 0 ? -4 : rnd(0, box.h)), vy: rnd(15, 38), s: big ? 2 : 1, a: big ? rnd(0.1, 0.24) : rnd(0.16, 0.42) });
      }
      gone = 0;
    }
    const before = flakes.length;
    flakes = flakes.filter((f) => {
      f.t += dt; f.vy += (f.g || 0) * dt; f.y += f.vy * dt; f.x += (f.vx + Math.sin(f.t * 1.3 + f.p) * f.sway) * dt;
      return f.t < f.life && f.y < (kind === 'open' && box ? box.y + box.h + 6 : innerHeight);
    });
    gone = before - flakes.length;
    if (want && lie < 1 && now > waitAt) lie = Math.min(1, lie + dt / 2.2);
    render();
    if ((open && lively()) || flakes.length || (want && lie < 1)) later(open ? 62 : 28); else running = false;
  }
  // Хлопья ложатся по клеткам в 2 px: в карточке они падают на клетку раз в 50–130 мс, и 16 кадров в секунду хватает.
  const later = (ms) => setTimeout(() => requestAnimationFrame(tick), ms);
  // Мышь не двигалась полминуты (карточку читают или забыли) — снег доидёт и перестанет, тронут — пойдёт снова.
  const lively = () => Date.now() - stirred < 30e3;
  function run() { if (!running) { running = true; last = performance.now() - 40; requestAnimationFrame(tick); } }

  return {
    // Зовёт жидкий слой на каждом своём кадре: где сейчас капсула или карточка.
    follow(r, radius) {
      const on = NY.on() && S.mode !== 'hidden' && !S.unseen;
      if (!on) { if (box) { box = null; flakes = []; lie = 0; want = false; drawn = ''; size(); render(); } return; }
      size();
      const mode = S.mode, was = kind;
      if (mode !== was) stirred = Date.now();
      kind = mode; box = { x: r.left, y: r.top, w: r.width, h: r.height, r: radius };
      // Снег лежит, пока капсула спокойна: под музыку танцует, с контуром таймера и шапкой мини-окна — стряхивает.
      const calm = mode === 'compact' && r.height < 60 && !D.on && S.kind !== 'mini' && ring.style.opacity !== '1';
      if (calm !== want) {
        want = calm;
        if (calm) { waitAt = performance.now() + 700; if (!Motion.on()) lie = 1; }
        else if (Motion.on() && was === 'compact') { const m = kind; kind = 'compact'; shake(); kind = m; }
        else lie = 0;
      }
      // Карточку свернули — снег из неё гаснет за полсекунды.
      if (mode !== 'open' && was === 'open') flakes.forEach((f) => { f.life = Math.min(f.life, f.t + 0.5); });
      // Рисовать нечего (музыка, таймер) — холст уже чист, и трогать его каждый кадр незачем.
      const key = lie <= 0 && !flakes.length ? 'clean' : [mode, r.left, r.top, r.width, r.height, lie, want].map((v) => (typeof v === 'number' ? v.toFixed(1) : v)).join();
      if (key !== drawn) { drawn = key; render(); }
      if (Motion.on() && (mode === 'open' || flakes.length || (want && lie < 1))) run();
    },
    wake() { stirred = Date.now(); if (!running && kind === 'open' && box && NY.on() && Motion.on()) run(); },
    state: () => ({ lie: +lie.toFixed(2), flakes: flakes.length, running, want }),
  };
})();

/* ---------- отсчёт ---------- */
const nyIs = (m, d) => { const n = NY.now(); return n.getMonth() === m && n.getDate() === d; };
const nyEve = () => NY.on() && nyIs(11, 31) && NY.now().getHours() >= 12;      // 31 декабря с полудня — время до полуночи в капсуле
// Последний час года и первые десять минут нового — капсула за отсчётом и поздравлением: итоги дня, перерыв и раздачи подождут.
const nyHush = () => { const t = NY.now(); return NY.on() && ((nyIs(11, 31) && t.getHours() === 23) || (nyIs(0, 1) && t.getHours() === 0 && t.getMinutes() < 10)); };
const nyTree = (size) => `<svg class="nytree" width="${size}" height="${size}" viewBox="0 0 11 11" shape-rendering="crispEdges" aria-hidden="true"><path fill="#4fcf8f" d="M5 1h1v1h1v1h1v1h-1v1h1v1h1v1h-1v1h1v1h1v1H1V9h1V8h1V7H2V6h1V5h1V4H3V3h1V2h1z"/><path fill="#ffc861" d="M5 0h1v2H5zM4 1h3v1H4z"/><path fill="#ff7e9b" d="M4 5h1v1H4zM7 7h1v1H7zM3 9h1v1H3z"/><path fill="#9ec0ff" d="M6 4h1v1H6zM4 7h1v1H4zM8 9h1v1H8z"/><path fill="#c08a5a" d="M5 10h1v1H5z"/></svg>`;
function nyParts() {
  const s = Math.max(0, Math.ceil(NY.left() / 1000));
  return { s, d: Math.floor(s / 86400), h: Math.floor(s / 3600) % 24, m: Math.floor(s / 60) % 60, sec: s % 60 };
}
const nyDays = (d) => `${d} ${plural(d, ['day', 'day', 'days'])}`;
// Коротко: «9 дней», «17 ч 12 мин», в последний час — «12:34».
function nyShort() {
  const { s, d, h, m, sec } = nyParts();
  return s <= 0 ? '' : d >= 2 ? nyDays(d) : s >= 3600 ? `${d * 24 + h} h${m ? ` ${m} min` : ''}` : `${m}:${pad(sec)}`;
}
// Справа от подвкладок «Главной» — ёлка и сколько осталось.
function nyPill() {
  if (!NY.on()) return '';
  return `<button class="nypill ${S.page === 'ny' ? 'on' : ''}" data-a="page" data-v="ny" title="${NY.left() > 0 ? 'Until New Year' : 'Happy New Year!'}">${nyTree(17)}<span data-b="nyshort">${NY.left() > 0 ? nyShort() : NY.year()}</span></button>`;
}
const nyStage = () => (!NY.on() ? 'off' : NY.left() <= 0 ? 'met' : NY.left() <= 60e3 ? 'last' : 'wait');
const nyCells = (p) => [['nyd', String(p.d), plural(p.d, ['day', 'day', 'days'])], ['nyh', String(p.h), plural(p.h, ['hour', 'hours', 'hours'])], ['nym', pad(p.m), plural(p.m, ['minute', 'minutes', 'minutes'])], ['nys', pad(p.sec), plural(p.sec, ['second', 'seconds', 'seconds'])]];
function nyUpdate(set) {
  if (!NY.on()) return;
  set('nyshort', NY.left() > 0 ? nyShort() : String(NY.year()));
  set('nycap', nyShort());
  if (S.page !== 'ny' || S.mode !== 'open') return;
  const p = nyParts();
  nyCells(p).forEach(([key, v, name]) => { set(key, v); set(key + 'n', name); });
  const big = $('[data-b="nybig"]');
  if (big && big.textContent !== String(p.s)) { big.textContent = p.s; big.classList.toggle('hot', p.s <= 10); if (Motion.on()) { big.classList.remove('beat'); void big.offsetWidth; big.classList.add('beat'); } }
}
function pageNy() {
  const stage = nyStage(), year = NY.year(), p = nyParts();
  if (stage === 'last') return `<div class="nylast"><div class="sub">Until New Year ${year}</div><div class="nybig ${p.s <= 10 ? 'hot' : ''}" data-b="nybig">${p.s}</div></div>`;
  const cells = nyCells(p).map(([key, v, name]) => `<div class="tile nycell"><b data-b="${key}">${v}</b><span data-b="${key}n">${name}</span></div>`).join('');
  const met = stage === 'met';
  return `
    <div class="hl-top nyhero">
      <div class="hl-bug">${bugIcon(44, met ? 'proud' : 'happy')}</div>
      <div class="grow"><div class="title">${met ? `Happy New Year ${year}!` : `Until New Year ${year}`}</div>
        <div class="sub">${met ? 'May your plans come true. And I\'m right here' : 'On December 31, before midnight, the countdown starts, then full-screen fireworks'}</div></div>
    </div>
    ${met ? '' : `<div class="tiles four">${cells}</div>`}
    <div class="buttons"><button class="cap fill grow nygo" data-a="ny-salute">${icon('spark', 16)}${met ? 'More fireworks' : 'Show fireworks now'}</button></div>
    ${nySet()}`;
}
const nySet = (where = 'in Settings') => (NY.season() ? `<div class="set">${nyTree(18)}<span class="grow">New Year island<small>${NY.on() && !Motion.on() ? `the snow lies still: motion is off, turn it on ${where}` : 'a hat for your buddy, snow, a countdown and midnight fireworks · gone on January 7'}</small></span><button class="switch ${NY.on() ? 'on' : ''}" data-a="ny-on" role="switch" aria-checked="${NY.on()}" aria-label="New Year island"><i></i></button></div>` : '');

const nyGreet = () => (!NY.on() ? '' : nyIs(11, 31) ? 'Happy holidays!' : nyIs(0, 1) ? 'Happy New Year!' : '');
const nyDate = () => { const { d } = nyParts(); return NY.on() && NY.left() > 0 && d > 0 ? ` · ${nyDays(d)} until New Year` : ''; };

/* ---------- полночь ---------- */
let nyAuto = false, nyLeave = 0, nyTest = false, nySecond = 0, nyFired = false;
// Не вовремя: игра, фильм, запись, созвон, набирает текст или спрятал островок.
const nyFree = () => S.mode !== 'hidden' && !S.game && !S.rec && !callNow() && !typingOn && !(S.day && S.day.film) && !S.timers.some((t) => t.done);
function nyTick() {
  if (!NY.on()) return;
  const left = NY.left();
  if (nyLeave && Date.now() > nyLeave) {                       // открылась сама — сама и свернётся
    nyLeave = 0;
    if (S.mode === 'open' && S.page === 'ny' && !island.matches(':hover')) setMode('compact');
  }
  if (left > 0 && left <= 60e3) {
    // Отошёл от компьютера — встретим, когда вернётся.
    if (!nyAuto && !S.mini.id && nyFree() && !(S.day && S.day.idle > 600)) { nyAuto = true; go('ny'); setMode('open'); invoke('note', { text: `ny count ${Math.round(left / 1000)}` }); }
    // Цифра меняется ровно на границе секунды, а не когда дойдёт общий тик.
    // Окну салюта и первой ракете нужно секунды полторы — тогда первый залп приходится на полночь.
    if (nyAuto && left <= 1600 && !nyFired && nyFree() && (Motion.on() || S.nySaw)) { nyFired = true; salute(); }
    if (!nySecond) nySecond = setTimeout(() => { nySecond = 0; render(); nyTick(); }, (left % 1000) + 8);
    return;
  }
  // Полночь — или первый раз за компьютером в новом году, если её проспали.
  if (left > 0 || S.nyMet === NY.year() || !nyFree()) return;
  if (!nyAuto && !nyTest && (performance.now() < 25e3 || (S.day && S.day.idle > 20))) return;
  S.nyMet = NY.year(); if (!nyTest) store.set('nyMet', S.nyMet);
  invoke('note', { text: `ny met ${S.nyMet} auto=${nyAuto}` });
  S.notices = S.notices.filter((n) => n.key !== 'hello');      // «С Новым годом!» вместо обычного привета
  if (nyAuto && S.mode !== 'open') toast('spark', `Happy New Year ${NY.year()}!`, '');      // отсчёт он свернул — карточку больше не открываем
  else if (!S.mini.id) { go('ny'); setMode('open'); nyLeave = Date.now() + 24e3; }
  if (!nyFired && (Motion.on() || S.nySaw)) salute();        // «без движения» — без салюта, если он сам его ни разу не смотрел
  nyFired = false; nyAuto = false;
}
function salute() {
  petMood = 'proud'; petUntil = Date.now() + 22e3; showMood();
  const top = S.mode === 'open' ? TOP + card.offsetHeight : TOP + 44;
  if (T) { invoke('salute', { year: NY.year(), top }); return; }
  // Просмотр в браузере: салют — поверх страницы.
  if (document.getElementById('salute')) return;
  const f = document.createElement('iframe');
  f.id = 'salute'; f.src = `salute.html?year=${NY.year()}&top=${top}`;
  f.style.cssText = 'position:fixed;inset:0;width:100%;height:100%;border:0;pointer-events:none;z-index:9';
  document.body.append(f);
  window.addEventListener('message', (e) => { if (e.data === 'salute-end') f.remove(); }, { once: true });
}
