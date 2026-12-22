// Сделано из src/places.js (lang/build.js) — править там.
/* Рабочие места (0.39): расставил окна один раз, назвал — и одно слово в строке Alt+Пробел открывает нужные программы и ставит
   их окна, как стояли. Места лежат только на этом ПК (saar.places): какие программы и где их окна, без содержимого.
   Что открыто сейчас и как вернуть окна — src-tauri/src/places.rs. */
const PL_MAX = 12, PL_EVERY = 2500;      // мест; как часто смотреть, что открыто, пока страница перед глазами
let plTimer = 0;

const plNorm = (t) => t.trim().toLowerCase().replace(/ё/g, 'е').replace(/\s+/g, ' ');
const plFind = (name) => S.places.find((p) => plNorm(p.name) === plNorm(name));
const plSite = (s) => !s.exe && !s.id;
const plSave = () => store.set('places', S.places);
const plCount = (n) => `${n} ${plural(n, ['window', 'windows', 'windows'])}`;
// Одна программа — одно имя, сколько бы окон у неё ни было.
const plNames = (spots) => [...new Set(spots.map((s) => s.name))];
const plSum = (p) => { const names = plNames(p.spots); return names.slice(0, 3).join(', ') + (names.length > 3 ? ` and ${names.length - 3} more` : ''); };

/* ---------- строка ---------- */
function placesQuick(t) {
  const exact = plFind(t);
  if (exact) return plPlank(exact);
  let m;
  if (/^(?:рабочие\s+места|места|робочі\s+місця|місця|workspaces?|(?:my\s+)?places|layouts?)$/i.test(t)) return { kind: 'places', ic: 'windows', text: S.places.length ? `Workspaces: ${cut(S.places.map((p) => p.name).join(', '), 60)}` : 'Workspaces: windows go where you arranged them', hint: 'Enter — open' };
  if (/^(?:(?:верни|вернуть|поверни)\s+(?:окна|вікна|как\s+было|як\s+було)(?:\s+(?:как\s+было|на\s+место|як\s+було))?|(?:restore|undo)\s+(?:my\s+)?windows|(?:put|bring)\s+(?:my\s+|the\s+)?windows\s+back)$/i.test(t)) return { kind: 'placeback', ic: 'restart', text: 'Put the windows back', hint: S.pl.back ? 'Enter — put back' : 'nothing has been moved yet' };
  if ((m = t.match(/^(?:запомни(?:ть)?|запам['’]ятай|save|remember|new|новое|нове)\s+(?:(?:рабочее\s+|робоче\s+|this\s+)?(?:место|місце|place|workspace)|(?:my\s+|the\s+)?(?:окна|вікна|windows)(?:\s+(?:как|як|as))?)(?:\s+(.*))?$/i))) {
    const name = (m[1] || '').replace(/^[«"]|[»"]$/g, '').trim(), was = name && plFind(name);
    return { kind: 'placenew', ic: 'windows', text: name ? `${was ? 'Remember again' : 'Remember windows as'} «${cut(name, 30)}»` : 'What\'s the name? “save place study”', hint: name ? 'Enter — remember' : '', name };
  }
  return null;
}
// Начало имени: программа с таким именем важнее, места — когда её нет.
const plBegins = (t) => { const q = plNorm(t), p = q.length > 1 && S.places.find((x) => plNorm(x.name).startsWith(q)); return p ? plPlank(p) : null; };
const plPlank = (p) => ({ kind: 'place', ic: 'windows', text: `${p.name}: ${plSum(p)}`, hint: 'Enter — open and arrange', id: p.id });

/* ---------- открыть, вернуть, запомнить ---------- */
function placeGo(id) {
  const p = S.places.find((x) => x.id === id); if (!p) return;
  used('places');
  S.pl.busy = p.name; S.pl.edit = null;
  setMode('compact');
  invoke('places_go', { name: p.name, spots: p.spots, clear: p.clear });
  toast('windows', p.name, 'opening…', 0.04);
  if (!T || isDemo) setTimeout(() => plStep({ name: p.name, ready: p.spots.length, total: p.spots.length, done: true, lost: [] }), 900);
}
function plStep(s) {
  if (s.back) { S.pl.busy = null; S.pl.back = false; toast('windows', 'Windows', 'are where they were', 1); render(); return; }
  if (!s.done) { S.pl.busy = s.name; toast('windows', s.name, `${s.ready} of ${s.total}`, s.total ? s.ready / s.total : 1); return; }
  S.pl.busy = null; S.pl.back = true;
  const lost = [...new Set(s.lost || [])];
  const say = { ic: lost.length ? 'info' : 'windows', html: lost.length ? `${esc(s.name)}: missing ${esc(cut(lost.join(', '), 34))}` : `${esc(s.name)}: everything is in place` };
  const back = { id: 'place-undo', ic: 'restart', label: 'Put it back', run: placeBack };
  if (!offer('place', [back], say, 7000)) toast(say.ic, s.name, lost.length ? 'no ' + cut(lost.join(', '), 24) : 'everything is in place', lost.length ? null : 1);
  render();
}
function placeBack() {
  if (!S.pl.back) return;
  S.pl.busy = 'back';
  invoke('places_back');
  if (!T || isDemo) plStep({ back: true });
}
const plTake = (look, off = []) => look.spots.filter((s, i) => !off.includes(i) && (s.exe || s.id)).map((s) => ({ ...s, min: false, ...(s.min ? { min: true } : {}) }));
// Имя уже есть — место запоминается заново, а его сайты и настройка остаются.
function placeKeep(name, look, off) {
  const title = name.trim().replace(/\s+/g, ' ').slice(0, 24), spots = look ? plTake(look, off) : [];
  if (!title) { S.pl.msg = 'Name the place: “study”, “work”, “game”'; render(); return false; }
  if (!spots.length) { S.pl.msg = 'Open the apps you need in this place'; render(); return false; }
  const was = plFind(title);
  if (!was && S.places.length >= PL_MAX) { S.pl.msg = `There are already ${PL_MAX} places: delete one`; render(); return false; }
  const p = was || { id: 'p' + Date.now().toString(36), name: title, clear: true, spots: [] };
  p.spots = [...spots, ...p.spots.filter(plSite)]; p.screens = look.screens;
  if (!was) S.places.push(p);
  plSave(); used('places');
  S.pl.msg = null; S.pl.off = S.pl.look && plOffOf(S.pl.look); S.pl.fresh = p.id;
  invoke('note', { text: `place saved windows=${spots.length} places=${S.places.length}` });
  render();
  return true;
}
// «запомни место учёба» в строке: спросить Windows и сразу запомнить всё, что не свёрнуто.
function placeFromLine(name) {
  plAsk().then((look) => {
    const ok = look && placeKeep(name, look, plOffOf(look));
    toast(ok ? 'windows' : 'info', ok ? name : 'Not remembered', ok ? plCount(plTake(look, plOffOf(look)).length) : 'no open windows', null);
  });
}

/* ---------- что открыто сейчас ---------- */
const plAsk = () => (T && !isDemo ? invoke('places_look').catch(() => null) : Promise.resolve(plDemo()));
const plOffOf = (look) => look.spots.map((s, i) => (s.min ? i : -1)).filter((i) => i >= 0);      // свёрнутое в место само не просится
const plKey = (s) => [s.exe, s.id, s.open, s.title].join('|');
function plLook() {
  clearTimeout(plTimer);
  if (S.page !== 'places' || S.mode !== 'open') return;
  plAsk().then((look) => {
    if (look) {
      // Окна меняются местами в списке — отметки держатся за окно, а не за номер.
      const out = S.pl.off && S.pl.look ? S.pl.off.map((i) => plKey(S.pl.look.spots[i])) : null, seen = S.pl.look ? S.pl.look.spots.map(plKey) : [];
      S.pl.off = look.spots.map((s, i) => ((out ? out.includes(plKey(s)) || (s.min && !seen.includes(plKey(s))) : s.min) ? i : -1)).filter((i) => i >= 0);
      S.pl.look = look;
      render();
    }
    plTimer = setTimeout(plLook, PL_EVERY);
  });
}
function plClose() { clearTimeout(plTimer); S.pl.look = null; S.pl.off = null; S.pl.edit = null; S.pl.msg = null; S.pl.fresh = null; }

/* ---------- страница ---------- */
const plIconPath = (s) => (s.id ? 'shell:AppsFolder\\' + s.id : s.open && !plSite(s) ? s.open : s.exe);
function plIcon(s, size) {
  if (plSite(s)) return `<span class="qi" style="--s:${size}px">${icon('globe', size)}</span>`;
  const path = plIconPath(s);
  if (T && !(path in S.thumbs)) { S.thumbs[path] = ''; thumbQueue.push(path); pumpThumbs(); }
  return `<span class="qi" data-thumb="${esc(path)}" style="--s:${size}px">${S.thumbs[path] ? `<img src="${S.thumbs[path]}" alt="">` : `<span class="mono">${esc((s.name || '?').slice(0, 1).toUpperCase())}</span>`}</span>`;
}
// Мониторы и окна на них, как на столе: верхнее окно закрывает нижние, свёрнутых не видно.
function plMap(spots, screens, size, most) {
  const all = screens && screens.length ? screens : [{ name: '', work: { x: 0, y: 0, w: 1920, h: 1040 }, main: true }];
  const x0 = Math.min(...all.map((s) => s.work.x)), y0 = Math.min(...all.map((s) => s.work.y));
  const w = Math.max(...all.map((s) => s.work.x + s.work.w)) - x0, h = Math.max(...all.map((s) => s.work.y + s.work.h)) - y0;
  const k = Math.min(most[0] / w, most[1] / h);
  const pct = (v, of) => (v / of * 100).toFixed(2) + '%';
  const box = (a, on) => `left:${pct(a.x - on.x, on.w)};top:${pct(a.y - on.y, on.h)};width:${pct(a.w, on.w)};height:${pct(a.h, on.h)}`;
  const of = (s) => all.find((m) => m.name === s.screen) || all.find((m) => m.main) || all[0];
  const shown = spots.filter((s) => !s.min && !plSite(s));
  return `<div class="pl-map" style="width:${Math.round(w * k)}px;height:${Math.round(h * k)}px" aria-hidden="true">${all.map((m) => {
    const above = [];
    return `<i class="pl-mon" style="${box(m.work, { x: x0, y: y0, w, h })}">${shown.filter((s) => of(s) === m).map((s) => {
      const on = { x: 0, y: 0, w: s.work.w || m.work.w, h: s.work.h || m.work.h }, a = s.max || s.full ? on : s.at, at = plSeen(a, above, size / k);
      above.push(a);
      return `<span class="pl-win" style="${box(a, on)};z-index:${shown.length - shown.indexOf(s)}">${at ? `<i style="left:${pct(at[0] - a.x, a.w)};top:${pct(at[1] - a.y, a.h)}">${plIcon(s, size)}</i>` : ''}</span>`;
    }).join('')}</i>`;
  }).join('')}</div>`;
}
// Значок окна — где его видно из-под верхних окон: посередине, а закрыта середина — в свободном углу или у края.
function plSeen(a, above, size) {
  const r = size / 2, free = ([x, y]) => !above.some((b) => x + r > b.x && x - r < b.x + b.w && y + r > b.y && y - r < b.y + b.h);
  const line = (from, len) => [from + len / 2, from + r * 1.5, from + len - r * 1.5];
  return line(a.x, a.w).flatMap((x) => line(a.y, a.h).map((y) => [x, y])).find(free) || null;
}
function plTile(p) {
  const n = p.spots.filter((s) => !plSite(s)).length, sites = p.spots.length - n, on = S.pl.edit === p.id;
  return `<div class="pl ${on ? 'on' : ''} ${S.pl.fresh === p.id ? 'fresh' : ''}">
      <button class="pl-go" data-a="place-go" data-v="${p.id}" aria-label="Open “${esc(p.name)}”: ${esc(plNames(p.spots).join(', '))}">${plMap(p.spots, p.screens, 20, [142, 80])}<span class="pl-name"><b>${esc(p.name)}</b><small>${plCount(n)}${sites ? ` · ${sites} ${plural(sites, ['site', 'sites', 'sites'])}` : ''}</small></span></button>
      <button class="pl-edit" data-a="place-edit" data-v="${p.id}" aria-expanded="${on}" aria-label="Edit “${esc(p.name)}”" title="Edit">${icon('sliders', 17)}</button>
    </div>`;
}
function plEditor(p) {
  const ask = S.confirm === 'place-del:' + p.id;
  const chips = p.spots.map((s, i) => `<button class="cap small" data-a="place-drop" data-v="${p.id}:${i}" title="${esc(s.title || s.open)}" aria-label="Remove from the place: ${esc(s.name)}">${plIcon(s, 16)}${esc(cut(s.name, 24))}${icon('x', 13)}</button>`).join('');
  return `<div class="pl-panel">
      <div class="pl-line"><input class="field ntitle grow" id="plname" type="text" maxlength="24" value="${esc(p.name)}" autocomplete="off" spellcheck="false" aria-label="Place name"><button class="cap small" data-a="place-again" data-v="${p.id}" ${S.pl.look ? '' : 'disabled'}>${icon('restart', 14)}Remember as it is now</button><button class="cap small ${ask ? 'ask' : ''}" data-a="place-del" data-v="${p.id}">${icon('trash', 14)}${ask ? 'Really delete?' : 'Delete'}</button></div>
      <div class="chips">${chips}</div>
      <div class="pl-line"><input class="field ntitle grow" id="plsite" type="text" value="${esc(S.pl.site)}" placeholder="A site to open with it: classroom.google.com" autocomplete="off" spellcheck="false" aria-label="A site to open together with the place"><button class="cap small" data-a="place-site" data-v="${p.id}">${icon('plus', 14)}Site</button></div>
      <div class="set">${icon('minus', 18)}<span class="grow">Minimize other windows<small>only this place stays on the screen; one button brings the rest back</small></span><button class="switch ${p.clear ? 'on' : ''}" data-a="place-clear" data-v="${p.id}" role="switch" aria-checked="${!!p.clear}" aria-label="Minimize other windows"><i></i></button></div>
    </div>`;
}
function pagePlaces() {
  const now = S.pl.look, off = S.pl.off || [], edit = S.places.find((p) => p.id === S.pl.edit);
  const tiles = S.places.length ? `<div class="places">${S.places.map(plTile).join('')}</div>${edit ? plEditor(edit) : ''}` : '';
  const back = S.pl.back ? `<div class="recrow"><span class="rr-ic calm">${icon('restart', 20)}</span><span class="grow"><b>Put the windows back</b><small>as before you opened the place; the opened apps stay</small></span><button class="cap" data-a="place-back">Bring back</button></div>` : '';
  const live = now ? now.spots.filter((s, i) => !off.includes(i)) : [];
  const chips = now ? now.spots.map((s, i) => `<button class="cap small pl-chip ${off.includes(i) ? '' : 'on'}" data-a="place-chip" data-v="${i}" aria-pressed="${!off.includes(i)}" title="${esc(s.title)}">${plIcon(s, 16)}${esc(cut(s.name, 22))}</button>`).join('') : '';
  const lead = S.places.length ? '' : `<div class="pl-lead"><b>One word, and everything is in place</b><span>Arrange the windows the way you like and name this place. Then type its name in the Alt+Space bar: the apps open and the windows go to the same spots.</span></div>`;
  // Правишь одно место — остальное не мешает: «Запомнить, как сейчас» есть и там.
  const bad = S.pl.msg ? `<div class="hint pad bad" role="status">${icon('info', 13)}${esc(S.pl.msg)}</div>` : '';
  if (edit) return tiles + bad;
  return `${tiles}${back}${lead}
    <div class="pl-now">
      ${plMap(live, now && now.screens, 24, [214, 122])}
      <div class="pl-side">
        <div class="sec">${icon('windows', 13)}Open now${now ? ` · ${plCount(now.spots.length)}` : ''}</div>
        <div class="chips">${chips || `<span class="hint">${now ? 'Open the apps you need together' : 'Looking at what\'s open…'}</span>`}</div>
      </div>
    </div>
    <div class="buttons"><input class="field grow" id="plnew" type="text" maxlength="24" value="${esc(S.pl.name)}" placeholder="Name: study, work, game" autocomplete="off" spellcheck="false" aria-label="Name of the new place"><button class="cap fill" data-a="place-save">${icon('check', 16)}Remember</button></div>
    ${bad}`;
}
const plOf = (v) => S.places.find((p) => p.id === v);
const PLACE_ACTS = {
  'place-go': (v) => placeGo(v),
  'place-back': () => placeBack(),
  'place-edit': (v) => { S.pl.edit = S.pl.edit === v ? null : v; S.pl.site = ''; S.pl.msg = null; S.confirm = null; render(); },
  'place-chip': (v) => { const i = +v, off = S.pl.off || []; S.pl.off = off.includes(i) ? off.filter((x) => x !== i) : [...off, i]; render(); },
  'place-save': () => {
    if (!S.pl.look || !placeKeep(S.pl.name, S.pl.look, S.pl.off || [])) return;
    S.pl.name = ''; const el = $('#plnew'); if (el) el.value = '';
    typing(false); render();
  },
  'place-again': (v) => { const p = plOf(v); if (p && S.pl.look) placeKeep(p.name, S.pl.look, plOffOf(S.pl.look)); },
  'place-clear': (v) => { const p = plOf(v); if (p) { p.clear = !p.clear; plSave(); render(); } },
  'place-drop': (v) => {
    const [id, i] = v.split(':'), p = plOf(id); if (!p) return;
    p.spots.splice(+i, 1);
    if (!p.spots.length) { S.places = S.places.filter((x) => x !== p); S.pl.edit = null; }
    plSave(); render();
  },
  'place-site': (v) => {
    const p = plOf(v), raw = S.pl.site.trim(); if (!p || !raw) return;
    let url; try { url = new URL(/^https?:\/\//i.test(raw) ? raw : 'https://' + raw); } catch { url = null; }
    if (!url || !url.hostname.includes('.')) { S.pl.msg = 'That doesn\'t look like a site address'; render(); return; }
    p.spots.push({ exe: '', id: '', open: url.href, name: url.hostname.replace(/^www\./, ''), title: '', screen: '', work: { x: 0, y: 0, w: 0, h: 0 }, at: { x: 0, y: 0, w: 0, h: 0 }, max: false, min: false });
    S.pl.msg = null; S.pl.site = ''; $('#plsite').value = ''; plSave(); render();
  },
  'place-del': (v) => {
    const key = 'place-del:' + v;
    if (S.confirm !== key) { S.confirm = key; render(); setTimeout(() => { if (S.confirm === key) { S.confirm = null; render(); } }, 4000); return; }
    S.confirm = null; S.places = S.places.filter((p) => p.id !== v); S.pl.edit = null; plSave(); render();
  },
};
// Имя места правится прямо в поле: ушёл из него или Enter — сохранилось.
function plRename(el) {
  const p = plOf(S.pl.edit), name = el.value.trim().replace(/\s+/g, ' ');
  if (!p || !name || name === p.name) return;
  const other = plFind(name);
  if (other && other !== p) { S.pl.msg = `There's already a place called “${other.name}”`; render(); return; }
  p.name = name; S.pl.msg = null; plSave(); render();
}
const placesSig = () => [S.places.map((p) => [p.id, p.name, p.clear, p.spots.length]), S.pl.edit, S.pl.msg, S.pl.back, S.pl.fresh, S.pl.off,
  S.page === 'places' && S.pl.look && S.pl.look.spots.map((s) => [plKey(s), s.at.x, s.at.y, s.at.w, s.at.h, s.max, s.min]), S.page === 'places' && !!S.pl.look];

function plDemo() {
  const work = { x: 0, y: 0, w: 1920, h: 1032 }, spot = (name, exe, title, at, more) => ({ exe: `C:\\Program Files\\${exe}`, id: '', open: '', name, title, screen: '\\\\.\\DISPLAY1', work, at, max: false, min: false, full: false, ...more });
  return {
    screens: [{ name: '\\\\.\\DISPLAY1', work, main: true }],
    spots: [
      spot('Google Chrome', 'chrome.exe', 'Lectures - Google Chrome', { x: 0, y: 0, w: 1152, h: 1032 }),
      spot('Visual Studio Code', 'Code.exe', 'main.py - Visual Studio Code', { x: 1152, y: 0, w: 768, h: 620 }),
      spot('Telegram', 'Telegram.exe', 'Telegram', { x: 1152, y: 620, w: 768, h: 412 }),
      spot('Spotify', 'Spotify.exe', 'Spotify', { x: 200, y: 120, w: 1200, h: 800 }, { min: true }),
    ],
  };
}
