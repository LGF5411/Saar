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
};
const BUG_INK = { d: 'var(--bug-eye, #2a1408)', w: '#fff', p: '#ff7e9b', g: '#ffb340', z: 'rgba(255,255,255,.55)' };

// look — куда смотрят зрачки у «любопытного»: [0|1, 0|1] (лево/право, верх/низ)
function bugIcon(size = 22, mood = 'calm', look = [1, 0]) {
  const m = BUG_MOODS[mood] || BUG_MOODS.calm;
  const px = (x, y, fill, extra = '') => `<rect x="${x}" y="${y}" width="1.03" height="1.03" fill="${fill}"${extra}/>`;
  const group = (set) => Object.keys(set || {}).filter((k) => BUG_INK[k]).map((k) => set[k].map(([x, y]) => px(x, y, BUG_INK[k])).join('')).join('');
  let body = '';
  BUG_BODY.forEach((row, y) => [...row].forEach((c, x) => { if (c === 'X') body += px(x, y, 'currentColor', y < 2 || y === 8 ? ' opacity=".72"' : ''); }));
  let open = group(m.e);
  if (m.look) open += `<g class="pupils">${px(2 + look[0], 4 + look[1], '#2a1408')}${px(7 + look[0], 4 + look[1], '#2a1408')}</g>`;
  // Моргание: глаза закрашиваются цветом тела, остаётся тёмная чёрточка.
  let shut = '';
  if (m.blink) {
    const cells = Object.values(m.e).flat();
    shut = cells.map(([x, y]) => px(x, y, 'currentColor')).join('') + [...new Set(cells.map(([x]) => x))].map((x) => px(x, 5, BUG_INK.d)).join('');
  }
  return `<svg class="bug${m.blink ? ' blink' : ''}" data-mood="${mood}" width="${size}" height="${Math.round(size * 9 / 11)}" viewBox="0 0 11 9" shape-rendering="crispEdges" aria-hidden="true">${body}<g class="bo">${open}</g>${shut ? `<g class="bc">${shut}</g>` : ''}${group(m)}</svg>`;
}
