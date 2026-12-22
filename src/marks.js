/* Пометки на снимке (0.34): чем рисуем. Одни и те же функции рисуют и на экране, и в готовую картинку, поэтому она
   выходит ровно такой, какой её видно. Все координаты и толщины — в точках снимка; m.s — толщина линии.
   Виды: arrow (стрелка), box (рамка), pen (карандаш), text (подпись), num (номер), blur (размытие). */
const Marks = (() => {
  const FONT = '"Segoe UI Variable Display", "Segoe UI", system-ui, sans-serif';
  const dist = (a, b) => Math.hypot(b[0] - a[0], b[1] - a[1]);
  const rect = (a, b) => ({ x: Math.min(a[0], b[0]), y: Math.min(a[1], b[1]), w: Math.abs(b[0] - a[0]), h: Math.abs(b[1] - a[1]) });
  // Чем писать по цвету: на жёлтом и белом — чёрным, на остальных — белым.
  const ink = (hex) => { const n = parseInt(hex.slice(1), 16), l = (n >> 16) * 0.299 + ((n >> 8) & 255) * 0.587 + (n & 255) * 0.114; return l > 165 ? '#111' : '#fff'; };

  /* ---------- размытие, из которого текст обратно не достать ---------- */
  // Не прозрачная «плёнка» поверх, а новая картинка из крупных клеток: каждая — средний цвет своего места, а сами клетки
  // перемешаны с соседними и чуть сбиты по яркости. Обычную мозаику подбором букв читают, эту — нечем.
  function frost(img, r, W, H) {
    const x = Math.max(0, Math.round(r.x)), y = Math.max(0, Math.round(r.y));
    const w = Math.min(W - x, Math.round(r.w)), h = Math.min(H - y, Math.round(r.h));
    if (w < 2 || h < 2) return null;
    const cell = Math.max(9, Math.min(w, h) / 4, Math.max(w, h) / 60);
    const cols = Math.max(2, Math.round(w / cell)), rows = Math.max(1, Math.round(h / cell));
    const c = document.createElement('canvas'); c.width = cols; c.height = rows;
    const g = c.getContext('2d', { willReadFrequently: true });
    g.imageSmoothingEnabled = true; g.imageSmoothingQuality = 'high';
    g.drawImage(img, x, y, w, h, 0, 0, cols, rows);
    const d = g.getImageData(0, 0, cols, rows), src = d.data.slice();
    const near = (v, n) => Math.min(n - 1, Math.max(0, v + Math.round((Math.random() - 0.5) * 4)));
    for (let j = 0; j < rows; j++) for (let i = 0; i < cols; i++) {
      const from = (near(j, rows) * cols + near(i, cols)) * 4, to = (j * cols + i) * 4, k = (Math.random() - 0.5) * 16;
      for (let n = 0; n < 3; n++) d.data[to + n] = src[from + n] + k;
      d.data[to + 3] = 255;
    }
    g.putImageData(d, 0, 0);
    return { c, x, y, w, h };
  }

  /* ---------- рисование ---------- */
  function shade(g, m) { g.shadowColor = 'rgba(0,0,0,0.38)'; g.shadowBlur = m.s * 1.3 * (g.zoom || 1); g.shadowOffsetY = m.s * 0.25 * (g.zoom || 1); }
  const DRAW = {
    arrow(g, m) {
      const L = dist(m.a, m.b), s = m.s, head = Math.min(s * 4.6, L * 0.62), wide = head * 0.46;
      if (L < 2) return;
      g.translate(m.b[0], m.b[1]); g.rotate(Math.atan2(m.b[1] - m.a[1], m.b[0] - m.a[0]));
      g.beginPath();
      g.moveTo(-L, -s * 0.16); g.lineTo(-head * 0.84, -s * 0.52); g.lineTo(-head, -wide);
      g.lineTo(0, 0);
      g.lineTo(-head, wide); g.lineTo(-head * 0.84, s * 0.52); g.lineTo(-L, s * 0.16); g.closePath();
      shade(g, m); g.fillStyle = g.strokeStyle = m.c; g.lineJoin = 'round'; g.lineWidth = s * 0.5;
      g.stroke(); g.shadowColor = 'transparent'; g.fill();
    },
    box(g, m) {
      const r = rect(m.a, m.b);
      g.beginPath(); g.roundRect(r.x, r.y, r.w, r.h, Math.min(m.s * 2, r.w / 2, r.h / 2));
      shade(g, m); g.strokeStyle = m.c; g.lineWidth = m.s; g.stroke();
    },
    pen(g, m) {
      const p = m.p;
      g.beginPath(); g.moveTo(p[0][0], p[0][1]);
      if (p.length === 1) g.lineTo(p[0][0] + 0.01, p[0][1]);
      for (let i = 1; i < p.length - 1; i++) g.quadraticCurveTo(p[i][0], p[i][1], (p[i][0] + p[i + 1][0]) / 2, (p[i][1] + p[i + 1][1]) / 2);
      if (p.length > 1) g.lineTo(p[p.length - 1][0], p[p.length - 1][1]);
      shade(g, m); g.strokeStyle = m.c; g.lineWidth = m.s; g.lineCap = g.lineJoin = 'round'; g.stroke();
    },
    text(g, m) {
      const b = textBox(m);
      g.beginPath(); g.roundRect(b.x, b.y, b.w, b.h, b.pad * 1.1);
      shade(g, m); g.fillStyle = m.c; g.fill(); g.shadowColor = 'transparent';
      g.fillStyle = ink(m.c); g.font = b.font; g.textBaseline = 'middle';
      b.lines.forEach((line, i) => g.fillText(line, b.x + b.pad * 1.5, b.y + b.pad + b.line * (i + 0.5)));
    },
    num(g, m) {
      const r = numR(m), [x, y] = m.at;
      g.beginPath(); g.arc(x, y, r, 0, 7);
      shade(g, m); g.fillStyle = m.c; g.fill(); g.shadowColor = 'transparent';
      g.lineWidth = Math.max(1, m.s * 0.34); g.strokeStyle = '#fff'; g.stroke();
      g.fillStyle = ink(m.c); g.font = `700 ${r * 1.15}px ${FONT}`; g.textAlign = 'center'; g.textBaseline = 'middle';
      g.fillText(String(m.n), x, y + r * 0.05);
    },
    blur(g, m) {
      if (!m.img) return;
      const { c, x, y, w, h } = m.img;
      g.beginPath(); g.roundRect(x, y, w, h, Math.min(8, w / 4, h / 4)); g.clip();
      g.imageSmoothingEnabled = true; g.imageSmoothingQuality = 'high';
      g.drawImage(c, x, y, w, h);
    },
  };
  const numR = (m) => m.s * 2.7 + 2;
  const pencil = document.createElement('canvas').getContext('2d');
  function textBox(m) {
    const size = m.s * 3.4 + 4, font = `600 ${size}px ${FONT}`, pad = size * 0.34, line = size * 1.25;
    pencil.font = font;
    const lines = String(m.text).split('\n'), w = Math.max(size * 0.4, ...lines.map((l) => pencil.measureText(l).width));
    return { x: m.at[0], y: m.at[1], w: w + pad * 3, h: lines.length * line + pad * 2, pad, line, lines, font, size };
  }
  function draw(g, m) { g.save(); DRAW[m.t](g, m); g.restore(); }

  /* ---------- что под курсором ---------- */
  function toLine(p, a, b) {
    const L = dist(a, b); if (!L) return dist(p, a);
    const k = Math.min(1, Math.max(0, ((p[0] - a[0]) * (b[0] - a[0]) + (p[1] - a[1]) * (b[1] - a[1])) / (L * L)));
    return dist(p, [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k]);
  }
  const inside = (p, r, pad = 0) => p[0] >= r.x - pad && p[0] <= r.x + r.w + pad && p[1] >= r.y - pad && p[1] <= r.y + r.h + pad;
  // near — запас вокруг тонких линий; по размытию рисуют дальше, поэтому берётся оно только за край.
  function hit(m, p, near) {
    if (m.t === 'arrow') return toLine(p, m.a, m.b) <= Math.max(near, m.s * 1.4);
    if (m.t === 'pen') return m.p.some((q, i) => (i ? toLine(p, m.p[i - 1], q) : dist(p, q)) <= Math.max(near, m.s));
    if (m.t === 'num') return dist(p, m.at) <= numR(m) + 2;
    if (m.t === 'text') return inside(p, textBox(m));
    const r = rect(m.a, m.b), k = Math.max(near, m.s);
    return inside(p, r, k) && !inside(p, { x: r.x + k, y: r.y + k, w: r.w - 2 * k, h: r.h - 2 * k });
  }
  function move(m, dx, dy) {
    const go = (p) => [p[0] + dx, p[1] + dy];
    if (m.a) return { ...m, a: go(m.a), b: go(m.b) };
    return m.p ? { ...m, p: m.p.map(go) } : { ...m, at: go(m.at) };
  }
  // Случайный клик — не пометка.
  const tiny = (m, min) => (m.t === 'arrow' ? dist(m.a, m.b) < min : m.a ? Math.min(...Object.values(rect(m.a, m.b)).slice(2)) < min / 2 : m.t === 'text' ? !m.text.trim() : false);
  return { draw, frost, rect, hit, move, tiny, textBox, ink, FONT };
})();
