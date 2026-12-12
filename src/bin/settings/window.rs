use std::path::PathBuf;

use capslock_plus::{DEFAULT_CONFIG_CONTENT, config_path, parse_config, read_config, save_config};
use eframe::egui::{self, Color32, RichText};

use super::editor::{Editor, Line, Mapping};

pub fn run() -> eframe::Result {
    let settings = settings_path().and_then(Settings::open);
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([600.0, 500.0])
            .with_min_inner_size([420.0, 360.0]),
        ..Default::default()
    };
    eframe::run_native(
        "CapsLock Plus 设置",
        options,
        Box::new(|context| {
            configure_ui(&context.egui_ctx);
            Ok(Box::new(Window(settings)))
        }),
    )
}

fn configure_ui(context: &egui::Context) {
    context.set_visuals(egui::Visuals::dark());
    // egui's built-in fonts do not cover Chinese. Keep their Latin glyphs for key names.
    let directory =
        PathBuf::from(std::env::var_os("WINDIR").unwrap_or_else(|| r"C:\Windows".into()))
            .join("Fonts");
    if let Some(bytes) = [
        "msyh.ttc",
        "msyh.ttf",
        "simsun.ttc",
        "simhei.ttf",
        "Deng.ttf",
    ]
    .iter()
    .find_map(|name| std::fs::read(directory.join(name)).ok())
    {
        let mut fonts = egui::FontDefinitions::default();
        fonts
            .font_data
            .insert("chinese".into(), egui::FontData::from_owned(bytes).into());
        for family in fonts.families.values_mut() {
            family.push("chinese".into());
        }
        context.set_fonts(fonts);
    }
    context.style_mut(|style| {
        use egui::{FontId, TextStyle};
        for (kind, size) in [
            (TextStyle::Heading, 22.0),
            (TextStyle::Body, 15.0),
            (TextStyle::Button, 15.0),
            (TextStyle::Small, 13.0),
        ] {
            style.text_styles.insert(kind, FontId::proportional(size));
        }
        style.spacing.button_padding = egui::vec2(11.0, 5.0);
        style.spacing.item_spacing = egui::vec2(10.0, 7.0);
    });
}

fn settings_path() -> Result<PathBuf, String> {
    let mut args = std::env::args_os().skip(1);
    match (args.next(), args.next(), args.next()) {
        (None, None, None) => config_path().map_err(|err| format!("找不到配置文件路径，{err}")),
        (Some(flag), Some(path), None) if flag == "--config" => Ok(path.into()),
        _ => Err("用法为 capslock-plus-settings.exe [--config <配置文件路径>]".into()),
    }
}

struct Settings {
    path: PathBuf,
    saved: Option<String>,
    editor: Editor,
    status: Option<Result<(), String>>,
}

impl Settings {
    fn open(path: PathBuf) -> Result<Self, String> {
        let saved =
            read_config(&path).map_err(|err| format!("无法读取 {}，{err}", path.display()))?;
        let contents = saved.as_deref().unwrap_or(DEFAULT_CONFIG_CONTENT);
        let status = parse_config(contents).err().map(Err);
        let editor = Editor::from_config(contents);
        Ok(Self {
            path,
            saved,
            editor,
            status,
        })
    }

    fn save(&mut self) -> Result<(), String> {
        let contents = self.editor.contents()?;
        save_config(&self.path, self.saved.as_deref(), &contents)?;
        self.editor = Editor::from_config(&contents);
        self.saved = Some(contents);
        Ok(())
    }

    fn editor_ui(&mut self, ui: &mut egui::Ui) {
        ui.heading("按键映射");
        ui.label("按住 Caps Lock 并按下源键，即可发送对应的目标键。");
        ui.add_space(6.0);
        match &mut self.editor {
            Editor::Table(lines) => {
                egui::ScrollArea::vertical()
                    .max_height((ui.available_height() - 40.0).max(50.0))
                    .show(ui, |ui| {
                        egui::Grid::new("mappings")
                            .striped(true)
                            .spacing([12.0, 8.0])
                            .show(ui, |ui| {
                                ui.strong("源键");
                                ui.strong("目标键");
                                ui.end_row();

                                for (index, line) in lines.iter_mut().enumerate() {
                                    let Line::Mapping(row) = line else { continue };
                                    if row.removed {
                                        continue;
                                    }
                                    ui.add(
                                        egui::TextEdit::singleline(&mut row.source)
                                            .id_salt((index, "source"))
                                            .hint_text("例如 H")
                                            .desired_width(105.0),
                                    );
                                    ui.add(
                                        egui::TextEdit::singleline(&mut row.target)
                                            .id_salt((index, "target"))
                                            .hint_text("例如 Left")
                                            .desired_width(105.0),
                                    );
                                    if ui.button("移除").clicked() {
                                        row.removed = true;
                                    }
                                    ui.end_row();
                                }
                            });
                    });

                if ui.button("添加映射").clicked() {
                    lines.push(Line::Mapping(Mapping {
                        original: String::new(),
                        source: String::new(),
                        target: String::new(),
                        removed: false,
                    }));
                }
            }
            Editor::Text(contents) => {
                ui.label("请修正下方的配置文本，保存后将返回映射表。");
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.add(
                        egui::TextEdit::multiline(contents)
                            .code_editor()
                            .desired_width(f32::INFINITY),
                    );
                });
            }
        }
    }

    fn footer(&mut self, ui: &mut egui::Ui) {
        if ui.button("保存更改").clicked() {
            self.status = Some(self.save());
        }
        egui::ScrollArea::vertical()
            .id_salt("status")
            .max_height(55.0)
            .show(ui, |ui| match &self.status {
                Some(Ok(())) => {
                    ui.colored_label(
                        Color32::LIGHT_GREEN,
                        "已保存，请从托盘菜单选择「重新加载配置」使其生效。",
                    );
                }
                Some(Err(err)) => {
                    ui.colored_label(Color32::LIGHT_RED, err);
                }
                None => {
                    ui.label("保存后，请从托盘菜单选择「重新加载配置」。");
                }
            });
        let path = self.path.display().to_string();
        ui.add(egui::Label::new(RichText::new(&path).small().weak()).truncate())
            .on_hover_text(path);
    }
}

struct Window(Result<Settings, String>);

impl eframe::App for Window {
    fn update(&mut self, context: &egui::Context, _frame: &mut eframe::Frame) {
        if let Ok(settings) = &mut self.0 {
            egui::TopBottomPanel::bottom("actions")
                .frame(
                    egui::Frame::side_top_panel(&context.style())
                        .inner_margin(egui::Margin::symmetric(20, 12)),
                )
                .show(context, |ui| settings.footer(ui));
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::central_panel(&context.style()).inner_margin(20))
            .show(context, |ui| match &mut self.0 {
                Ok(settings) => settings.editor_ui(ui),
                Err(err) => {
                    ui.heading("无法打开设置");
                    ui.label(RichText::new(err.as_str()).color(Color32::LIGHT_RED));
                }
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_fonts_cover_settings_and_config_comments() {
        let context = egui::Context::default();
        configure_ui(&context);
        let _ = context.run(egui::RawInput::default(), |ctx| {
            for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
                let id = egui::FontId::new(15.0, family);
                assert!(ctx.fonts_mut(|fonts| {
                    fonts.has_glyphs(&id, "设置按键映射源键目标键应用配置，保存更改。")
                }));
            }
        });
    }

    #[test]
    fn old_settings_can_be_edited_saved_and_reloaded() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("旧版配置.conf");
        std::fs::write(&path, "[mappings]\r\n'h' = VK_LEFT # 旧键位\r\nj=DOWN").unwrap();
        let mut settings = Settings::open(path.clone()).unwrap();
        let Editor::Table(lines) = &mut settings.editor else {
            panic!()
        };
        let Line::Mapping(row) = &mut lines[1] else {
            panic!()
        };
        row.target = "Backspace".into();
        settings.save().unwrap();
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "[mappings]\r\n'h' = Backspace # 旧键位\r\nj=DOWN"
        );
        let mappings = capslock_plus::load_config(&path).unwrap();
        assert_eq!(mappings[b'H' as usize], Some(8));
        assert_eq!(mappings[b'J' as usize], Some(0x28));
    }
}
