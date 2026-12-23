//! Чем человек занят за ПК: работает, играет или отдыхает — от этого зависит режим Saar.
//! Видно только, какая программа впереди, а у браузера — название открытой вкладки. Всё живёт в памяти: на диск и в интернет
//! отсюда ничего не уходит, наружу идёт один вывод («работа», «игра», «отдых»).
use serde::Serialize;
use std::collections::{HashMap, VecDeque};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Work,
    Game,
    Rest,
}

impl Kind {
    pub fn parse(name: &str) -> Option<Kind> {
        match name {
            "work" => Some(Kind::Work),
            "game" => Some(Kind::Game),
            "rest" => Some(Kind::Rest),
            _ => None,
        }
    }
}

/// Что программа говорит о занятии.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sort {
    Is(Kind),
    /// Браузер: всё решает вкладка.
    Browser,
    /// Мессенджер, музыка, сама Windows: бывает при любом занятии, спрашивать о ней незачем.
    Any,
    /// Незнакомая: можно один раз спросить.
    New,
}

/// Код, документы, макеты, чертежи, учёба, рабочие чаты.
const WORK: &[&str] = &[
    "code", "code - insiders", "vscodium", "cursor", "windsurf", "zed", "devenv", "rider64", "idea64", "pycharm64", "webstorm64", "phpstorm64", "clion64",
    "goland64", "rubymine64", "datagrip64", "rustrover64", "studio64", "eclipse", "netbeans64", "sublime_text", "notepad++", "githubdesktop", "gitkraken",
    "sourcetree", "postman", "insomnia", "docker desktop", "dbeaver", "heidisql", "ssms", "mysqlworkbench", "mongodbcompass", "tableplus", "filezilla",
    "winscp", "putty", "mobaxterm", "termius", "windowsterminal", "arduino ide", "matlab", "rstudio", "unity", "unrealeditor", "godot", "winword", "excel",
    "powerpnt", "onenote", "outlook", "olk", "msaccess", "mspub", "visio", "winproj", "thunderbird", "soffice.bin", "desktopeditors", "wps", "et", "wpp",
    "acrobat", "acrord32", "foxitpdfreader", "foxitpdfeditor", "notion", "obsidian", "evernote", "logseq", "joplin", "todoist", "ticktick", "clickup",
    "asana", "linear", "trello", "miro", "anki", "zotero", "xmind", "slack", "ms-teams", "teams", "webex", "mattermost", "photoshop", "illustrator",
    "indesign", "afterfx", "adobe premiere pro", "adobe media encoder", "adobe audition", "lightroom", "xd", "animate", "figma", "sketchup", "canva",
    "krita", "gimp", "inkscape", "clipstudiopaint", "coreldrw", "affinity", "blender", "maya", "3dsmax", "cinema 4d", "houdini", "zbrush", "resolve",
    "capcut", "acad", "revit", "sldworks", "fusion360", "inventor", "freecad", "kicad", "rhino", "archicad", "prusa-slicer", "bambu-studio",
    "ultimaker-cura", "fl64", "reaper", "audacity",
];
/// У этих в имени файла номер версии.
const WORK_BEGINS: &[&str] = &["ableton live", "cubase", "gimp-", "studio one"];

/// Магазины и запускалки игр: выбирает, во что играть.
const GAME: &[&str] = &[
    "steam", "steamwebhelper", "epicgameslauncher", "riot client", "riotclientux", "leagueclientux", "battle.net", "eadesktop", "galaxyclient", "upc",
    "ubisoftconnect", "playnite.desktopapp", "playnite.fullscreenapp", "minecraftlauncher", "minecraft launcher", "xboxpcapp", "xboxapp", "heroic",
    "robloxplayerbeta",
];
/// Папки, где лежат сами игры: в окне игра такая же игра.
const GAME_DIRS: &[&str] = &[
    "\\steamapps\\common\\", "\\epic games\\", "\\riot games\\", "\\xboxgames\\", "\\gog games\\", "\\gog galaxy\\games\\", "\\ea games\\", "\\origin games\\",
    "\\ubisoft game launcher\\games\\", "\\.minecraft\\", "\\runtime\\java-runtime-",
];

/// Кино и видео.
const REST: &[&str] = &[
    "vlc", "mpc-hc64", "mpc-hc", "mpc-be64", "mpc-be", "mpv", "mpvnet", "potplayermini64", "potplayermini", "potplayer64", "kmplayer64", "kmplayer", "gom",
    "smplayer", "wmplayer", "video.ui", "microsoft.media.player", "kodi", "plex", "plex htpc", "stremio", "stremio-shell-ng", "jellyfinmediaplayer",
    "netflix", "appletv", "tiktok", "instagram",
];

const BROWSERS: &[&str] = &[
    "msedge", "chrome", "chromium", "firefox", "opera", "opera_gx", "brave", "vivaldi", "browser", "arc", "zen", "librewolf", "waterfox", "floorp", "thorium",
];

/// Мессенджеры, музыка, помощники, архивы, просмотр картинок, настройки устройств — ни о чём не говорят.
const ANY: &[&str] = &[
    "discord", "discordptb", "discordcanary", "telegram", "ayugram", "unigram", "whatsapp", "whatsapp.root", "viber", "signal", "messenger", "zoom", "skype",
    "element", "claude", "chatgpt", "copilot", "perplexity", "spotify", "itunes", "applemusic", "music.ui", "foobar2000", "aimp", "winamp", "deezer", "tidal",
    "obs64", "photos", "microsoft.photos", "photoviewer", "imageglass", "i_view64", "i_view32", "honeyview", "nomacs", "fsviewer", "calculatorapp",
    "calculator", "notepad", "wordpad", "mspaint", "paintdotnet", "winrar", "7zfm", "7zg", "bandizip", "winzip64", "totalcmd64", "totalcmd", "dopus", "far",
    "everything", "files", "qbittorrent", "utorrent", "bittorrent", "fdm", "idman", "nvidia app", "nvcplui", "radeonsoftware", "icue", "lghub", "msiafterburner",
    "hwinfo64", "cpuz", "gpu-z", "wallpaper32", "wallpaper64", "ui32", "anydesk", "teamviewer", "mstsc", "parsecd", "rustdesk", "vmware", "virtualboxvm",
    "bitwarden", "1password", "keepass", "keepassxc", "phoneexperiencehost", "winstore.app", "onedrive", "dropbox", "googledrivefs", "powertoys.settings",
    "pwsh", "sumatrapdf", "javaw", "java",
];

/// Вкладка браузера: сервисы, по которым занятие видно сразу. Имя — отдельная часть заголовка («Котики - YouTube»).
const SITES: &[(&str, Kind)] = &[
    ("youtube", Kind::Rest), ("twitch", Kind::Rest), ("netflix", Kind::Rest), ("disney+", Kind::Rest), ("prime video", Kind::Rest), ("hbo max", Kind::Rest),
    ("crunchyroll", Kind::Rest), ("apple tv", Kind::Rest), ("megogo", Kind::Rest), ("sweet.tv", Kind::Rest), ("kick", Kind::Rest), ("tiktok", Kind::Rest),
    ("instagram", Kind::Rest), ("facebook", Kind::Rest),
    ("figma", Kind::Work), ("canva", Kind::Work), ("miro", Kind::Work), ("github", Kind::Work), ("gitlab", Kind::Work), ("stack overflow", Kind::Work),
    ("jira", Kind::Work), ("confluence", Kind::Work), ("trello", Kind::Work), ("asana", Kind::Work), ("linear", Kind::Work), ("clickup", Kind::Work),
    ("airtable", Kind::Work), ("shopify", Kind::Work), ("supabase", Kind::Work), ("cloudflare", Kind::Work), ("vercel", Kind::Work), ("wordpress", Kind::Work),
    ("overleaf", Kind::Work), ("coursera", Kind::Work), ("udemy", Kind::Work), ("google docs", Kind::Work), ("google sheets", Kind::Work),
    ("google slides", Kind::Work), ("google forms", Kind::Work), ("google classroom", Kind::Work), ("google документы", Kind::Work),
    ("google таблицы", Kind::Work), ("google презентации", Kind::Work), ("google формы", Kind::Work), ("google класс", Kind::Work),
    ("google документи", Kind::Work), ("google таблиці", Kind::Work), ("google презентації", Kind::Work), ("google форми", Kind::Work),
];

/// Окна игровых движков: программа незнакомая, но спросить лучше «это игра?».
const ENGINES: &[&str] = &["unitywndclass", "unrealwindow", "sdl_app", "glfw30", "lwjgl", "valve001", "yygamemakeryy", "engine"];

/// Похоже ли окно на игру — по классу окна.
pub fn engine(class: &str) -> bool {
    ENGINES.contains(&class.to_lowercase().as_str())
}

/// Программа по полному пути к файлу. Имя важнее папки: Blender из Steam — это работа.
pub fn sort(path: &str) -> Sort {
    let path = path.replace('/', "\\").to_lowercase();
    let file = path.rsplit('\\').next().unwrap_or("");
    let name = file.strip_suffix(".exe").unwrap_or(file);
    if WORK.contains(&name) || WORK_BEGINS.iter().any(|begin| name.starts_with(begin)) {
        Sort::Is(Kind::Work)
    } else if GAME.contains(&name) {
        Sort::Is(Kind::Game)
    } else if REST.contains(&name) {
        Sort::Is(Kind::Rest)
    } else if BROWSERS.contains(&name) {
        Sort::Browser
    } else if GAME_DIRS.iter().any(|dir| path.contains(dir)) && !path.contains("\\launcher\\") && !ANY.contains(&name) || path.contains("\\runtime\\java-runtime-") {
        Sort::Is(Kind::Game)
    } else if name.is_empty() || name.ends_with(".scr") || ANY.contains(&name) || path.contains(":\\windows\\") || super::who::who(file) == super::Who::Passing || setup(name) {
        Sort::Any
    } else {
        Sort::New
    }
}

/// Установщики и обновления: мелькнут и уйдут.
fn setup(name: &str) -> bool {
    ["setup", "install", "unins", "update"].iter().any(|word| name.contains(word))
}

/// Вкладка браузера по заголовку окна: «Котики - YouTube и ещё 3 страницы - Личный: Microsoft Edge» — это отдых, «YouTube».
pub fn site(title: &str) -> Option<(Kind, String)> {
    let title = title.replace(['–', '—', '|', '·'], "-");
    title.split(" - ").flat_map(|part| part.split(": ")).find_map(|part| {
        // «(3) YouTube» — столько непросмотренных уведомлений.
        let part = part.trim().trim_start_matches(|c: char| c == '(' || c == ')' || c.is_ascii_digit()).trim();
        let low = part.to_lowercase();
        let found = SITES.iter().find(|(name, _)| low.strip_prefix(name).is_some_and(|rest| rest.is_empty() || more_tabs(rest)));
        found.map(|(name, kind)| (*kind, part.chars().take(name.chars().count()).collect()))
    })
}

/// Хвост, который дописывает Edge, когда вкладок несколько: « и ещё 3 страницы», « and 3 more pages».
fn more_tabs(rest: &str) -> bool {
    [" и ещё ", " та ще ", " і ще ", " and "].iter().any(|word| rest.strip_prefix(word).is_some_and(|tail| tail.starts_with(|c: char| c.is_ascii_digit())))
}

/// Что сейчас впереди.
#[derive(Clone, Copy, Debug, Default)]
pub struct Seen<'a> {
    pub path: &'a str,
    /// Как программа называется.
    pub name: &'a str,
    /// Заголовок окна — нужен только у браузера.
    pub title: &'a str,
    /// Окно похоже на игровое.
    pub engine: bool,
    /// Идёт игра на весь экран.
    pub game: bool,
}

/// О чём сказать странице.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "lowercase", tag = "what")]
pub enum Said {
    /// Занятие стало другим; name — по какой программе или вкладке это видно. kind пустой — человек надолго ушёл, судить не по чему.
    Now { kind: Option<Kind>, name: String },
    /// Незнакомой программой пользуются давно — можно спросить.
    New { exe: String, name: String, game: bool },
}

/// За сколько последних секунд судим.
const LOOK: u32 = 600;
/// Сколько из них нужно, чтобы назвать занятие: игра видна сразу, работа — за три минуты, отдых — за пять.
const GAME_FOR: u32 = 60;
const WORK_FOR: u32 = 180;
const REST_FOR: u32 = 300;
/// Сколько незнакомая программа должна пробыть впереди, чтобы о ней спросить, и через сколько напомнить, если спросить не вышло.
const NEW_FOR: u32 = 600;
const NEW_AGAIN: u32 = 300;
/// Не было столько — прежнее занятие уже ни о чём не говорит.
const GONE: u32 = 1800;

#[derive(Default)]
pub struct Doing {
    /// Последние минуты: сколько секунд и на что они похожи.
    past: VecDeque<(u32, Option<Kind>)>,
    now: Option<Kind>,
    /// Сколько прошло с тех пор, как это сказано.
    told: u32,
    away: u32,
    /// Сколько секунд впереди были незнакомые программы.
    new: HashMap<String, u32>,
    /// Ответы человека: exe → занятие; None — ни то, ни другое.
    know: HashMap<String, Option<Kind>>,
}

impl Doing {
    pub fn know(&mut self, apps: HashMap<String, Option<Kind>>) {
        self.know = apps;
    }

    /// Чем занят сейчас, если это видно.
    pub fn now(&self) -> Option<Kind> {
        self.now
    }

    fn total(&self, kind: Kind) -> u32 {
        self.past.iter().filter(|(_, k)| *k == Some(kind)).map(|(secs, _)| secs).sum()
    }

    fn verdict(&self) -> Option<Kind> {
        let (work, game, rest) = (self.total(Kind::Work), self.total(Kind::Game), self.total(Kind::Rest));
        if game >= GAME_FOR && game >= work && game >= rest {
            Some(Kind::Game)
        } else if work >= WORK_FOR && work >= rest {
            Some(Kind::Work)
        } else if rest >= REST_FOR && rest > work * 2 {
            Some(Kind::Rest)
        } else {
            None
        }
    }

    /// Один замер: secs — сколько прошло с прошлого, None — человека за ПК нет.
    pub fn tick(&mut self, secs: u32, seen: Option<Seen>) -> Option<Said> {
        let Some(seen) = seen else {
            self.away = self.away.saturating_add(secs);
            if self.away >= GONE && (self.now.is_some() || !self.past.is_empty()) {
                self.past.clear();
                return self.now.take().map(|_| Said::Now { kind: None, name: String::new() });
            }
            return None;
        };
        self.away = 0;
        let exe = seen.path.rsplit(['\\', '/']).next().unwrap_or("").to_lowercase();
        let known = self.know.get(&exe).copied();
        let sort = match known {
            _ if seen.game => Sort::Is(Kind::Game),
            Some(kind) => kind.map_or(Sort::Any, Sort::Is),
            None => sort(seen.path),
        };
        let tab = if sort == Sort::Browser { site(seen.title) } else { None };
        let kind = match sort {
            Sort::Is(kind) => Some(kind),
            _ => tab.as_ref().map(|(kind, _)| *kind),
        };
        self.past.push_back((secs, kind));
        let mut sum: u32 = self.past.iter().map(|(secs, _)| secs).sum();
        while sum > LOOK {
            sum -= self.past.pop_front().map_or(0, |(secs, _)| secs);
        }
        // Игра на весь экран видна сразу. Остальное — по последним десяти минутам, и раз в десять минут повторяется: выбранный руками
        // режим мог давно разойтись с тем, что человек делает.
        let now = if seen.game { Some(Kind::Game) } else { self.verdict() };
        self.told = self.told.saturating_add(secs);
        if now.is_some() && now == kind && (now != self.now || self.told >= LOOK) {
            (self.now, self.told) = (now, 0);
            return Some(Said::Now { kind: now, name: tab.map_or_else(|| seen.name.to_string(), |(_, name)| name) });
        }
        if sort == Sort::New {
            let spent = self.new.entry(exe.clone()).or_insert(0);
            *spent += secs;
            if *spent >= NEW_FOR {
                *spent = NEW_FOR - NEW_AGAIN;
                return Some(Said::New { exe, name: seen.name.to_string(), game: seen.engine });
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen(path: &str) -> Option<Seen<'_>> {
        Some(Seen { path, name: "Имя", ..Default::default() })
    }

    /// Программа впереди столько минут; вернёт всё, что за это время сказано.
    fn spend(doing: &mut Doing, minutes: u32, seen: Option<Seen>) -> Vec<Said> {
        (0..minutes * 12).filter_map(|_| doing.tick(5, seen)).collect()
    }

    fn now(kind: Kind) -> Said {
        Said::Now { kind: Some(kind), name: "Имя".into() }
    }

    const CODE: &str = "C:\\Users\\a\\AppData\\Local\\Programs\\Microsoft VS Code\\Code.exe";
    const VLC: &str = "C:\\Program Files\\VideoLAN\\VLC\\vlc.exe";

    #[test]
    fn sorts_programs() {
        for path in [CODE, "C:\\Program Files\\Microsoft Office\\root\\Office16\\WINWORD.EXE", "D:\\Steam\\steamapps\\common\\Blender\\blender.exe", "C:\\ProgramData\\Ableton Live 12 Suite.exe"] {
            assert_eq!(sort(path), Sort::Is(Kind::Work), "{path}");
        }
        for path in ["C:\\Program Files (x86)\\Steam\\steam.exe", "D:\\SteamLibrary\\steamapps\\common\\Terraria\\Terraria.exe", "C:\\Riot Games\\VALORANT\\live\\VALORANT.exe", "C:\\Users\\a\\AppData\\Roaming\\.minecraft\\runtime\\java-runtime-gamma\\bin\\javaw.exe"] {
            assert_eq!(sort(path), Sort::Is(Kind::Game), "{path}");
        }
        assert_eq!(sort(VLC), Sort::Is(Kind::Rest));
        assert_eq!(sort("C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe"), Sort::Browser);
        for path in ["C:\\Windows\\System32\\Taskmgr.exe", "C:\\Users\\a\\AppData\\Roaming\\Telegram Desktop\\Telegram.exe", "D:\\Steam\\steamapps\\common\\wallpaper_engine\\wallpaper64.exe", "C:\\Temp\\SomethingSetup.exe", "C:\\Users\\a\\AppData\\Local\\Saar\\saar.exe", "C:\\Program Files\\Java\\bin\\javaw.exe", ""] {
            assert_eq!(sort(path), Sort::Any, "{path}");
        }
        assert_eq!(sort("D:\\Tools\\LightBurn\\LightBurn.exe"), Sort::New);
    }

    #[test]
    fn lists_are_lowercase_and_do_not_overlap() {
        let lists = [WORK, GAME, REST, BROWSERS, ANY];
        for (i, list) in lists.iter().enumerate() {
            for name in *list {
                assert_eq!(*name, name.to_lowercase());
                assert!(!lists[i + 1..].iter().any(|other| other.contains(name)), "{name} дважды");
            }
        }
        assert!(SITES.iter().all(|(name, _)| *name == name.to_lowercase()));
    }

    #[test]
    fn reads_the_tab() {
        for title in ["Котики - YouTube - Google Chrome", "(3) Котики — YouTube — Mozilla Firefox", "Котики - YouTube и ещё 3 страницы - Личный: Microsoft\u{200b} Edge", "(5) YouTube - Google Chrome", "Cats - YouTube and 12 more pages - Personal - Microsoft Edge"] {
            assert_eq!(site(title), Some((Kind::Rest, "YouTube".into())), "{title}");
        }
        for title in ["Отчёт - Google Документы - Google Chrome", "Products · Shop · Shopify - Google Chrome", "Table Editor | Supabase — Mozilla Firefox"] {
            assert_eq!(site(title).map(|(kind, _)| kind), Some(Kind::Work), "{title}");
        }
        for title in ["как завести канал youtube - Поиск в Google - Google Chrome", "YouTube and I - Blog - Google Chrome", "Новая вкладка - Google Chrome", ""] {
            assert_eq!(site(title), None, "{title}");
        }
    }

    #[test]
    fn work_takes_three_minutes_rest_takes_longer() {
        let mut doing = Doing::default();
        assert_eq!(spend(&mut doing, 2, seen(CODE)), []);
        assert_eq!(spend(&mut doing, 2, seen(CODE)), [now(Kind::Work)], "названо один раз");
        assert_eq!(spend(&mut doing, 8, seen(CODE)), []);
        assert_eq!(spend(&mut doing, 2, seen(CODE)), [now(Kind::Work)], "и повторено через десять минут");
        // Пять минут кино среди работы — ещё не отдых: в последних десяти минутах работы столько же.
        assert_eq!(spend(&mut doing, 5, seen(VLC)), []);
        assert_eq!(spend(&mut doing, 3, seen(VLC)), [now(Kind::Rest)]);
        assert_eq!(spend(&mut doing, 4, seen(CODE)), [], "четыре минуты против шести");
        assert_eq!(spend(&mut doing, 2, seen(CODE)), [now(Kind::Work)]);
    }

    #[test]
    fn a_game_is_seen_at_once_and_lingers() {
        let mut doing = Doing::default();
        spend(&mut doing, 1, seen(CODE));
        let game = Some(Seen { path: "D:\\cs2.exe", name: "Имя", game: true, ..Default::default() });
        assert_eq!(doing.tick(5, game), Some(now(Kind::Game)), "с первого замера");
        spend(&mut doing, 20, game);
        assert_eq!(spend(&mut doing, 4, seen(CODE)), [], "сразу после игры режим ещё игровой");
        assert_eq!(spend(&mut doing, 2, seen(CODE)), [now(Kind::Work)]);
    }

    #[test]
    fn after_a_short_game_the_work_is_said_again() {
        let mut doing = Doing::default();
        spend(&mut doing, 6, seen(CODE));
        let game = Some(Seen { path: "D:\\cs2.exe", name: "Имя", game: true, ..Default::default() });
        assert_eq!(doing.tick(5, game), Some(now(Kind::Game)));
        assert_eq!(doing.tick(5, seen(CODE)), Some(now(Kind::Work)));
    }

    #[test]
    fn messengers_and_searching_change_nothing() {
        let mut doing = Doing::default();
        spend(&mut doing, 5, seen(CODE));
        assert_eq!(spend(&mut doing, 30, seen("C:\\Telegram Desktop\\Telegram.exe")), []);
        let video = Some(Seen { path: "C:\\chrome.exe", name: "Chrome", title: "Котики - YouTube - Google Chrome", ..Default::default() });
        assert_eq!(spend(&mut Doing::default(), 6, video), [Said::Now { kind: Some(Kind::Rest), name: "YouTube".into() }], "названа вкладка, а не браузер");
        let search = Some(Seen { path: "C:\\chrome.exe", name: "Chrome", title: "погода - Поиск в Google - Google Chrome", ..Default::default() });
        assert_eq!(spend(&mut doing, 30, search), []);
    }

    #[test]
    fn forgets_after_a_long_break() {
        let mut doing = Doing::default();
        spend(&mut doing, 5, seen(CODE));
        assert_eq!(spend(&mut doing, 20, None), []);
        assert_eq!(spend(&mut doing, 20, None), [Said::Now { kind: None, name: String::new() }]);
        assert_eq!(spend(&mut doing, 60, None), []);
        assert_eq!(spend(&mut doing, 4, seen(CODE)), [now(Kind::Work)], "вернулся к работе — сказано снова");
    }

    #[test]
    fn asks_about_a_stranger_and_remembers_the_answer() {
        let mut doing = Doing::default();
        let laser = "D:\\Tools\\LightBurn.exe";
        assert_eq!(spend(&mut doing, 9, seen(laser)), []);
        let ask = Said::New { exe: "lightburn.exe".into(), name: "Имя".into(), game: false };
        assert_eq!(spend(&mut doing, 2, seen(laser)), [ask.clone()]);
        assert_eq!(spend(&mut doing, 3, seen(laser)), []);
        assert_eq!(spend(&mut doing, 2, seen(laser)), [ask], "спросить не вышло — ещё раз через пять минут");
        doing.know(HashMap::from([("lightburn.exe".into(), Some(Kind::Work))]));
        assert_eq!(spend(&mut doing, 4, seen(laser)), [now(Kind::Work)]);
        doing.know(HashMap::from([("lightburn.exe".into(), None), ("code.exe".into(), Some(Kind::Rest))]));
        assert_eq!(spend(&mut doing, 30, seen(laser)), [], "«нет» — больше не спрашиваю");
        assert_eq!(spend(&mut doing, 6, seen(CODE)), [now(Kind::Rest)], "ответ важнее моего списка");
    }

    #[test]
    fn knows_a_game_window() {
        assert!(engine("UnityWndClass") && engine("SDL_app") && !engine("Chrome_WidgetWin_1"));
    }
}
