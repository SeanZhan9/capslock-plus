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
        for name in ["keyboard", "settings", "capslock-plus-icon"] {
            let path = svg_path.with_file_name(format!("{name}.svg"));
            println!("cargo:rerun-if-changed={}", path.display());
            let tree = resvg::usvg::Tree::from_data(&fs::read(path).unwrap(), &Default::default())
                .unwrap();
            let mut image = resvg::tiny_skia::Pixmap::new(64, 64).unwrap();
            let scale = 64.0 / tree.size().width();
            resvg::render(
                &tree,
                resvg::tiny_skia::Transform::from_scale(scale, scale),
                &mut image.as_mut(),
            );
            fs::write(
                std::path::Path::new(&out_dir).join(format!("{name}.rgba")),
                image.data(),
            )
            .unwrap();
        }

        let mut res = winres::WindowsResource::new();
        let icon_path = icon_path.to_string_lossy();
        res.set_icon(&icon_path);
        println!("cargo:rerun-if-env-changed=CAPSLOCK_PLUS_VERSION");
        if let Ok(version) = std::env::var("CAPSLOCK_PLUS_VERSION") {
            set_windows_version(&mut res, &version);
        }
        res.compile().expect("Failed to embed resources");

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
fn set_windows_version(res: &mut winres::WindowsResource, version: &str) {
    let parsed = semver::Version::parse(version).expect("Invalid CAPSLOCK_PLUS_VERSION");
    // Windows uses four 16-bit fields. Preserve prerelease labels in the string values.
    let mut numeric = 0u64;
    for value in [parsed.major, parsed.minor, parsed.patch, 0] {
        let part = u16::try_from(value).expect("Windows version components must be <= 65535");
        numeric = (numeric << 16) | u64::from(part);
    }
    res.set("FileVersion", version)
        .set("ProductVersion", version)
        .set_version_info(winres::VersionInfo::FILEVERSION, numeric)
        .set_version_info(winres::VersionInfo::PRODUCTVERSION, numeric);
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
