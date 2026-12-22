// Опыт: почему Saar не узнаёт папки Проводника. Каждый шаг — с ответом Windows, в двух видах потока.
use windows::core::{Interface, BSTR, VARIANT};
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

unsafe fn class(h: HWND) -> String { let mut b = [0u16; 100]; let n = GetClassNameW(h, &mut b); String::from_utf16_lossy(&b[..n.max(0) as usize]) }

unsafe fn one(all: &IShellWindows, i: i32) {
    let item = match all.Item(&VARIANT::from(i)) { Ok(x) => x, Err(e) => { println!("  {i}: Item {e:?}"); return; } };
    match item.cast::<IWebBrowserApp>() {
        Ok(app) => println!("  {i}: app hwnd={:?} class={} name={:?} url={:?}", app.HWND().map(|h| h.0), class(HWND(app.HWND().map(|h| h.0).unwrap_or(0) as _)), app.cast::<IWebBrowser>().and_then(|b| b.LocationName()).map(|u: BSTR| u.to_string()), app.cast::<IWebBrowser>().and_then(|b| b.LocationURL()).map(|u: BSTR| u.to_string())),
        Err(e) => println!("  {i}: IWebBrowserApp {e:?}"),
    }
    let sp = match item.cast::<IServiceProvider>() { Ok(x) => x, Err(e) => { println!("  {i}: IServiceProvider {e:?}"); return; } };
    let browser: IShellBrowser = match sp.QueryService(&SID_STopLevelBrowser) { Ok(x) => x, Err(e) => { println!("  {i}: IShellBrowser {e:?}"); return; } };
    match browser.GetWindow() { Ok(h) => { let top = GetAncestor(h, GA_ROOT); println!("  {i}: window {h:?} {} root {top:?} {}", class(h), class(top)) } Err(e) => println!("  {i}: GetWindow {e:?}") }
    let view = match browser.QueryActiveShellView() { Ok(x) => x, Err(e) => { println!("  {i}: QueryActiveShellView {e:?}"); return; } };
    match view.GetWindow() { Ok(h) => println!("  {i}: view window {h:?} {}", class(h)), Err(e) => println!("  {i}: view GetWindow {e:?}") }
    let folder_view: IFolderView = match view.cast() { Ok(x) => x, Err(e) => { println!("  {i}: IFolderView {e:?}"); return; } };
    let folder: IPersistFolder2 = match folder_view.GetFolder() { Ok(x) => x, Err(e) => { println!("  {i}: GetFolder {e:?}"); return; } };
    let list = match folder.GetCurFolder() { Ok(x) => x, Err(e) => { println!("  {i}: GetCurFolder {e:?}"); return; } };
    match SHGetNameFromIDList(list, SIGDN_DESKTOPABSOLUTEPARSING) { Ok(n) => println!("  {i}: name {:?}", n.to_string()), Err(e) => println!("  {i}: SHGetNameFromIDList {e:?}") }
}

unsafe fn look(kind: &str, how: COINIT) {
    println!("== {kind}: init {:?}", CoInitializeEx(None, how));
    let all: IShellWindows = match CoCreateInstance(&ShellWindows, None, CLSCTX_ALL) { Ok(x) => x, Err(e) => { println!("ShellWindows {e:?}"); return; } };
    let n = all.Count();
    println!("count {n:?}");
    for i in 0..n.unwrap_or(0) { one(&all, i); }
}

unsafe extern "system" fn each(h: HWND, _: LPARAM) -> BOOL {
    if IsWindowVisible(h).as_bool() && class(h) == "CabinetWClass" { let mut b = [0u16; 200]; let n = GetWindowTextW(h, &mut b); println!("окно {} «{}»", h.0 as isize, String::from_utf16_lossy(&b[..n.max(0) as usize])); }
    BOOL(1)
}

fn main() {
    unsafe { let _ = EnumWindows(Some(each), LPARAM(0)); }
    std::thread::spawn(|| unsafe { look("MTA", COINIT_MULTITHREADED) }).join().unwrap();
}
