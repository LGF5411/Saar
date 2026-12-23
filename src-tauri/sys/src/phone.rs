//! Телефон и ПК: страница Saar, которую телефон открывает в домашнем Wi-Fi по QR-коду.
//! С телефона — фото, файлы, текст и ссылки; на телефон — то, что лежит на «Полке».
//!
//! Что нельзя, решено заранее: команд с телефона нет (только файлы и текст), из интернета сервер не виден —
//! он слушает один адрес домашней сети и отвечает только адресам домашних сетей. Код в ссылке одноразовый:
//! первый телефон, который её открыл, привязывает её к себе, другому нужен новый код. Чужие попытки считаются,
//! много разных — сервер закрывается. Полчаса без телефона — сеанс закончился.
use crate::lang::either;
use serde::Serialize;
use std::collections::HashSet;
use std::fs::{self, File, OpenOptions};
use std::hash::{Hash, Hasher};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::net::{IpAddr, Ipv4Addr, Shutdown, SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, Weak};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Порты сервера: берётся первый свободный. Правило брандмауэра открывает только их.
pub const PORTS: std::ops::RangeInclusive<u16> = 8722..=8726;

const HEAD_MAX: usize = 16 * 1024;
const TEXT_MAX: u64 = 200 * 1024;
/// Сколько соединений обслуживать разом: телефону хватает нескольких.
const BUSY_MAX: usize = 24;
/// Столько разных чужих кодов — и сервер закрывается: это уже подбор, а не старая вкладка.
const BAD_MAX: usize = 30;
/// Телефон молчит дольше — сеанс закончился, нужен новый код.
const DOOR_LIFE: Duration = Duration::from_secs(30 * 60);
/// Никто не пришёл и код на экране не показан — сервер закрывается.
const EMPTY_LIFE: Duration = Duration::from_secs(5 * 60);
/// Страница на телефоне спрашивает список раз в 2 с; тишина дольше — телефон уснул или страницу закрыли.
const NEAR: Duration = Duration::from_secs(7);

/// Что случилось — для островка.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Event {
    /// Телефон открыл страницу по коду.
    Joined { name: String },
    /// Кто сейчас подключён и на связи ли.
    Doors { list: Vec<Near> },
    /// Идёт файл с телефона: `n`-й из `of`.
    Progress { id: u64, name: String, got: u64, size: u64, n: u32, of: u32 },
    /// Файл с телефона сохранён.
    File { id: u64, name: String, path: String, size: u64, n: u32, of: u32 },
    /// Файл не дошёл.
    Failed { id: u64, name: String, why: String, n: u32, of: u32 },
    /// Текст или ссылка с телефона.
    Text { text: String },
    /// Телефон скачал файл с ПК.
    Taken { name: String },
    /// Сервер закрылся сам: `why` — idle (долго никого) или attack (подбирали код).
    Closed { why: String },
}

/// Подключённый телефон: имя («iPhone») и открыта ли страница прямо сейчас.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Near {
    pub name: String,
    pub on: bool,
}

/// Что отдать телефону: файл с «Полки» или текст (ссылка).
#[derive(Clone, Debug, PartialEq)]
pub enum Give {
    File(String),
    Text(String),
}

/// Строка списка на телефоне.
#[derive(Clone, Debug, Serialize)]
struct Offer {
    id: String,
    /// file · link · text
    kind: &'static str,
    name: String,
    size: u64,
    /// Картинка, которую телефон покажет сам: её можно сохранить в «Фото».
    photo: bool,
    #[serde(skip)]
    path: PathBuf,
    #[serde(skip_serializing_if = "String::is_empty")]
    text: String,
}

/// Дверь — один код из ссылки. Пока её никто не открыл, адреса нет; открыл — дверь только его.
struct Door {
    code: String,
    ip: Option<IpAddr>,
    name: String,
    seen: Instant,
}

#[derive(Default)]
struct Rooms {
    doors: Vec<Door>,
    offers: Vec<Offer>,
    bad: HashSet<String>,
}

type OnEvent = Box<dyn Fn(Event) + Send + Sync>;
type Thumb = Box<dyn Fn(&str) -> Option<Vec<u8>> + Send + Sync>;

pub struct Setup {
    pub ip: Ipv4Addr,
    pub ports: std::ops::RangeInclusive<u16>,
    /// Папка для файлов с телефона.
    pub dir: PathBuf,
    /// Страница для телефона целиком (стили и скрипт внутри).
    pub page: String,
    pub on: OnEvent,
    /// Миниатюра файла (PNG).
    pub thumb: Thumb,
}

struct Inner {
    addr: SocketAddr,
    dir: PathBuf,
    page: String,
    on: OnEvent,
    thumb: Thumb,
    rooms: Mutex<Rooms>,
    /// Код сейчас на экране: сервер не закрывается, даже если никого нет.
    showing: AtomicBool,
    stop: AtomicBool,
    busy: AtomicUsize,
    next: AtomicU64,
    /// Когда сервер в последний раз был нужен.
    used: Mutex<Instant>,
}

/// Открытый сервер. Пропал (drop) — закрылся.
pub struct Phone(Arc<Inner>);

impl Drop for Phone {
    fn drop(&mut self) {
        self.0.close();
    }
}

impl Phone {
    pub fn start(setup: Setup) -> io::Result<Phone> {
        let mut last = io::Error::new(io::ErrorKind::AddrInUse, "нет свободного порта");
        let mut listener = None;
        for port in setup.ports.clone() {
            match TcpListener::bind((setup.ip, port)) {
                Ok(l) => {
                    listener = Some(l);
                    break;
                }
                Err(e) => last = e,
            }
        }
        let listener = listener.ok_or(last)?;
        sweep(&setup.dir);
        let inner = Arc::new(Inner {
            addr: listener.local_addr()?,
            dir: setup.dir,
            page: setup.page,
            on: setup.on,
            thumb: setup.thumb,
            rooms: Mutex::new(Rooms::default()),
            showing: AtomicBool::new(true),
            stop: AtomicBool::new(false),
            busy: AtomicUsize::new(0),
            next: AtomicU64::new(1),
            used: Mutex::new(Instant::now()),
        });
        let server = inner.clone();
        std::thread::spawn(move || accept(server, listener));
        let watched = Arc::downgrade(&inner);
        std::thread::spawn(move || keep(watched));
        Ok(Phone(inner))
    }

    pub fn addr(&self) -> SocketAddr {
        self.0.addr
    }

    /// Сервер ещё открыт (мог закрыться сам).
    pub fn is_open(&self) -> bool {
        !self.0.stop.load(Ordering::SeqCst)
    }

    /// Ссылка для QR-кода с кодом, который ещё никто не открывал.
    pub fn link(&self) -> String {
        let mut rooms = self.0.rooms();
        let code = match rooms.doors.iter().find(|d| d.ip.is_none()) {
            Some(door) => door.code.clone(),
            None => {
                let code = secret();
                rooms.doors.push(Door { code: code.clone(), ip: None, name: String::new(), seen: Instant::now() });
                code
            }
        };
        format!("http://{}/{code}", self.0.addr)
    }

    /// Код на экране или уже нет.
    pub fn show(&self, on: bool) {
        self.0.showing.store(on, Ordering::SeqCst);
        self.0.touch();
    }

    /// Что телефон видит в списке «С ПК» — по порядку, первое сверху.
    pub fn give(&self, items: Vec<Give>) {
        let offers = items.into_iter().filter_map(offer).collect();
        self.0.rooms().offers = offers;
    }

    pub fn near(&self) -> Vec<Near> {
        self.0.near()
    }
}

impl Inner {
    fn rooms(&self) -> MutexGuard<'_, Rooms> {
        self.rooms.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn touch(&self) {
        *self.used.lock().unwrap_or_else(|e| e.into_inner()) = Instant::now();
    }

    fn near(&self) -> Vec<Near> {
        self.rooms().doors.iter().filter(|d| d.ip.is_some()).map(|d| Near { name: d.name.clone(), on: d.seen.elapsed() < NEAR }).collect()
    }

    fn close(&self) {
        if !self.stop.swap(true, Ordering::SeqCst) {
            // Поток приёма ждёт соединения — будим его своим.
            let _ = TcpStream::connect_timeout(&self.addr, Duration::from_millis(500));
        }
    }

    fn close_self(&self, why: &str) {
        if !self.stop.load(Ordering::SeqCst) {
            self.close();
            (self.on)(Event::Closed { why: why.to_string() });
        }
    }

    /// Впустить: код знакомый и дверь свободна или уже его. Первый вход занимает дверь.
    fn enter(&self, code: &str, ip: IpAddr, agent: &str) -> Result<(), Refusal> {
        let mut rooms = self.rooms();
        let Some(door) = rooms.doors.iter_mut().find(|d| same(&d.code, code)) else {
            rooms.bad.insert(code.chars().take(64).collect());
            let attack = rooms.bad.len() > BAD_MAX;
            drop(rooms);
            if attack {
                self.close_self("attack");
            }
            return Err(Refusal::Unknown);
        };
        match door.ip {
            Some(owner) if owner != ip => return Err(Refusal::Taken),
            Some(_) => door.seen = Instant::now(),
            None => {
                door.ip = Some(ip);
                door.name = device_name(agent).to_string();
                door.seen = Instant::now();
                let name = door.name.clone();
                drop(rooms);
                self.touch();
                (self.on)(Event::Joined { name });
                return Ok(());
            }
        }
        drop(rooms);
        self.touch();
        Ok(())
    }
}

enum Refusal {
    Unknown,
    Taken,
}

fn accept(inner: Arc<Inner>, listener: TcpListener) {
    loop {
        let got = listener.accept();
        if inner.stop.load(Ordering::SeqCst) {
            return;
        }
        let Ok((stream, peer)) = got else {
            std::thread::sleep(Duration::from_millis(200));
            continue;
        };
        if !home(peer.ip()) || inner.busy.load(Ordering::SeqCst) >= BUSY_MAX {
            continue;
        }
        let inner = inner.clone();
        inner.busy.fetch_add(1, Ordering::SeqCst);
        std::thread::spawn(move || {
            let _ = handle(&inner, stream, peer.ip());
            inner.busy.fetch_sub(1, Ordering::SeqCst);
        });
    }
}

/// Раз в секунду: кто на связи, не пора ли закрыться.
fn keep(inner: Weak<Inner>) {
    let mut last: Vec<Near> = Vec::new();
    loop {
        std::thread::sleep(Duration::from_secs(1));
        let Some(inner) = inner.upgrade() else { return };
        if inner.stop.load(Ordering::SeqCst) {
            return;
        }
        inner.rooms().doors.retain(|d| d.ip.is_none() || d.seen.elapsed() < DOOR_LIFE);
        let near = inner.near();
        let idle = inner.used.lock().unwrap_or_else(|e| e.into_inner()).elapsed();
        if near.is_empty() && !inner.showing.load(Ordering::SeqCst) && idle > EMPTY_LIFE {
            inner.close_self("idle");
            return;
        }
        if near != last {
            last = near.clone();
            (inner.on)(Event::Doors { list: near });
        }
    }
}

/* ---------- домашняя сеть ---------- */

/// Сетевая карта этого ПК и один её адрес.
#[derive(Clone, Debug)]
pub struct Adapter {
    /// Как её называет Windows: «Intel(R) Wi-Fi 6 AX200 160MHz».
    pub name: String,
    /// Вид по номеру IANA: 6 — кабель, 71 — Wi-Fi.
    pub kind: u32,
    pub up: bool,
    pub ip: Ipv4Addr,
    /// Есть выход наружу (роутер): у сетей виртуальных машин его обычно нет.
    pub gateway: bool,
    pub metric: u32,
}

/// Адрес, по которому этот ПК видно в домашней сети. VPN и сети виртуальных машин не годятся: телефон в них не попадёт.
pub fn lan_pick(list: &[Adapter]) -> Option<Ipv4Addr> {
    const FAKE: [&str; 15] = [
        "hyper-v virtual", "virtualbox", "vmware", "wsl", "tap-", "tap adapter", "tunnel", "wintun", "wireguard", "openvpn", "zerotier", "tailscale", "hamachi", "radmin", "bluetooth",
    ];
    list.iter()
        .filter(|a| a.up && a.gateway && matches!(a.kind, 6 | 71) && a.ip.is_private())
        .filter(|a| {
            let name = a.name.to_lowercase();
            !FAKE.iter().any(|f| name.contains(f))
        })
        .min_by_key(|a| a.metric)
        .map(|a| a.ip)
}

/* ---------- запрос и ответ ---------- */

struct Request {
    method: String,
    path: String,
    query: String,
    headers: Vec<(String, String)>,
    /// Начало тела, прочитанное вместе с заголовками.
    rest: Vec<u8>,
}

impl Request {
    fn header(&self, name: &str) -> &str {
        self.headers.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str()).unwrap_or("")
    }
    fn param(&self, name: &str) -> Option<String> {
        self.query.split('&').find_map(|pair| {
            let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
            (k == name).then(|| decode(v))
        })
    }
    fn length(&self) -> Option<u64> {
        self.header("content-length").parse().ok()
    }
}

/// Заголовки запроса. None — соединение без запроса: браузеры открывают такие про запас.
fn read_request(stream: &mut TcpStream) -> io::Result<Option<Request>> {
    let mut buf: Vec<u8> = Vec::with_capacity(2048);
    let mut chunk = [0u8; 2048];
    let end = loop {
        if let Some(i) = find(&buf, b"\r\n\r\n") {
            break i;
        }
        if buf.len() > HEAD_MAX {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let n = stream.read(&mut chunk)?;
        if n == 0 {
            return Ok(None);
        }
        buf.extend_from_slice(&chunk[..n]);
    };
    let head = String::from_utf8_lossy(&buf[..end]).into_owned();
    let mut lines = head.split("\r\n");
    let mut first = lines.next().unwrap_or("").split(' ');
    let (method, target) = (first.next().unwrap_or("").to_string(), first.next().unwrap_or(""));
    if !target.starts_with('/') {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let headers = lines.filter_map(|l| l.split_once(':')).map(|(k, v)| (k.trim().to_ascii_lowercase(), v.trim().to_string())).collect();
    Ok(Some(Request { method, path: path.to_string(), query: query.to_string(), headers, rest: buf[end + 4..].to_vec() }))
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

/// Общие для всех ответов заголовки: ничего не кэшировать, никуда не отдавать адрес страницы (в нём код),
/// не встраиваться в чужие сайты; скрипты и картинки — только свои.
const GUARD: &str = "Cache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nX-Content-Type-Options: nosniff\r\nCross-Origin-Resource-Policy: same-origin\r\nConnection: close\r\n";
const PAGE_CSP: &str = "Content-Security-Policy: default-src 'none'; img-src 'self' data: blob:; style-src 'unsafe-inline'; script-src 'unsafe-inline'; connect-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'\r\n";
const FILE_CSP: &str = "Content-Security-Policy: default-src 'none'; sandbox\r\n";

fn reply(stream: &mut TcpStream, status: &str, kind: &str, extra: &str, body: &[u8]) -> io::Result<()> {
    let head = format!("HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\n{GUARD}{extra}\r\n", body.len());
    stream.write_all(head.as_bytes())?;
    stream.write_all(body)?;
    stream.flush()
}

fn json(stream: &mut TcpStream, status: &str, value: serde_json::Value) -> io::Result<()> {
    reply(stream, status, "application/json; charset=utf-8", "", value.to_string().as_bytes())
}

/// Отказ до того, как прочитано тело: ответить и дочитать немного, иначе телефон увидит обрыв вместо ответа.
fn refuse(stream: &mut TcpStream, status: &str, why: &str) -> io::Result<()> {
    json(stream, status, serde_json::json!({ "ok": false, "why": why }))?;
    let _ = stream.shutdown(Shutdown::Write);
    let _ = stream.set_read_timeout(Some(Duration::from_millis(400)));
    let (mut left, mut buf, at) = (4 * 1024 * 1024usize, [0u8; 16 * 1024], Instant::now());
    while left > 0 && at.elapsed() < Duration::from_secs(2) {
        match stream.read(&mut buf) {
            Ok(n) if n > 0 => left = left.saturating_sub(n),
            _ => break,
        }
    }
    Ok(())
}

/// Страница без кода или с чужим кодом: что случилось и что делать.
fn sorry(title: &str, text: &str) -> String {
    format!(
        "<!doctype html><html lang=ru><meta charset=utf-8><meta name=viewport content='width=device-width,initial-scale=1'><title>Saar</title>\
<style>html{{background:#000;color:#f5f5f7;font:17px/1.45 -apple-system,system-ui,sans-serif}}body{{margin:0;min-height:100vh;display:flex;flex-direction:column;align-items:center;justify-content:center;padding:32px;box-sizing:border-box;text-align:center}}b{{font-size:22px}}p{{color:#a1a1a8;max-width:22em;margin:10px 0 0}}</style>\
<b>{title}</b><p>{text}</p></html>"
    )
}

fn handle(inner: &Arc<Inner>, mut stream: TcpStream, ip: IpAddr) -> io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(20)))?;
    stream.set_write_timeout(Some(Duration::from_secs(30)))?;
    let _ = stream.set_nodelay(true);
    let Some(req) = read_request(&mut stream)? else { return Ok(()) };
    // Обращаться можно только по нашему адресу: так чужой сайт не подсунет себя вместо Saar (DNS rebinding).
    let own = inner.addr.to_string();
    let origin = req.header("origin");
    if req.header("host") != own || !(origin.is_empty() || origin == "null" || origin == format!("http://{own}")) {
        return refuse(&mut stream, "421 Misdirected Request", either("чужой адрес", "wrong address"));
    }
    let (code, action) = {
        let path = req.path.trim_start_matches('/');
        path.split_once('/').unwrap_or((path, ""))
    };
    let html = "text/html; charset=utf-8";
    if code.is_empty() || code.contains('.') {      // «/», favicon.ico, robots.txt — кода тут нет, это не попытка подобрать
        let page = sorry(
            either("Нужен код", "You need the code"),
            either("На компьютере открой Saar: «Карман», потом «Телефон» — и наведи камеру на код", "On the computer open Saar: Pocket, then Phone, and point the camera at the code"),
        );
        return reply(&mut stream, "404 Not Found", html, PAGE_CSP, page.as_bytes());
    }
    if let Err(no) = inner.enter(code, ip, req.header("user-agent")) {
        let (status, why, title, text) = match no {
            Refusal::Unknown => ("410 Gone", "old", either("Код уже не действует", "This code no longer works"),
                either("На компьютере открой Saar: «Карман», потом «Телефон» — и наведи камеру на новый код", "On the computer open Saar: Pocket, then Phone, and point the camera at the new code")),
            Refusal::Taken => ("403 Forbidden", "taken", either("Код занят", "This code is taken"),
                either("Эту ссылку уже открыл другой телефон. На компьютере нажми «Ещё телефон» — появится новый код", "Another phone has already opened this link. On the computer press Another phone to get a new code")),
        };
        if action.is_empty() && req.method == "GET" {
            return reply(&mut stream, status, html, PAGE_CSP, sorry(title, text).as_bytes());
        }
        return refuse(&mut stream, status, why);
    }
    match (req.method.as_str(), action) {
        ("GET", "") => reply(&mut stream, "200 OK", html, PAGE_CSP, inner.page.as_bytes()),
        ("GET", "list") => {
            let items = inner.rooms().offers.clone();
            json(&mut stream, "200 OK", serde_json::json!({ "ok": true, "items": items }))
        }
        ("POST", "text") => take_text(inner, stream, req),
        ("POST", "file") => take_file(inner, stream, req),
        ("GET" | "HEAD", a) if a.starts_with("get/") => give_file(inner, stream, &req, &a[4..]),
        ("GET", a) if a.starts_with("thumb/") => {
            let path = inner.rooms().offers.iter().find(|o| o.id == a[6..]).map(|o| o.path.clone());
            match path.and_then(|p| (inner.thumb)(&p.to_string_lossy())) {
                Some(png) => reply(&mut stream, "200 OK", "image/png", FILE_CSP, &png),
                None => refuse(&mut stream, "404 Not Found", either("нет миниатюры", "no thumbnail")),
            }
        }
        _ => refuse(&mut stream, "404 Not Found", either("нет такого", "no such page")),
    }
}

/// curl и старые программы ждут разрешения, прежде чем слать тело.
fn go_on(stream: &mut TcpStream, req: &Request) -> io::Result<()> {
    if req.header("expect").eq_ignore_ascii_case("100-continue") && req.rest.is_empty() {
        stream.write_all(b"HTTP/1.1 100 Continue\r\n\r\n")?;
    }
    Ok(())
}

fn take_text(inner: &Arc<Inner>, mut stream: TcpStream, req: Request) -> io::Result<()> {
    let Some(len) = req.length() else { return refuse(&mut stream, "411 Length Required", either("нет длины", "no length given")) };
    if len > TEXT_MAX {
        return refuse(&mut stream, "413 Content Too Large", either("слишком длинный текст", "the text is too long"));
    }
    go_on(&mut stream, &req)?;
    let mut body = req.rest;
    body.truncate(len as usize);
    let have = body.len();
    body.resize(len as usize, 0);
    stream.read_exact(&mut body[have..])?;
    let text = String::from_utf8_lossy(&body).replace('\0', "").trim().to_string();
    if text.is_empty() {
        return refuse(&mut stream, "400 Bad Request", either("пустой текст", "the text is empty"));
    }
    (inner.on)(Event::Text { text });
    json(&mut stream, "200 OK", serde_json::json!({ "ok": true }))
}

/// Файл с телефона: пишем рядом под временным именем, дошёл целиком — получает своё.
fn take_file(inner: &Arc<Inner>, mut stream: TcpStream, req: Request) -> io::Result<()> {
    let Some(size) = req.length() else { return refuse(&mut stream, "411 Length Required", either("нет длины", "no length given")) };
    let name = safe_name(&req.param("name").unwrap_or_default());
    let num = |key: &str| req.param(key).and_then(|v| v.parse::<u32>().ok()).unwrap_or(1).clamp(1, 9999);
    let (n, of) = (num("n"), num("of"));
    let id = inner.next.fetch_add(1, Ordering::SeqCst);
    let fail = |why: String| (inner.on)(Event::Failed { id, name: name.clone(), why, n, of });

    let temp = inner.dir.join(format!("~{}.saar", secret()));
    let opened = fs::create_dir_all(&inner.dir).and_then(|_| OpenOptions::new().write(true).create_new(true).open(&temp)).and_then(|f| {
        f.set_len(size)?;      // место занимаем сразу: не хватает — известно до передачи, а не в конце
        Ok(f)
    });
    let mut file = match opened {
        Ok(f) => f,
        Err(e) => {
            let _ = fs::remove_file(&temp);
            let why = disk_error(&e);
            fail(why.clone());
            return refuse(&mut stream, "507 Insufficient Storage", &why);
        }
    };
    go_on(&mut stream, &req)?;
    let got = receive(&mut stream, &mut file, &req.rest, size, &inner.stop, |got| {
        inner.touch();
        (inner.on)(Event::Progress { id, name: name.clone(), got, size, n, of });
    });
    if let Err(e) = got {
        drop(file);
        let _ = fs::remove_file(&temp);
        let lost = matches!(e.kind(), io::ErrorKind::UnexpectedEof | io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock | io::ErrorKind::ConnectionReset | io::ErrorKind::ConnectionAborted);
        let why = if lost { either("связь прервалась", "the connection was lost").to_string() } else { disk_error(&e) };
        fail(why.clone());
        return refuse(&mut stream, "500 Internal Server Error", &why);
    }
    // Дата снимка остаётся настоящей: фото с телефона встают по порядку.
    if let Some(ms) = req.param("t").and_then(|v| v.parse::<u64>().ok()).filter(|ms| *ms > 0) {
        let _ = file.set_modified(UNIX_EPOCH + Duration::from_millis(ms.min(now_ms())));
    }
    drop(file);
    let path = match settle(&temp, &inner.dir, &name) {
        Ok(path) => path,
        Err(e) => {
            let _ = fs::remove_file(&temp);
            let why = disk_error(&e);
            fail(why.clone());
            return refuse(&mut stream, "500 Internal Server Error", &why);
        }
    };
    if is_program(&path) {
        mark_foreign(&path);
    }
    let saved = path.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
    (inner.on)(Event::File { id, name: saved.clone(), path: path.to_string_lossy().into_owned(), size, n, of });
    json(&mut stream, "200 OK", serde_json::json!({ "ok": true, "name": saved }))
}

/// Тело запроса в файл. О ходе — не чаще пяти раз в секунду. Сервер закрыли — передача обрывается сразу.
fn receive(stream: &mut TcpStream, file: &mut File, start: &[u8], size: u64, stop: &AtomicBool, mut told: impl FnMut(u64)) -> io::Result<()> {
    let first = &start[..start.len().min(size as usize)];
    file.write_all(first)?;
    let mut got = first.len() as u64;
    told(got);
    let mut at = Instant::now();
    let mut buf = vec![0u8; 256 * 1024];
    while got < size {
        if stop.load(Ordering::SeqCst) {
            return Err(io::ErrorKind::ConnectionAborted.into());
        }
        let want = buf.len().min((size - got) as usize);
        let n = match stream.read(&mut buf[..want]) {
            Ok(0) => return Err(io::ErrorKind::UnexpectedEof.into()),
            Ok(n) => n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        };
        file.write_all(&buf[..n])?;
        got += n as u64;
        if at.elapsed() > Duration::from_millis(200) {
            at = Instant::now();
            told(got);
        }
    }
    file.flush()
}

/// Убрать недокачанное с прошлого раза — Saar закрыли посреди передачи. Только свои временные файлы: «~<20 знаков>.saar».
fn sweep(dir: &Path) {
    for file in fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = file.file_name().to_string_lossy().into_owned();
        let own = name.strip_prefix('~').and_then(|n| n.strip_suffix(".saar"));
        if own.is_some_and(|n| n.len() == 20 && n.bytes().all(|b| b.is_ascii_alphanumeric())) {
            let _ = fs::remove_file(file.path());
        }
    }
}

/// Дать готовому файлу своё имя, ничего не затерев: занято — «имя (2).jpg».
fn settle(temp: &Path, dir: &Path, name: &str) -> io::Result<PathBuf> {
    let (stem, ext) = split_ext(name);
    for i in 1..1000 {
        let file = match (i, ext) {
            (1, "") => stem.to_string(),
            (1, e) => format!("{stem}.{e}"),
            (i, "") => format!("{stem} ({i})"),
            (i, e) => format!("{stem} ({i}).{e}"),
        };
        let path = dir.join(file);
        // Имя занимаем пустым файлом и только потом кладём на его место готовый: rename в Windows затирает молча.
        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(_) => return fs::rename(temp, &path).map(|_| path),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    Err(io::ErrorKind::AlreadyExists.into())
}

fn give_file(inner: &Arc<Inner>, mut stream: TcpStream, req: &Request, id: &str) -> io::Result<()> {
    let found = inner.rooms().offers.iter().find(|o| o.id == id && o.kind == "file").cloned();
    let Some((offer, mut file)) = found.and_then(|o| File::open(&o.path).ok().map(|f| (o, f))) else {
        return refuse(&mut stream, "404 Not Found", either("файла уже нет", "the file is gone"));
    };
    let size = file.metadata()?.len();
    let save = req.param("dl").is_some();
    let kind = content_type(&offer.name);
    // Показать сам телефон может картинку, видео, звук и PDF; остальное — только скачать: чужая страница
    // с «Полки» не должна открыться под адресом Saar.
    let inline = !save && kind != "application/octet-stream";
    let range = parse_range(req.header("range"), size);
    let (status, from, len) = match range {
        Range::Whole => ("200 OK", 0, size),
        Range::Part(from, to) => ("206 Partial Content", from, to - from + 1),
        Range::Bad => {
            return reply(&mut stream, "416 Range Not Satisfiable", "text/plain", &format!("Content-Range: bytes */{size}\r\n"), b"");
        }
    };
    let part = if status.starts_with("206") { format!("Content-Range: bytes {from}-{}/{size}\r\n", from + len - 1) } else { String::new() };
    let head = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {len}\r\nAccept-Ranges: bytes\r\n{part}Content-Disposition: {}; filename*=UTF-8''{}\r\n{GUARD}{FILE_CSP}\r\n",
        if inline { "inline" } else { "attachment" },
        encode(&offer.name),
    );
    stream.write_all(head.as_bytes())?;
    if req.method == "HEAD" {
        return Ok(());
    }
    file.seek(SeekFrom::Start(from))?;
    let (mut left, mut buf) = (len, vec![0u8; 256 * 1024]);
    while left > 0 && !inner.stop.load(Ordering::SeqCst) {
        let want = buf.len().min(left as usize);
        let n = file.read(&mut buf[..want])?;
        if n == 0 {
            return Ok(());      // файл стал короче, пока отдавали
        }
        stream.write_all(&buf[..n])?;
        left -= n as u64;
        inner.touch();
    }
    stream.flush()?;
    if save && left == 0 && from + len == size {
        (inner.on)(Event::Taken { name: offer.name });
    }
    Ok(())
}

/* ---------- мелочи ---------- */

fn offer(give: Give) -> Option<Offer> {
    match give {
        Give::File(path) => {
            let path = PathBuf::from(path);
            let meta = fs::metadata(&path).ok().filter(|m| m.is_file())?;
            let name = path.file_name()?.to_string_lossy().into_owned();
            let photo = content_type(&name).starts_with("image/");
            Some(Offer { id: id_of(&path), kind: "file", name, size: meta.len(), photo, path, text: String::new() })
        }
        Give::Text(text) => {
            let text = text.trim().to_string();
            let link = !text.contains(char::is_whitespace) && (text.starts_with("https://") || text.starts_with("http://"));
            (!text.is_empty()).then(|| Offer { id: id_of(&text), kind: if link { "link" } else { "text" }, name: String::new(), size: 0, photo: false, path: PathBuf::new(), text })
        }
    }
}

/// Номер строки списка: одинаковый, пока файл лежит на «Полке», — телефон не перерисовывает её заново.
fn id_of(what: &impl Hash) -> String {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    what.hash(&mut h);
    format!("{:016x}", h.finish())
}

/// Код в ссылке: 20 знаков, ~119 бит — подобрать нельзя.
pub(crate) fn secret() -> String {
    const ABC: &[u8; 62] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";
    let mut out = String::with_capacity(20);
    let mut buf = [0u8; 64];
    while out.len() < 20 {
        getrandom::fill(&mut buf).expect("Windows не дала случайных чисел");
        // Байты от 248 и выше пропускаем: иначе первые буквы алфавита выпадали бы чаще.
        out.extend(buf.iter().filter(|b| **b < 248).take(20 - out.len()).map(|b| ABC[(*b % 62) as usize] as char));
    }
    out
}

/// Сравнение без ранней остановки: по времени ответа код не угадать.
fn same(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// Адрес домашней сети (или сам этот ПК — для проверки).
fn home(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => v4.is_private() || v4.is_link_local() || v4.is_loopback(),
        IpAddr::V6(_) => false,
    }
}

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

/// Что за телефон — по строке браузера. Модель браузеры не говорят.
fn device_name(agent: &str) -> &'static str {
    if agent.contains("iPhone") {
        "iPhone"
    } else if agent.contains("iPad") {
        "iPad"
    } else if agent.contains("Android") {
        "Android"
    } else if agent.contains("Macintosh") {
        either("Mac или iPad", "Mac or iPad")      // iPad представляется компьютером
    } else {
        either("Телефон", "Phone")
    }
}

fn disk_error(e: &io::Error) -> String {
    match e.raw_os_error() {
        Some(112) | Some(39) | Some(28) => either("на диске ПК не хватает места", "the PC disk is full").to_string(),      // ERROR_DISK_FULL, ERROR_HANDLE_DISK_FULL, ENOSPC
        _ => crate::say!("ПК не смог сохранить файл ({e})", "the PC could not save the file ({e})"),
    }
}

/// Имя и расширение: «фото.jpg» → («фото», «jpg»). Длинный «хвост» — не расширение.
fn split_ext(name: &str) -> (&str, &str) {
    match name.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() && !ext.is_empty() && ext.len() <= 10 => (stem, ext),
        _ => (name, ""),
    }
}

/// Имя файла с телефона → безопасное имя для Windows: без папок, без запрещённых и невидимых знаков
/// (разворот текста U+202E прячет настоящее расширение), не служебное (CON, NUL), не длиннее 120 знаков.
pub fn safe_name(raw: &str) -> String {
    let last = raw.rsplit(['/', '\\']).next().unwrap_or("");
    let hidden = |c: char| c.is_control() || matches!(c, '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2060}'..='\u{2069}' | '\u{FEFF}');
    let clean: String = last.chars().filter(|c| !hidden(*c)).map(|c| if matches!(c, '<' | '>' | ':' | '"' | '|' | '?' | '*') { '_' } else { c }).collect();
    let clean = clean.trim().trim_start_matches('.').trim_end_matches(['.', ' ']).trim_start();
    if clean.is_empty() {
        return either("Файл с телефона", "File from phone").to_string();
    }
    let (stem, ext) = split_ext(clean);
    let stem: String = stem.chars().take(110).collect();
    let stem = stem.trim_end_matches(['.', ' ']);
    let upper = stem.split('.').next().unwrap_or("").trim().to_ascii_uppercase();
    let numbered = |p: &str| upper.strip_prefix(p).is_some_and(|d| d.len() == 1 && d.as_bytes()[0].is_ascii_digit());
    let reserved = matches!(upper.as_str(), "CON" | "PRN" | "AUX" | "NUL") || numbered("COM") || numbered("LPT");
    let stem = if reserved { format!("_{stem}") } else { stem.to_string() };
    if ext.is_empty() {
        stem
    } else {
        format!("{stem}.{ext}")
    }
}

/// Программы, документы с макросами и архивы (в них бывают программы) получают «метку интернета», как скачанное
/// браузером: перед запуском Windows спросит, а Word откроет без макросов.
fn is_program(path: &Path) -> bool {
    let ext = path.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    matches!(
        ext.as_str(),
        "exe" | "msi" | "msix" | "appx" | "bat" | "cmd" | "com" | "scr" | "pif" | "ps1" | "vbs" | "vbe" | "js" | "jse" | "wsf" | "hta" | "lnk" | "url" | "reg" | "jar" | "cpl" | "msc" | "iso" | "img" | "vhd" | "vhdx"
            | "docm" | "dotm" | "xlsm" | "xltm" | "xlam" | "xll" | "pptm" | "one" | "chm" | "application" | "appref-ms" | "library-ms" | "search-ms"
            | "zip" | "rar" | "7z" | "cab" | "tar" | "gz"
    )
}

#[cfg(windows)]
fn mark_foreign(path: &Path) {
    let mut stream = path.as_os_str().to_os_string();
    stream.push(":Zone.Identifier");
    let _ = fs::write(stream, "[ZoneTransfer]\r\nZoneId=3\r\n");
}
#[cfg(not(windows))]
fn mark_foreign(_: &Path) {}

fn content_type(name: &str) -> &'static str {
    let ext = split_ext(name).1.to_ascii_lowercase();
    match ext.as_str() {
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "avif" => "image/avif",
        "heic" | "heif" => "image/heic",
        "bmp" => "image/bmp",
        "mp4" | "m4v" => "video/mp4",
        "mov" => "video/quicktime",
        "webm" => "video/webm",
        "mp3" => "audio/mpeg",
        "m4a" | "aac" => "audio/mp4",
        "wav" => "audio/wav",
        "ogg" | "opus" => "audio/ogg",
        "flac" => "audio/flac",
        "pdf" => "application/pdf",
        _ => "application/octet-stream",
    }
}

#[derive(Debug, PartialEq)]
enum Range {
    Whole,
    Part(u64, u64),
    Bad,
}

/// «bytes=0-1», «bytes=500-», «bytes=-500» — одним куском (iPhone без этого не проигрывает видео).
fn parse_range(header: &str, size: u64) -> Range {
    let Some(spec) = header.trim().strip_prefix("bytes=") else { return Range::Whole };
    if spec.contains(',') {
        return Range::Whole;      // несколько кусков разом — проще отдать целиком, так можно
    }
    let Some((from, to)) = spec.split_once('-') else { return Range::Whole };
    let (from, to) = (from.trim(), to.trim());
    if from.is_empty() {
        return match to.parse::<u64>() {
            Ok(n) if n > 0 && size > 0 => Range::Part(size.saturating_sub(n), size - 1),
            _ => Range::Bad,
        };
    }
    let Ok(from) = from.parse::<u64>() else { return Range::Whole };
    let to = if to.is_empty() { size.saturating_sub(1) } else { to.parse::<u64>().unwrap_or(0).min(size.saturating_sub(1)) };
    if from >= size || to < from {
        Range::Bad
    } else {
        Range::Part(from, to)
    }
}

/// %D1%84 → «ф»; «+» остаётся плюсом: телефон кодирует через encodeURIComponent.
fn decode(s: &str) -> String {
    let b = s.as_bytes();
    let hex = |c: u8| (c as char).to_digit(16);
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let (Some(h), Some(l)) = (hex(b[i + 1]), hex(b[i + 2])) {
                out.push((h * 16 + l) as u8);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn encode(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        assert_eq!(safe_name("IMG_0012.JPG"), "IMG_0012.JPG");
        assert_eq!(safe_name("../../etc/passwd"), "passwd");
        assert_eq!(safe_name("C:\\Windows\\a.exe"), "a.exe");
        assert_eq!(safe_name("a:b*c?.png"), "a_b_c_.png");
        assert_eq!(safe_name("отчёт за декабрь.pdf"), "отчёт за декабрь.pdf");
        assert_eq!(safe_name("CON.txt"), "_CON.txt");
        assert_eq!(safe_name("com1"), "_com1");
        assert_eq!(safe_name("common.txt"), "common.txt");
        assert_eq!(safe_name("  ..hidden. "), "hidden");
        assert_eq!(safe_name("фото\u{202E}gpj.exe"), "фотоgpj.exe");
        assert_eq!(safe_name("a\0b\r\n.txt"), "ab.txt");
        assert_eq!(safe_name(""), "Файл с телефона");
        assert_eq!(safe_name("///"), "Файл с телефона");
        let long = safe_name(&format!("{}.jpeg", "я".repeat(400)));
        assert!(long.chars().count() <= 120 && long.ends_with(".jpeg"));
    }

    #[test]
    fn ranges() {
        assert_eq!(parse_range("", 10), Range::Whole);
        assert_eq!(parse_range("bytes=0-1", 10), Range::Part(0, 1));
        assert_eq!(parse_range("bytes=4-", 10), Range::Part(4, 9));
        assert_eq!(parse_range("bytes=-3", 10), Range::Part(7, 9));
        assert_eq!(parse_range("bytes=0-99", 10), Range::Part(0, 9));
        assert_eq!(parse_range("bytes=10-", 10), Range::Bad);
        assert_eq!(parse_range("bytes=0-", 0), Range::Bad);
        assert_eq!(parse_range("bytes=0-1,4-5", 10), Range::Whole);
    }

    #[test]
    fn percent() {
        assert_eq!(decode("%D1%84%D0%BE%D1%82%D0%BE+1.jpg"), "фото+1.jpg");
        assert_eq!(decode("100%"), "100%");
        assert_eq!(decode(&encode("отпуск & море?.png")), "отпуск & море?.png");
    }

    #[test]
    fn secrets() {
        let (a, b) = (secret(), secret());
        assert!(a.len() == 20 && a != b && a.chars().all(|c| c.is_ascii_alphanumeric()));
        assert!(same(&a, &a.clone()) && !same(&a, &b) && !same(&a, &a[..19]));
    }

    /* ---------- настоящий сервер на этом же компьютере ---------- */

    struct Bench {
        phone: Phone,
        dir: PathBuf,
        seen: Arc<Mutex<Vec<Event>>>,
    }

    fn bench(tag: &str) -> Bench {
        let dir = std::env::temp_dir().join(format!("saar-phone-{tag}-{}", secret()));
        let seen: Arc<Mutex<Vec<Event>>> = Arc::default();
        let log = seen.clone();
        let phone = Phone::start(Setup {
            ip: Ipv4Addr::LOCALHOST,
            ports: 0..=0,      // любой свободный: тесты идут разом
            dir: dir.join("in"),
            page: "страница".to_string(),
            on: Box::new(move |e| log.lock().unwrap().push(e)),
            thumb: Box::new(|_| Some(vec![1, 2, 3])),
        })
        .unwrap();
        fs::create_dir_all(&dir).unwrap();
        Bench { phone, dir, seen }
    }

    impl Bench {
        /// Запрос с адреса `from` (127.0.0.1 или 127.0.0.2 — «другой телефон»). Ответ: заголовки и тело.
        fn ask(&self, from: &str, head: &str, body: &[u8]) -> (String, Vec<u8>) {
            let mut s = connect(from, self.phone.addr());
            s.write_all(head.replace("HOST", &self.phone.addr().to_string()).as_bytes()).unwrap();
            let _ = s.write_all(body);
            let mut out = Vec::new();
            let _ = s.read_to_end(&mut out);
            let end = find(&out, b"\r\n\r\n").unwrap_or(out.len());
            (String::from_utf8_lossy(&out[..end]).into_owned(), out.get(end + 4..).unwrap_or(&[]).to_vec())
        }
        fn get(&self, from: &str, path: &str) -> (String, Vec<u8>) {
            self.ask(from, &format!("GET {path} HTTP/1.1\r\nHost: HOST\r\nUser-Agent: Mozilla/5.0 (iPhone; CPU iPhone OS 18_0)\r\n\r\n"), b"")
        }
        fn code(&self) -> String {
            self.phone.link().rsplit('/').next().unwrap().to_string()
        }
        fn events(&self) -> Vec<Event> {
            self.seen.lock().unwrap().clone()
        }
    }

    impl Drop for Bench {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.dir);
        }
    }

    /// Соединение с выбранного адреса петли. В Linux вся сеть 127.0.0.0/8 — свой компьютер.
    fn connect(from: &str, to: SocketAddr) -> TcpStream {
        if from == "127.0.0.1" {
            return TcpStream::connect(to).unwrap();
        }
        let std::net::SocketAddr::V4(to) = to else { unreachable!() };
        let from: Ipv4Addr = from.parse().unwrap();
        tests_bind::connect_from(from, to)
    }

    /// std не умеет выбрать свой адрес до соединения — в тестах просим libc напрямую.
    mod tests_bind {
        use std::net::{Ipv4Addr, SocketAddrV4, TcpStream};
        #[cfg(target_os = "linux")]
        pub fn connect_from(from: Ipv4Addr, to: SocketAddrV4) -> TcpStream {
            use std::os::fd::FromRawFd;
            #[repr(C)]
            struct In {
                family: u16,
                port: u16,
                addr: [u8; 4],
                zero: [u8; 8],
            }
            extern "C" {
                fn socket(a: i32, b: i32, c: i32) -> i32;
                fn bind(fd: i32, addr: *const In, len: u32) -> i32;
                fn connect(fd: i32, addr: *const In, len: u32) -> i32;
            }
            unsafe {
                let fd = socket(2, 1, 0);
                let a = In { family: 2, port: 0, addr: from.octets(), zero: [0; 8] };
                assert_eq!(bind(fd, &a, 16), 0);
                let b = In { family: 2, port: to.port().to_be(), addr: to.ip().octets(), zero: [0; 8] };
                assert_eq!(connect(fd, &b, 16), 0);
                TcpStream::from_raw_fd(fd)
            }
        }
        #[cfg(not(target_os = "linux"))]
        pub fn connect_from(_: Ipv4Addr, to: SocketAddrV4) -> TcpStream {
            TcpStream::connect(to).unwrap()
        }
    }

    #[test]
    fn code_belongs_to_first_phone() {
        let b = bench("doors");
        let code = b.code();
        assert_eq!(b.code(), code, "код на экране не меняется, пока его никто не открыл");
        let (head, body) = b.get("127.0.0.1", &format!("/{code}"));
        assert!(head.starts_with("HTTP/1.1 200"), "{head}");
        assert_eq!(body, "страница".as_bytes());
        assert!(head.contains("Referrer-Policy: no-referrer") && head.contains("Cache-Control: no-store") && head.contains("default-src 'none'"));
        assert_ne!(b.code(), code, "после входа на экране новый код");
        // Тот же телефон входит снова, другой — нет.
        assert!(b.get("127.0.0.1", &format!("/{code}/list")).0.starts_with("HTTP/1.1 200"));
        if cfg!(target_os = "linux") {
            let (head, body) = b.get("127.0.0.2", &format!("/{code}"));
            assert!(head.starts_with("HTTP/1.1 403"), "{head}");
            assert!(String::from_utf8_lossy(&body).contains("другой телефон"));
        }
        assert!(b.events().contains(&Event::Joined { name: "iPhone".into() }));
        assert_eq!(b.phone.near(), vec![Near { name: "iPhone".into(), on: true }]);
    }

    #[test]
    fn strangers_stay_out() {
        let b = bench("strangers");
        let code = b.code();
        assert!(b.get("127.0.0.1", "/").0.starts_with("HTTP/1.1 404"));
        assert!(b.get("127.0.0.1", "/favicon.ico").0.starts_with("HTTP/1.1 404"));
        assert!(b.get("127.0.0.1", "/AAAAAAAAAAAAAAAAAAAA").0.starts_with("HTTP/1.1 410"));
        // Чужое имя сайта вместо нашего адреса и чужой источник.
        let rebind = b.ask("127.0.0.1", &format!("GET /{code} HTTP/1.1\r\nHost: evil.example\r\n\r\n"), b"");
        assert!(rebind.0.starts_with("HTTP/1.1 421"), "{}", rebind.0);
        let cross = b.ask("127.0.0.1", &format!("POST /{code}/text HTTP/1.1\r\nHost: HOST\r\nOrigin: http://evil.example\r\nContent-Length: 2\r\n\r\n"), b"hi");
        assert!(cross.0.starts_with("HTTP/1.1 421"), "{}", cross.0);
        assert!(b.phone.near().is_empty() && b.events().is_empty(), "никто не вошёл");
        // Старая вкладка со своим кодом — не подбор: одинаковый код считается один раз.
        for _ in 0..60 {
            b.get("127.0.0.1", "/BBBBBBBBBBBBBBBBBBBB/list");
        }
        assert!(b.phone.is_open());
        // А много разных — подбор: сервер закрывается.
        for i in 0..=BAD_MAX {
            if b.phone.is_open() {
                b.get("127.0.0.1", &format!("/CCCCCCCCCCCCCCCCCC{i:02}"));
            }
        }
        assert!(!b.phone.is_open());
        assert!(b.events().contains(&Event::Closed { why: "attack".into() }));
    }

    #[test]
    fn file_arrives_whole() {
        let b = bench("file");
        let code = b.code();
        b.get("127.0.0.1", &format!("/{code}"));
        let data: Vec<u8> = (0..700_000u32).map(|i| (i * 7 % 251) as u8).collect();
        let post = |name: &str, body: &[u8], len: usize| {
            b.ask("127.0.0.1", &format!("POST /{code}/file?name={}&n=1&of=2&t=1700000000000 HTTP/1.1\r\nHost: HOST\r\nContent-Length: {len}\r\n\r\n", encode(name)), body)
        };
        let (head, body) = post("море.jpg", &data, data.len());
        assert!(head.starts_with("HTTP/1.1 200"), "{head}");
        assert!(String::from_utf8_lossy(&body).contains("море.jpg"));
        assert_eq!(fs::read(b.dir.join("in/море.jpg")).unwrap(), data);
        let modified = fs::metadata(b.dir.join("in/море.jpg")).unwrap().modified().unwrap();
        assert_eq!(modified.duration_since(UNIX_EPOCH).unwrap().as_secs(), 1_700_000_000);
        // Такое же имя не затирает прежний файл.
        post("море.jpg", b"second", 6);
        assert_eq!(fs::read(b.dir.join("in/море (2).jpg")).unwrap(), b"second");
        assert_eq!(fs::read(b.dir.join("in/море.jpg")).unwrap().len(), data.len());
        // Пустой файл — тоже файл.
        assert!(post("пусто.txt", b"", 0).0.starts_with("HTTP/1.1 200"));
        // Имя с папками остаётся в папке приёма.
        post("..\\..\\up.txt", b"x", 1);
        assert!(b.dir.join("in/up.txt").exists() && !b.dir.join("up.txt").exists());
        let ev = b.events();
        assert!(ev.iter().any(|e| matches!(e, Event::Progress { got, size, .. } if *size == 700_000 && *got <= *size)));
        assert!(ev.iter().any(|e| matches!(e, Event::File { name, size, n: 1, of: 2, .. } if name == "море.jpg" && *size == 700_000)));
    }

    #[test]
    fn broken_file_leaves_nothing() {
        let b = bench("broken");
        let code = b.code();
        b.get("127.0.0.1", &format!("/{code}"));
        {
            let mut s = connect("127.0.0.1", b.phone.addr());
            s.write_all(format!("POST /{code}/file?name=a.bin HTTP/1.1\r\nHost: {}\r\nContent-Length: 1000\r\n\r\n", b.phone.addr()).as_bytes()).unwrap();
            s.write_all(&[7u8; 100]).unwrap();
        }      // соединение закрылось посреди файла
        for _ in 0..50 {
            if b.events().iter().any(|e| matches!(e, Event::Failed { .. })) {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(b.events().iter().any(|e| matches!(e, Event::Failed { why, .. } if why == "связь прервалась")), "{:?}", b.events());
        assert_eq!(fs::read_dir(b.dir.join("in")).unwrap().count(), 0, "недокачанный файл убран");
    }

    #[test]
    fn closing_cuts_the_transfer() {
        let b = bench("cut");
        let code = b.code();
        b.get("127.0.0.1", &format!("/{code}"));
        let mut s = connect("127.0.0.1", b.phone.addr());
        s.write_all(format!("POST /{code}/file?name=a.bin HTTP/1.1\r\nHost: {}\r\nContent-Length: 100000000\r\n\r\n", b.phone.addr()).as_bytes()).unwrap();
        s.write_all(&[7u8; 1000]).unwrap();
        std::thread::sleep(Duration::from_millis(100));
        b.phone.0.close();
        let at = Instant::now();
        while s.write_all(&[7u8; 1000]).is_ok() && at.elapsed() < Duration::from_secs(5) {
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(at.elapsed() < Duration::from_secs(5), "«Отключить» обрывает и то, что идёт");
        assert!(b.events().iter().any(|e| matches!(e, Event::Failed { .. })));
        assert_eq!(fs::read_dir(b.dir.join("in")).unwrap().count(), 0);
    }

    #[test]
    fn leftovers_are_swept() {
        let dir = std::env::temp_dir().join(format!("saar-phone-sweep-{}", secret()));
        fs::create_dir_all(&dir).unwrap();
        let old = format!("~{}.saar", secret());
        for name in [old.as_str(), "~мои заметки.saar", "фото.jpg", "~short.saar"] {
            fs::write(dir.join(name), b"x").unwrap();
        }
        sweep(&dir);
        assert!(!dir.join(&old).exists());
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 3, "чужое не трогаем");
        fs::remove_dir_all(&dir).unwrap();
        sweep(&dir);      // папки ещё нет — и ладно
    }

    #[test]
    fn programs_get_a_mark() {
        for name in ["игра.exe", "A.MSI", "отчёт.xlsm", "архив.zip"] {
            assert!(is_program(Path::new(name)), "{name}");
        }
        for name in ["фото.jpg", "видео.MOV", "отчёт.pdf", "без расширения", "таблица.xlsx"] {
            assert!(!is_program(Path::new(name)), "{name}");
        }
    }

    #[test]
    fn shelf_goes_to_phone() {
        let b = bench("shelf");
        let code = b.code();
        b.get("127.0.0.1", &format!("/{code}"));
        let photo = b.dir.join("снимок.png");
        let page = b.dir.join("page.html");
        fs::write(&photo, b"0123456789").unwrap();
        fs::write(&page, b"<script>1</script>").unwrap();
        b.phone.give(vec![
            Give::File(photo.to_string_lossy().into()),
            Give::File(page.to_string_lossy().into()),
            Give::File(b.dir.to_string_lossy().into()),            // папку отдать нельзя
            Give::File(b.dir.join("нет.txt").to_string_lossy().into()),
            Give::Text("https://example.com/a".into()),
            Give::Text("  привет  ".into()),
        ]);
        let (_, body) = b.get("127.0.0.1", &format!("/{code}/list"));
        let list: serde_json::Value = serde_json::from_slice(&body).unwrap();
        let items = list["items"].as_array().unwrap();
        assert_eq!(items.len(), 4, "{list}");
        assert!(items[0]["kind"] == "file" && items[0]["photo"] == true && items[0]["size"] == 10 && items[0].get("path").is_none());
        assert!(items[2]["kind"] == "link" && items[3]["kind"] == "text" && items[3]["text"] == "привет");
        let id = items[0]["id"].as_str().unwrap();
        let (head, body) = b.get("127.0.0.1", &format!("/{code}/get/{id}"));
        assert!(head.contains("Content-Type: image/png") && head.contains("Content-Disposition: inline") && body == b"0123456789", "{head}");
        let (head, body) = b.ask("127.0.0.1", &format!("GET /{code}/get/{id} HTTP/1.1\r\nHost: HOST\r\nRange: bytes=2-4\r\n\r\n"), b"");
        assert!(head.starts_with("HTTP/1.1 206") && head.contains("Content-Range: bytes 2-4/10") && body == b"234", "{head}");
        // Чужую страницу с «Полки» браузер не откроет под нашим адресом — только скачает.
        let id2 = items[1]["id"].as_str().unwrap();
        let (head, _) = b.get("127.0.0.1", &format!("/{code}/get/{id2}"));
        assert!(head.contains("Content-Disposition: attachment") && head.contains("application/octet-stream") && head.contains("sandbox"), "{head}");
        assert!(!b.events().iter().any(|e| matches!(e, Event::Taken { .. })));
        b.get("127.0.0.1", &format!("/{code}/get/{id}?dl=1"));
        assert!(b.events().contains(&Event::Taken { name: "снимок.png".into() }));
        assert_eq!(b.get("127.0.0.1", &format!("/{code}/thumb/{id}")).1, vec![1, 2, 3]);
        // Убрал с «Полки» — телефон больше не может забрать.
        b.phone.give(vec![]);
        assert!(b.get("127.0.0.1", &format!("/{code}/get/{id}")).0.starts_with("HTTP/1.1 404"));
    }

    #[test]
    fn text_arrives() {
        let b = bench("text");
        let code = b.code();
        b.get("127.0.0.1", &format!("/{code}"));
        let text = "привет с телефона";
        let post = |len: usize, body: &[u8]| b.ask("127.0.0.1", &format!("POST /{code}/text HTTP/1.1\r\nHost: HOST\r\nContent-Length: {len}\r\n\r\n"), body);
        assert!(post(text.len(), text.as_bytes()).0.starts_with("HTTP/1.1 200"));
        assert!(b.events().contains(&Event::Text { text: text.into() }));
        assert!(post(2, b"  ").0.starts_with("HTTP/1.1 400"));
        assert!(post(300_000, b"x").0.starts_with("HTTP/1.1 413"));
    }

    #[test]
    fn closes_when_dropped() {
        let b = bench("drop");
        let addr = b.phone.addr();
        let Bench { .. } = &b;
        b.phone.0.close();
        assert!(!b.phone.is_open());
        std::thread::sleep(Duration::from_millis(150));
        assert!(TcpStream::connect_timeout(&addr, Duration::from_millis(300)).is_err(), "порт закрыт");
    }

    #[test]
    fn home_address_is_picked() {
        let card = |name: &str, kind, ip: [u8; 4], gateway, metric| Adapter { name: name.into(), kind, up: true, ip: ip.into(), gateway, metric };
        let wifi = card("Intel(R) Wi-Fi 6 AX200 160MHz", 71, [192, 168, 1, 20], true, 45);
        let cable = card("Realtek Gaming 2.5GbE Family Controller", 6, [192, 168, 1, 21], true, 25);
        let vm = card("Hyper-V Virtual Ethernet Adapter", 6, [172, 28, 0, 1], false, 15);
        let vpn = card("WireGuard Tunnel", 53, [10, 2, 0, 2], true, 5);
        let tap = card("TAP-Windows Adapter V9", 6, [10, 8, 0, 6], true, 1);
        assert_eq!(lan_pick(&[vm.clone(), vpn.clone(), tap.clone(), wifi.clone(), cable.clone()]), Some(cable.ip));
        assert_eq!(lan_pick(&[vpn.clone(), wifi.clone()]), Some(wifi.ip));
        // Кабель вынут, прямой адрес провайдера, только VPN — отдавать нечего.
        assert_eq!(lan_pick(&[Adapter { up: false, ..cable.clone() }, vm, vpn, tap]), None);
        assert_eq!(lan_pick(&[card("Realtek PCIe GbE", 6, [85, 253, 10, 4], true, 25)]), None);
        // Машина сборки GitHub: настоящая для неё карта называется «Microsoft Hyper-V Network Adapter».
        assert_eq!(lan_pick(&[card("Microsoft Hyper-V Network Adapter", 6, [10, 1, 0, 4], true, 10)]), Some([10, 1, 0, 4].into()));
    }
}
