fn main() {
    // Only run on Windows
    #[cfg(windows)]
    {
        use std::fs;

        let mut res = winres::WindowsResource::new();
        // Icon file at project root
        res.set_icon("capslock-plus.ico");
        res.compile().expect("Failed to embed resources");

        println!("cargo:rerun-if-changed=capslock-plus.conf");

        if let (Ok(manifest_dir), Ok(out_dir)) = (
            std::env::var("CARGO_MANIFEST_DIR"),
            std::env::var("OUT_DIR"),
        ) {
            let source = std::path::Path::new(&manifest_dir).join("capslock-plus.conf");
            let target = std::path::Path::new(&out_dir)
                .ancestors()
                .nth(3)
                .map(|profile_dir| profile_dir.join("capslock-plus.conf"));

            if source.exists() {
                if let Some(target) = target {
                    let _ = fs::copy(source, target);
                }
            }
        }
    }
}
