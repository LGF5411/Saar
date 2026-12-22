// Сделано из src/files.js (lang/build.js) — править там.
/* Файлы в строке (0.38): набрал часть имени — под строкой до пяти файлов и папок с этого ПК. Стрелка вниз выбирает, Enter открывает,
   Shift+Enter показывает в папке; строку можно тянуть мышью в чат или папку. Без выбора Enter работает как раньше: программа или Google.
   Имена читает сам Saar (src-tauri/src/seek.rs) и только пока открыта строка: они в памяти, на диск и в интернет не попадают. */
const FILES_WAIT = 60, FILES_FIRST = 120;      // быстро печатает — не спрашивать на каждую букву; команду целиком — не читать имена вовсе
let flAsked = 0, flTimer = 0, flOpen = false;
let flBusy = false, flAgain = false;            // вопрос ещё без ответа; имён прибавилось, пока ждали
const flThumbs = new Set();       // миниатюры найденного: строка закрылась — забыть вместе с именами

// «файл договор», «найди фото дача», «папка сериалы» — искать только файлы: Enter сразу открывает первый. «файлы» — самые свежие.
function filesQuick(t) {
  if (!S.filesOn) return null;
  let m;
  if (/^(?:(?:свежие|последние|недавние|новые|останні|recent|latest|new|my)\s+)?(?:файлы|файли|files)$/i.test(t)) return filesPlank('');
  if ((m = t.match(/^(?:файлы?|файли|найди|найти|знайди|знайти|files?|find)\s+(\S[\s\S]*)$/i))) return filesPlank(m[1].trim());
  if (/^(?:папка|folder)\s+\S/i.test(t)) return filesPlank(t);
  return null;
}
function filesPlank(q) {
  const f = S.files && S.files.q === q ? S.files : null, one = f && f.list[Math.max(0, f.sel)];
  if (one) return { kind: 'files', shown: true, ic: one.dir ? 'folder' : 'open', text: `Open ${fileTitle(one)}`, hint: 'Enter — open', find: q };      // выбранная строка списка говорит то же — плашка не нужна
  if (f && f.done) return { kind: 'files', ic: 'search', text: q ? `No such file: “${cut(q, 40)}”` : 'No recent files', hint: q ? 'Enter — search Google' : '', find: q };
  return { kind: 'files', ic: 'search', text: q ? `Looking for a file: “${cut(q, 44)}”` : 'Looking at recent files…', hint: '', find: q };
}
// Что искать для набранного: команды («таймер 25», «100 usd в eur») файлов не касаются.
function filesWanted(text) {
  const t = text.trim(), q = S.quick;
  if (!S.filesOn || !t) return null;
  if (q && q.kind === 'files') return q.find;
  return t.length > 1 && (!q || q.kind === 'app') ? t : null;
}
function filesLook(text) {
  const q = filesWanted(text);
  clearTimeout(flTimer);
  if (q == null) { flAsked++; flBusy = flAgain = false; S.files = null; filesShow(); return; }
  if (S.files && S.files.q === q) { filesShow(); return; }
  flTimer = setTimeout(() => filesFind(q), S.files ? FILES_WAIT : FILES_FIRST);      // прежний список остаётся, пока не пришёл новый
  filesShow();
}
function filesFind(q) {
  const ask = ++flAsked, fresh = !flOpen;
  flOpen = flBusy = true;
  const got = (a) => {
    if (ask !== flAsked) return;      // пока искали, он напечатал другое
    const was = S.files && S.files.q === q ? S.files : null, on = was && was.list[was.sel];
    const list = ((a && a.hits) || []).map((h) => ({ path: h.path, name: h.name, place: h.place, dir: h.folder, size: h.size, changed: h.changed }));
    const only = S.quick && S.quick.kind === 'files';
    const sel = on ? list.findIndex((f) => f.path === on.path) : -1;      // дочитал ещё — выбранный остаётся выбранным
    S.files = { q, list, done: !a || a.done, sel: sel < 0 && only && list.length ? 0 : sel };
    if (S.files.done) invoke('note', { text: `files list=${list.length}` });
    const again = flAgain && !S.files.done; flBusy = flAgain = false;
    askShow();
    if (again) filesMore();
  };
  if (!T || isDemo) { got({ hits: filesDemo(q), done: true }); return; }
  invoke('files_find', { query: q, other: swapLayout(q), fresh }).then(got).catch(() => got(null));
}
// Имена ещё читаются: своё уже нашлось, дальше список пополняется (событие files-more).
function filesMore() { if (flBusy) flAgain = true; else if (S.files && !S.files.done) filesFind(S.files.q); }

const fileTitle = (f) => (f.dir ? f.name : f.name.replace(/\.(?:lnk|url)$/i, ''));
function fileWhen(sec) {
  const d = new Date(sec * 1000), day = (x) => new Date(x.getFullYear(), x.getMonth(), x.getDate()).getTime(), ago = Math.round((day(new Date()) - day(d)) / 864e5);
  if (ago <= 0) return `today at ${clock(d)}`;
  if (ago === 1) return `yesterday at ${clock(d)}`;
  return d.toLocaleDateString('en-US', d.getFullYear() === new Date().getFullYear() ? { day: 'numeric', month: 'long' } : { day: 'numeric', month: 'short', year: 'numeric' }).replace(/\s?г\.$/, '');
}
// Найденные буквы в имени — ярче: видно, почему он здесь.
function fileMark(name, q) {
  const low = name.toLowerCase().replace(/ё/g, 'е'), on = new Array(name.length).fill(false);
  if (low.length === name.length) {
    [q, swapLayout(q)].some((text) => {
      let hit = false;
      text.toLowerCase().replace(/ё/g, 'е').split(/[\s_\-(),+«»"[\]]+/).filter(Boolean).forEach((w) => { const at = low.indexOf(w); if (at >= 0) { hit = true; on.fill(true, at, at + w.length); } });
      return hit;
    });
  }
  let out = '', was = false;
  [...name.split('')].forEach((c, i) => { if (on[i] !== was) { out += on[i] ? '<mark>' : '</mark>'; was = on[i]; } out += esc(c); });
  return out + (was ? '</mark>' : '');
}
function filesHTML() {
  const f = S.files; if (!f) return '';
  return f.list.map((x, i) => {
    const [ic] = kindOfFile(x), on = i === f.sel, title = fileTitle(x);
    const sub = [x.place, x.changed ? fileWhen(x.changed) : '', x.dir ? (x.changed ? '' : 'folder') : bytes(x.size)].filter(Boolean).join(' · ');
    return `<div class="qf ${on ? 'on' : ''}" id="qf${i}" role="option" aria-selected="${on}" style="--i:${i}" data-a="file-open" data-v="${i}" data-drag="f${i}" title="${esc(x.path)}">
      <span class="qf-ic ${ic === 'image' || ic === 'film' ? 'photo' : ''}" data-thumb="${esc(x.path)}">${thumbHTML(x, 20)}</span>
      <span class="grow"><b>${fileMark(title, f.q)}</b><small>${esc(sub)}</small></span>
      ${on ? '<kbd>Enter</kbd>' : i === 0 && f.sel < 0 ? '<kbd>↓</kbd>' : ''}
      <span class="qf-acts"><button data-a="file-reveal" data-v="${i}" title="Show in folder" aria-label="Show in folder">${icon('folder', 18)}</button><button data-a="file-shelf" data-v="${i}" title="To Shelf" aria-label="To Shelf">${icon(S.shelf.some((s) => s.path === x.path) ? 'check' : 'tray', 18)}</button></span>
    </div>`;
  }).join('');
}
// Нашлось — список занимает место «Главной»: погода и нагрузка сейчас ни к чему, а строка не прыгает.
function filesShow() {
  const box = $('[data-b="files"]'); if (!box) return;
  const html = filesHTML(), had = !!box.innerHTML;
  if (box.dataset.html !== html) {
    box.dataset.html = html; box.innerHTML = html;
    box.classList.toggle('fresh', !had && !!html);
  }
  box.parentElement.classList.toggle('finding', !!html);
  const el = $('#ask'); if (el) { el.setAttribute('aria-expanded', !!html); if (S.files && S.files.sel >= 0) el.setAttribute('aria-activedescendant', 'qf' + S.files.sel); else el.removeAttribute('aria-activedescendant'); }
  if (!T || isDemo || !S.files) return;
  // Миниатюры того, чего уже нет на экране, ждать незачем.
  const now = new Set(S.files.list.map((f) => f.path));
  for (let i = thumbQueue.length - 1; i >= 0; i--) if (flThumbs.has(thumbQueue[i]) && !now.has(thumbQueue[i])) { delete S.thumbs[thumbQueue[i]]; thumbQueue.splice(i, 1); }
  now.forEach((path) => { if (!(path in S.thumbs)) { flThumbs.add(path); shelfThumb(path); } });
}
// Стрелки в строке: вниз — к файлам, вверх с первого — обратно к строке.
function filesStep(by) {
  const f = S.files; if (!f || !f.list.length) return false;
  const only = S.quick && S.quick.kind === 'files';
  f.sel = clampTo(f.sel + by, only ? 0 : -1, f.list.length - 1);
  askShow();
  return true;
}
const clampTo = (v, lo, hi) => Math.max(lo, Math.min(hi, v));
const filesPicked = () => (S.files && S.files.list[S.files.sel]) || null;
function filesGone(what) {
  used('files');
  invoke('note', { text: 'file ' + what });
  invoke('quick_forget');      // фокус получит открывшееся окно, а не прежнее
  const el = $('#ask'); if (el) el.value = '';
  S.quick = null; typing(false); setMode('compact');
}
function fileOpen(f) { invoke('launch_app', { path: f.path }); filesGone('open'); }
function fileReveal(f) {
  invoke('shelf_reveal', { path: f.path }).then((ok) => { if (ok === false) toast('info', 'The file is gone', fileTitle(f), null); });
  filesGone('reveal');
}
// Строка закрылась или открыта другая страница: имена больше не нужны.
function filesClose() {
  clearTimeout(flTimer); flAsked++; flBusy = flAgain = false; S.files = null;
  flThumbs.forEach((path) => { if (!S.shelf.some((f) => f.path === path)) delete S.thumbs[path]; });
  flThumbs.clear();
  if (flOpen) { flOpen = false; invoke('files_close'); }
}
const filesSet = () => `<div class="set">${icon('folder', 18)}<span class="grow">Files in the quick bar<small>${S.filesOn ? 'names are read only while the bar is open and never leave this PC' : 'the bar looks for apps but not files'}</small></span><button class="switch ${S.filesOn ? 'on' : ''}" data-a="files-on" role="switch" aria-checked="${S.filesOn}" aria-label="Look for files in the bar"><i></i></button></div>`;

function filesDemo(q) {
  const day = 86400, now = Math.floor(Date.now() / 1000), at = (n, place, size, days, dir) => ({ path: `C:\\Users\\me\\${place}\\${n}`, name: n, place, size, folder: !!dir, changed: now - days * day });
  const all = [at('Rental agreement.docx', 'Documents', 86000, 0), at('Rental agreement, signed.pdf', 'Downloads', 1240000, 1), at('Summer house', 'Pictures', 0, 40, true), at('Summer house, lake view.jpg', 'Summer house', 3400000, 41),
    at('November report.xlsx', 'Desktop', 54000, 9), at('School presentation.pptx', 'Documents', 8800000, 380), at('Vacation 2026.mp4', 'Video', 912000000, 160), at('Old agreement.docx', 'Archive', 41000, 700)];
  const words = q.toLowerCase().split(/\s+/).filter(Boolean);
  return all.filter((f) => words.every((w) => w.length > 1 && f.name.toLowerCase().includes(w))).slice(0, 5);
}
