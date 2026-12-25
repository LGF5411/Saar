// Английский Saar. Страницы в src/ написаны по-русски; отсюда выходят такие же в src/en/, где русские слова заменены по словарю
// lang/en.json. Русская версия при этом не меняется ни на знак. Поправил страницу — node lang/build.js, и src/en идёт в тот же
// коммит. --check ничего не пишет: говорит, чего нет в словаре и какие страницы в src/en отстали (это делает задание pages).
// --missing — непереведённое одним списком. Разбирает JavaScript acorn: npm install --no-save acorn@8.15.0.
const fs = require('fs'), path = require('path');
const acorn = require('acorn');
const SRC = path.join(__dirname, '..', 'src'), OUT = path.join(SRC, 'en');
const words = JSON.parse(fs.readFileSync(path.join(__dirname, 'en.json'), 'utf8'));
const RU = /[А-Яа-яЁёІіЇїЄєҐґ]/;
const missing = new Map(), used = new Set();

// Кусок текста с местами для значений: «Скачиваю {0}%», номера — по порядку в самом куске. Пробелы по краям и переносы строк
// к смыслу не относятся.
const keyOf = (text) => text.trim().replace(/\s+/g, ' ');
function say(text, where) {
  const key = keyOf(text);
  if (!RU.test(key)) return null;
  // Одно слово в разных местах бывает разным: «free.js|Обновить» — Refresh, а просто «Обновить» — Update.
  const own = `${where.split(':')[0]}|${key}`, at = own in words ? own : key;
  used.add(at);
  if (!(at in words)) { if (!missing.has(at)) missing.set(at, where); return null; }
  return words[at];
}

/* ---------- JavaScript ---------- */
// Строки, которые человек не видит: сравнения, ключи, запись в журнал, разбор набранного.
const LOOKUPS = /^(includes|startsWith|endsWith|indexOf|split|join|test|match|replace|matchAll|replaceAll)$/;
function hidden(up) {
  const n = up[up.length - 1], p = up[up.length - 2];
  if (p.type === 'BinaryExpression' && /^[!=]==?$/.test(p.operator)) return true;
  if (p.type === 'CallExpression' && p.callee.type === 'MemberExpression' && LOOKUPS.test(p.callee.property.name) && p.arguments.includes(n) && !(p.callee.property.name === 'join') && !(p.callee.property.name === 'replace' && p.arguments[1] === n)) return true;
  if (p.type === 'Property' && p.key === n && !p.computed) return true;
  if (p.type === 'MemberExpression' && p.property === n) return true;
  return up.some((a) => a.type === 'CallExpression' && a.callee.name === 'invoke' && a.arguments[0] && a.arguments[0].value === 'note');
}
function script(code, file, line0 = 0) {
  const ast = acorn.parse(code, { ecmaVersion: 'latest', sourceType: 'script', locations: true });
  const kids = (node) => {
    const list = [];
    for (const k in node) if (k !== 'loc') for (const c of [].concat(node[k])) if (c && typeof c.type === 'string' && c.end > c.start) list.push(c);
    return list.sort((a, b) => a.start - b.start || b.end - a.end);
  };
  const where = (node) => `${file}:${node.loc.start.line + line0}`;
  // Код узла с заменами внутри: всё между детьми берётся как есть.
  function out(node, up) {
    const here = [...up, node];
    if (node.type === 'Literal' && typeof node.value === 'string') {
      const en = up.length && !hidden(here) ? say(node.value, where(node)) : null;
      if (en == null) return code.slice(node.start, node.end);
      const [, a, z] = node.value.match(/^(\s*)[^]*?(\s*)$/);
      return "'" + (a + en + z).replace(/\\/g, '\\\\').replace(/'/g, "\\'").replace(/\n/g, '\\n') + "'";
    }
    if (node.type === 'TemplateLiteral') return template(node, here);
    let s = '', at = node.start;
    for (const c of kids(node)) {
      if (c.start < at) continue;      // { name } — один узел дважды
      s += code.slice(at, c.start) + out(c, here); at = c.end;
    }
    return s + code.slice(at, node.end);
  }
  // В шаблоне HTML переводятся отдельно куски текста между метками и значения атрибутов; значения `${…}` остаются на своих местах
  // или переезжают туда, где им место в английской фразе.
  function template(node, here) {
    const seq = [];
    node.quasis.forEach((q, i) => { for (const ch of q.value.raw) seq.push(ch); if (i < node.expressions.length) seq.push(i); });
    const value = (i) => '${' + code.slice(...gap(node, i)) .replace(code.slice(node.expressions[i].start, node.expressions[i].end), () => out(node.expressions[i], here)) + '}';
    const mute = hidden(here);
    let res = '', run = [], state = 'text', quote = '';
    const flush = () => {
      const at = run.filter((x) => typeof x === 'number'), plain = run.map((x) => (typeof x === 'number' ? `{${at.indexOf(x)}}` : x)).join('');
      const en = mute ? null : say(plain, where(node));
      // Не из словаря — как есть, только «40 %» по-английски — «40%».
      if (en == null) res += run.map((x) => (typeof x === 'number' ? value(x) : x)).join('').replace(/\}(?: |\u00a0|\\u00a0)%/g, '}%');
      else {
        const [, a, z] = plain.match(/^(\s*)[^]*?(\s*)$/);
        res += a + en.replace(/`/g, '\\`').replace(/\{(\d+)\}/g, (_, i) => value(at[+i])) + z;
      }
      run = [];
    };
    seq.forEach((x, k) => {
      if (state === 'text' && x === '<' && typeof seq[k + 1] === 'string' && /[a-z/!]/i.test(seq[k + 1])) { flush(); state = 'tag'; res += x; return; }
      if (state === 'attr' && x === quote) { flush(); state = 'tag'; res += x; return; }
      if (state !== 'tag') { run.push(x); return; }
      if (typeof x === 'number') { res += value(x); return; }
      res += x;
      if (x === '>') state = 'text'; else if (x === '"' || x === "'") { state = 'attr'; quote = x; }
    });
    flush();
    return '`' + res + '`';
  }
  // Место выражения вместе с пробелами вокруг него внутри ${ }.
  const gap = (node, i) => [node.quasis[i].end + 2, node.quasis[i + 1].start - 1];
  // Числа и даты: «61,9» — 61.9, «37 %» — 37%, день недели по-английски.
  return out(ast, []).replace(/'ru-RU'/g, "'en-US'").replace(/\.replace\('\.', ','\)/g, '').replace(/'[ \u00a0\u202f]%'/g, "'%'");
}

/* ---------- HTML ---------- */
function page(html, file, own) {
  const parts = html.replace(/<!--[^]*?-->\n?/g, '').split(/(<script\b[^>]*>[^]*?<\/script>|<style\b[^>]*>[^]*?<\/style>)/);
  const text = (t) => { const en = say(t, file); return en == null ? t : t.replace(/^(\s*)[^]*?(\s*)$/, (_, a, z) => a + en + z); };
  const link = (url) => (/^(https?:|data:|#|\/)/.test(url) || own.has(url) ? url : '../' + url);
  const tag = (t) => t.replace(/\b(href|src)="([^"]+)"/g, (_, name, url) => `${name}="${link(url)}"`)
    .replace(/="([^"]*)"/g, (all, v) => { const en = say(v, file); return en == null ? all : `="${en}"`; }).replace('<html lang="ru"', '<html lang="en"');
  return parts.map((p) => {
    const m = p.match(/^(<script\b[^>]*>)([^]*)(<\/script>)$/);
    if (m) return tag(m[1]) + (m[2].trim() ? script(m[2], file) : m[2]) + m[3];
    if (p.startsWith('<style')) return p;
    return p.split(/(<[^>]+>)/).map((x) => (x.startsWith('<') ? tag(x) : RU.test(x) ? text(x) : x)).join('');
  }).join('');
}

// slang.js — язык чатов: русские слова в нём не надписи, а то, что переводит «Ответ по-английски».
const code = fs.readdirSync(SRC).filter((f) => f.endsWith('.js') && f !== 'slang.js'), pages = fs.readdirSync(SRC).filter((f) => f.endsWith('.html'));
const done = new Map();
for (const f of code) { const src = fs.readFileSync(path.join(SRC, f), 'utf8'), en = script(src, f); if (en !== src) done.set(f, `// Сделано из src/${f} (lang/build.js) — править там.\n${en}`); }
for (const f of pages) done.set(f, page(fs.readFileSync(path.join(SRC, f), 'utf8'), f, new Set(done.keys())));
const only = process.argv.includes('--check'), kept = (f) => { try { return fs.readFileSync(path.join(OUT, f), 'utf8'); } catch { return ''; } };
const stale = only ? [...new Set([...done.keys(), ...(fs.existsSync(OUT) ? fs.readdirSync(OUT) : [])])].filter((f) => kept(f) !== done.get(f)) : [];
if (!only) {
  fs.rmSync(OUT, { recursive: true, force: true }); fs.mkdirSync(OUT);
  for (const [f, s] of done) fs.writeFileSync(path.join(OUT, f), s);
}
const spare = Object.keys(words).filter((k) => !used.has(k));
if (process.argv.includes('--missing')) console.log(JSON.stringify(Object.fromEntries(missing), null, 1));
else {
  console.log(`страниц и скриптов: ${done.size}, слов в словаре: ${Object.keys(words).length}, не переведено: ${missing.size}${spare.length ? `, лишних: ${spare.length}` : ''}`);
  [...missing].slice(0, 30).forEach(([k, w]) => console.log(`  ${w}  ${k}`)); spare.slice(0, 10).forEach((k) => console.log(`  лишнее: ${k}`));
  if (stale.length) console.log(`src/en отстал от src: ${stale.join(', ')} — запусти node lang/build.js`);
}
process.exit(only && (missing.size || stale.length) ? 1 : 0);
