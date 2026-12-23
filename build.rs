fn main() {
    slint_build::compile("ui/app.slint").unwrap();
    winresource::WindowsResource::new().set_icon("assets/icon.ico").compile().unwrap();
}
