//! Дописал ли Claude, пока его окно закрыто: окно раз в пару секунд отвечает «пишу», «жду разрешения» или «тихо»,
//! а здесь решается, что из этого следует. Само окно и его ответы — src-tauri/src/calls.rs.
use std::time::Duration;

/// Отправил вопрос и тут же закрыл окно: ответ начинает писаться не сразу.
const START: Duration = Duration::from_secs(12);
/// Дольше не ждём: разговор так и остался недописанным.
const PATIENCE: Duration = Duration::from_secs(60 * 60);
/// Столько раз подряд «тихо» — и ответ готов: между поиском в сети и самим ответом страница ненадолго замолкает.
const STILL: u8 = 2;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Said {
    Writing,
    Asking,
    Still,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    /// Спросить ещё раз через столько.
    Wait(Duration),
    /// Начал писать — первый раз за это наблюдение.
    Started,
    /// Ждёт разрешения человека.
    Asks,
    Done,
    /// Ничего не писалось или уже незачем ждать.
    Over,
}

#[derive(Default)]
pub struct Reply {
    wrote: bool,
    asked: bool,
    still: u8,
}

impl Reply {
    /// Окно ответило: что оно сказало и сколько прошло с тех пор, как его закрыли.
    pub fn hear(&mut self, said: Said, since: Duration) -> Step {
        if since > PATIENCE {
            return Step::Over;
        }
        // Чем дольше пишет, тем реже спрашиваем.
        let wait = Step::Wait(Duration::from_secs(match since.as_secs() { 0..=59 => 2, 60..=299 => 4, _ => 8 }));
        match said {
            Said::Still if !self.wrote => if since > START { Step::Over } else { wait },
            Said::Still => {
                self.still += 1;
                if self.still >= STILL { Step::Done } else { Step::Wait(Duration::from_secs(2)) }
            }
            // Закрыл окно прямо на вопросе — его он уже видел. Новый вопрос — повод позвать.
            Said::Asking => {
                self.still = 0;
                let seen = !std::mem::replace(&mut self.wrote, true);
                if std::mem::replace(&mut self.asked, true) || seen { wait } else { Step::Asks }
            }
            Said::Writing => {
                self.still = 0;
                self.asked = false;
                if std::mem::replace(&mut self.wrote, true) { wait } else { Step::Started }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Reply, Said::*, Step};
    use std::time::Duration;

    fn run(said: &[(super::Said, u64)]) -> Vec<Step> {
        let mut reply = Reply::default();
        said.iter().map(|(s, at)| reply.hear(*s, Duration::from_secs(*at))).collect()
    }
    fn wait(secs: u64) -> Step { Step::Wait(Duration::from_secs(secs)) }

    #[test]
    fn calls_once_the_answer_is_ready() {
        assert_eq!(run(&[(Writing, 2), (Writing, 4), (Still, 6), (Still, 8)]), [Step::Started, wait(2), wait(2), Step::Done]);
        // закрыл сразу после отправки: ответ начался на четвёртой секунде
        assert_eq!(run(&[(Still, 2), (Writing, 4), (Still, 6), (Still, 8)]), [wait(2), Step::Started, wait(2), Step::Done]);
        // замолчал между поиском и ответом — это ещё не конец
        assert_eq!(run(&[(Writing, 2), (Still, 4), (Writing, 6), (Still, 8), (Still, 10)]), [Step::Started, wait(2), wait(2), wait(2), Step::Done]);
    }

    #[test]
    fn nothing_written_is_not_a_call() {
        assert_eq!(run(&[(Still, 2), (Still, 8), (Still, 13)]), [wait(2), wait(2), Step::Over]);
        assert_eq!(run(&[(Writing, 2), (Writing, 3700)]), [Step::Started, Step::Over]);
    }

    #[test]
    fn asks_for_permission_once() {
        assert_eq!(run(&[(Writing, 2), (Asking, 4), (Asking, 6), (Writing, 8), (Asking, 10)]), [Step::Started, Step::Asks, wait(2), wait(2), Step::Asks]);
        // закрыл окно на вопросе: он его видел, а готовый ответ — нет
        assert_eq!(run(&[(Asking, 2), (Asking, 4), (Writing, 6), (Still, 8), (Still, 10)]), [wait(2), wait(2), wait(2), wait(2), Step::Done]);
    }
}
