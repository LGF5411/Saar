//! Кто занял весь экран: игра, фильм или только система и снимок экрана.
//! Игр тысячи, а программ, которые бывают на весь экран и игрой не являются, — десятки, поэтому список из них.

/// Кем считать программу, занявшую весь экран.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Who {
    /// Сам Saar, «Представление задач», рамка снимка, оверлей: мелькнёт и уйдёт, решать по нему ничего нельзя.
    Passing,
    /// Браузер, плеер, созвон, документ: островок прячется совсем.
    Show,
    /// Всё остальное — игра.
    Game,
}

/// Программа на весь экран: номер процесса (0 — режим презентации Windows) и её монитор (x, y, ширина, высота в пикселях).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Full {
    pub pid: u32,
    pub monitor: [i32; 4],
}

/// Окно на переднем плане.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Front {
    pub pid: u32,
    /// Имя файла программы; известно, только когда окно закрывает весь монитор.
    pub exe: String,
    pub class: String,
    pub covers: bool,
    pub caption: bool,
    pub ours: bool,
    pub monitor: [i32; 4],
}

/// Система, снимки экрана и оверлеи.
const PASSING: &[&str] = &[
    "saar", "explorer", "searchhost", "searchapp", "searchui", "shellexperiencehost", "startmenuexperiencehost", "shellhost", "textinputhost", "lockapp",
    "logonui", "consent", "dwm", "gamebar", "gamebarftserver", "nvidia share", "nvidia overlay", "radeonsoftware", "screenclippinghost", "snippingtool",
    "screensketch", "sharex", "lightshot", "greenshot", "flameshot", "picpick", "screenpresso", "snagit32", "snagitcapture", "gyazowin", "monosnap",
    "fscapture", "powertoys.powerocr", "powertoys.screenrulerui", "powertoys.colorpickerui", "zoomit", "zoomit64", "powertoys.zoomit",
];

/// Браузеры, плееры, созвоны, картинки, документы, работа и магазины игр.
const SHOW: &[&str] = &[
    "msedge", "chrome", "chromium", "firefox", "opera", "opera_gx", "brave", "vivaldi", "browser", "arc", "zen", "librewolf", "waterfox", "floorp", "thorium",
    "vlc", "mpc-hc64", "mpc-hc", "mpc-be64", "mpc-be", "mpv", "mpvnet", "potplayermini64", "potplayermini", "potplayer64", "kmplayer64", "kmplayer", "gom",
    "smplayer", "wmplayer", "video.ui", "microsoft.media.player", "music.ui", "spotify", "itunes", "applemusic", "appletv", "foobar2000", "kodi", "plex",
    "plex htpc", "stremio", "stremio-shell-ng", "jellyfinmediaplayer", "netflix", "applicationframehost",
    "discord", "discordptb", "discordcanary", "telegram", "ayugram", "unigram", "whatsapp", "whatsapp.root", "viber", "signal", "messenger", "zoom", "ms-teams",
    "teams", "slack", "skype", "webex", "webexhost", "mattermost", "element", "claude", "chatgpt",
    "photos", "microsoft.photos", "photoviewer", "imageglass", "i_view64", "i_view32", "honeyview", "nomacs", "fsviewer",
    "powerpnt", "winword", "excel", "onenote", "acrobat", "acrord32", "foxitpdfreader", "sumatrapdf", "soffice.bin", "obsidian", "notion", "figma",
    "photoshop", "adobe premiere pro", "afterfx", "illustrator", "lightroom", "resolve", "blender", "krita", "obs64",
    "code", "cursor", "devenv", "idea64", "windowsterminal", "notepad", "mstsc", "anydesk", "teamviewer",
    "steam", "steamwebhelper", "epicgameslauncher", "playnite.fullscreenapp",
];

/// Чья это программа — по имени её файла. Windows его не назвала — считаем игрой: так закрываются некоторые античиты.
pub fn who(exe: &str) -> Who {
    let exe = exe.trim().to_lowercase();
    let name = exe.strip_suffix(".exe").unwrap_or(&exe);
    if PASSING.contains(&name) {
        Who::Passing
    } else if name.ends_with(".scr") || SHOW.contains(&name) {
        // .scr — заставка Windows.
        Who::Show
    } else {
        Who::Game
    }
}

/// Рабочий стол и панель задач тоже закрывают монитор целиком.
fn desktop(class: &str) -> bool {
    matches!(class, "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd")
}

/// Что сейчас на весь экран. `busy` — Windows сама говорит «занято», `slides` — включён режим презентации,
/// `was` — что было на прошлом круге: пока окна переключаются или мелькнула рамка снимка, ничего не меняется.
/// Развёрнутое обычное окно заголовок сохраняет, поэтому окно с заголовком идёт в счёт, только если «занято» говорит и Windows.
pub fn judge(front: Option<&Front>, busy: bool, slides: bool, was: Option<Full>) -> Option<Full> {
    let Some(front) = front else { return was };
    if front.covers && !front.ours && !desktop(&front.class) && (busy || !front.caption) {
        return if who(&front.exe) == Who::Passing { was } else { Some(Full { pid: front.pid, monitor: front.monitor }) };
    }
    // Впереди обычное окно, а Windows ещё «занята»: фильм или игра остались на другом мониторе.
    if busy && was.is_some_and(|w| w.monitor != front.monitor) {
        return was;
    }
    slides.then(Full::default)
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAIN: [i32; 4] = [0, 0, 1920, 1080];
    const SIDE: [i32; 4] = [1920, 0, 1920, 1080];

    fn front(exe: &str, covers: bool) -> Front {
        Front { pid: 7, exe: exe.into(), class: "Window".into(), covers, monitor: MAIN, ..Default::default() }
    }

    #[test]
    fn knows_who_is_a_game() {
        for exe in ["cs2.exe", "Terraria.exe", "javaw.exe", "eldenring.exe", "powershell.exe", ""] {
            assert_eq!(who(exe), Who::Game, "{exe}");
        }
        for exe in ["saar.exe", "Explorer.EXE", "ScreenClippingHost.exe", "SnippingTool.exe", "ShareX.exe", "NVIDIA Share.exe"] {
            assert_eq!(who(exe), Who::Passing, "{exe}");
        }
        for exe in ["msedge.exe", "Telegram.exe", "Discord.exe", "vlc.exe", "Mystify.scr", "steamwebhelper.exe"] {
            assert_eq!(who(exe), Who::Show, "{exe}");
        }
    }

    #[test]
    fn lists_are_lowercase_and_do_not_overlap() {
        for name in PASSING.iter().chain(SHOW) {
            assert_eq!(*name, name.to_lowercase().trim_end_matches(".exe"));
        }
        assert!(PASSING.iter().all(|name| !SHOW.contains(name)));
    }

    #[test]
    fn full_screen_by_window_and_by_system() {
        let game = Some(Full { pid: 7, monitor: MAIN });
        assert_eq!(judge(Some(&front("cs2.exe", true)), false, false, None), game);
        assert_eq!(judge(Some(&front("cs2.exe", false)), false, false, None), None);
        // Развёрнутое окно с заголовком — не игра, пока так не скажет сама Windows.
        let titled = Front { caption: true, ..front("cs2.exe", true) };
        assert_eq!(judge(Some(&titled), false, false, None), None);
        assert_eq!(judge(Some(&titled), true, false, None), game);
        let desk = Front { class: "WorkerW".into(), ..front("explorer.exe", true) };
        assert_eq!(judge(Some(&desk), true, false, None), None);
        assert_eq!(judge(Some(&front("notepad.exe", false)), false, true, None), Some(Full::default()));
    }

    #[test]
    fn own_windows_and_screenshots_are_not_games() {
        let game = Some(Full { pid: 3, monitor: MAIN });
        let own = Front { ours: true, ..front("saar.exe", true) };
        // Рамка выделения Saar: Windows отвечает «занято», но игры нет.
        assert_eq!(judge(Some(&own), true, false, None), None);
        for exe in ["screenclippinghost.exe", "explorer.exe"] {
            assert_eq!(judge(Some(&front(exe, true)), true, false, None), None, "{exe}");
            assert_eq!(judge(Some(&front(exe, true)), true, false, game), game, "{exe}");
        }
        assert_eq!(judge(None, false, false, game), game);
    }

    #[test]
    fn other_window_ends_the_game_only_on_its_own_monitor() {
        let game = Some(Full { pid: 3, monitor: MAIN });
        let chat = front("discord.exe", false);
        assert_eq!(judge(Some(&chat), true, false, game), None);
        let beside = Front { monitor: SIDE, ..chat };
        assert_eq!(judge(Some(&beside), true, false, game), game);
        assert_eq!(judge(Some(&beside), false, false, game), None);
        // Поверх игры развернули фильм — это уже другая программа.
        assert_eq!(judge(Some(&front("chrome.exe", true)), true, false, game), Some(Full { pid: 7, monitor: MAIN }));
    }
}
