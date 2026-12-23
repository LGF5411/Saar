// Сам островок: капсула, карточка, таймер, погода, полка, сообщения.
module.exports = ({ open, check }) => ({
  async timer() {
    // Имя таймера видно в его карточке; у безымянного — только время.
    const p = await open();
    await p.w(() => { addTimer(15); setMode('open'); }); await p.waitForTimeout(700);
    check('без имени', /^до \d\d:\d\d$/.test(await p.text('[data-b="until"]')), await p.text('[data-b="until"]'));
    await p.w(() => { S.timers = []; addTimer(15, 'Чай'); render(); }); await p.waitForTimeout(400);
    check('с именем', /^до \d\d:\d\d · Чай$/.test(await p.text('[data-b="until"]')), await p.text('[data-b="until"]'));
    await p.shot('island-timer-named', [0, 0, 760, 300]);
    await p.w(() => { S.timers = []; addTimer(15, 'Достать пирог из духовки, выключить её и позвать всех за стол, пока горячий, а потом ещё и чай'); render(); }); await p.waitForTimeout(400);
    const fit = await p.w(() => { const e = document.querySelector('.right .sub'), c = document.querySelector('#card').getBoundingClientRect(), r = e.getBoundingClientRect(); return { in: r.left >= c.left && r.right <= c.right, cut: getComputedStyle(e.querySelector('span')).textOverflow, start: e.innerText.trim().slice(0, 3), digits: document.querySelector('.digits').getBoundingClientRect().right <= c.right }; });
    check('длинное не вылезает', fit.in && fit.cut === 'ellipsis' && fit.start === 'до ' && fit.digits, fit);
    await p.shot('island-timer-long', [0, 0, 760, 300]);
    check('запись без звука', (await p.w(() => recNote('устройство звука: Element not found. (0x80070490)'))) === 'без звука: колонок и наушников нет');
  },
  async drag() {
    // Файл с полки тянут за миниатюру: Windows получает его от Saar, а сам браузер картинку не тащит.
    const p = await open();
    await p.w(() => {
      W.drags = []; window.addEventListener('dragstart', (e) => W.drags.push(e.defaultPrevented));
      const c = document.createElement('canvas'); c.width = 120; c.height = 90; c.getContext('2d').fillRect(0, 0, 120, 90);
      S.shelf = [{ path: 'C:\\Users\\me\\photo.png', name: 'photo.png', size: 4321 }]; S.thumbs['C:\\Users\\me\\photo.png'] = c.toDataURL();
      const was = W.invoke; W.invoke = null; window.__TAURI__.core.invoke = was;
    });
    await p.show('shelf');
    const at = await p.w(() => { const r = document.querySelector('.sf-thumb img').getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]; });
    await p.mouse.move(...at); await p.mouse.down();
    for (let i = 1; i <= 12; i++) { await p.mouse.move(at[0] + i * 6, at[1] + i * 9); await p.waitForTimeout(25); }
    const got = await p.w(() => ({ drags: W.drags, out: W.notes.filter((n) => n.startsWith('shelf drag-out')), kind: getComputedStyle(document.querySelector('.sf-thumb img')).webkitUserDrag }));
    check('браузер картинку не тянет', got.drags.every((x) => x), got);
    check('файл отдан Windows один раз', got.out.length === 1, got);
    await p.mouse.up();
  },
  async weather() {
    // Интернета ещё нет: погода спрашивается снова через 4 и 8 секунд, а не через четверть часа; открыл страницу — сразу.
    const p = await open({}, { saved: { city: { name: 'Рига', lat: 56.9, lon: 24.1 } } }); let asked = 0, down = true;
    const hour = (i) => `2026-12-22T${String(12 + i).padStart(2, '0')}:00`, days = Array.from({ length: 7 }, (_, i) => `2026-12-${22 + i}`);
    await p.route(/api\.open-meteo\.com/, (r) => { asked++; if (down) return r.abort(); const h = [0, 1, 2, 3, 4, 5, 6, 7];
      r.fulfill({ contentType: 'application/json', headers: { 'access-control-allow-origin': '*' }, body: JSON.stringify({ current: { temperature_2m: 3, apparent_temperature: 1, weather_code: 3, is_day: 1, wind_speed_10m: 2, relative_humidity_2m: 80, surface_pressure: 1010 },
        hourly: { time: h.map(hour), temperature_2m: h, weather_code: h.map(() => 3), precipitation_probability: h, is_day: h.map(() => 1) },
        daily: { time: days, weather_code: days.map(() => 3), temperature_2m_max: days.map(() => 5), temperature_2m_min: days.map(() => 0), sunrise: days.map((d) => d + 'T09:00'), sunset: days.map((d) => d + 'T15:40'), uv_index_max: days.map(() => 0), precipitation_sum: days.map(() => 0) }, minutely_15: { precipitation: [0, 0, 0] } }) }); });
    const err = () => p.w(() => W.notes.filter((n) => n.startsWith('weather error')).length);
    await p.waitForTimeout(4600); check('через 4 с спросил снова', (await err()) === 2, [asked, await err()]);
    down = false; await p.waitForTimeout(8400); check('погода появилась сама', (await p.w(() => S.weather && S.weather.t)) === 3, await p.w(() => W.notes.filter((n) => /weather/.test(n))));
    const was = asked; await p.show('weather'); check('свежую не переспрашивает', asked === was, [asked, was]);
    await p.w(() => { S.weather.stamp -= 30 * 60e3; go('home'); go('weather'); }); await p.waitForTimeout(500); check('старую на странице обновляет', asked === was + 1, [asked, was]);
    await p.w(() => { S.weather = null; window.dispatchEvent(new Event('online')); }); await p.waitForTimeout(500); check('интернет вернулся — сразу', (await p.w(() => !!S.weather)));
  },
  async city() {
    // Выбрал город: пока погода едет — «Узнаю погоду…», а поздний ответ для прежнего города не показывается.
    const p = await open({}, { saved: { city: { name: 'Рига', lat: 56.9, lon: 24.1 } } }); let slow = 0;
    const hour = (i) => `2026-12-22T${String(12 + i).padStart(2, '0')}:00`, days = Array.from({ length: 7 }, (_, i) => `2026-12-${22 + i}`), h = [0, 1, 2, 3, 4, 5, 6, 7];
    const body = (t) => JSON.stringify({ current: { temperature_2m: t, apparent_temperature: 1, weather_code: 3, is_day: 1, wind_speed_10m: 2, relative_humidity_2m: 80, surface_pressure: 1010 },
      hourly: { time: h.map(hour), temperature_2m: h, weather_code: h.map(() => 3), precipitation_probability: h, is_day: h.map(() => 1) },
      daily: { time: days, weather_code: days.map(() => 3), temperature_2m_max: days.map(() => 5), temperature_2m_min: days.map(() => 0), sunrise: days.map((d) => d + 'T09:00'), sunset: days.map((d) => d + 'T15:40'), uv_index_max: days.map(() => 0), precipitation_sum: days.map(() => 0) }, minutely_15: { precipitation: [0, 0, 0] } });
    await p.route(/open-meteo\.com/, async (r) => { const u = r.request().url(), head = { 'access-control-allow-origin': '*' };
      if (/geocoding/.test(u)) return r.fulfill({ contentType: 'application/json', headers: head, body: JSON.stringify({ results: [{ name: 'Львов', latitude: 49.8, longitude: 24 }] }) });
      const old = /latitude=56/.test(u); await new Promise((k) => setTimeout(k, old ? slow : 700)); r.fulfill({ contentType: 'application/json', headers: head, body: body(old ? 11 : 3) }).catch(() => {}); });
    await p.w(() => { S.weather = null; }); slow = 1500;
    await p.show('weather'); check('открыл — «Узнаю погоду…»', /Узнаю погоду/.test(await p.text('#card .body')), await p.text('#card .body'));
    await p.w(() => go('city')); await p.waitForTimeout(200);
    await p.fill('#city', 'Львов'); await p.w(() => actions['city-save']()); await p.waitForTimeout(250);
    check('выбрал — «Узнаю погоду…»', /Узнаю погоду/.test(await p.text('#card .body')), await p.text('#card .body'));
    await p.waitForTimeout(900); const seen = await p.text('#card .body');
    check('прежний город не мелькает', !/11/.test(seen.slice(0, 60)), seen.slice(0, 80));
    await p.waitForTimeout(1200); check('погода Львова', /3°/.test(await p.text('#card .body')) && /Львов/.test(await p.text('#card .body')), (await p.text('#card .body')).slice(0, 120));
    check('спросил один лишний раз, не больше', (await p.w(() => W.notes.filter((n) => /weather ok/.test(n)).length)) === 1, await p.w(() => W.notes.filter((n) => /weather/.test(n))));
  },
  async stay() {
    // Сообщение ушло само — открытая страница остаётся; карточка самого сообщения уходит на «Главную».
    const p = await open();
    await p.show('clip');
    await p.w(() => { S.notices.push({ id: 'n1', title: 'Добрый вечер', icon: 'sun', until: Date.now() + 700, quiet: true }); render(); }); await p.waitForTimeout(1800);
    check('сообщение ушло', (await p.w(() => S.notices.length)) === 0);
    check('страница осталась', (await p.w(() => S.page)) === 'clip', await p.w(() => S.page));
    await p.w(() => { S.notices.push({ id: 'n2', title: 'Привет', icon: 'sun', until: Date.now() + 900 }); S.current = 'n2'; S.page = null; render(); }); await p.waitForTimeout(300);
    check('видно сообщение', /Привет/.test(await p.text('#card .body')), await p.text('#card .body'));
    await p.waitForTimeout(1500);
    check('ушло — «Главная»', /Google/.test(await p.text('#card')), await p.text('#card'));
  },
  async squash() {
    const p = await open();
    const sample = (from, to) => p.w(([from, to]) => new Promise((done) => {
      setMode(from);
      setTimeout(() => { const out = [], el = document.querySelector('#island'), t0 = performance.now(); setMode(to);
        (function f() { const r = el.getBoundingClientRect(); out.push([Math.round(performance.now() - t0), Math.round(r.width), +r.height.toFixed(1)]); if (performance.now() - t0 < 900) requestAnimationFrame(f); else done(out); })(); }, 1100);
    }), [from, to]);
    let s = await sample('open', 'compact'); let low = Math.min(...s.map((x) => x[2]));
    check('свернулась — не тоньше 31 px', low >= 31, low); check('и встала на 36', s[s.length - 1][2] === 36, s[s.length - 1]);
    // Занятая машина пропускает кадры, поэтому плавность видна не по ним, а по самому движению, остановленному на полпути.
    const midway = await p.w(() => new Promise((done) => {
      setMode('hidden');
      setTimeout(() => { const el = document.querySelector('#island'); setMode('compact'); el.getBoundingClientRect();
        const run = el.getAnimations().filter((a) => a.transitionProperty === 'height'); run.forEach((a) => { a.pause(); a.currentTime = 80; });
        const h = el.getBoundingClientRect().height; run.forEach((a) => a.play()); done([run.length, +h.toFixed(1)]); }, 1100);
    }));
    check('из полоски вырастает плавно', midway[0] === 1 && midway[1] > 8 && midway[1] < 30, midway);
    await p.waitForTimeout(1000); check('встала на 36', (await p.w(() => document.querySelector('#island').getBoundingClientRect().height)) === 36);
    s = await sample('open', 'hidden'); check('из карточки в полоску', s[s.length - 1][2] === 6, s[s.length - 1]);
    s = await sample('compact', 'open'); check('раскрылась', s[s.length - 1][2] > 200);
  },
  async fresh() {
    // Карточка «только что скопировал»: кнопки в один ряд, подписи в одну строку, всё внутри карточки.
    const url = 'data:image/gif;base64,R0lGODlhAQABAIAAAAAAAP///yH5BAEAAAAALAAAAAABAAEAAAIBRAA7', link = 'https://github.com/LGF5411/Saar/releases';
    const own = ['Отчёт за декабрь готов, файлы в папке', 'The December report is ready, files are in the folder'];
    for (const en of [false, true]) {
      const p = await open(en ? { region: { country: 'US' } } : {}, en ? { file: 'en/index.html' } : {}), [mine, other] = en ? [...own].reverse() : own;
      const see = async (what, send) => {
        await p.w(send[0], send[1]); await p.waitForTimeout(250); await p.show('fresh'); await p.waitForTimeout(150);
        const got = await p.w(() => { const card = document.querySelector('#card').getBoundingClientRect(), list = [...document.querySelectorAll('#card .buttons.wrap .cap')];
          return { page: S.page, names: list.map((b) => b.textContent.trim()), rows: new Set(list.map((b) => Math.round(b.getBoundingClientRect().top))).size,
            bad: list.filter((b) => { const r = document.createRange(); r.selectNodeContents(b.lastChild); return r.getClientRects().length > 1 || b.scrollWidth > b.clientWidth || b.getBoundingClientRect().right > card.right - 12; }).map((b) => b.textContent.trim()) }; });
        check(`${en ? 'EN' : 'RU'} ${what}`, got.names.length && got.rows === 1 && !got.bad.length && got.page === 'fresh', got);
      };
      const text = (t) => [(t) => W.emit('clip', { text: t, own: false }), t], shot = (id, seen) => [([id, seen, url]) => { W.seen = seen; W.emit('clip-image', { id, w: 1920, h: 1080, url }); }, [id, seen, url]];
      await see('снимок', shot('a', '')); await see('снимок с текстом', shot('b', mine)); await see('снимок с чужим текстом', shot('c', other));
      await see('ссылка', text(link)); await see('текст', text(mine)); await see('чужой текст', text(other)); await see('цвет', text('#7ee0b5'));
    }
  },
  async eve() {
    for (const [h, w1, w2] of [[9, 'день', 'дня'], [18, 'вечер', 'вечера']]) {
      const p = await open();
      await p.w((h) => { const D0 = Date, at = new D0(); at.setHours(h, 5, 0, 0); const off = at - new D0(); window.Date = class extends D0 { constructor(...a) { a.length ? super(...a) : super(D0.now() + off); } static now() { return D0.now() + off; } }; notify('hello', 'sun', greet(), '', 6e5); go('home'); S.page = null; setMode('open'); render(); }, h);
      await p.waitForTimeout(600);
      const t = await p.text('#card');
      check(`${h}:05 — ${w1}`, t.includes('Спланировать ' + w1) && t.includes('Хорошего ' + w2) && (await p.w(() => morningStory())).includes('спланировать ' + w1), t);
    }
  },
  async busy() {
    // Буфер обмена держит другая программа: снимок сохранён, но «в буфере» говорить нельзя; текст и цвет можно скопировать ещё раз.
    const p = await open();
    const snip = (r) => p.w((r) => W.emit('snip', { ok: true, text: '', path: 'C:\\Users\\me\\Pictures\\Saar\\Saar 2026-12-22 19-37-41.png', w: 636, h: 316, lang: '', black: false, copied: true, ...r }), r);
    const pill = async () => { await p.waitForTimeout(500); return p.text('#compact'); };
    await snip({ kind: 'area' }); let t = await pill();
    check('снимок в буфере', t.includes('Снимок') && t.includes('в буфере'), t);
    await snip({ kind: 'area', copied: false }); t = await pill();
    check('снимок только сохранён', t.includes('Снимок сохранён') && t.includes('буфер занят') && !t.includes('в буфере'), t);
    await p.show('screen'); t = await p.text('#card');
    check('и в карточке так же', t.includes('Снимок сохранён, но буфер занят другой программой') && t.includes('Открыть'), t);
    await p.shot('island-busy-shot');
    for (const r of [{ kind: 'text', text: 'Press the blue button' }, { kind: 'color', text: '#4169E1' }]) {
      await snip({ ...r, copied: false }); await p.waitForTimeout(500);
      check(r.kind + ': кнопка «Скопировать»', (await p.w(() => document.querySelectorAll('[data-a="snip-again"]').length)) === 1);
      await p.shot('island-busy-' + r.kind);
      await p.w(() => { W.ok = false; document.querySelector('[data-a="snip-again"]').click(); }); await p.waitForTimeout(300);
      check(r.kind + ': всё ещё занят — кнопка осталась', (await p.w(() => document.querySelectorAll('[data-a="snip-again"]').length)) === 1);
      await p.w(() => { W.ok = true; document.querySelector('[data-a="snip-again"]').click(); }); await p.waitForTimeout(300);
      t = await p.text('#card');
      check(r.kind + ': скопировано', t.includes('уже в буфере') && (await p.w((text) => W.calls.filter((c) => c[0] === 'copy_text' && c[1].text === text).length, r.text)) === 2, t);
    }
  },
  async thumb() {
    const p = await open({}, { saved: { shelf: [{ path: 'C:\\a.png', name: 'a.png', added: 1 }] } });
    const asked = [];
    for (let i = 0; i < 6; i++) { await p.show('shelf'); await p.w(() => shelfRefresh()); await p.waitForTimeout(250); asked.push(await p.w(() => thumbMiss['C:\\a.png'] || 0)); await p.w(() => setMode('compact')); await p.waitForTimeout(200); }
    check('не вышло — спрашивает снова, но не больше четырёх раз', asked[0] >= 1 && asked[1] > asked[0] && asked[5] === 4, asked);
  },
});
