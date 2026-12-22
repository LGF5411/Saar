// Новогодний островок (0.32): с 15 декабря по 7 января жучок в шапке, на капсуле лежит снег, идёт отсчёт,
// в полночь — салют. Выключатель — в «Настройках» (saar.ny: false).
// Общий для островка, оболочки мини-окна и салюта: выбор приходит в другие окна событием storage.
const NY = (() => {
  const read = () => { try { return localStorage.getItem('saar.ny') !== 'false'; } catch { return true; } };
  let pick = read(), shift = 0;
  const subs = [];
  const now = () => new Date(Date.now() + shift);
  const season = () => { const d = now(), m = d.getMonth(), n = d.getDate(); return (m === 11 && n >= 15) || (m === 0 && n <= 7); };
  // Какой год встречаем: в декабре — следующий, в январе — уже этот.
  const year = () => { const d = now(); return d.getFullYear() + (d.getMonth() === 11 ? 1 : 0); };
  const changed = () => subs.forEach((f) => f());
  window.addEventListener('storage', (e) => { if (e.key === 'saar.ny') { pick = read(); changed(); } });
  return {
    now,
    season,
    year,
    on: () => pick && season(),
    left: () => new Date(year(), 0, 1).getTime() - now().getTime(),      // мс до полуночи; после неё — меньше нуля
    set(v) { pick = !!v; try { localStorage.setItem('saar.ny', JSON.stringify(pick)); } catch {} changed(); },
    // Проверка: сделать вид, что до Нового года столько секунд.
    pretend(sec) { shift = 0; shift = new Date(year(), 0, 1).getTime() - Date.now() - sec * 1000; changed(); },
    onChange(f) { subs.push(f); },
  };
})();
