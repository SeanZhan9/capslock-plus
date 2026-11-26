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
        "CapsLock Plus Settings",
        options,
        Box::new(|context| {
            context.egui_ctx.set_visuals(egui::Visuals::dark());
            Ok(Box::new(Window(settings)))
        }),
    )
}

fn settings_path() -> Result<PathBuf, String> {
    let mut args = std::env::args_os().skip(1);
    match (args.next(), args.next(), args.next()) {
        (None, None, None) => config_path().map_err(|err| err.to_string()),
        (Some(flag), Some(path), None) if flag == "--config" => Ok(path.into()),
        _ => Err("Usage: capslock-plus-settings.exe [--config <path>]".into()),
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
        let saved = read_config(&path)
            .map_err(|err| format!("Could not read {}: {err}", path.display()))?;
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

    fn ui(&mut self, ui: &mut egui::Ui) {
        ui.heading("Key mappings");
        ui.label("Hold Caps Lock and press a source key to send its target key.");
        ui.add_space(12.0);
        match &mut self.editor {
            Editor::Table(lines) => {
                egui::ScrollArea::vertical()
                    .max_height((ui.available_height() - 160.0).max(75.0))
                    .show(ui, |ui| {
                        egui::Grid::new("mappings")
                            .striped(true)
                            .spacing([12.0, 8.0])
                            .show(ui, |ui| {
                                ui.strong("Source key");
                                ui.strong("Target key");
                                ui.end_row();

                                for (index, line) in lines.iter_mut().enumerate() {
                                    let Line::Mapping(row) = line else { continue };
                                    if row.removed {
                                        continue;
                                    }
                                    ui.add(
                                        egui::TextEdit::singleline(&mut row.source)
                                            .id_salt((index, "source"))
                                            .hint_text("e.g. H")
                                            .desired_width(105.0),
                                    );
                                    ui.add(
                                        egui::TextEdit::singleline(&mut row.target)
                                            .id_salt((index, "target"))
                                            .hint_text("e.g. Left")
                                            .desired_width(105.0),
                                    );
                                    if ui.button("Remove").clicked() {
                                        row.removed = true;
                                    }
                                    ui.end_row();
                                }
                            });
                    });

                if ui.button("Add mapping").clicked() {
                    lines.push(Line::Mapping(Mapping {
                        original: String::new(),
                        source: String::new(),
                        target: String::new(),
                        removed: false,
                    }));
                }
            }
            Editor::Text(contents) => {
                ui.label("Correct the configuration below to reopen the mapping table.");
                egui::ScrollArea::vertical()
                    .max_height((ui.available_height() - 150.0).max(75.0))
                    .show(ui, |ui| {
                        ui.add(
                            egui::TextEdit::multiline(contents)
                                .code_editor()
                                .desired_width(f32::INFINITY),
                        );
                    });
            }
        }

        ui.add_space(12.0);
        ui.separator();
        ui.label("After saving, choose Reload Config in the CapsLock Plus tray menu.");
        if ui.button("Save changes").clicked() {
            self.status = Some(self.save());
        }
        if let Some(status) = &self.status {
            match status {
                Ok(()) => {
                    ui.label(RichText::new("Saved to disk.").color(Color32::LIGHT_GREEN));
                }
                Err(err) => {
                    ui.label(RichText::new(err).color(Color32::LIGHT_RED));
                }
            }
        }
        ui.add_space(6.0);
        ui.label(
            RichText::new(self.path.display().to_string())
                .small()
                .weak(),
        );
    }
}

struct Window(Result<Settings, String>);

impl eframe::App for Window {
    fn update(&mut self, context: &egui::Context, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default()
            .frame(egui::Frame::central_panel(&context.style()).inner_margin(20))
            .show(context, |ui| match &mut self.0 {
                Ok(settings) => settings.ui(ui),
                Err(err) => {
                    ui.heading("Could not open Settings");
                    ui.label(RichText::new(err.as_str()).color(Color32::LIGHT_RED));
                }
            });
    }
}
