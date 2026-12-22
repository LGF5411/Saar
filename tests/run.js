// Проверка страниц без Windows, около минуты: node tests/run.js — всё; node tests/run.js games island.weather — только это.
// Печатает то, что не прошло (-v — всё); снимки — во временной папке saar-pages. Нужен Playwright (или playwright-core и Chrome).
let chromium, options = {};
try { ({ chromium } = require('playwright')); } catch { ({ chromium } = require('playwright-core')); options = { channel: 'chrome' }; }
const fs = require('fs'), path = require('path'), fake = require('./fake.js');
const loud = process.argv.includes('-v'), want = process.argv.slice(2).filter((a) => a !== '-v');
(async () => {
  const world = await fake.start(chromium, options), began = Date.now(), queue = [];
  for (const file of fs.readdirSync(__dirname).filter((f) => !['fake.js', 'run.js'].includes(f) && f.endsWith('.js'))) {
    const topic = path.basename(file, '.js'), make = require('./' + file);
    for (const name of Object.keys(make({ open: world.open, check() {} }))) {
      if (!want.length || want.includes(topic) || want.includes(`${topic}.${name}`)) queue.push([topic, name, make]);
    }
  }
  let passed = 0, failed = 0;
  const one = async ([topic, name, make]) => {
    const said = [], pages = [], t0 = Date.now();
    const check = (what, ok, more) => { if (ok) passed++; else failed++; if (!ok || loud) said.push(`${ok ? '  ok  ' : '  НЕТ '} ${what}${!ok && more !== undefined ? '  ' + JSON.stringify(more) : ''}`); };
    const open = async (...a) => { const p = await world.open(...a); pages.push(p); return p; };
    try { await make({ open, check })[name](); } catch (e) { check('упала: ' + e.stack.split('\n').slice(0, 4).join(' | '), false); }
    for (const p of pages) { if (p.errors.length) check('ошибки страницы', false, p.errors); await p.context().close(); }
    if (said.length) console.log(`${topic}.${name} · ${((Date.now() - t0) / 1000).toFixed(1)} с\n${said.join('\n')}`);
  };
  // Проверки ждут таймеров и анимаций, поэтому идут по шесть сразу.
  await Promise.all(Array.from({ length: 6 }, async () => { while (queue.length) await one(queue.shift()); }));
  await world.stop();
  console.log(failed ? `не прошло: ${failed} из ${passed + failed}` : `всё прошло: ${passed}, ${Math.round((Date.now() - began) / 1000)} с`);
  process.exit(failed ? 1 : 0);
})();
