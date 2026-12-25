'use strict';
/* Жучок — значок Claude в Saar. Свой пиксельный рисунок 11×9 клеток; настроение меняет глаза и рот.
   Тело красится цветом текста (currentColor), глаза — переменной --bug-eye. */
const BUG_BODY = [
  '..X.....X..',
  '...X...X...',
  '..XXXXXXX..',
  '.XXXXXXXXX.',
  '.XXXXXXXXX.',
  '.XXXXXXXXX.',
  '.XXXXXXXXX.',
  '..XXXXXXX..',
  '..X.X.X.X..',
];
// d — тёмный пиксель, w — белый, p — розовый, g — золотой, z — серый; e — открытые глаза (их закрывает моргание)
const BUG_MOODS = {
  calm: { e: { d: [[3, 4], [3, 5], [7, 4], [7, 5]] }, blink: 1 },
  happy: { e: { d: [[3, 4], [3, 5], [7, 4], [7, 5]] }, d: [[4, 6], [5, 6], [6, 6]], p: [[2, 6], [8, 6]], blink: 1 },
  curious: { e: { w: [[2, 4], [2, 5], [3, 4], [3, 5], [7, 4], [7, 5], [8, 4], [8, 5]] }, d: [[5, 6]], look: 1, blink: 1 },
  think: { e: { d: [[3, 4], [7, 4]] }, d: [[5, 6], [6, 6]], g: [[9, 1], [10, 0]], blink: 1 },
  wow: { e: { g: [[3, 4], [3, 5], [7, 4], [7, 5]] }, d: [[4, 6], [5, 6], [6, 6], [5, 7]] },
  sleepy: { e: { d: [[2, 5], [3, 5], [7, 5], [8, 5]] }, z: [[9, 2], [10, 0]] },
  love: { e: { p: [[2, 4], [4, 4], [3, 5], [6, 4], [8, 4], [7, 5]] }, d: [[5, 6]], p: [[1, 6], [9, 6]] },
  surprised: { e: { w: [[3, 4], [3, 5], [7, 4], [7, 5]] }, d: [[5, 6], [5, 7]] },
  wink: { e: { d: [[2, 5], [3, 5], [7, 4], [7, 5]] }, d: [[4, 6], [5, 6], [6, 6]], p: [[6, 7]] },
  // Утро: улыбается и машет лапкой (два кадра лапки сменяют друг друга).
  hello: { e: { d: [[3, 4], [3, 5], [7, 4], [7, 5]] }, d: [[4, 6], [5, 6], [6, 6]], p: [[2, 6], [8, 6]], wave: [[[10, 2], [10, 3]], [[10, 3], [10, 4]]], blink: 1 },
  // Сделал дело: глаза-дуги, искорки вокруг.
  proud: { e: { d: [[2, 5], [3, 4], [4, 5], [6, 5], [7, 4], [8, 5]] }, d: [[5, 6]], p: [[1, 6], [9, 6]], g: [[0, 1], [10, 1], [5, 0]] },
  // Перерыв: потягивается — обе лапки вверх (два кадра), глаза зажмурены от удовольствия.
  stretch: { e: { d: [[2, 5], [3, 4], [4, 5], [6, 5], [7, 4], [8, 5]] }, d: [[5, 6]], p: [[2, 6], [8, 6]], wave: [[[0, 3], [0, 4], [10, 3], [10, 4]], [[0, 1], [0, 2], [10, 1], [10, 2]]] },
  // Слушает вопрос: усики поднимаются вместе с голосом, по бокам — золотые точки звука. Три позы: тихо, говорят, громко.
  listen: {
    e: { d: [[3, 4], [3, 5], [7, 4], [7, 5]] }, d: [[5, 6]], blink: 1,
    ears: [[[1, 1], [2, 1], [8, 1], [9, 1]], [[2, 0], [3, 1], [7, 1], [8, 0]], [[3, 0], [3, 1], [7, 0], [7, 1]]],
    sound: [[], [[0, 3], [10, 3]], [[0, 2], [0, 4], [10, 2], [10, 4]]],
  },
  // После часа ночи: глаза закрыты, рот открыт.
  yawn: { e: { d: [[2, 5], [3, 5], [7, 5], [8, 5]] }, d: [[4, 6], [5, 6], [6, 6], [4, 7], [6, 7]], p: [[5, 7]] },
};
const BUG_INK = { d: 'var(--bug-eye, #2a1408)', w: '#fff', p: '#ff7e9b', g: '#ffb340', z: 'rgba(255,255,255,.55)' };

// Новогодняя шапка (season.js): помпон свисает влево, белая оторочка лежит на голове вместо усиков.
// Рядов пять, верхний — на две клетки выше рисунка: r — красный, s — его тень, f — мех, h — тень меха.
const BUG_HAT = [
  '...rr......',
  '..rrrrs....',
  'ffrrrrrs...',
  'fh.rrrrrs..',
  '.fffffffhh.',
];
const HAT_INK = { r: '#e5383b', s: '#b3202a', f: '#fff', h: '#cfdaf0' };

// look — куда смотрят зрачки у «любопытного»: [0|1, 0|1] (лево/право, верх/низ);
// eyes — сдвиг глаз у спокойного, весёлого и задумчивого: −1 влево, 1 вправо (жучок следит за курсором);
// up — поза усиков у слушающего: 0 тихо, 1 говорят, 2 громко.
const BUG_LOOKS = ['calm', 'happy', 'think', 'hello'];
function bugIcon(size = 22, mood = 'calm', look = [1, 0], eyes = 0, up = 1) {
  const m = BUG_MOODS[mood] || BUG_MOODS.calm;
  const dx = BUG_LOOKS.includes(mood) ? Math.max(-1, Math.min(1, eyes | 0)) : 0;
  const px = (x, y, fill, extra = '') => `<rect x="${x}" y="${y}" width="1.03" height="1.03" fill="${fill}"${extra}/>`;
  const group = (set, shift = 0) => Object.keys(set || {}).filter((k) => BUG_INK[k]).map((k) => set[k].map(([x, y]) => px(x + shift, y, BUG_INK[k])).join('')).join('');
  const hat = typeof NY !== 'undefined' && NY.on();
  let body = '';
  BUG_BODY.forEach((row, y) => [...row].forEach((c, x) => { if (c === 'X' && !((hat || m.ears) && y < 2)) body += px(x, y, 'currentColor', y < 2 || y === 8 ? ' opacity=".72"' : ''); }));
  if (m.ears) body += (hat ? '' : m.ears[up].map(([x, y]) => px(x, y, 'currentColor', ' opacity=".72"')).join('')) + m.sound[up].map(([x, y]) => px(x, y, BUG_INK.g)).join('');
  let open = group(m.e, dx);
  if (m.look) open += `<g class="pupils">${px(2 + look[0], 4 + look[1], '#2a1408')}${px(7 + look[0], 4 + look[1], '#2a1408')}</g>`;
  // Моргание: глаза закрашиваются цветом тела, остаётся тёмная чёрточка.
  let shut = '';
  if (m.blink) {
    const cells = Object.values(m.e).flat().map(([x, y]) => [x + dx, y]);
    shut = cells.map(([x, y]) => px(x, y, 'currentColor')).join('') + [...new Set(cells.map(([x]) => x))].map((x) => px(x, 5, BUG_INK.d)).join('');
  }
  if (hat) body += BUG_HAT.map((row, i) => [...row].map((c, x) => (HAT_INK[c] ? px(x, i - 2, HAT_INK[c]) : '')).join('')).join('');
  if (typeof Beat !== 'undefined') Beat.wake();      // моргание, прыжки и лапку ведёт общий тихий ход (motion.js)
  // Лапка: два кадра, их по очереди показывает data-paw (style.css, .bug .w1/.w2).
  const wave = m.wave ? m.wave.map((cells, i) => `<g class="w${i + 1}">${cells.map(([x, y]) => px(x, y, 'currentColor')).join('')}</g>`).join('') : '';
  return `<svg class="bug${m.blink ? ' blink' : ''}" data-mood="${mood}" width="${size}" height="${Math.round(size * 9 / 11)}" viewBox="0 0 11 9" shape-rendering="crispEdges" aria-hidden="true">${body}<g class="bo">${open}</g>${shut ? `<g class="bc">${shut}</g>` : ''}${group(m)}${wave}</svg>`;
}
