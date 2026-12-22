// Сделано из src/phone.js (lang/build.js) — править там.
/* Телефон и ПК (0.33): код на странице «Телефон» открывает на телефоне страницу Saar, и фото, файлы и текст ходят
   в обе стороны по домашнему Wi-Fi — без приложения, проводов и облаков. Сервер — sys/src/phone.rs, команды phone_* —
   lib.rs, страница на телефоне — src/phone.html.
   С телефона: файлы — в «Загрузки → Saar» и на «Полку», текст — в буфер. На телефон: файлы с «Полки» (кроме
   присланных им самим) и текст, который ему отдали здесь. Управлять компьютером телефон не может. */
const TEL_ASK = 5000;             // пока страница открыта: та ли ещё сеть, свежий ли код
const TEL_HOLD = 3 * 60e3;        // столько карточка с кодом ждёт телефон и не сворачивается сама
const TEL_SHELF = 12;             // больше файлов за раз — только в папку, «Полку» не заваливаем
let telAskAt = 0, telSince = 0, telJoinedAt = 0, telLastAt = 0, telShown = false, telBusy = false, telActive = false, telBatch = [];

const telPage = () => S.mode === 'open' && S.page === 'phone';
const telOn = () => S.telNear.some((n) => n.on);
const TEL_ANY = 'Phone';      // модель не узнали: так его называет и phone.rs
const telNow = () => (S.telNear.find((n) => n.on) || S.telNear[0] || { name: TEL_ANY }).name;
const telFrom = () => { const n = telNow(); return n === TEL_ANY ? 'From phone' : 'From ' + n; };
const telTo = () => { const n = telNow(); return n === TEL_ANY ? 'To phone' : 'To ' + n; };
// На экране код: ещё никто не подключён или нажали «Ещё телефон».
const telCode = () => !S.telNear.length || S.telMore;
const telHold = () => telPage() && S.tel.state === 'on' && telCode() && Date.now() - telSince < TEL_HOLD;

/* ---------- что видит телефон ---------- */
function telShelf() {
  const his = new Set(S.telGot.filter((g) => g.path).map((g) => g.path.toLowerCase()));
  return liveShelf().filter((f) => !f.dir && !his.has(f.path.toLowerCase()));
}
const telItems = () => [...S.telTexts.map((text) => ({ text })), ...telShelf().map((f) => ({ file: f.path }))];
// «Полка» изменилась или ему отдали текст — телефон увидит это через пару секунд.
function telSync() { if (T && S.tel.state === 'on') invoke('phone_give', { items: telItems() }); }
function telGive(text) {
  const t = text.trim();
  if (!t) return;
  S.telTexts = [t, ...S.telTexts.filter((x) => x !== t)].slice(0, 10);
  telSync();
  toast('phone', telTo(), 'already in the list');
  render();
}

/* ---------- страница открыта: сервер, код, разрешение ---------- */
async function telOpen() {
  if (telBusy) return;
  telBusy = true; telAskAt = Date.now();
  const r = T ? await invoke('phone_open', { hat: NY.on(), items: telItems() }).catch((e) => ({ state: 'error', why: String(e) })) : telDemo();
  telBusy = false;
  if (!r) return;
  if (r.state !== S.tel.state) { telSince = Date.now(); invoke('note', { text: `phone state=${r.state}${r.why ? ' why=' + r.why : ''}` }); }
  // Ссылка — это пропуск: в журнал она попадает только в проверочном запуске.
  if (selftest && r.link && r.link !== S.tel.link) invoke('note', { text: 'phone link=' + r.link });
  S.tel = { state: r.state, link: r.link || '', why: r.why || '' };
  S.telNear = r.state === 'on' ? r.near || [] : [];
  render();
}
function telEnter() { S.telMore = false; S.telMsg = ''; telSince = Date.now(); telOpen(); }
function telTick() {
  const on = telPage();
  if (on) {
    telShown = true;
    if (Date.now() - telAskAt > TEL_ASK) telOpen();
    // Пока ждал телефон, карточка не сворачивалась; дождался (или прошло время) — курсора на ней нет, значит, пора.
    if (T && !cursorIn && !telHold() && !typingOn && Date.now() > Math.max(graceUntil, telJoinedAt + 7000, telSince + 7000)) setMode('compact');
  } else if (telShown && !telBusy) {
    telShown = false; S.telMore = false;
    invoke('phone_show', { on: false });      // без телефонов сервер закроется сам через 5 минут
  }
  // Прислал часть и ушёл со страницы: подвести итог по тому, что дошло.
  if ((telBatch.length || S.telIn) && !telActive && Date.now() - telLastAt > 4000) telDone();
}
async function telGrant() {
  if (S.telBusy) return;
  S.telBusy = true; S.telMsg = ''; render();
  const r = T ? await invoke('phone_grant').catch((e) => ({ ok: false, error: String(e) })) : { ok: true };
  S.telBusy = false;
  S.telMsg = !r || r.ok ? '' : r.cancelled ? 'Nothing changed: the answer in the Windows prompt was “No”' : r.error || 'Windows didn\'t allow it';
  if (!T) telDemoState = 'on';
  render();
  if (r && r.ok) telOpen();
}

/* ---------- что приходит ---------- */
function telEvent(p) {
  const on = { joined: telJoined, doors: telDoors, progress: telProgress, file: telFile, failed: telFailed, text: telText, taken: telTaken, closed: telClosed }[p.kind];
  if (on) { on(p); render(); }
}
function telJoined(p) {
  used('phone');
  S.telMore = false; telJoinedAt = Date.now();
  S.telNear = [...S.telNear.filter((n) => n.name !== p.name), { name: p.name, on: true }];
  petMood = 'hello'; petUntil = Date.now() + 5000; showMood();
  toast('phone', p.name, 'connected');
  invoke('note', { text: `phone joined ${p.name}` });
}
function telDoors(p) { S.telNear = p.list || []; }
function telProgress(p) {
  const first = !S.telIn;
  telActive = true; telLastAt = Date.now();
  S.telIn = p;
  if (!first || S.game) return;
  const cur = topOf();
  // Музыку и тихое сообщение (прежние «3 фото») можно подвинуть, таймер, запись и созвон — нет.
  if (!cur || cur.kind === 'media' || cur.kind === 'dl' || (cur.kind === 'notice' && cur.n.quiet)) S.current = 'tel';
  invoke('note', { text: `phone in ${p.n}/${p.of} ${p.name}` });
}
function telFile(p) {
  telActive = false; telLastAt = Date.now();
  const f = { kind: 'file', name: p.name, path: p.path, size: p.size, at: Date.now() };
  S.telGot = [f, ...S.telGot].slice(0, 200);
  telBatch.push(f);
  // На «Полку» — если есть место: прежние файлы с неё не вытесняем.
  if (p.of <= TEL_SHELF && S.shelf.length < SHELF_MAX && !S.shelf.some((x) => x.path.toLowerCase() === p.path.toLowerCase())) {
    S.shelf = [{ path: p.path, added: Date.now(), name: p.name, size: p.size }, ...S.shelf];
    saveShelf();
  }
  shelfThumb(p.path);
  invoke('note', { text: `phone file ${p.n}/${p.of} ${p.name} size=${p.size}` });
  if (p.n >= p.of) telDone();
}
function telFailed(p) {
  telActive = false; telLastAt = Date.now();
  toast('info', 'Didn\'t arrive', cut(p.name, 26));
  invoke('note', { text: `phone failed ${p.n}/${p.of} ${p.name}: ${p.why}` });
  if (p.n >= p.of) telDone();
}
// Программу с телефона одним нажатием не запускаем: сначала папка (Windows при запуске ещё и переспросит).
const telRisky = (f) => /\.(exe|msi|msix|appx|bat|cmd|com|scr|pif|ps1|vbs|vbe|js|jse|wsf|hta|lnk|url|reg|jar|cpl|msc)$/i.test(f.name);
const telKinds = (list) => {
  const kinds = new Set(list.map((f) => kindOfFile(f)[0])), n = list.length;
  if (kinds.size === 1 && kinds.has('image')) return `${n} photos`;
  if (kinds.size === 1 && kinds.has('film')) return `${n} videos`;
  return [...kinds].every((k) => k === 'image' || k === 'film') ? `${n} photos and videos` : files(n);
};
function telDone() {
  const got = telBatch;
  telBatch = []; telActive = false; S.telIn = null;
  if (S.current === 'tel') S.current = null;
  if (!got.length) return;
  const one = got.length === 1 ? got[0] : null, what = one ? one.name : telKinds(got);
  petMood = 'happy'; petUntil = Date.now() + 5000; showMood();
  notify('tel', 'phone', telFrom(), what, 15 * 60e3, true, { tel: got, what });
  invoke('note', { text: `phone done ${got.length}: ${what}` });
  const n = S.notices.find((x) => x.key === 'tel');
  if (!n || S.current !== n.id) return;
  const folder = { id: 'folder', ic: 'folder', label: 'Show in folder', run: () => actions['dl-folder'](got[0].path) };
  const copy = { id: 'copy', ic: 'copy', label: one ? 'Copy the file: paste with Ctrl+V' : 'Copy them all: paste with Ctrl+V', run: () => telCopy(got) };
  offer('tel' + n.id, one && telRisky(one) ? [folder, copy] : one
    ? [{ id: 'open', ic: 'open', label: 'Open', run: () => { invoke('launch_app', { path: one.path }); actions.dismiss(n.id); } }, copy, folder]
    : [folder, copy, { id: 'all', ic: 'grid', label: 'See all', run: () => { go('phone'); setMode('open'); } }], null, 9000);
}
function telCopy(list) {
  const paths = list.map((f) => f.path);
  const say = (ok) => toast(ok ? 'copy' : 'info', ok ? 'Copied' : 'Clipboard is busy', ok ? `${files(paths.length)} — Ctrl+V` : 'try again');
  if (T) invoke('shelf_copy', { paths }).then(say); else say(true);
}
// Текст с телефона — в буфер и в историю буфера; рядом те же кнопки, что и у скопированного здесь.
function telText(p) {
  const t = String(p.text || '').trim();
  if (!t) return;
  S.telGot = [{ kind: 'text', text: t, at: Date.now() }, ...S.telGot].slice(0, 200);
  ownCopy = t; invoke('copy_text', { text: t });
  S.clips = [t, ...S.clips.filter((x) => x !== t)].slice(0, 12); S.copied = -1; S.clipLast = 'text';
  invoke('note', { text: `phone text len=${t.length}` });
  const tip = tipOf(t, t), c = clipActs(t, tip === 'wait' ? null : tip, true), one = t.replace(/\s+/g, ' ');
  const shown = offer('teltext' + Date.now(), c.acts, { ic: 'phone', html: `${esc(telFrom())} <span>· ${esc(cut(one, 60))}</span>` }, 9000);
  if (!shown) notify('teltext', 'phone', `${telFrom()}: ${cut(one, 40)}`, 'already copied — paste with Ctrl+V', 5 * 60e3, true);
}
function telTaken(p) { S.telTook[p.name] = Date.now(); toast('phone', 'Picked up from the PC', cut(p.name, 22)); }
function telClosed(p) {
  S.tel = { state: '', link: '', why: '' }; S.telNear = []; S.telMore = false;
  invoke('note', { text: `phone closed ${p.why}` });
  if (p.why === 'attack') notify('telbad', 'lock', 'Phone access is closed', 'someone on the network was guessing the code — open Phone to connect again', 30 * 60e3);
}
function telClose() {
  invoke('phone_close');
  S.tel = { state: '', link: '', why: '' }; S.telNear = []; S.telTexts = []; S.telMore = false; telShown = false;
  S.shelfMsg = { text: 'phone disconnected', icon: 'phone', until: Date.now() + 3200 };
  go('shelf');
}

/* ---------- страница «Телефон» ---------- */
// Телефон с жучком на экране: на связи — светится, ушёл — тёмный.
const telPic = (on) => `<span class="telpic ${on ? 'on' : ''}">${bugIcon(26, on ? 'happy' : 'sleepy')}</span>`;
const telSay = (ic, title, text, buttons) => `<div class="row"><div class="art">${icon(ic, 26)}</div><div class="grow"><div class="title">${title}</div><div class="sub wrap">${text}</div></div></div><div class="buttons">${buttons}</div>`;
function pagePhone() {
  const st = S.tel.state;
  if (st === 'wall') return telSay('lock', 'Windows isn\'t letting the phone in yet', 'Allow it once. The rule opens only Saar and only for devices on this same network — it can\'t be seen from the internet.',
    `<button class="cap fill grow" data-a="tel-grant" ${S.telBusy ? 'disabled' : ''}>${icon(S.telBusy ? 'clock' : 'check', 16)}${S.telBusy ? 'Answer in the Windows prompt' : 'Allow'}</button>`)
    + (S.telMsg ? `<div class="hint bad pad">${icon('info', 13)}${esc(S.telMsg)}</div>` : '');
  if (st === 'blocked') return telSay('lock', 'The firewall is closed to everyone', '“Block all incoming connections” is on in Windows — the phone can\'t get through. Turn it off for your network.',
    `<button class="cap fill grow" data-a="open-uri" data-v="windowsdefender://network">${icon('gear', 16)}Open firewall</button>`);
  if (st === 'net') return telSay('wifioff', 'The PC isn\'t on a home network', 'Connect it to the router by Wi-Fi or cable and a code will show up here. Turn off the VPN for now.',
    `<button class="cap fill grow" data-a="open-uri" data-v="ms-settings:network">${icon('gear', 16)}Network settings</button>`);
  if (st === 'error') return telSay('info', 'Couldn\'t open the page for the phone', esc(S.tel.why || 'Try again'),
    `<button class="cap fill grow" data-a="tel-try">${icon('restart', 16)}Again</button>`);
  return telCode() ? telCodePage() : telNearPage();
}
function telCodePage() {
  const n = telShelf().length, code = S.tel.link ? QR.svg(S.tel.link, 232) : '';
  const way = (ic, title, text) => `<div class="telway"><span class="telic">${icon(ic, 18)}</span><span class="grow"><b>${title}</b><small>${text}</small></span></div>`;
  return `
    <div class="qrpage">
      <div class="qrbox ${code ? '' : 'wait'}">${code || bugIcon(72, 'think')}</div>
      <div class="grow">
        <div class="title">Point your phone's camera at the code</div>
        <div class="sub wrap">a Saar page opens, nothing to install</div>
        <div class="telways">
          ${way('image', 'Photos and files from the phone', 'straight to the Shelf and to Downloads → Saar')}
          ${way('clip', 'Text and links', 'to the clipboard: paste with Ctrl+V')}
          ${way('tray', n ? `From the Shelf to the phone: ${files(n)}` : 'From the Shelf to the phone', n ? 'the phone sees them on its page' : 'put a file on the Shelf and the phone will see it')}
        </div>
      </div>
    </div>
    <div class="buttons"><span class="hint grow">${icon('wifi', 13)}The phone must be on the same home Wi-Fi. Direct, no internet</span>
      <button class="cap small" data-a="tel-link" title="It opens one phone, then you need a new one">${icon('copy', 14)}Link</button>
      ${S.telMore ? `<button class="cap small" data-a="tel-more">${icon('x', 14)}No need</button>` : ''}
    </div>`;
}
const telAt = (at) => clock(new Date(at));
function telRow(g, i) {
  if (g.kind === 'text') return `<button class="telrow" data-a="tel-open" data-v="${i}" title="Copy again"><span class="telth">${icon(/^https?:\/\/\S+$/i.test(g.text) ? 'globe' : 'text', 18)}</span><span class="grow"><b>${esc(cut(g.text.replace(/\s+/g, ' '), 80))}</b><small>copied · ${telAt(g.at)}</small></span></button>`;
  return `<button class="telrow" data-a="tel-open" data-v="${i}" title="Open"><span class="telth" data-thumb="${esc(g.path)}">${thumbHTML(g, 18)}</span><span class="grow"><b>${esc(g.name)}</b><small>${bytes(g.size)} · ${telAt(g.at)}</small></span></button>`;
}
// Что можно отдать одной кнопкой: последнее скопированное — текст или снимок.
function telClip() {
  if (S.clipLast === 'image' && S.clipImgs[0]) return { ic: 'image', label: 'Picture from the clipboard' };
  const t = S.clips[0];
  return t && !S.telTexts.includes(t) && !S.telGot.some((g) => g.text === t) ? { ic: 'clip', label: `From the clipboard: “${esc(cut(t.replace(/\s+/g, ' '), 18))}”` } : null;
}
function telNearPage() {
  const on = telOn(), names = S.telNear.map((n) => n.name).join(' and '), got = S.telGot, shelf = telShelf(), clip = telClip(), p = S.telIn;
  const wait = (ic, text) => `<div class="telnone">${icon(ic, 20)}<span>${text}</span></div>`;
  const inRow = p ? `<div class="telrow in"><span class="telth">${icon('download', 18)}</span><span class="grow"><b>${esc(p.name)}</b><span class="track thin"><i data-b="telbar"></i></span></span><small data-b="telpct"></small></div>` : '';
  const texts = S.telTexts.map((t, i) => `<div class="telrow"><span class="telth">${icon(/^https?:\/\/\S+$/i.test(t) ? 'globe' : 'text', 18)}</span><span class="grow"><b>${esc(cut(t.replace(/\s+/g, ' '), 80))}</b><small>text from the clipboard</small></span><button class="tab" data-a="tel-untext" data-v="${i}" title="Remove" aria-label="Remove">${icon('x', 16)}</button></div>`);
  const shown = [...texts, ...shelf.map((f) => `<div class="telrow"><span class="telth" data-thumb="${esc(f.path)}">${thumbHTML(f, 18)}</span><span class="grow"><b>${esc(f.name || baseName(f.path))}</b><small>${S.telTook[f.name] ? 'already on the phone' : bytes(f.size || 0)}</small></span></div>`)];
  const more = (n, act, v, text) => (n > 0 ? `<button class="telmore" data-a="${act}" data-v="${v}">${text}</button>` : '');
  const left = got.length - 4 + (p ? 1 : 0), right = shown.length - 3;
  return `
    <div class="row telhead">
      ${telPic(on)}
      <div class="grow"><div class="title">${esc(names)}</div><div class="sub"><i class="teldot ${on ? 'on' : ''}"></i>${on ? 'connected' : 'open the page on the phone again'}</div></div>
      <button class="cap small" data-a="tel-more">${icon('plus', 14)}Another phone</button>
      <button class="cap small" data-a="tel-close">${icon('x', 14)}Disconnect</button>
    </div>
    <div class="telcols">
      <section>
        <div class="telname">${icon('down', 14)}From phone<span class="grow"></span>${got.some((g) => g.path) ? `<button class="tab" data-a="tel-folder" title="Downloads → Saar folder" aria-label="Open folder">${icon('folder', 17)}</button>` : ''}</div>
        ${inRow}${got.slice(0, p ? 3 : 4).map(telRow).join('')}
        ${got.length || p ? more(left, 'tel-folder', '', `${left} more in the folder`) : wait('image', 'Photos, files and text from the phone show up here')}
      </section>
      <section>
        <div class="telname">${icon('upload', 14)}To phone<span class="grow"></span><button class="tab" data-a="page" data-v="shelf" title="Shelf" aria-label="Shelf">${icon('tray', 17)}</button></div>
        ${shown.slice(0, 3).join('')}
        ${shown.length ? more(right, 'page', 'shelf', `${right} more on the Shelf`) : wait('tray', 'Drag a file onto the island: it goes to the Shelf and shows up on the phone')}
        ${clip ? `<button class="cap small telclip" data-a="tel-clip">${icon(clip.ic, 14)}<span>${clip.label}</span></button>` : ''}
      </section>
    </div>`;
}
// Карточка «Прислал с телефона»: миниатюры и что с ними сделать.
function telCard(cur) {
  const got = cur.n.tel, one = got.length === 1 ? got[0] : null;
  const strip = got.slice(0, 7).map((f) => `<span class="telbig" data-thumb="${esc(f.path)}">${thumbHTML(f, 26)}</span>`).join('');
  return `
    <div class="row">
      ${one ? `<span class="art telart" data-thumb="${esc(one.path)}">${thumbHTML(one, 26)}</span>` : `<div class="art">${icon('phone', 26)}</div>`}
      <div class="grow"><div class="title">${esc(cur.n.what)}</div><div class="sub">${icon('check', 14)}${esc(telFrom())}<span class="dot"></span>${bytes(got.reduce((sum, f) => sum + (f.size || 0), 0))}<span class="dot"></span>Downloads → Saar</div></div>
    </div>
    ${one ? '' : `<div class="telstrip">${strip}${got.length > 7 ? `<span class="telbig n">+${got.length - 7}</span>` : ''}</div>`}
    <div class="buttons">
      ${one && !telRisky(one) ? `<button class="cap fill grow" data-a="tel-one" data-v="${cur.id}">${icon('open', 16)}Open</button>` : `<button class="cap fill grow" data-a="dl-folder" data-v="${esc(got[0].path)}">${icon('folder', 16)}Show in folder</button>`}
      <button class="cap" data-a="tel-copy" data-v="${cur.id}">${icon('copy', 16)}Copy</button>
      ${one && !telRisky(one) ? `<button class="cap" data-a="dl-folder" data-v="${esc(one.path)}">${icon('folder', 16)}Folder</button>` : ''}
      <button class="tab" data-a="dismiss" data-v="${cur.id}" title="Remove message" aria-label="Remove message">${icon('x', 18)}</button>
    </div>`;
}
// Карточка, пока файлы идут.
const telInCard = () => { const p = S.telIn; return `
    <div class="row">
      <div class="art">${icon('phone', 26)}</div>
      <div class="grow"><div class="title">${esc(p.name)}</div><div class="sub">${esc(telFrom())}${p.of > 1 ? `<span class="dot"></span>${p.n} of ${p.of}` : ''}<span class="dot"></span>${bytes(p.size)}</div></div>
      <div class="big" data-b="telpct"></div>
    </div>
    <div class="track thin"><i data-b="telbar"></i></div>
    <div class="buttons"><span class="hint grow">${icon('info', 13)}you can stop it on the phone</span><button class="cap" data-a="page" data-v="phone">${icon('phone', 16)}Phone</button></div>`; };
const telShare = () => { const p = S.telIn; return p ? Math.min(1, (p.n - 1 + (p.size ? p.got / p.size : 0)) / Math.max(1, p.of)) : 0; };
function telUpdate(set, width) {
  if (!S.telIn) return;
  set('telpct', Math.round(telShare() * 100) + '%');
  width('telbar', telShare());
}

/* ---------- пример для просмотра в браузере: ?phone=on|near|in|got|wall|net|blocked ---------- */
let telDemoState = '';
function telDemo() {
  const q = telDemoState || new URLSearchParams(location.search).get('phone') || 'on';
  if (['wall', 'net', 'blocked', 'error'].includes(q)) return { state: q };
  return { state: 'on', link: 'http://192.168.1.37:8722/kP4xT9wQb2LmR7sVnC3e', near: q === 'on' ? [] : [{ name: 'iPhone', on: q !== 'gone' }] };
}
function telDemoStart() {
  const q = new URLSearchParams(location.search).get('phone');
  if (!q) return;
  telDemoState = q;
  const at = Date.now();
  if (['near', 'in', 'got', 'gone'].includes(q)) {
    S.telNear = [{ name: 'iPhone', on: q !== 'gone' }]; S.tel = { state: 'on', link: 'x', why: '' };
    S.telGot = [
      { kind: 'file', name: 'IMG_4821.HEIC', path: 'C:\\demo\\Saar\\IMG_4821.HEIC', size: 2.4e6, at: at - 60e3 },
      { kind: 'text', text: 'https://www.youtube.com/watch?v=saar', at: at - 300e3 },
      { kind: 'file', name: 'concert tickets.pdf', path: 'C:\\demo\\Saar\\concert tickets.pdf', size: 3.1e5, at: at - 900e3 },
    ];
  }
  if (q === 'in') setTimeout(() => { telProgress({ kind: 'progress', id: 9, name: 'IMG_4822.MOV', got: 61e6, size: 98e6, n: 3, of: 8 }); render(); }, 700);
  if (q === 'got') setTimeout(() => { for (let i = 1; i <= 8; i++) telFile({ id: i, name: `IMG_48${30 + i}.JPG`, path: `C:\\demo\\Saar\\IMG_48${30 + i}.JPG`, size: 2.1e6 + i * 2e5, n: i, of: 8 }); render(); }, 700);
  if (q === 'one') setTimeout(() => { S.telNear = [{ name: 'iPhone', on: true }]; telFile({ id: 1, name: 'IMG_4821.JPG', path: 'C:\\demo\\Saar\\IMG_4821.JPG', size: 2.1e6, n: 1, of: 1 }); render(); }, 700);
  if (q === 'text') setTimeout(() => { S.telNear = [{ name: 'iPhone', on: true }]; telText({ text: 'https://www.youtube.com/watch?v=saar' }); render(); }, 700);
}
