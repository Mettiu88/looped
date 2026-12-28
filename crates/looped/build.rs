//! Gives the Windows program its icon, and the details that Explorer shows.

fn main() {
    println!("cargo::rerun-if-changed=icon/looped.ico");
    #[cfg(windows)]
    winresource::WindowsResource::new()
        .set_icon("icon/looped.ico")
        .set("ProductName", "looped")
        .set("FileDescription", "looped")
        .set("LegalCopyright", "GPL-3.0-or-later")
        .compile()
        .expect("the resources of the program");
}
