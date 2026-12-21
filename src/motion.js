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
