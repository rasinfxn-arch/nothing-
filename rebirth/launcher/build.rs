//! Gives the program its icon and its name.
fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    #[cfg(windows)]
    winresource::WindowsResource::new().set_icon("assets/icon.ico").set("ProductName", "DCUO RP -Dev-").set("FileDescription", "DCUO RP -Dev-").compile().expect("the icon can be added");
}
