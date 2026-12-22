// Страница для скачивания: node site/build.js <куда> [версия]. Островок на ней — те же файлы из src/, поэтому пример
// никогда не отстаёт от программы: к ним добавляются только «поддельная Windows» и сцены дня (site/demo).
const fs = require('fs'), path = require('path');
const root = path.join(__dirname, '..'), src = path.join(root, 'src'), out = path.resolve(process.argv[2] || path.join(root, 'dist-site'));
const copy = (from, to) => { fs.mkdirSync(path.dirname(to), { recursive: true }); fs.copyFileSync(from, to); };
fs.rmSync(out, { recursive: true, force: true });
for (const f of ['index.html', 'page.css', 'page.js']) copy(path.join(__dirname, f), path.join(out, f));
const version = process.argv[3] || JSON.parse(fs.readFileSync(path.join(root, 'src-tauri', 'tauri.conf.json'), 'utf8')).version;
fs.writeFileSync(path.join(out, 'page.js'), fs.readFileSync(path.join(out, 'page.js'), 'utf8').replace('{{version}}', version));
for (const dir of ['font', 'img']) if (fs.existsSync(path.join(__dirname, dir))) for (const f of fs.readdirSync(path.join(__dirname, dir))) copy(path.join(__dirname, dir, f), path.join(out, dir, f));
for (const lang of ['', 'en']) {
  const html = fs.readFileSync(path.join(src, lang, 'index.html'), 'utf8'), up = lang ? '../' : '';
  const used = [...html.matchAll(/(?:src|href)="([^"]+)"/g)].map((m) => path.normalize(path.join(lang, m[1])));
  for (const f of new Set(used)) {
    copy(path.join(src, f), path.join(out, 'demo', f));
    if (f.endsWith('.js')) { const to = path.join(out, 'demo', f); fs.writeFileSync(to, fs.readFileSync(to, 'utf8').replace(/^[ \t]*\/\/.*\n/gm, '')); }      // рабочие заметки посетителю ни к чему
  }
  const page = html.replace('<link rel="stylesheet"', `<script src="${up}windows.js"></script>\n<link rel="stylesheet"`).replace('</body>', `<script src="${up}story.js"></script>\n</body>`);
  fs.mkdirSync(path.join(out, 'demo', lang), { recursive: true });
  fs.writeFileSync(path.join(out, 'demo', lang, 'index.html'), page);
}
for (const f of ['windows.js', 'story.js']) copy(path.join(__dirname, 'demo', f), path.join(out, 'demo', f));
const size = (dir) => fs.readdirSync(dir, { withFileTypes: true }).reduce((n, f) => n + (f.isDirectory() ? size(path.join(dir, f.name)) : fs.statSync(path.join(dir, f.name)).size), 0);
console.log(`${out}: ${(size(out) / 1024).toFixed(0)} КБ`);
