use std::path::PathBuf;

use capslock_plus::{
    DEFAULT_CONFIG_CONTENT, config_path, parse_config, read_config, reload, save_config,
};
use eframe::egui::{self, Color32, RichText};

use super::capture::{Capture, Column};
use super::editor::{Editor, Line, Mapping};

pub fn run() -> eframe::Result {
    let settings = settings_path().and_then(Settings::open);
    let options = eframe::NativeOptions {
        event_loop_builder: settings
            .as_ref()
            .ok()
            .map(|settings| settings.capture.hook()),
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
    status: Option<Result<&'static str, String>>,
    capture: Capture,
    recording: Option<(usize, Column)>,
}

enum SaveMode {
    Apply,
    DiskOnly,
}

fn key_button(ui: &mut egui::Ui, width: f32, key: &str, preview: Option<&str>) -> bool {
    let label = preview.unwrap_or(if key.is_empty() { "点击录入" } else { key });
    let button = egui::Button::new(label)
        .selected(preview.is_some())
        .truncate();
    let response = ui.add_sized([width, 30.0], button);
    if preview.is_some() {
        response.scroll_to_me(None);
    }
    response.on_hover_text(label).clicked()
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
            capture: Capture::default(),
            recording: None,
        })
    }

    fn save(&mut self, mode: SaveMode) -> Result<&'static str, String> {
        let contents = self.editor.contents()?;
        save_config(&self.path, self.saved.as_deref(), &contents)?;
        self.editor = Editor::from_config(&contents);
        let result = match mode {
            SaveMode::DiskOnly => Ok("已保存到文件。选择「应用配置」可更新后台映射。"),
            SaveMode::Apply => {
                reload::request(&self.path, &contents).map_err(|err| format!("配置已保存。{err}"))
            }
        };
        // A failed reload does not undo the disk write. Retain the new
        // conflict-detection baseline so a retry can succeed.
        self.saved = Some(contents);
        result
    }

    fn cancel_capture(&mut self) {
        self.recording = None;
        self.capture.cancel();
    }

    fn receive_key(&mut self, context: &egui::Context) {
        let Some((index, column)) = self.recording else {
            return;
        };
        if context.input(|input| {
            !input.focused || input.events.contains(&egui::Event::WindowFocused(false))
        }) {
            self.cancel_capture();
        } else if let Some(key) = self.capture.take() {
            if column == Column::Source && key == "CapsLock" {
                self.status = Some(Err("Caps Lock 已用作组合键，请选择其他源键。".into()));
                self.cancel_capture();
                return;
            }
            if let Editor::Table(lines) = &mut self.editor
                && let Some(Line::Mapping(row)) = lines.get_mut(index)
                && !row.removed
            {
                match column {
                    Column::Source => row.source = key,
                    Column::Target => row.target = key,
                }
                self.status = None;
            }
            self.cancel_capture();
        }
    }

    fn switch_editor(&mut self) -> Result<(), String> {
        self.cancel_capture();
        self.editor = match &self.editor {
            Editor::Table(_) => Editor::Text(self.editor.contents()?),
            Editor::Text(contents) => {
                parse_config(contents)?;
                Editor::from_config(contents)
            }
        };
        Ok(())
    }

    fn editor_ui(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.heading("按键映射");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let toggle = match self.editor {
                    Editor::Table(_) => "编辑文本",
                    Editor::Text(_) => "返回映射表",
                };
                if ui.button(toggle).clicked() {
                    self.status = self.switch_editor().err().map(Err);
                }
            });
        });
        match &mut self.editor {
            Editor::Table(lines) => {
                ui.label("按住 Caps Lock 再按源键，可发送单键或组合键。");
                ui.add_space(6.0);
                let mut next = self.recording;
                egui::ScrollArea::vertical()
                    .id_salt("rows")
                    .max_height((ui.available_height() - 40.0).max(50.0))
                    .show(ui, |ui| {
                        let width = ui.available_width() - 92.0;
                        let source_width = (width * 0.38).floor();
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
                                    for (column, key, cell_width) in [
                                        (Column::Source, &row.source, source_width),
                                        (Column::Target, &row.target, width - source_width),
                                    ] {
                                        let cell = (index, column);
                                        let active = self.recording == Some(cell);
                                        let preview = active.then(|| self.capture.preview());
                                        if key_button(ui, cell_width, key, preview.as_deref()) {
                                            next = (!active).then_some(cell);
                                        }
                                    }
                                    if ui.button("移除").clicked() {
                                        row.removed = true;
                                        next = None;
                                        self.status = None;
                                    }
                                    ui.end_row();
                                }
                            });
                    });

                if ui.button("添加映射").clicked() {
                    next = Some((lines.len(), Column::Source));
                    self.status = None;
                    lines.push(Line::Mapping(Mapping {
                        original: String::new(),
                        source: String::new(),
                        target: String::new(),
                        removed: false,
                    }));
                }
                if self.recording != next {
                    self.cancel_capture();
                    self.recording = next;
                    if let Some((_, column)) = next {
                        self.capture.begin(ui.ctx(), column);
                    }
                    ui.ctx().request_repaint();
                }
            }
            Editor::Text(contents) => {
                ui.label("每行填写一条映射，例如 U = Ctrl + Left。");
                egui::ScrollArea::vertical().show(ui, |ui| {
                    if ui
                        .add(
                            egui::TextEdit::multiline(contents)
                                .code_editor()
                                .desired_width(f32::INFINITY),
                        )
                        .changed()
                    {
                        self.status = None;
                    }
                });
            }
        }
    }

    fn footer(&mut self, ui: &mut egui::Ui) {
        if self.recording.is_some() {
            if ui.button("取消录入").clicked() {
                self.cancel_capture();
            }
        } else {
            ui.horizontal(|ui| {
                let apply =
                    egui::Button::new(RichText::new("应用配置").strong().color(Color32::WHITE))
                        .fill(Color32::from_rgb(32, 95, 187));
                if ui.add(apply).clicked() {
                    self.status = Some(self.save(SaveMode::Apply));
                }
                if ui.button("仅保存").clicked() {
                    self.status = Some(self.save(SaveMode::DiskOnly));
                }
            });
        }
        egui::ScrollArea::vertical()
            .id_salt("status")
            .max_height(55.0)
            .show(ui, |ui| match (self.recording, &self.status) {
                (Some((_, column)), _) => {
                    ui.label(match column {
                        Column::Source => "请按一个源键，无需按住 Caps Lock。",
                        Column::Target => "请按目标键或组合键，例如按住 Ctrl 再按 ←。",
                    });
                }
                (None, Some(Ok(message))) => {
                    ui.colored_label(Color32::LIGHT_GREEN, *message);
                }
                (None, Some(Err(err))) => {
                    ui.colored_label(Color32::LIGHT_RED, err);
                }
                (None, None) => {
                    ui.label("点击键名录入。应用配置会自动保存并更新后台映射。");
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
        self.show(context);
    }
}

impl Window {
    fn show(&mut self, context: &egui::Context) {
        if let Ok(settings) = &mut self.0 {
            settings.receive_key(context);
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
#[path = "window_tests.rs"]
mod tests;
