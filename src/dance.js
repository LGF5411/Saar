'use strict';
/* Танец под музыку. Пока музыка на островке, кромка капсулы идёт волнами в такт настоящему звуку: программа 25 раз в секунду
   сообщает громкость («level»). Если уровень узнать нельзя (нет звукового устройства) — мягкий запасной ритм.
   Волну и полоски эквалайзера рисует один холст размером с капсулу, под содержимым (0.37). Раньше это были двенадцать капель
   под «жидким» размытием — в разы больше работы для видеокарты, а под музыку островок стоит часами. */
const D = { on: false, song: false, level: 0, heardAt: 0, smooth: 0, avg: 0, kick: 0, at: 0 };
const sea = document.getElementById('wave'), seaG = sea.getContext('2d');
let seaBox = null, seaBars = null, seaBarsAt = 0, seaTurn = 0;

function wantDance() {
  return S.mode !== 'hidden' && !S.unseen && Motion.on() && (S.kind === 'media' ? !!(S.media && S.media.playing) : talkOn());
}
// Диктовка: волна идёт по голосу, громкость присылает сам микрофон (talk.rs).
const talkOn = () => S.kind === 'talk' && !!S.talk && S.talk.state === 'on';
function danceCheck() {
  const want = wantDance(), song = want && !talkOn();
  if (song !== D.song) { D.song = song; invoke('dance', { on: song }); }
  if (want === D.on) return;
  D.on = want;
  flow(want ? 200 : 600);
}

// Кадр: r — капсула или карточка, round — её скругление, moved — формы ещё двигаются (полоски тоже перемерить).
function danceFrame(r, round, moved) {
  const t = performance.now() / 1000, k = Math.max(0.2, Math.min(4, (t - D.at) * 60)), ease = (part) => 1 - (1 - part) ** k;      // одинаково быстро на любом мониторе
  D.at = t;
  if (D.on && !D.song && performance.now() - D.heardAt > 300) D.level = 0;      // молчат
  else if (D.on && performance.now() - D.heardAt > 600) {
    // Запасной ритм ~110 ударов в минуту.
    const beat = (t * 1.83) % 1;
    D.level = 0.22 + 0.5 * Math.exp(-beat * 5) + 0.08 * Math.sin(t * 7.3);
  }
  const target = D.on ? Math.min(1, D.level * 1.9) : 0;
  D.smooth += (target - D.smooth) * ease(target > D.smooth ? 0.45 : 0.12);      // быстро вверх, плавно вниз
  D.avg += (target - D.avg) * ease(0.04);
  if (target - D.avg > 0.16 && D.kick < 0.4) D.kick = 1;                     // удар: резкий скачок громкости
  D.kick *= 0.9 ** k;
  const live = !!r && D.smooth > 0.02;
  if (live !== !!seaBox) { island.classList.toggle('live', live); if (!live) { seaBox = null; sea.width = sea.height = 1; sea.style.display = 'none'; } }
  if (!live) return;
  if (S.mode === 'open') waveCard(r, round, t); else waveCapsule(r, round, t, moved);
}

// Холст точно по месту: угол — на целой точке экрана, иначе всё размоется.
function seaPlace(x, y, w, h) {
  const q = window.devicePixelRatio || 1;
  x = Math.floor(x * q) / q; y = Math.max(0, Math.floor(y * q) / q);
  const wide = Math.ceil(w * q), high = Math.ceil(h * q);
  if (sea.width !== wide || sea.height !== high) { sea.width = wide; sea.height = high; sea.style.width = wide / q + 'px'; sea.style.height = high / q + 'px'; }
  else { seaG.setTransform(1, 0, 0, 1, 0, 0); seaG.clearRect(0, 0, wide, high); }
  if (!seaBox || seaBox[0] !== x || seaBox[1] !== y) { sea.style.transform = `translate(${x}px, ${y}px)`; sea.style.display = 'block'; }
  seaBox = [x, y];
  seaG.setTransform(q, 0, 0, q, -x * q, -y * q);
}
// Точки края слева направо: на скруглениях волна сходит на нет. side: 1 — нижний край, −1 — верхний.
function seaEdge(left, right, y, r, side, lift) {
  const pts = [];
  for (let i = 0; i <= 8; i++) { const a = (i / 8) * Math.PI / 2, x = left + r * (1 - Math.cos(a)); pts.push([x, y - side * r * (1 - Math.sin(a)) + side * lift(x) * Math.sin(a) ** 2]); }
  for (let x = left + r + 4; x < right - r - 2; x += 4) pts.push([x, y + side * lift(x)]);
  for (let i = 8; i >= 0; i--) { const a = (i / 8) * Math.PI / 2, x = right - r * (1 - Math.cos(a)); pts.push([x, y - side * r * (1 - Math.sin(a)) + side * lift(x) * Math.sin(a) ** 2]); }
  return pts;
}
const seaBell = (d) => (d < 1 ? 0.5 + 0.5 * Math.cos(Math.PI * d) : 0);
const seaLift = (at, out, half) => (x) => at.reduce((sum, c, i) => sum + out[i] * seaBell(Math.abs(x - c) / half), 0);

function waveCapsule(r, round, t, moved) {
  const L = D.smooth, amp = (2.7 + 8 * L + 4.4 * D.kick) * L;
  const dx = 0.8 * D.kick, dy = 1 + 1.2 * D.kick;      // на ударе капсула слегка раздувается; вбок почти не растёт — рядом кружки
  const left = r.left - dx, right = r.right + dx, top = r.top - dy, bottom = r.bottom + dy;
  const spots = (n) => Array.from({ length: n }, (_, i) => r.left + 20 + (r.width - 40) * (i / (n - 1)));
  const out = (n, from, part) => Array.from({ length: n }, (_, i) => amp * part * (0.5 + 0.5 * Math.sin(t * (4.2 + i * 0.9) + i * 1.7 + from)));
  seaPlace(left - 3, 0, r.width + 8, r.bottom + 22);
  const R = Math.min(round + dy, (bottom - top) / 2);
  const up = seaEdge(left, right, top, R, -1, seaLift(spots(5), out(5, 2, 0.5), 20)), down = seaEdge(left, right, bottom, R, 1, seaLift(spots(7), out(7, 0, 1), 20));
  seaFill([...up, ...down.reverse()]);
  // Полоски: где стоит эквалайзер и каким цветом — у самой разметки (она под ними невидима).
  if (moved || t - seaBarsAt > 1) {
    seaBarsAt = t;
    const eq = compact.querySelector('.eq:not(.off)'), b = eq && eq.getBoundingClientRect();
    seaBars = b && b.width ? { x: b.left, y: b.top, h: b.height, k: b.width / (eq.offsetWidth || 1), color: getComputedStyle(eq).color } : null;
  }
  if (!seaBars) return;
  seaG.fillStyle = seaBars.color;
  for (let i = 0; i < 5; i++) {
    const w = 3 * seaBars.k, h = Math.max(w, seaBars.h * (0.22 + 0.78 * L * (0.55 + 0.45 * Math.sin(t * (9 + i * 2.3) + i))));
    seaG.beginPath(); seaG.roundRect(seaBars.x + i * 5 * seaBars.k, seaBars.y + (seaBars.h - h) / 2, w, h, w / 2); seaG.fill();
  }
}
// Раскрытая карточка музыки: вся нижняя кромка идёт крупной волной, полоски — в разметке.
function waveCard(r, round, t) {
  const L = D.smooth, n = 12, at = [], out = [];
  for (let i = 0; i < n; i++) { at.push(r.left + 42 + (r.width - 84) * (i / (n - 1))); out.push((3 + 13 * L + 7 * D.kick) * (0.5 + 0.5 * Math.sin(t * (2.6 + (i % 5) * 0.55) + i * 1.3))); }
  seaPlace(r.left - 2, r.bottom - round - 2, r.width + 4, round + 40);
  seaFill([[r.left - 1, r.bottom - round], ...seaEdge(r.left - 1, r.right + 1, r.bottom + 1, round, 1, seaLift(at, out, 31)), [r.right + 1, r.bottom - round]]);
  if (seaTurn++ % 2) return;
  card.querySelectorAll('.eq:not(.off) i').forEach((bar, i) => bar.style.setProperty('--v', (0.22 + 0.78 * L * (0.55 + 0.45 * Math.sin(t * (9 + i * 2.3) + i))).toFixed(2)));
}
function seaFill(pts) {
  seaG.fillStyle = '#000'; seaG.beginPath();
  pts.forEach(([x, y], i) => (i ? seaG.lineTo(x, y) : seaG.moveTo(x, y)));
  seaG.closePath(); seaG.fill();
}
