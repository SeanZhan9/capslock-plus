use eframe::egui::*;
pub const INK: Color32 = Color32::from_rgb(23, 32, 56);
pub const SUB: Color32 = Color32::from_rgb(93, 105, 125);
pub const BLUE: Color32 = Color32::from_rgb(49, 87, 213);
pub const BG: Color32 = Color32::from_rgb(246, 248, 251);
pub const LINE: Color32 = Color32::from_rgb(223, 228, 238);
pub const PALE: Color32 = Color32::from_rgb(237, 242, 255);
pub const WHITE: Color32 = Color32::WHITE;
pub const HEADER: f32 = 90.;
pub const FOOTER: f32 = 66.;
pub const ROW: f32 = 58.;
pub fn bold_font() -> FontFamily {
    FontFamily::Name("bold".into())
}
pub fn configure_ui(ctx: &Context) {
    ctx.set_visuals(Visuals::light());
    let dir = std::path::PathBuf::from(
        std::env::var_os("WINDIR").unwrap_or_else(|| r"C:\Windows".into()),
    )
    .join("Fonts");
    let mut fonts = FontDefinitions::default();
    for (name, files) in [
        (
            "body",
            &[
                "msyh.ttc",
                "msyh.ttf",
                "Deng.ttf",
                "simhei.ttf",
                "simsun.ttc",
            ][..],
        ),
        ("heading", &["msyhbd.ttc", "msyhbd.ttf", "Dengb.ttf"][..]),
    ] {
        if let Some(data) = files
            .iter()
            .find_map(|file| std::fs::read(dir.join(file)).ok())
        {
            fonts
                .font_data
                .insert(name.into(), FontData::from_owned(data).into());
            if name == "body" {
                fonts
                    .families
                    .get_mut(&FontFamily::Proportional)
                    .unwrap()
                    .insert(0, name.into());
                fonts
                    .families
                    .get_mut(&FontFamily::Monospace)
                    .unwrap()
                    .push(name.into());
            }
        }
    }
    let mut bold = fonts.families[&FontFamily::Proportional].clone();
    if fonts.font_data.contains_key("heading") {
        bold.insert(0, "heading".into());
    }
    fonts.families.insert(bold_font(), bold);
    ctx.set_fonts(fonts);
    ctx.style_mut(|s| {
        s.visuals.selection.bg_fill = PALE;
        s.visuals.selection.stroke.color = BLUE;
        s.visuals.override_text_color = Some(INK);
    });
}
