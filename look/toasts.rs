fn main() {
    saar_sys::init_thread();
    println!("access {}", saar_sys::toast_access());
    match saar_sys::toasts() {
        Ok(list) => list.iter().for_each(|t| println!("{t:?} logo={:?}", saar_sys::toast_logo(t.id).map(|b| b.len()))),
        Err(e) => println!("error {e}"),
    }
    println!("front {:?}", saar_sys::foreground_path());
    if let Some(id) = std::env::args().nth(1) {
        saar_sys::focus_app(&id);
        std::thread::sleep(std::time::Duration::from_secs(3));
        println!("opened {id}: front {:?}", saar_sys::foreground_path());
    }
}
