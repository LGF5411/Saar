//! Закрытые окна не держат память.
//! Спрятанное мини-окно для браузера — всё ещё открытая вкладка: она считает, рисует и занимает сотню-другую мегабайт.
//! Поэтому страница сразу узнаёт, что её не видно, а если окно долго не нужно (или идёт игра — память нужнее ей), оно
//! закрывается совсем. Адрес остаётся в памяти программы, и следующее открытие вернёт тот же разговор.
use super::*;
use std::collections::BTreeMap;
use std::sync::atomic::AtomicU64;

/// Через столько закрытое окно сайта отдаёт свою память Windows (страница Claude занимает до 390 МБ), но живёт дальше
/// и открывается так же мгновенно.
const SITE_LEAN: Duration = Duration::from_secs(60);
/// Столько закрытое мини-окно ждёт наготове, чтобы открыться мгновенно.
const SITE_REST: Duration = Duration::from_secs(30 * 60);
const SITE_REST_GAME: Duration = Duration::from_secs(3 * 60);
/// Разговор с ИИ без входа живёт только на странице: закрыть окно — потерять его, поэтому такое ждёт дольше.
const CHAT_REST: Duration = Duration::from_secs(2 * 3600);
/// Окно выделения открывается за доли секунды и без запаса.
const SNIP_REST: Duration = Duration::from_secs(10 * 60);
/// Столько островок не трогают — и память, к которой он сам не притрагивается, возвращается Windows. В игре она нужнее ей:
/// ждать только, пока встанет на место строка с FPS.
const DOZE: Duration = Duration::from_secs(5 * 60);
const DOZE_GAME: Duration = Duration::from_secs(25);
/// Пока островок дремлет, память понемногу возвращается: каждую минуту меняются часы, приходит погода (на обычном ПК
/// за полчаса — с 35 до 80 МБ). Раз в столько она отдаётся снова, если набралось хотя бы столько мегабайт. В игре — один раз.
const DOZE_AGAIN: Duration = Duration::from_secs(10 * 60);
const DOZE_OVER: u32 = 15;

struct Nap {
    since: Instant,
    /// В окне остался неотправленный текст (или страница ещё не ответила) — такое окно не закрывать.
    draft: bool,
    /// Спрятали посреди игры — скорее всего, оно к ней и относится (прохождение, вопрос к ИИ) и скоро понадобится снова.
    in_game: bool,
    /// Память уже отдана.
    lean: bool,
    /// Claude ещё пишет ответ (calls.rs) — пусть допишет.
    busy: bool,
}

/// Идёт ли игра.
static GAMING: AtomicBool = AtomicBool::new(false);
/// Сколько окон закрылось совсем: каждое закрытие снова поднимает в память то, что лежало без дела.
static CLOSED: AtomicU64 = AtomicU64::new(0);

fn limit(label: &str, gaming: bool, in_game: bool) -> Duration {
    match label {
        "snip" => SNIP_REST,
        _ if label.starts_with("mini-ai-") => CHAT_REST,
        _ if gaming && !in_game => SITE_REST_GAME,
        _ => SITE_REST,
    }
}

static NAPS: Mutex<BTreeMap<String, Nap>> = Mutex::new(BTreeMap::new());
/// Где стояли закрытые совсем окна: имя окна → адрес. Только в памяти.
static PLACES: Mutex<BTreeMap<String, String>> = Mutex::new(BTreeMap::new());
/// Пока окно закрывается совсем, новое с тем же именем создать нельзя: открывает и закрывает кто-то один.
pub static TURN: Mutex<()> = Mutex::new(());

/// Написал ли он что-то, но не отправил: только да или нет, сам текст страницу не покидает.
const DRAFT: &str = r#"(() => [...document.querySelectorAll('textarea, input:not([type]), input[type=text], input[type=email], [contenteditable=""], [contenteditable=true]')]
  .some(e => { const now = (e.value ?? e.innerText ?? '').trim(); return e.offsetParent && now && now !== (e.defaultValue ?? '').trim(); }))()"#;

/// Спрятать окно и сказать странице, что её не видно: она перестаёт рисовать и отдаёт лишнюю память.
pub fn hide(window: &WebviewWindow) {
    let label = window.label().to_string();
    let _ = window.hide();
    // Claude мог не дописать ответ, а страница, которую не видно, рисует не всё: о том, что её не видно, она узнает, когда
    // допишет (calls.rs).
    let claude = label == calls::WINDOW;
    if !claude {
        let _ = AsRef::<tauri::Webview>::as_ref(window).hide();
        lean(window, true);
    }
    let site = label.starts_with("mini-");
    NAPS.lock().unwrap().insert(label.clone(), Nap { since: Instant::now(), draft: site, in_game: GAMING.load(Ordering::Relaxed), lean: !site, busy: false });
    if site {
        let _ = window.eval_with_callback(DRAFT, move |answer| {
            if let Some(nap) = NAPS.lock().unwrap().get_mut(&label) {
                nap.draft = answer.trim() != "false";
            }
        });
    }
    if claude {
        calls::watch(window.app_handle());
    }
}

/// Дописал: сказать странице, что её не видно, если окно тем временем не открыли. Проверить и спрятать — в главном потоке:
/// там же окна и показываются, поэтому открытое окно пустым не окажется.
pub fn unseen(app: &AppHandle, label: &'static str) {
    keep(label, false);
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Some(window) = handle.get_webview_window(label).filter(|_| napping(label)) {
            let _ = AsRef::<tauri::Webview>::as_ref(&window).hide();
            lean(&window, true);
        }
    });
}

/// Окно спрятано и ждёт (не открыто и не закрыто совсем).
pub fn napping(label: &str) -> bool {
    NAPS.lock().unwrap().contains_key(label)
}

/// В окне ещё идёт дело — не закрывать и память не отбирать; кончилось — и минута до памяти, и полчаса до закрытия с начала.
pub fn keep(label: &str, busy: bool) {
    if let Some(nap) = NAPS.lock().unwrap().get_mut(label) {
        *nap = Nap { since: Instant::now(), lean: false, busy, ..*nap };
    }
}

/// Показать окно, спрятанное через hide (или только что созданное).
pub fn show(window: &WebviewWindow) {
    awake(window.label());
    lean(window, false);
    let _ = AsRef::<tauri::Webview>::as_ref(window).show();
    let _ = window.show();
}

/// Окно спрятано, но страница пусть живёт как есть (окно выделения: ему важно открыться сразу).
pub fn idle(label: &str) {
    NAPS.lock().unwrap().insert(label.to_string(), Nap { since: Instant::now(), draft: false, in_game: false, lean: true, busy: false });
}

/// Окно снова нужно.
pub fn awake(label: &str) {
    NAPS.lock().unwrap().remove(label);
}

/// Адрес, на котором окно закрылось совсем: открыть его там же (один раз).
pub fn place(label: &str) -> Option<String> {
    let url = PLACES.lock().unwrap().remove(label)?;
    selftest(format!("rest back {label} {}", url.split('?').next().unwrap_or_default()));
    Some(url)
}

/// Время от времени: отдать память недавно закрытых окон и закрыть совсем то, что давно не нужно. busy — островок сейчас
/// в руках: память подождёт, иначе он на миг замешкается.
pub fn tick(app: &AppHandle, gaming: bool, busy: bool) {
    GAMING.store(gaming, Ordering::Relaxed);
    // Проверка на GitHub: ждать не полчаса, а столько секунд.
    let test = std::env::var("SAAR_REST_TEST").ok().and_then(|secs| secs.parse().ok()).map(Duration::from_secs);
    if !busy {
        let wait = test.map_or(SITE_LEAN, |test| test / 3);
        let due = NAPS.lock().unwrap().values_mut().filter(|nap| !nap.lean && !nap.busy && nap.since.elapsed() > wait).map(|nap| nap.lean = true).count();
        if due > 0 {
            let own = saar_sys::own_processes(std::process::id());
            selftest(format!("rest let go windows={due} processes={}/{}", saar_sys::let_go(&own), own.len()));
        }
    }
    let due: Vec<String> = NAPS
        .lock()
        .unwrap()
        .iter()
        .filter(|(label, nap)| !nap.draft && !nap.busy && nap.since.elapsed() > test.unwrap_or(limit(label, gaming, nap.in_game)))
        .map(|(label, _)| label.clone())
        .collect();
    if !due.is_empty() {
        let app = app.clone();
        std::thread::spawn(move || due.iter().for_each(|label| close(&app, label)));
    }
}

/// Сколько Saar занимает, когда его не трогают: память (МБ) и доля одного ядра (%) — обычно и в игре. Меряет сам, пока дремлет:
/// открытые «Настройки» такого не покажут, при них он уже не дремлет.
pub static IDLE: Mutex<[Option<(u32, f32)>; 2]> = Mutex::new([None; 2]);
/// Столько смотреть, во что обходится дремота.
const IDLE_LOOK: Duration = Duration::from_secs(60);

/// Дремота: островок свёрнут, и его давно не трогали — лишняя память отдаётся Windows, а потом снова, когда наберётся.
/// Тронули, началась или кончилась игра, закрылось окно — отсчёт заново.
pub struct Doze {
    calm: Instant,
    seen: (bool, u64),
    /// Когда отдал память в последний раз и сколько процессор к тому времени поработал на Saar.
    since: Option<(Instant, Duration)>,
    /// Сколько Saar занимал вскоре после этого, МБ.
    least: Option<u32>,
}

impl Default for Doze {
    fn default() -> Self {
        Self { calm: Instant::now(), seen: (false, 0), since: None, least: None }
    }
}

impl Doze {
    pub fn tick(&mut self, busy: bool, gaming: bool) {
        let now = (gaming, CLOSED.load(Ordering::Relaxed));
        if busy || now != self.seen {
            *self = Self { seen: now, ..Default::default() };
        }
        // Проверка на GitHub: ждать не пять минут, а столько секунд; смотреть четверть минуты, а отдавать снова через минуту.
        let test = std::env::var("SAAR_DOZE_TEST").ok().and_then(|secs| secs.parse().ok()).map(Duration::from_secs);
        let (look, again) = if test.is_some() { (IDLE_LOOK / 4, IDLE_LOOK) } else { (IDLE_LOOK, DOZE_AGAIN) };
        let Some((since, work)) = self.since else {
            if self.calm.elapsed() >= if gaming { DOZE_GAME } else { test.unwrap_or(DOZE) } {
                self.let_go(gaming);
            }
            return;
        };
        let measure = || {
            let core = saar_sys::own_work().saturating_sub(work).as_secs_f32() / since.elapsed().as_secs_f32() * 100.0;
            let memory = saar_sys::own_usage().1;
            IDLE.lock().unwrap()[gaming as usize] = Some((memory, core));
            selftest(format!("idle game={gaming} memory={memory} MB core={core:.2} % after={} s", since.elapsed().as_secs()));
            memory
        };
        match self.least {
            None if since.elapsed() >= look => self.least = Some(measure()),
            // Перед новой отдачей — заодно и честная цифра «без дела»: сколько к этому времени набралось.
            Some(least) if !gaming && since.elapsed() >= again => {
                if measure() > least + DOZE_OVER {
                    self.let_go(gaming);
                } else {
                    self.since = Some((Instant::now(), saar_sys::own_work()));
                }
            }
            _ => {}
        }
    }

    fn let_go(&mut self, gaming: bool) {
        let own = saar_sys::own_processes(std::process::id());
        selftest(format!("dozed game={gaming} processes={}/{}", saar_sys::let_go(&own), own.len()));
        self.since = Some((Instant::now(), saar_sys::own_work()));
        self.least = None;
    }
}

fn close(app: &AppHandle, label: &str) {
    let _turn = TURN.lock().unwrap();
    // Пока ждали очереди, окно могли открыть снова.
    if !NAPS.lock().unwrap().contains_key(label) {
        return;
    }
    let Some(window) = app.get_webview_window(label) else { return awake(label) };
    if label.starts_with("mini-") {
        if sounds(&window) {
            return;
        }
        // Вопрос прямо в адресе чата при возвращении задался бы заново — такой чат откроется с начала.
        let chat = label == "mini-claude" || label.starts_with("mini-ai-");
        let asks = |url: &tauri::Url| chat && url.query_pairs().any(|(name, _)| name == "q");
        if let Some(url) = window.url().ok().filter(|url| url.scheme().starts_with("http") && !asks(url)) {
            PLACES.lock().unwrap().insert(label.to_string(), url.into());
        }
    }
    awake(label);
    gone(app, window);
    CLOSED.fetch_add(1, Ordering::Relaxed);
    selftest(format!("rest closed {label}"));
    // Сайтов больше нет — рамка с шапкой тоже не нужна.
    if label.starts_with("mini-") && mini_current(app).is_none() && !app.webview_windows().keys().any(|l| l.starts_with("mini-")) {
        if let Some(shell) = app.get_webview_window("shell") {
            awake("shell");
            gone(app, shell);
            selftest("rest closed shell");
        }
    }
}

/// Закрыть окно и дождаться, пока освободится его имя.
fn gone(app: &AppHandle, window: WebviewWindow) {
    let label = window.label().to_string();
    let _ = window.destroy();
    for _ in 0..60 {
        if app.get_webview_window(&label).is_none() {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[cfg(windows)]
use webview2_com::Microsoft::Web::WebView2::Win32::{
    ICoreWebView2_19, ICoreWebView2_8, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL,
};
#[cfg(windows)]
use windows_core::Interface;

/// Попросить движок держать для окна поменьше памяти (или как обычно).
pub fn lean(window: &WebviewWindow, on: bool) {
    #[cfg(windows)]
    let _ = window.with_webview(move |view| unsafe {
        if let Ok(page) = view.controller().CoreWebView2().and_then(|page| page.cast::<ICoreWebView2_19>()) {
            let _ = page.SetMemoryUsageTargetLevel(if on { COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW } else { COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL });
        }
    });
    #[cfg(not(windows))]
    let _ = (window, on);
}

/// Звучит ли страница: музыку или видео закрывать нельзя. Не ответила — считаем, что звучит.
fn sounds(window: &WebviewWindow) -> bool {
    #[cfg(windows)]
    {
        let (tell, told) = std::sync::mpsc::channel();
        let asked = window.with_webview(move |view| unsafe {
            let playing = view.controller().CoreWebView2().and_then(|page| page.cast::<ICoreWebView2_8>()).and_then(|page| {
                let mut on = windows_core::BOOL(0);
                page.IsDocumentPlayingAudio(&mut on).map(|_| on.as_bool())
            });
            let _ = tell.send(playing.unwrap_or(false));
        });
        asked.is_err() || told.recv_timeout(Duration::from_secs(3)).unwrap_or(true)
    }
    #[cfg(not(windows))]
    {
        let _ = window;
        false
    }
}
