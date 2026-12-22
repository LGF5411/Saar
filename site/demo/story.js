/* День на странице: что делает островок в каждый его час. Сцену называет страница (postMessage), дальше работает сам Saar —
   здесь только «события Windows» и нажатия, которые сделал бы человек. */
const Story = (() => {
  const W = Windows, FOR = 40 * 60e3;
  let timers = [], now = '';
  const later = (ms, fn) => timers.push(setTimeout(fn, ms));
  const pet = (mood, ms) => { petMood = mood; petUntil = Date.now() + ms; showMood(); };
  const card = (page, ms = 900) => later(ms, () => { if (page) go(page); setMode('open'); });

  function clean() {
    timers.forEach(clearTimeout); timers = [];
    if (S.game) W.emit('game', { on: false });
    quickSession = false; petUntil = 0;
    Object.assign(S, { notices: [], toast: null, drop: null, dropHover: null, tip: null, tipCopied: null, qr: null, current: null, page: null, timers: [], reminders: [], held: 0 });
    S.pl.busy = null; S.pl.back = false;
    W.sounds.list[0].volume = 70; S.mix = null;
    if ((S.mic.apps || []).length) { S.mic = { app: null, apps: [], muted: false }; S.callApp = ''; callTick(); }
    if (!W.song.playing) { W.song.playing = true; W.emit('media', { ...W.song }); }
    if (S.mode === 'hidden') setMode('compact');
  }
  // Набрать в строке Alt+Пробел по букве — фокус у страницы не отбираем.
  function type(text, then) {
    setMode('open'); go('home'); loadApps();
    [...text].forEach((_, i) => later(700 + i * 130, () => { const el = $('#ask'); if (el) { el.value = text.slice(0, i + 1); askShow(); } }));
    later(700 + text.length * 130 + 900, then);
  }
  const fold = () => { if (S.mode === 'open') setMode('compact'); };

  const SCENES = {
    now: () => {},      // первый экран: играет музыка, островок ждёт, пока его тронут
    morning: () => { S.reminders = [{ id: 'r1', at: new Date().setHours(18, 0, 0, 0), text: W.say('Забрать посылку', 'Pick up the parcel') }]; notify('hello', 'sun', nyGreet() || greet(), '', FOR, true); pet('hello', 9000); card(null, 1500); },
    copy: () => { fold(); },
    quick: () => {
      const p = S.places[0];
      type(p.name, () => { placeGo(p.id); });
    },
    call: () => {
      S.mic = { app: 'chats.exe', apps: [W.say('Чаты', 'Chats')], muted: false }; S.callApp = S.mic.apps[0]; S.micAt = Date.now() - 64e3; callTick(); render();
      card('control', 1300);
      later(2600, () => {      // так же плавно, как это делает сама программа
        const music = W.sounds.list[0], from = music.volume, t0 = performance.now();
        (function down() {
          const k = Math.min(1, (performance.now() - t0) / 1600);
          music.volume = Math.round(from - (from - 25) * k * (2 - k));
          if (S.mix) { const a = mixApp(music.key); if (a) a.volume = music.volume; mixHold = Date.now() + 300; mixShow(); }
          if (k < 1) requestAnimationFrame(down);
        })();
      });
    },
    game: () => { setMode('compact'); later(300, () => { S.barMode = 'standard'; W.emit('game', { on: true, exe: 'lighthouse.exe', pid: 1 }); }); },
    night: () => { loadDays(() => { S.day = { ...S.days.find((d) => d.date === dayKey()), idle: 0, off: false }; dayTest = S.eveOn = true; S.eveShown = ''; eveningCheck(true); dayTest = S.eveOn = false; pet('yawn', 9000); card(null, 1500); }); },
    tomorrow: () => { fold(); pet('hello', 6000); },
  };
  const HOURS = { morning: '08:30', copy: '10:15', quick: '13:00', call: '15:30', game: '19:40', night: '23:40', tomorrow: '08:30' };
  // Какая вкладка была открыта, решает человек: листает страницу — день идёт дальше, трогает островок — сцена не мешает.
  function play(id) {
    if (!SCENES[id] || id === now) return;
    now = id;
    clean(); fold();
    Clock.set(HOURS[id]);
    loadWeather(); W.emit('day', { ...S.day, date: dayKey(), off: false });
    render();
    later(120, SCENES[id]);
  }

  window.addEventListener('message', (e) => {
    const m = e.data || {};
    if (m.saar === 'scene') play(m.id);
    if (m.saar === 'clip') { fold(); S.notices = []; setTimeout(() => W.emit('clip', { text: m.text, own: false }), S.mode === 'open' ? 500 : 0); }
    if (m.saar === 'motion') Motion.set(m.on, false);
    if (m.saar === 'again') { now = ''; play(m.id); }
  });
  // Колесо над островком листает страницу (в программе оно раскрывает и прячет островок).
  window.addEventListener('wheel', (e) => { const list = e.target.closest && e.target.closest('.scroll, .body.tall'); if (!list || list.scrollHeight <= list.clientHeight + 1) e.stopImmediatePropagation(); }, { capture: true, passive: true });
  document.addEventListener('mouseover', () => W.emit('hit', true));
  document.documentElement.addEventListener('mouseleave', () => W.emit('hit', false));

  W.emit('peripherals', { receivers: 1, note: '', devices: [{ name: W.say('Беспроводная мышь', 'Wireless mouse'), kind: 'mouse', percent: 73, charging: false, full: false, level: 'good' }] });
  W.emit('audio', { value: { ...W.audio }, initial: true });
  W.emit('media', { ...W.song });
  W.emit('media-art', W.cover);
  later(300, () => W.tell('ready'));

  return {
    get now() { return now; },
    // То, чего на странице быть не может: окна, снимки, питание.
    only() { fold(); setTimeout(() => toast('info', W.say('Это пример', 'This is a demo'), W.say('в Saar сработает', 'works in Saar'), null), 380); },
    play,
  };
})();
