// Движение Saar: как в Windows или свой выбор из «Настроек».
// Windows сообщает о выключенных «Эффектах анимации» через prefers-reduced-motion; в «Настройках»
// можно выбрать «двигаться всегда» или «без движения» (saar.motion: true / false, нет записи — как в Windows).
// Без движения на <html> стоит класс reduce-motion: по нему стили выключают анимации.
// Общий для островка, оболочки мини-окна и окна выделения: выбор приходит в другие окна событием storage.
const Motion = (() => {
  const windows = window.matchMedia('(prefers-reduced-motion: reduce)');
  const read = () => { try { const v = localStorage.getItem('saar.motion'); return v == null ? null : JSON.parse(v); } catch { return null; } };
  let pick = read();
  const subs = [];
  const on = () => (pick == null ? !windows.matches : !!pick);
  const apply = () => { document.documentElement.classList.toggle('reduce-motion', !on()); subs.forEach((f) => f()); };
  windows.addEventListener('change', apply);
  window.addEventListener('storage', (e) => { if (e.key === 'saar.motion') { pick = read(); apply(); } });
  apply();
  return {
    on,
    windowsOff: () => windows.matches,      // в Windows выключены «Эффекты анимации»
    chosen: () => pick,                     // null — как в Windows
    set(v, save = true) {
      pick = v;
      if (save) { try { v == null ? localStorage.removeItem('saar.motion') : localStorage.setItem('saar.motion', JSON.stringify(v)); } catch {} }
      apply();
    },
    refresh() { const p = read(); if (p !== pick) { pick = p; apply(); } },   // окно показали снова: вдруг выбор сменили
    onChange(f) { subs.push(f); },
  };
})();

// Тихий ход: моргание и прыжки жучка, точка записи, огонёк загрузки. Бесконечная CSS-анимация, даже невидимая (жучок с
// открытыми глазами), заставляет браузер готовить кадр 60–240 раз в секунду. Здесь у движения есть позы и время каждой:
// картинка меняется, только когда сменилась поза (data-… на элементе, как она выглядит — в стилях), между ними Saar спит.
const Beat = (() => {
  const lap = (el, pose) => { el.style.strokeDashoffset = pose == null ? '' : pose * -6.25; };
  const TRACKS = [
    ['.bug.blink', 'shut', [[0, 4560], [1, 240]]],                                             // моргает
    ['.bug[data-mood="happy"]', 'hop', [[0, 140], [1, 140], [2, 140], [1, 140]]],              // подпрыгивает под музыку
    ['.bug[data-mood="sleepy"]', 'hop', [[0, 1600], ['down', 1600]]],                          // дремлет
    ['.bug[data-mood="hello"]', 'paw', [[1, 250], [2, 250]]],                                  // машет
    ['.bug[data-mood="stretch"]', 'paw', [[1, 350], [2, 350]]],                                // потягивается
    ['.recdot, .lv-eye', 'beat', [[1, 1000], [0, 800]]],                                       // идёт запись, идёт перевод
    ['#ring rect.spin', lap, Array.from({ length: 16 }, (_, i) => [i, 110])],                  // загрузка: огонёк по контуру
  ];
  let timer = 0, due = 0, resting = () => false;
  const put = (el, how, pose) => {
    if (typeof how === 'function') how(el, pose);
    else if (pose == null) delete el.dataset[how];
    else if (el.dataset[how] !== String(pose)) el.dataset[how] = pose;
  };
  function tick() {
    timer = 0;
    if (document.hidden || resting()) return;
    const now = performance.now(), on = Motion.on();
    let next = Infinity;
    for (const [where, how, poses] of TRACKS) {
      const found = document.querySelectorAll(where);
      if (!found.length) continue;
      if (!on) { found.forEach((el) => put(el, how, null)); continue; }
      let at = now % poses.reduce((sum, p) => sum + p[1], 0), i = 0;
      while (i < poses.length - 1 && at >= poses[i][1]) at -= poses[i++][1];
      found.forEach((el) => put(el, how, poses[i][0]));
      next = Math.min(next, poses[i][1] - at);
    }
    if (next < Infinity) { due = now + next; timer = setTimeout(tick, next + 2); }
  }
  // Появился новый жучок или точка, окно показали снова — посмотреть сейчас, а не когда дойдёт очередь.
  function wake() {
    if (timer && due - performance.now() < 40) return;
    clearTimeout(timer); due = 0; timer = setTimeout(tick, 0);
  }
  document.addEventListener('visibilitychange', wake);
  Motion.onChange(wake);
  return { wake, rest(f) { resting = f; } };      // rest — когда смотреть некому (островок спрятан)
})();
