fn main() {
    // Only run on Windows
    #[cfg(windows)]
    {
        use std::fs;

        let manifest_dir =
            std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR is not set");
        let out_dir = std::env::var("OUT_DIR").expect("OUT_DIR is not set");
        let svg_path =
            std::path::Path::new(&manifest_dir).join("assets/icons/source/capslock-plus-icon.svg");
        let icon_path = std::path::Path::new(&out_dir).join("capslock-plus.ico");

        generate_icon(&svg_path, &icon_path).expect("Failed to generate app icon from SVG");

        let mut res = winres::WindowsResource::new();
        let icon_path = icon_path.to_string_lossy();
        res.set_icon(&icon_path);
        res.compile().expect("Failed to embed resources");

        println!("cargo:rerun-if-changed={}", svg_path.display());
        println!("cargo:rerun-if-changed=capslock-plus.conf");

        let source = std::path::Path::new(&manifest_dir).join("capslock-plus.conf");
        let target = std::path::Path::new(&out_dir)
            .ancestors()
            .nth(3)
            .map(|profile_dir| profile_dir.join("capslock-plus.conf"));

        if source.exists()
            && let Some(target) = target
            && !target.exists()
        {
            let _ = fs::copy(source, target);
        }
    }
}

#[cfg(windows)]
fn generate_icon(
    svg_path: &std::path::Path,
    icon_path: &std::path::Path,
) -> Result<(), Box<dyn std::error::Error>> {
    use ico::{IconDir, IconDirEntry, IconImage, ResourceType};
    use resvg::{tiny_skia, usvg};

    const ICON_SIZES: [u32; 9] = [16, 20, 24, 32, 40, 48, 64, 128, 256];

    let svg_data = std::fs::read(svg_path)?;
    let tree = usvg::Tree::from_data(&svg_data, &usvg::Options::default())?;
    let svg_size = tree.size();
    let mut icon = IconDir::new(ResourceType::Icon);

    for size in ICON_SIZES {
        let mut pixmap = tiny_skia::Pixmap::new(size, size)
            .ok_or_else(|| format!("Invalid icon size: {size}"))?;
        let scale = (size as f32 / svg_size.width()).min(size as f32 / svg_size.height());
        let offset_x = (size as f32 - svg_size.width() * scale) / 2.0;
        let offset_y = (size as f32 - svg_size.height() * scale) / 2.0;
        let transform = tiny_skia::Transform::from_row(scale, 0.0, 0.0, scale, offset_x, offset_y);

        resvg::render(&tree, transform, &mut pixmap.as_mut());

        let image = IconImage::from_rgba_data(size, size, pixmap.data().to_vec());
        icon.add_entry(IconDirEntry::encode(&image)?);
    }

    icon.write(std::fs::File::create(icon_path)?)?;
    Ok(())
}
