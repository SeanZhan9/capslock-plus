fn main() {
    // Only run on Windows
    #[cfg(windows)]
    {
        let mut res = winres::WindowsResource::new();
        // Icon file at project root
        res.set_icon("capslock-plus.ico");
        res.compile().expect("Failed to embed resources");
    }
}
