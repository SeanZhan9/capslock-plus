use std::path::PathBuf;

use capslock_plus::{
    DEFAULT_CONFIG_CONTENT, config_path, parse_config, read_config, reload, save_config,
};
use eframe::egui;

#[path = "ui/mod.rs"]
mod ui;
use ui::{Language, Page, configure_ui};

use super::capture::{Capture, Column};
use super::editor::{Editor, Line, Mapping};

pub fn run() -> eframe::Result {
    let mut settings = settings_path().and_then(Settings::open);
    if let Ok(state) = &mut settings {
        state.language_path = std::env::var_os("LOCALAPPDATA")
            .map(|dir| PathBuf::from(dir).join("CapsLockPlus/language"));
        state.language = Language::load(state.language_path.as_deref());
    }
    let options = eframe::NativeOptions {
        event_loop_builder: settings
            .as_ref()
            .ok()
            .map(|settings| settings.capture.hook()),
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([800.0, 500.0])
            .with_min_inner_size([420.0, 360.0]),
        ..Default::default()
    };
    eframe::run_native(
        "CapsLock Plus",
        options,
        Box::new(|context| {
            configure_ui(&context.egui_ctx);
            Ok(Box::new(Window(settings)))
        }),
    )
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
    page: Page,
    language: Language,
    language_path: Option<PathBuf>,
    language_error: Option<String>,
    dirty: bool,
    // Only newly added rows are discarded when recording is cancelled.
    pending: Option<usize>,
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

impl Settings {
    fn open(path: PathBuf) -> Result<Self, String> {
        let saved =
            read_config(&path).map_err(|err| format!("无法读取 {}，{err}", path.display()))?;
        let contents = saved.as_deref().unwrap_or(DEFAULT_CONFIG_CONTENT);
        let status = parse_config(contents).err().map(Err);
        let editor = Editor::from_config(contents);
        Ok(Self {
            page: Page::Mappings,
            language: Language::Chinese,
            language_path: None,
            language_error: None,
            dirty: false,
            pending: None,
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
        self.dirty = false;
        result
    }

    fn cancel_capture(&mut self) {
        if let Some(index) = self.pending.take()
            && let Editor::Table(lines) = &mut self.editor
        {
            lines.remove(index);
        }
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
                if self.pending.is_some() && column == Column::Source {
                    self.recording = Some((index, Column::Target));
                    self.capture.begin(context, Column::Target);
                    return;
                }
                self.pending = None;
                self.dirty = true;
                self.status = None;
            }
            self.cancel_capture();
        }
    }
}

struct Window(Result<Settings, String>);

impl eframe::App for Window {
    fn update(&mut self, context: &egui::Context, _frame: &mut eframe::Frame) {
        self.show(context);
    }
}

#[cfg(test)]
#[path = "window_tests.rs"]
mod tests;
