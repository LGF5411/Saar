// Сделано из src/news.js (lang/build.js) — править там.
/* «Что нового» (0.47). Обновляют не каждую версию, поэтому Saar показывает сразу всё, что появилось с прошлой, и каждую новинку можно
   тут же открыть. Говорит тихо и один раз; потом это в «Настройках», рядом с версией, или словом «новое» в строке.
   Вышла версия с новой функцией — первой строкой в NEWS (без неё не пройдёт tests/news.js); исправлениям вроде 0.47.1 строка не нужна. */
const NEWS_MAX = 6, NEWS_SHOWS = 3;      // сколько новинок помещается без прокрутки; сколько запусков напоминать, пока не открыли
const NEWS = [
  { v: '0.49', id: 'gist', pic: () => icon('gist', 24), color: 'timer', name: 'Video notes', text: 'I listen to the lecture and write it down, then you ask Claude for the main points', run: () => go('gist') },
  { v: '0.48', id: 'reply', pic: () => icon('translate', 24), color: 'system', name: 'Reply in English', text: 'You speak Russian, and your Discord or Steam chat gets English', run: () => replyFirst() },
  { v: '0.47', id: 'ask', pic: () => bugIcon(27, 'listen'), color: 'claude', name: 'Ask out loud', text: 'Hold your buddy and talk. Let go, and the question is already in the Claude chat', run: () => { S.talkWant = 'ask'; go('talk'); } },
  { v: '0.46', id: 'cs', pic: () => icon('target', 24), color: 'alarm', name: 'CS2 matches', text: 'The score in the capsule, your match history and a call when the game is minimized and a round starts', run: () => go('cs') },
  { v: '0.45', id: 'hear', pic: () => icon('subs', 24), color: 'system', name: 'Captions by ear', text: 'A video, a stream or a call, and what they say is written at the bottom of the screen', run: () => go('subs') },
  { v: '0.44', id: 'talk', pic: () => icon('mic', 24), color: 'timer', name: 'Dictation', text: 'Hold the keys and talk: the words are typed where your cursor is', run: () => go('talk') },
  { v: '0.43', id: 'modes', pic: () => icon(MODES[S.md.id].ic, 24), color: 'media-base', name: 'Modes', text: 'Work, play and rest each have their own Home, and the rest stays out of the way', run: () => go('home') },
  { v: '0.42', id: 'calls', pic: () => bugIcon(27, 'hello'), color: 'claude', name: 'Claude calls you', text: 'It answered or it\'s waiting for you, and your buddy tells you', run: () => go('settings') },
];
const newsNum = (v) => { const [big, small] = String(v).split('.'); return big * 1000 + Number(small || 0); };
// Что появилось с версии was. Версию запоминает только 0.47: раньше этого не было, и тогда знакомое — то, чем уже пользовались.
const newsSince = (was) => NEWS.filter((x) => (was ? newsNum(x.v) > newsNum(was) : !S.used[x.id])).slice(0, NEWS_MAX);
const newsSeen = () => { store.set('ver', S.version); store.set('newsShows', 0); };

// При запуске: версия сменилась — рассказать. Новому человеку рассказывает знакомство.
function newsStart(first, test) {
  if (!S.version || isDemo || (selftest && !test)) return;
  const was = test || store.get('ver', null), same = was && newsNum(was) >= newsNum(S.version);
  const ids = first || S.intro || same ? [] : newsSince(was).map((x) => x.id);
  if (!ids.length || store.get('newsShows', 0) >= NEWS_SHOWS) { newsSeen(); return; }
  newsSoon(ids, 3000, Date.now());
}
// Не поверх игры, записи и утреннего привета: сначала его, а он ждёт погоду до 12 секунд.
function newsSoon(ids, ms, from) {
  setTimeout(() => {
    const hello = S.notices.find((n) => n.key === 'hello'), greets = S.helloOn && (S.helloShown || store.get('helloDay', '') !== dayKey());
    if (S.game || S.rec || S.unseen || S.mode === 'open' || (greets && Date.now() - (hello ? hello.at : from) < (hello ? 15e3 : 20e3))) { newsSoon(ids, 4000, from); return; }
    store.set('newsShows', store.get('newsShows', 0) + 1);
    store.set('hintDay', dayKey());      // новинок на сегодня хватит — подсказка жучка подождёт до завтра
    notify('news', 'spark', 'Saar is updated', '', 2 * 3600e3, true, { ids });
    petMood = 'happy'; petUntil = Date.now() + 6000; showMood();
    invoke('note', { text: `news shown ${ids.join()}` });
  }, ms);
}
const newsVer = () => S.version.replace(/\.0$/, '');
const newsOf = (n) => NEWS.filter((x) => n.ids.includes(x.id));
function newsCapsule(n) {
  const list = newsOf(n);
  return [bugIcon(18, 'happy'), list.length === 1 ? `New <span>· ${esc(list[0].name)}</span>` : `Saar is updated <span>· ${list.length} ${plural(list.length, ['new thing', 'new things', 'new things'])}</span>`, icon('chev', 16)];
}
// С карточкой сообщения — только новое с прошлого раза, страница из «Настроек» — последнее из всего.
function pageNews(cur) {
  const list = cur ? newsOf(cur.n) : NEWS.slice(0, NEWS_MAX);
  if (cur && S.mode === 'open') newsSeen();
  return `
    <div class="row">
      <div class="art bug-art">${bugIcon(40, 'happy')}</div>
      <div class="grow"><div class="title">${cur ? `Saar is now ${esc(newsVer())}` : `What's new in Saar ${esc(newsVer())}`}</div><div class="sub">${list.length === 1 ? 'Click to try it' : cur ? 'New since last time: click one to try it' : 'The latest first: click one to try it'}</div></div>
    </div>
    <div class="tiles nws">${list.map((x) => `<button class="tile nw" style="--c:var(--${x.color})" data-a="news-go" data-v="${x.id}"><i>${x.pic()}</i><span><b>${x.name}</b><small>${x.text}</small></span></button>`).join('')}</div>
    ${cur ? `<div class="buttons"><button class="cap fill grow" data-a="dismiss" data-v="${cur.id}">${icon('check', 16)}Got it</button></div>` : ''}`;
}
function newsQuick(t) {
  if (!/^(?:что\s+нового|новое|новинки|що\s+нового|нове|новини\s+saar|what.?s\s+new|new|news|changelog)\??$/i.test(t)) return null;
  return { kind: 'news', ic: 'spark', text: `What's new in Saar ${newsVer()}`, hint: 'Enter to show' };
}
const NEWS_ACTS = {
  'news-go': (v) => {
    const x = NEWS.find((n) => n.id === v), at = S.notices.find((n) => n.key === 'news');
    if (!x) return;
    if (at) { S.notices = S.notices.filter((n) => n !== at); if (S.current === at.id) S.current = null; }
    invoke('note', { text: 'news go ' + v });
    x.run();
  },
};
