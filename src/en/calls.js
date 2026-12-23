// Сделано из src/calls.js (lang/build.js) — править там.
/* Claude зовёт сам (0.42): ответил или ждёт — жучок машет, рядом первые слова и «Открыть»; проверять чат незачем.
   Откуда известно: программа Claude говорит об этом уведомлением Windows (toast_loop в lib.rs; из всех уведомлений берём только её),
   а за окном Claude в самом островке Saar присматривает, пока оно закрыто (calls.rs). Слова живут только в памяти.
   Включает человек сам; в игре, на записи, в фокусе и на созвоне зов ждёт, как и сообщения. */
const CALL_DROP = 12e3;      // столько рядом держится «Открыть»
const CALLS_MAX = 12;

const callName = (c) => (c.title && !/^claude$/i.test(c.title) ? c.title : c.asks ? 'Claude is asking' : 'Claude replied');
const callText = (c) => (c.asks ? c.body || 'waiting for your permission' : c.body || 'the reply is ready');
const callFrom = (c) => (c.from === 'mini' ? 'Claude window in the island' : 'Claude app');
// Первые слова видны целиком, пока зов свежий; потом капсула становится обычной ширины, а у жучка остаётся точка.
const callFresh = () => { const n = S.notices.find((x) => x.id === S.current); return !!n && n.key === 'claude' && Date.now() - n.at < CALL_DROP; };
const callsN = (n) => `${n} ${plural(n, ['times', 'times', 'times'])}`;
const callsHas = (from) => S.calls.some((c) => c.from === from);

function callIn(c) {
  // У своего окна зов один — последний; у программы Claude каждый разговор зовёт сам за себя.
  S.calls = [c, ...S.calls.filter((x) => x.id !== c.id)].slice(0, CALLS_MAX);
  used('calls');
  const why = holdWhy();
  invoke('note', { text: `claude call from=${c.from} n=${S.calls.length} asks=${!!c.asks} words=${c.body.length}${why ? ` held=${why}` : ''}` });
  if (why) { S.callsHeld++; return render(); }
  callShow();
}
function callShow(held) {
  petMood = 'hello'; petUntil = Date.now() + 9000; showMood();
  const c = S.calls[0];
  notify('claude', 'chat', callName(c), callText(c), 30 * 60e3, true, held ? { held } : null);
  offer('claude', [{ id: 'open', text: 'Open', label: 'Open Claude', run: () => callOpen() }], null, CALL_DROP);
  setTimeout(() => layout(), CALL_DROP + 200);
}
// Кончилась игра, запись, фокус или созвон: что пришло за это время — одним зовом.
function callsHoldEnd(why) {
  const n = Math.min(S.callsHeld, S.calls.length);
  S.callsHeld = 0;
  if (n) callShow(n > 1 ? `Claude called ${callsN(n)} ${HOLD_TEXT[why] || ''}`.trim() : '');
}
// Прочитано: открыл программу, окно, убрал уведомление или нажал «Прочитано».
function callsSeen(gone) {
  const left = S.calls.filter((c) => !gone(c));
  if (left.length === S.calls.length) return;
  S.calls = left;
  if (!left.length) { S.notices = S.notices.filter((n) => n.key !== 'claude'); if (S.drop && S.drop.key === 'claude') dropOff(); }
  invoke('note', { text: `claude seen left=${left.length}` });
  render();
}
function callOpen(id) {
  const c = S.calls.find((x) => String(x.id) === String(id)) || S.calls[0];
  if (!c) return;
  invoke('note', { text: `claude open from=${c.from}` });
  if (c.from !== 'mini') invoke('toast_open', { aumid: c.aumid });
  else if (S.mini.id !== 'claude') openMini(CLAUDE);
  callsSeen((x) => x.from === c.from);
  setMode('compact');
}

// Окно Claude, пока оно закрыто, дописало ответ или спросило разрешения.
function callDone(c) {
  if (S.callsOn && S.mini.id !== 'claude') callIn({ id: 'mini', from: 'mini', title: c.title || '', body: c.body || '', asks: !!c.asks, at: Date.now() });
}
// Закрыл окно, а Claude ещё пишет — самое время предложить: позвать, когда допишет? Не больше двух раз и не дважды за день.
function callOffer() {
  const asked = store.get('callsAsked', []);
  if (S.callsOn || asked.length >= 2 || asked.includes(dayKey())) return;
  const acts = [{ id: 'call', text: 'Call me', label: 'Call me when Claude replies', run: () => { callsEnable(true); toast('check', 'I\'ll call you', 'when Claude replies'); } }];
  if (offer('claude-ask', acts, { ic: 'chat', html: 'Claude is still writing' }, 8000)) store.set('callsAsked', [...asked, dayKey()]);
}

/* ---------- включить ---------- */
// Сообщения мессенджеров и зов Claude Windows отдаёт одним списком: что из него брать, Saar говорит одной командой.
function toastsEnable() {
  return invoke('toasts_enable', { on: S.msgOn, claude: S.callsOn }).then((a) => {
    S.msgAccess = a || '';
    invoke('note', { text: `msg enable on=${S.msgOn} claude=${S.callsOn} access=${S.msgAccess}` });
    render();
  }).catch(() => {});
}
function callsEnable(on) {
  S.callsOn = on; store.set('callsOn', on);
  if (!on) { S.callsHeld = 0; callsSeen(() => true); }
  toastsEnable(); render();
}
// Есть ли здесь Claude: его программа бывала впереди в последние дни.
const claudeHere = () => [S.day, ...(S.days || [])].some((d) => d && Object.keys(d.apps || {}).some((name) => /^claude$/i.test(name)));
function callsSub() {
  const a = S.msgAccess || '';
  if (!S.callsOn) return 'when it replies or needs you, your buddy waves, with the first words and “Open” beside it';
  if (a === 'allowed') return 'on · the only Windows notifications I read are Claude\'s · in a game or on a call I wait';
  if (a === 'denied') return 'I hear the Claude window here, but not the app: Windows blocks notifications · allow it in Settings';
  if (a === 'unspecified') return 'Windows is asking for permission — answer in its window';
  if (a.startsWith('error')) return 'I hear the Claude window here, but this Windows doesn\'t share app notifications (' + a.replace('error ', '') + ')';
  return 'turning on…';
}
const callsSet = () => `<div class="set">${bugIcon(20, 'hello')}<span class="grow">Claude calls you<small>${esc(callsSub())}</small></span>${S.callsOn && S.msgAccess === 'denied' ? `<button class="cap small" data-a="msg-settings">${icon('gear', 14)}Settings</button>` : ''}<button class="switch ${S.callsOn ? 'on' : ''}" data-a="calls-on" role="switch" aria-checked="${S.callsOn}" aria-label="Claude calls you"><i></i></button></div>`;

/* ---------- капсула и карточка ---------- */
function callCapsule(n) {
  const c = S.calls[0] || { title: '', body: '' }, more = S.calls.length - 1;
  return [icon('chat'), n.held ? esc(n.held) : `<b class="c-who">${esc(callName(c))}</b> <span>· ${esc(callText(c).split('\n')[0])}</span>`, !n.held && more > 0 ? `<b class="c-more">+${more}</b>` : ''];
}
function pageCalls() {
  const c = S.calls[0]; if (!c) return pageHome();
  const more = S.calls.slice(1, 4).map((x) => `<button class="msg" data-a="call-open" data-v="${esc(x.id)}">
      <span class="mono">${bugIcon(18)}</span><span class="grow"><b>${esc(callName(x))}</b><small>${callFrom(x)} · ${msgAgo(x.at)}</small><span class="msg-text">${esc(callText(x))}</span></span>
      ${icon('chev', 14)}</button>`).join('');
  return `
    <div class="row call-row">
      <div class="art bug-art mine">${bugIcon(40, c.asks ? 'curious' : 'hello')}</div>
      <div class="grow"><div class="title">${esc(callName(c))}</div><div class="call-text">${esc(callText(c))}</div><div class="call-from">${callFrom(c)} · ${msgAgo(c.at)}</div></div>
    </div>
    ${more ? `<div class="msgs">${more}</div>` : ''}
    <div class="buttons">
      <button class="cap claude grow" data-a="call-open" data-v="${esc(c.id)}">${icon('chat', 16)}Open Claude</button>
      <button class="cap" data-a="call-read">${icon('check', 16)}Mark as read</button>
      <button class="tab" data-a="page" data-v="settings" aria-label="Set up calls" title="Set up calls">${icon('gear')}</button>
    </div>`;
}
const callsSig = () => [S.callsOn, S.calls.map((c) => c.id + c.at), S.calls.length && S.mode === 'open' && Math.floor(Date.now() / 60e3)];
