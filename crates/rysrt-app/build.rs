fn main() {
    slint_build::compile("ui/main.slint").expect("Slint build failed");
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("../../assets/logo.ico");
        res.compile()
            .expect("Failed to compile Windows icon resource");
    }
}
