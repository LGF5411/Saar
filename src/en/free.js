// Сделано из src/free.js (lang/build.js) — править там.
/* Раздачи игр (0.32): что сейчас отдают бесплатно и насовсем Epic и Steam.
   Спрашивает сами магазины программа (sys/src/free.rs): раз в 3 часа и сразу, как открывается следующая игра.
   Новая — один раз тихой строкой в капсуле с каплей «Забрать»; дальше ждёт на «Главной» и на странице «Раздачи».
   Забирает игру он сам: Saar только открывает её страницу в магазине. */
const FREE_EVERY = 3 * 3600e3;
const FREE_NAME = { epic: 'Epic', steam: 'Steam' };
let freeBusy = false, freeNextAt = Infinity, freeRetry = 0, freeAskAt = 0, freeTest = false;
// В проверочном запуске раздачи молчат, чтобы не мешать остальным частям (SAAR_FREE_TEST — наоборот, сразу).
const freeMute = () => (isDemo && !!T) || (selftest && !freeTest);

const freeLive = (g) => g.from <= Date.now() && (!g.to || g.to > Date.now());
const freeAll = () => (S.free && S.free.list) || [];
// Открытые сейчас; игра-сюрприз считается, когда магазин сказал, что это. Кончается раньше — стоит выше.
const freeNow = () => freeAll().filter((g) => freeLive(g) && !g.secret).sort((a, b) => (a.to || 9e15) - (b.to || 9e15));
const freeSoon = () => freeAll().filter((g) => g.from > Date.now()).sort((a, b) => a.from - b.from);
const freeWaiting = () => freeNow().filter((g) => !S.freeGot[g.id]);
const freeById = (id) => freeAll().find((g) => g.id === id);

function dayDiff(at) {
  const start = (d) => new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime();
  return Math.round((start(new Date(at)) - start(new Date())) / 864e5);
}
const freeDay = (at) => { const n = dayDiff(at); return n === 0 ? '' : n === 1 ? 'tomorrow' : new Date(at).toLocaleDateString('en-US', { day: 'numeric', month: 'short' }).replace('.', ''); };
const freeTill = (g) => (!g.to ? 'for a short time' : `until ${[freeDay(g.to), clock(new Date(g.to))].filter(Boolean).join(', ')}`);
const freeFrom = (g) => `${freeDay(g.from) || 'today'} at ${clock(new Date(g.from))}`;
const freeLeft = (g) => (g.to && g.to - Date.now() < 864e5 ? `${hm((g.to - Date.now()) / 1000)} left` : '');
// Обложка с сервера магазина; у Epic сразу просим маленькую, а не картинку на весь экран.
const freeImg = (g) => (/^https:\/\/cdn1\.epicgames\.com\//.test(g.image) && !g.image.includes('?') ? g.image + '?h=360&quality=medium&resize=1&w=640' : g.image);
const freeCover = (g) => `<div class="fr-img">${icon('gift', 30)}${g.image ? `<img src="${esc(freeImg(g))}" alt="" loading="lazy" onerror="this.remove()">` : ''}</div>`;

async function loadFree(why) {
  if (freeBusy || (!S.freeOn && why !== 'page')) return;
  freeAskAt = Date.now();
  if (!T) { S.free = { at: Date.now(), list: freeDemo(), errors: {} }; render(); return; }
  freeBusy = true; render();
  const r = await invoke('free_games').catch((e) => ({ list: [], errors: { epic: String(e), steam: String(e) } }));
  freeBusy = false;
  const list = (r && r.list) || [], errors = (r && r.errors) || {};
  // Магазин не ответил — его прошлые раздачи остаются, пока не кончатся (без даты конца — не дольше суток).
  const kept = freeAll().filter((g) => errors[g.store] && (g.to ? g.to > Date.now() : Date.now() - S.free.at < 864e5));
  S.free = { at: Object.keys(errors).length === 2 ? S.free.at : Date.now(), list: [...list, ...kept], errors };
  store.set('free', S.free);
  invoke('note', { text: `free ${why} now=${freeNow().map((g) => g.title).join(' | ') || '-'} soon=${freeSoon().length} errors=${Object.keys(errors).join()}` });
  freePlan();
  render();
}
// Когда спросить снова: через 3 часа или через минуту после начала следующей раздачи. Игра открылась,
// а магазин ещё не назвал её, или не было интернета — переспросить через 5 минут, потом реже.
function freePlan() {
  const next = freeSoon()[0], unsure = Object.keys(S.free.errors || {}).length > 0 || freeAll().some((g) => g.secret && freeLive(g));
  freeRetry = unsure ? Math.min(freeRetry + 1, 6) : 0;
  const wait = unsure ? Math.min(FREE_EVERY, 5 * 60e3 * 2 ** (freeRetry - 1)) : FREE_EVERY;
  freeNextAt = Math.min(Date.now() + wait, next ? next.from + 60e3 : Infinity);
}
// При запуске — через полминуты, если ответу больше трёх часов или раздача с тех пор сменилась.
function freeStart() {
  if (!T) { loadFree('demo'); return; }
  if (freeMute()) return;
  const next = freeAll().find((g) => g.from > S.free.at && g.from <= Date.now());
  const old = freeTest || next || Date.now() - S.free.at > FREE_EVERY;
  if (old) freeNextAt = Date.now() + (freeTest ? 4000 : 30e3); else { freePlan(); freeNextAt = Math.min(freeNextAt, S.free.at + FREE_EVERY); }
}
let freeSlow = 0;
function freeTick() {
  if (!S.freeOn || freeMute()) return;
  if (Date.now() >= freeNextAt) { freeNextAt = Date.now() + FREE_EVERY; loadFree('time'); }
  if (Date.now() - freeSlow > 3000) { freeSlow = Date.now(); freeCheck(); }
}
// Можно ли сейчас сказать: он за компьютером, островок свёрнут и ничем срочным не занят.
function freeQuiet() {
  if (S.mode !== 'compact' || S.toast || S.drop || S.mini.id || holdWhy() || nyHush()) return false;
  if (S.day && (S.day.idle > 120 || S.day.film)) return false;
  if (S.timers.some((t) => t.done)) return false;
  return !S.notices.some((n) => S.current === n.id && (!n.quiet || Date.now() - n.at < 15e3));
}
function freeCheck() {
  if (!S.freeOn || !freeQuiet()) return;
  // В «Работе» раздачи ждут — кроме той, что кончится за два часа и о которой ещё не говорил.
  const calm = !mdSays('free'), fresh = freeWaiting().filter((g) => !S.freeSeen.includes(g.id) && (!calm || (g.to && g.to - Date.now() < 2 * 3600e3)));
  if (fresh.length) {
    S.freeSeen = [...S.freeSeen, ...fresh.map((g) => g.id)].slice(-80); store.set('freeSeen', S.freeSeen);
    // Сказал впервые уже под конец раздачи — второй раз не напоминаю.
    freeLooked(fresh.filter((g) => g.to && g.to - Date.now() < 5 * 3600e3).map((g) => 'last:' + g.id));
    freeSay(fresh, false);
    return;
  }
  // Последние два часа — один раз, и только если он на эту раздачу ещё не смотрел.
  const last = calm ? [] : freeWaiting().filter((g) => g.to && g.to - Date.now() < 2 * 3600e3 && g.to - Date.now() > 10 * 60e3 && !S.freeLook.includes(g.id) && !S.freeLook.includes('last:' + g.id));
  if (last.length) { freeLooked(last.map((g) => 'last:' + g.id)); freeSay(last, true); }
}
function freeSay(games, last) {
  const g = games[0], more = games.length - 1;
  notify('free', 'gift', g.title, '', Math.min(25 * 60e3, g.to ? Math.max(60e3, g.to - Date.now()) : Infinity), true, { game: g.id, more, last });
  petMood = 'wow'; petUntil = Date.now() + 5000; showMood();
  invoke('note', { text: `free shown ${games.map((x) => x.id).join(',')}${last ? ' last' : ''}` });
  const acts = [
    { id: 'get', ic: 'gift', label: `Get it on ${FREE_NAME[g.store]}`, run: () => actions['free-get'](g.id) },
    { id: 'skip', ic: 'x', label: 'Not interested', run: () => actions['free-skip'](g.id) },
  ];
  if (more) acts.splice(1, 0, { id: 'all', ic: 'grid', label: `All giveaways: ${games.length}`, run: () => { go('free'); setMode('open'); } });
  offer('free', acts, null, 9000);
}
function freeLooked(ids) {
  const fresh = ids.filter((id) => !S.freeLook.includes(id));
  if (!fresh.length) return;
  S.freeLook = [...S.freeLook, ...fresh].slice(-80); store.set('freeLook', S.freeLook);
}
function freeGone(id) {
  S.freeGot[id] = Date.now();
  // Помним только недавние: раздачи живут до пары недель.
  Object.keys(S.freeGot).forEach((k) => { if (Date.now() - S.freeGot[k] > 40 * 864e5) delete S.freeGot[k]; });
  store.set('freeGot', S.freeGot);
  const n = S.notices.find((x) => x.key === 'free' && x.game === id);
  if (n) { S.notices = S.notices.filter((x) => x !== n); if (S.current === n.id) S.current = null; }
}

/* ---------- где видно ---------- */
// Строка на «Главной» и в утреннем привете — пока есть что забрать.
function freeRow() {
  const list = S.freeOn ? freeWaiting() : [];
  if (!list.length) return '';
  const g = list[0], more = list.length - 1;
  return `<button class="devrow freerow" data-a="page" data-v="free">${icon('gift', 16)}<span class="grow">Free on ${FREE_NAME[g.store]}: <b>${esc(g.title)}</b>${more ? ` and ${more} more` : ''}</span><small>${freeTill(g)}</small>${icon('chev', 14)}</button>`;
}
// Первая строка страницы «Игра» — всегда: отсюда в «Раздачи» попадают, и когда всё уже забрал.
function freeTop() {
  const row = freeRow();
  if (row) return row;
  const now = freeNow(), next = freeSoon()[0];
  return `<button class="devrow freerow" data-a="page" data-v="free">${icon('gift', 16)}<span class="grow">Game giveaways${now.length ? ` <span>· ${esc(cut(now.map((g) => g.title).join(', '), 48))}</span>` : ''}</span><small>${now.length ? freeTill(now[0]) : next ? `next one ${freeFrom(next)}` : 'nothing now'}</small>${icon('chev', 14)}</button>`;
}
function freeCard(g, big) {
  const got = S.freeGot[g.id], left = freeLeft(g);
  return `<div class="fr-card ${big ? 'big' : ''} ${got ? 'got' : ''}">
      ${freeCover(g)}
      <div class="fr-info">
        <div class="fr-store">${FREE_NAME[g.store]}${g.was ? `<s>${esc(g.was)}</s>` : ''}</div>
        <div class="title">${esc(g.title)}</div>
        <div class="sub">${icon('clock', 13)}${freeTill(g)}${left ? `<span class="fr-left"><span class="dot"></span>${left}</span>` : ''}</div>
        <div class="buttons">
          <button class="cap ${got ? '' : 'fill'} grow" data-a="free-get" data-v="${esc(g.id)}">${icon(got ? 'open' : 'gift', 16)}${got ? 'Open again' : 'Get it'}</button>
          ${g.app ? `<button class="tab" data-a="free-web" data-v="${esc(g.id)}" title="Open in browser" aria-label="Open in browser">${icon('globe', 18)}</button>` : ''}
          ${got ? '' : `<button class="tab" data-a="free-skip" data-v="${esc(g.id)}" title="I have it or don't need it — don't show it again" aria-label="Not interested">${icon('x', 18)}</button>`}
        </div>
      </div>
    </div>`;
}
function pageFree() {
  const now = freeNow().slice(0, 6), soon = freeSoon().slice(0, 3), errors = Object.keys((S.free && S.free.errors) || {});
  if (S.mode === 'open') freeLooked(now.map((g) => g.id));
  const main = now.length
    ? `<div class="fr-list n${Math.min(now.length, 3)}">${now.map((g) => freeCard(g, now.length === 1)).join('')}</div>`
    : `<div class="row"><div class="art">${icon('gift', 26)}</div><div class="grow"><div class="title">${freeBusy && !S.free.at ? 'Asking Epic and Steam…' : errors.length === 2 ? 'The stores don\'t answer' : 'Nothing is being given away now'}</div><div class="sub wrap">${errors.length === 2 ? 'Check the internet: I\'ll ask again by myself in a few minutes' : 'When a new giveaway opens, I\'ll say so quietly in the island'}</div></div></div>`;
  const next = soon.length
    ? `<div class="sect">${icon('clock', 13)}Next</div>${soon.map((g) => `<div class="fr-next"><div class="fr-mini">${freeCover(g)}</div><span class="grow"><b>${g.secret ? 'Mystery game' : esc(g.title)}</b><small>${FREE_NAME[g.store]} opens ${freeFrom(g)}</small></span><span class="hint">${icon('bell', 13)}I'll tell you</span></div>`).join('')}`
    : '';
  const bad = errors.length === 1 ? ` · ${FREE_NAME[errors[0]]} didn't answer` : '';
  const at = S.free.at ? `asked at ${clock(new Date(S.free.at))}${bad}` : '';
  return `${main}${next}
    <div class="buttons"><span class="hint grow">${icon('info', 13)}Once you get it, the game is yours for good${at ? ' · ' + at : ''}</span>
      <button class="cap small" data-a="free-refresh" ${freeBusy ? 'disabled' : ''}>${icon('restart', 14)}${freeBusy ? 'Asking…' : 'Refresh'}</button></div>`;
}

/* ---------- пример для просмотра в браузере ---------- */
function freeDemo() {
  const at = (h) => Date.now() + h * 3600e3;
  const pic = (a, b, t) => 'data:image/svg+xml,' + encodeURIComponent(`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 640 360"><defs><linearGradient id="g" x1="0" y1="0" x2="1" y2="1"><stop stop-color="${a}"/><stop offset="1" stop-color="${b}"/></linearGradient></defs><rect width="640" height="360" fill="url(#g)"/><circle cx="470" cy="120" r="90" fill="#fff" opacity=".12"/><path d="M0 300l130-90 110 60 150-120 250 150v60H0z" fill="#000" opacity=".28"/><text x="40" y="320" font-family="Segoe UI,sans-serif" font-size="44" font-weight="700" fill="#fff">${t}</text></svg>`);
  const q = new URLSearchParams(location.search).get('free');
  const list = [
    { store: 'epic', id: 'epic:demo1', title: 'Demonic Mahjong', url: 'https://store.epicgames.com/free-games', app: '', image: pic('#3b1d4e', '#b2453f', 'Demonic Mahjong'), from: at(-14), to: at(9.5), was: '', secret: false },
    { store: 'steam', id: 'steam:demo2', title: 'A long game title that doesn\'t fit on one line', url: 'https://store.steampowered.com/', app: 'steam://store/1', image: pic('#123a5a', '#2f9e8f', 'Steam'), from: 0, to: at(52), was: '9,99€', secret: false },
    { store: 'steam', id: 'steam:demo3', title: 'Third One', url: 'https://store.steampowered.com/', app: 'steam://store/2', image: '', from: 0, to: 0, was: '4,99€', secret: false },
    { store: 'epic', id: 'epic:demo4', title: 'Mystery Game 7', url: 'https://store.epicgames.com/free-games', app: '', image: pic('#23262f', '#4b5262', '?'), from: at(9.5), to: at(33.5), was: '', secret: true },
  ];
  return q === '0' ? [] : q === '3' ? list : [list[0], list[3]];
}
