// Сделано из src/cs.js (lang/build.js) — править там.
/* Матчи CS2 (0.46): игра сама рассказывает Saar счёт и начало раундов — это её собственный способ (Game State Integration), в неё
   ничего не внедряется. Приём и подсчёт — src-tauri/src/cs.rs. Здесь — островок: игра свёрнута — в капсуле счёт, начинается раунд —
   зову, и страница «Матчи CS2». Матчи лежат только на этом ПК. */
const CS_LAST = 20;              // по стольким матчам сводка
const CS_NONE = { found: false, on: false, restart: false, play: { on: false }, matches: [] };

// Имя карты: de_mirage → Mirage, карта из мастерской — без её номера.
function csMap(id) {
  const name = String(id || '').split('/').pop().replace(/^(?:de|cs|ar|gd|aim|awp|fy)_/, '').replace(/_/g, ' ');
  return name === 'dust2' ? 'Dust II' : name ? name[0].toUpperCase() + name.slice(1) : 'CS2';
}
const csScore = (m) => `${m.own}:${m.foe}`;
const csSign = (m) => Math.sign(m.own - m.foe);
const csWord = (m) => ['loss', 'draw', 'win'][csSign(m) + 1];
const csRound = (p) => p.m.own + p.m.foe + 1;
const csKd = (kills, deaths) => (kills / Math.max(1, deaths)).toFixed(2);
const csNum = (n) => n.toFixed(1);
// Идёт матч, а перед глазами не игра.
const csAway = () => S.cs.play.on && !S.cs.play.front;
const csShown = () => S.cs.found || S.cs.on || S.cs.matches.length > 0;
function csStep(p) {
  return p.stage === 'warmup' ? 'warm-up' : p.stage === 'break' ? 'break'
    : p.step === 'over' ? 'round over' : p.step ? `round ${csRound(p)}` : 'match on';
}

function csLoad() {
  return invoke('cs_state').then((s) => { if (s && s.play) { S.cs = s; render(); } }).catch(() => {});
}

/* ---------- матч идёт ---------- */
function csEvent(p) {
  const was = S.cs.play, now = p.play, events = p.events || [];
  S.cs = { ...S.cs, on: true, restart: false, play: now };
  if (now.step === 'freeze' && was.step !== 'freeze') S.csFroze = Date.now();
  if (now.front || (was.on && !now.on)) csHush();      // вернулся в игру или матч кончился — прежний зов ни к чему
  else if (now.on && (was.front || !was.on)) { if (S.mode !== 'open') S.current = 'cs'; flow(1200); }      // игру свернули — счёт впереди
  if (events.includes('done')) csLoad();      // матч уже в истории
  const what = ['done', 'round', 'map'].find((e) => events.includes(e));
  if (what) csCall(what); else if (events.includes('go')) csGo();
  render();
}
// Что сказать, когда зову: главное и подробность.
const CS_CALL = {
  round: (p) => [`Round ${csRound(p)} is starting`, csScore(p.m)],
  map: (p) => [`${csMap(p.m.map)} is loaded`, csStep(p)],
  done: (p) => [`Match over ${csScore(p.m)}`, csWord(p.m)],
};
// Игра свёрнута, а там что-то началось. Ради этого её и подключали: спрятанный островок показывается и прячется снова, поверх фильма
// на весь экран — тоже. В другой игре молчу.
function csCall(what) {
  const p = S.cs.play;
  if (!S.csCallOn || p.front || S.game) return;
  const [text, side] = CS_CALL[what](p), ms = what === 'round' ? Math.max(8, p.freeze || 15) * 1000 : 9000;
  invoke('note', { text: `cs call ${what} mode=${S.mode} unseen=${!!S.unseen}` });
  if (S.csSound) chime();
  if (S.mode === 'open') { S.csFoot = { text, side, until: Date.now() + ms }; return; }
  if (S.unseen) { S.csPeek = true; invoke('peek', { on: true }); }
  if (S.mode === 'hidden') { S.csHid = true; setMode('compact'); }
  dropOff(); S.toast = null;
  offer('cs', [{ id: 'cs', text: 'Open', label: 'Back to CS2', run: csOpen }], { ic: 'target', kind: 'cs', html: `${text} <span>· ${side}</span>`, w: 330 }, ms)
    || talkSay('target', `${text} · ${side}`, 5000);
}
// Раунд пошёл, а игра всё ещё свёрнута: кнопка ждёт ещё немного.
function csGo() {
  const until = Date.now() + 5000, text = `Round ${csRound(S.cs.play)} is on`;
  if (S.csFoot) S.csFoot = { ...S.csFoot, text, until };
  if (!S.drop || S.drop.key !== 'cs') return;
  S.drop.until = until;
  if (S.toast && S.toast.drop === 'cs') Object.assign(S.toast, { until, html: `${text} <span>· ${csScore(S.cs.play.m)}</span>` });
}
function csHush() {
  S.csFoot = null;
  if (S.drop && S.drop.key === 'cs') dropOff();
}
function csOpen() {
  csHush();
  if (S.mode === 'open') setMode('compact');
  invoke('cs_open').then((ok) => { if (!ok) talkSay('target', 'Couldn\'t find the CS2 window', 4000); });
}
// Позвал и договорил — снова спрятаться, если до этого островка не было видно.
function csTick() {
  if (S.csFoot && Date.now() > S.csFoot.until) S.csFoot = null;
  if (!(S.csPeek || S.csHid) || S.mode === 'open' || S.toast || S.drop) return;
  if (S.csPeek) invoke('peek', { on: false });
  if (S.csHid && S.mode === 'compact') setMode('hidden');
  S.csPeek = S.csHid = false;
}
const csCapsule = (p = S.cs.play) => [icon('target'), `${csMap(p.m.map)} <span>· ${csStep(p)}</span>`, `<b>${csScore(p.m)}</b>`];
// Сколько закупки прошло: по этому кольцу видно, успеваешь ли.
const csShare = (p = S.cs.play) => (p.step === 'freeze' && p.stage === 'live' ? clamp((Date.now() - S.csFroze) / 1000 / (p.freeze || 15)) : 0);
// Раскрыта другая страница: зов — строкой внизу карточки.
function csFoot(page) {
  const f = S.csFoot;
  if (!f || page === 'cs' || (page === 'act' && (topOf() || {}).kind === 'cs')) return '';
  return `<span class="grow tk-foot">${icon('target', 15)}<span>${f.text} · ${f.side}</span><button class="cap small" data-a="cs-open">Open</button></span>`;
}

/* ---------- страница «Матчи CS2» ---------- */
function pageCs() {
  const c = S.cs;
  if (!c.on) return csJoin() + (c.matches.length ? csPast() : '');
  return csNow() + csPast() + csSets();
}
// Ещё не подключено: что это даст и чего не будет.
function csJoin() {
  const c = S.cs, bad = { game: 'Couldn\'t find the game\'s folder. Is it installed through Steam on this PC?', port: 'Other programs are using these addresses on this PC. Restart the PC and try again' }[S.csErr] || S.csErr;
  const fact = (ic, name, text) => `<div class="set">${icon(ic, 18)}<span class="grow">${name}<small>${text}</small></span></div>`;
  return `<div class="row"><div class="art">${icon('target', 26)}</div><div class="grow"><div class="title">CS2 matches</div><div class="sub wrap">${c.found ? 'The game can report the score and round starts by itself, you only need to allow it' : 'I couldn\'t find CS2 on this PC. Install it through Steam, and a Connect button appears here'}</div></div></div>
    <div class="cs-facts">${fact('bell', 'A call when the round starts', 'Alt-Tab out, and I\'ll say when the next buy time starts, with an Open button')}
    ${fact('trophy', 'Your matches, remembered', 'score, rounds, kills and deaths, best map; kept only on this PC')}
    ${fact('lock', 'The game stays untouched', 'this is Valve\'s own way: one text file appears in the CS2 settings folder')}</div>
    ${bad ? `<div class="hint pad bad">${icon('info', 13)}${esc(bad)}</div>` : ''}
    <div class="buttons">${c.found ? `<button class="cap fill grow" data-a="cs-on" ${S.csBusy ? 'disabled' : ''}>${icon('check', 16)}${S.csBusy ? 'Connecting…' : 'Connect CS2'}</button>` : `<button class="cap grow" data-a="cs-look">${icon('restart', 16)}Look again</button>`}</div>
    <div class="hint pad">${icon('info', 13)}CS2 doesn't report damage or headshots to anyone, so they won't be here</div>`;
}
function csNow() {
  const c = S.cs, p = c.play, m = p.m;
  if (!p.on) {
    return `<div class="row"><div class="art">${icon('target', 26)}</div><div class="grow"><div class="title">${c.restart ? 'Restart CS2' : 'Waiting for a match'}</div><div class="sub wrap">${c.restart ? 'It only learns about Saar when it starts' : 'Start CS2: the score and round starts come by themselves'}</div></div></div>`;
  }
  return `<div class="row"><div class="art">${icon('target', 26)}</div>
      <div class="grow"><div class="title">${csMap(m.map)} · ${csStep(p)}</div><div class="sub">${csOwn(m)}</div></div>
      <div class="cs-big">${csScore(m)}</div>
      ${p.front ? '' : `<button class="cap small fill" data-a="cs-open">Open CS2</button>`}</div>
    ${csRounds(m)}`;
}
const csOwn = (m) => `${m.kills} ${plural(m.kills, ['kill', 'kills', 'kills'])}<span class="dot"></span>${m.deaths} ${plural(m.deaths, ['death', 'deaths', 'deaths'])}<span class="dot"></span>${m.assists} ${plural(m.assists, ['assist', 'assists', 'assists'])}`;
// Раунды по порядку: выигранный — вверх, проигранный — вниз. Просвет — где меняются стороны (если Saar видел матч с начала).
function csRounds(m) {
  const all = [...(m.rounds || '')], half = m.mode === 'scrimcomp2v2' ? 8 : 12;
  if (!all.length) return '';
  const whole = all.length === m.own + m.foe, turn = (i) => whole && i && (i <= half * 2 ? i % half === 0 : (i - half * 2) % 3 === 0);
  return `<div class="cs-rounds" role="img" aria-label="Rounds: ${m.own} won, ${m.foe} lost">${all.map((r, i) => `<i class="${r === '+' ? 'won' : 'lost'}${turn(i) ? ' turn' : ''}" title="Round ${i + 1}"></i>`).join('')}</div>`;
}
// Сыгранное: сводка по последним двадцати, столбик на матч (нажал — он ниже подробно).
function csPast() {
  const all = [...S.cs.matches].reverse();
  if (!all.length) return `<div class="hint pad">${icon('info', 13)}Finished matches will appear here: Competitive, Premier and Wingman</div>`;
  const last = all.slice(0, CS_LAST), n = last.length, sum = (key) => last.reduce((v, m) => v + m[key], 0), won = last.filter((m) => csSign(m) > 0).length;
  const cur = all.find((m) => m.at === S.csCur) || all[0], best = csBest(last);
  const tile = (i, name, big, sub) => `<div class="tile still"><div class="t-top">${icon(i, 22)}<span class="t-mid">${big}</span></div><div class="t-name">${name}</div><div class="t-sub">${sub}</div></div>`;
  const bar = (m) => `<button class="cs-bar ${['lost', 'even', 'won'][csSign(m) + 1]} ${m === cur ? 'on' : ''}" data-a="cs-pick" data-v="${m.at}" aria-label="${csMap(m.map)} ${csScore(m)}, ${csWord(m)}" title="${csMap(m.map)} ${csScore(m)}"><i style="--h:${(0.24 + 0.76 * Math.min(1, Math.abs(m.own - m.foe) / 10)).toFixed(2)}"></i></button>`;
  return `
    <div class="sect">${icon('trophy', 13)}${n === 1 ? 'Last match' : `Last ${n} ${plural(n, ['match', 'matches', 'matches'])}`}<span class="grow"></span><span>${won} ${plural(won, ['win', 'wins', 'wins'])}${n >= 5 ? ` · ${Math.round(won / n * 100)}%` : ''}</span></div>
    ${n > 1 ? `<div class="cs-bars">${[...last].reverse().map(bar).join('')}</div>` : ''}
    <div class="cs-one"><div class="row"><div class="grow"><div class="title">${csMap(cur.map)} ${csScore(cur)}, ${csWord(cur)}</div><div class="sub">${csOwn(cur)}</div></div>
      <div class="cs-when">${playDay(cur.at)}, ${clock(new Date(cur.at))}<br>${hm(cur.secs)}</div>
      <button class="cap small claude" data-a="cs-ask" title="Put the match into the Claude chat, sending is up to you">${bugIcon(15)}Ask Claude</button></div>${csRounds(cur)}</div>
    <div class="tiles three">
      ${tile('target', 'Kills per death', csKd(sum('kills'), sum('deaths')), n > 1 ? `over ${n} ${plural(n, ['match', 'matches', 'matches'])}` : 'in this match')}
      ${tile('chart', 'Kills per match', csNum(sum('kills') / n), `on average, ${csNum(sum('deaths') / n)} deaths`)}
      ${best ? tile('trophy', 'Best map', csMap(best.map), `${best.won} of ${best.n} ${plural(best.n, ['matches', 'matches', 'matches'])}`) : tile('trophy', 'Best map', '—', 'needs three matches on one')}
    </div>`;
}
// Карта, где выигрываешь чаще: хотя бы три матча на ней.
function csBest(list) {
  const maps = new Map();
  for (const m of list) { const x = maps.get(m.map) || { map: m.map, n: 0, won: 0 }; x.n++; x.won += csSign(m) > 0; maps.set(m.map, x); }
  return [...maps.values()].filter((x) => x.n >= 3 && x.won).sort((a, b) => b.won / b.n - a.won / a.n || b.n - a.n)[0] || null;
}
function csSets() {
  const sw = (a, on, label) => `<button class="switch ${on ? 'on' : ''}" data-a="${a}" role="switch" aria-checked="${on}" aria-label="${label}"><i></i></button>`;
  return `<div class="sect">${icon('sliders', 13)}Settings</div>
    <div class="set">${icon('bell', 18)}<span class="grow">Call me when the game is minimized<small>round starting, map loaded, match over; a hidden island shows itself</small></span>${sw('cs-call', S.csCallOn, 'Call when the round starts')}</div>
    ${S.csCallOn ? `<div class="set">${icon('volume', 18)}<span class="grow">With sound<small>two soft notes</small></span>${sw('cs-sound', S.csSound, 'Call with sound')}</div>` : ''}
    <div class="buttons"><button class="cap grow" data-a="cs-off">${icon('x', 16)}${S.confirm === 'cs-off' ? 'Remove the file from the game?' : 'Disconnect CS2'}</button>${S.cs.matches.length ? `<button class="cap grow" data-a="cs-clear">${icon('trash', 16)}${S.confirm === 'cs-clear' ? 'Erase all matches?' : 'Erase matches'}</button>` : ''}</div>`;
}

/* ---------- в других местах ---------- */
// «Игра» → строка под «Проверкой ПК».
function csRow() {
  const c = S.cs, last = c.matches[c.matches.length - 1];
  return csShown() ? `<button class="devrow" data-a="page" data-v="cs">${icon('target', 16)}<span class="grow">CS2 matches</span><small>${c.play.on ? `${csMap(c.play.m.map)} ${csScore(c.play.m)}` : last ? `${csMap(last.map)} ${csScore(last)}` : c.on ? 'waiting for a match' : 'connect'}</small>${icon('chev', 14)}</button>` : '';
}
// «Разбор игры» CS2: каким был матч, а не подключена — здесь об этом и сказать.
function csPlayed(p) {
  if (!/^cs2\.exe$/i.test(p.exe) || !csShown()) return '';
  const m = [...S.cs.matches].reverse().find((x) => x.at <= p.at && x.at > p.at - (p.mins + 10) * 60e3);
  if (!m && S.cs.on) return '';
  return `<button class="devrow" data-a="page" data-v="cs">${icon('target', 16)}<span class="grow">${m ? `${csMap(m.map)} ${csScore(m)}, ${csWord(m)} <span>· ${m.kills} ${plural(m.kills, ['kill', 'kills', 'kills'])}</span>` : 'I can also remember match scores and call you when a round starts'}</span>${icon('chev', 14)}</button>`;
}
// Плитка «Игры» на «Главной».
function mdCs() {
  const c = S.cs, p = c.play, last = c.matches[c.matches.length - 1], ten = c.matches.slice(-10), won = ten.filter((m) => csSign(m) > 0).length;
  if (p.on) return mdTile(['page', 'cs'], 'target', csMap(p.m.map), csScore(p.m), csStep(p));
  if (last) return mdTile(['page', 'cs'], 'target', 'CS2 matches', `${csMap(last.map)} ${csScore(last)}`, ten.length > 1 ? `${won} of ${ten.length} won` : csWord(last));
  return mdTile(['page', 'cs'], 'target', 'CS2 matches', !c.on ? 'Connect' : c.restart ? 'Restart CS2' : 'Waiting for a match', c.on ? 'the score comes by itself' : 'score and round calls');
}
// «матчи», «матчи cs2», «история матчей».
const csQuick = (t) => (csShown() && /^(?:(?:история\s+|історія\s+)?матч(?:и|ей|і|ів)(?:\s+(?:cs|кс)\s?2?)?|(?:cs|кс)\s?2?\s+матчи|(?:cs2?\s+)?match(?:es|\s+history))$/i.test(t)
  ? { kind: 'cs', ic: 'target', text: 'CS2 matches: score, rounds, best map', hint: 'Enter — open' } : null);
// Что уйдёт в чат: только цифры матча.
const csAsk = (m) => tellClaude(`Review my CS2 match. Map ${csMap(m.map)}, score ${csScore(m)} (${csWord(m)}), ${hm(m.secs)}. Kills ${m.kills}, deaths ${m.deaths}, assists ${m.assists}, round MVP ${m.mvps} ${plural(m.mvps, ['times', 'times', 'times'])}.${m.rounds ? ` Rounds in order (+ won, - lost): ${m.rounds}.` : ''} What do these numbers show, and what should I work on?`);

// Второе нажатие подтверждает: через четыре секунды вопрос пропадает.
function csSure(key, run) {
  if (S.confirm === key) { S.confirm = null; run(); return; }
  S.confirm = key; render();
  setTimeout(() => { if (S.confirm === key) { S.confirm = null; render(); } }, 4000);
}
const CS_ACTS = {
  'cs-on': () => {
    S.csBusy = true; S.csErr = ''; render();
    invoke('cs_connect').then((bad) => { S.csErr = bad || ''; if (!bad) used('cs'); }).catch((e) => { S.csErr = String(e); }).then(() => { S.csBusy = false; csLoad(); render(); });
  },
  'cs-look': () => { S.csErr = ''; csLoad(); },
  // Кнопка внизу длинной страницы, а «Подключить» — вверху: вернуть туда.
  'cs-off': () => csSure('cs-off', () => invoke('cs_off').then(csLoad).then(() => { const body = card.querySelector('.body'); if (body) body.scrollTop = 0; })),
  'cs-clear': () => csSure('cs-clear', () => invoke('cs_forget').then(csLoad)),
  'cs-open': () => csOpen(),
  'cs-pick': (v) => { S.csCur = Number(v); render(); },
  'cs-ask': () => { const all = S.cs.matches, m = all.find((x) => x.at === S.csCur) || all[all.length - 1]; if (m) csAsk(m); },
  'cs-call': () => { S.csCallOn = !S.csCallOn; store.set('csCall', S.csCallOn); render(); },
  'cs-sound': () => { S.csSound = !S.csSound; store.set('csSound', S.csSound); if (S.csSound) chime(); render(); },
};
const csSig = () => [JSON.stringify(S.cs.play), S.cs.found, S.cs.on, S.cs.restart, S.cs.matches.length, S.csCur, S.csCallOn, S.csSound, S.csErr, S.csBusy, S.csFoot && S.csFoot.text];
