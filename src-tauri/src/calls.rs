//! Claude зовёт сам (0.42): его мини-окно закрыли, а ответ ещё пишется — допишет, и жучок позовёт.
//! Открытое окно человек видит сам, туда Saar не смотрит. Закрытое раз в пару секунд отвечает на один вопрос: пишется ли ещё ответ.
//! Готов — островок получает название чата и первые слова, только если он сам это включил; живут они в памяти и никуда не уходят.
//! Про ответы в программе Claude для Windows говорит сама Windows — toast_loop в lib.rs.
use super::*;
use saar_sys::reply::{Reply, Said, Step};
use std::sync::atomic::AtomicU64;

pub const WINDOW: &str = "mini-claude";

/// «writing» — ответ пишется, «asking» — Claude ждёт разрешения (подключённые сервисы), «still» — тихо.
const STATE: &str = r#"(() => {
  const seen = (e) => e.offsetParent && e.innerText;
  if ([...document.querySelectorAll('button')].some((b) => /^(allow once|always allow)\b/i.test((seen(b) || '').trim()))) return 'asking';
  return document.querySelector('[data-is-streaming="true"], button[aria-label="Stop response"]') ? 'writing' : 'still';
})()"#;

/// Название чата и начало последнего ответа.
const WORDS: &str = r#"(() => {
  const all = document.querySelectorAll('[data-is-streaming]'), last = all[all.length - 1];
  const text = last && [...last.querySelectorAll('.standard-markdown, .progressive-markdown')].pop();
  return [document.title.replace(/\s*[-–—|]\s*Claude\s*$/, '').trim(), text ? text.innerText.trim().slice(0, 300) : ''];
})()"#;

/// Номер наблюдения: окно закрыли снова — прежнее наблюдение уходит само.
static TURN: AtomicU64 = AtomicU64::new(0);

/// Спросить страницу и дождаться ответа (JSON). None — страница занята или окна уже нет.
pub fn ask(app: &AppHandle, script: &str) -> Option<String> {
    let (tx, rx) = std::sync::mpsc::channel();
    app.get_webview_window(WINDOW)?.eval_with_callback(script, move |answer| drop(tx.send(answer))).ok()?;
    rx.recv_timeout(Duration::from_secs(5)).ok()
}

/// Окно Claude закрыли: если ответ ещё пишется, дождаться его.
pub fn watch(app: &AppHandle) {
    let turn = TURN.fetch_add(1, Ordering::Relaxed) + 1;
    let app = app.clone();
    std::thread::spawn(move || {
        let (since, mut reply, mut pause) = (Instant::now(), Reply::default(), Duration::from_secs(1));
        loop {
            std::thread::sleep(pause);
            // Окно снова открыто, закрылось совсем или его закрыли ещё раз.
            if TURN.load(Ordering::Relaxed) != turn || !rest::napping(WINDOW) {
                return;
            }
            let said = match ask(&app, STATE).as_deref().map(|answer| answer.trim_matches('"')) {
                Some("writing") => Said::Writing,
                Some("asking") => Said::Asking,
                Some(_) => Said::Still,
                // Не ответила — занята: считать, что ничего не изменилось.
                None if since.elapsed() > Duration::from_secs(3600) => return rest::unseen(&app, WINDOW),
                None => {
                    pause = Duration::from_secs(4);
                    continue;
                }
            };
            let step = reply.hear(said, since.elapsed());
            let on = app.state::<Shared>().claude_on.load(Ordering::Relaxed);
            match step {
                Step::Wait(next) => pause = next,
                Step::Started => {
                    selftest(format!("claude writing on={on}"));
                    rest::keep(WINDOW, true);
                    // Ещё не включено — островок предложит позвать.
                    let _ = app.emit("claude-writing", ());
                    pause = Duration::from_secs(2);
                }
                Step::Asks | Step::Done => {
                    let asks = step == Step::Asks;
                    selftest(format!("claude {} on={on} secs={}", if asks { "asks" } else { "done" }, since.elapsed().as_secs()));
                    if on {
                        let (title, body) = ask(&app, WORDS).and_then(|answer| serde_json::from_str::<(String, String)>(&answer).ok()).unwrap_or_default();
                        let _ = app.emit("claude-done", serde_json::json!({ "title": title, "body": if asks { "" } else { &body }, "asks": asks }));
                    }
                    if !asks {
                        return rest::unseen(&app, WINDOW);
                    }
                    pause = Duration::from_secs(4);
                }
                Step::Over => return rest::unseen(&app, WINDOW),
            }
        }
    });
}
