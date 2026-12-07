// Embeds assets/logo.ico as the exe icon (Explorer, both right-click menus, Alt+Tab).
fn main() {
    println!("cargo:rerun-if-changed=assets/logo.ico");
    winresource::WindowsResource::new().set_icon("../assets/logo.ico").compile().expect("icon resource");
}
