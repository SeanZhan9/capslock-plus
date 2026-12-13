use super::{components::*, theme::*, *};
enum Action {
    Add,
    Cancel,
    Delete(usize),
    Record(usize, Column),
    Repair,
}
fn cells(r: Rect) -> [Rect; 4] {
    let small = r.width() < 470.;
    let action = if small { 62. } else { 92. };
    let arrow = if small { 20. } else { 42. };
    let keys = r.width() - action - arrow;
    let mut x = r.left();
    [keys * 0.51, arrow, keys * 0.49, action].map(|w| {
        let c = Rect::from_min_size(pos2(x, r.top()), vec2(w, r.height()));
        x += w;
        c
    })
}
fn display_key(s: &str, l: Language) -> String {
    if s.len() == 1 {
        return s.to_ascii_uppercase();
    }
    match s.to_ascii_lowercase().as_str() {
        "up" => l.t("↑  上", "↑  Up"),
        "down" => l.t("↓  下", "↓  Down"),
        "left" => l.t("←  左", "←  Left"),
        "right" => l.t("→  右", "→  Right"),
        _ => s,
    }
    .into()
}
fn keycap(ui: &mut Ui, mut r: Rect, s: &str, source: bool, active: bool) -> bool {
    let w = (ui
        .painter()
        .layout_no_wrap(s.into(), FontId::proportional(13.), INK)
        .size()
        .x
        + 22.)
        .max(if s.starts_with(['↑', '↓', '←', '→']) {
            74.
        } else {
            36.
        })
        .min(r.width() - 2.);
    if source && w + 116. < r.width() {
        let left = r.center().x - (w + 110.) / 2.;
        let prefix = Rect::from_center_size(pos2(left + 43., r.center().y), vec2(86., 30.));
        ui.painter()
            .rect(prefix, 7, BG, Stroke::new(1_f32, LINE), StrokeKind::Inside);
        label(ui, prefix, "Caps Lock", 13., SUB, false);
        label(ui, prefix.translate(vec2(55., 0.)), "+", 14., SUB, false);
        r = Rect::from_min_size(pos2(left + 110., r.top()), vec2(w, r.height()));
    }
    button(
        ui,
        centered(r, w, 30.),
        s,
        if active {
            Kind::Active
        } else {
            Kind::Secondary
        },
    )
}
impl Settings {
    pub(super) fn mappings(&mut self, ui: &mut Ui, r: Rect) {
        let l = self.language;
        let pad = if r.width() < 480. { 10. } else { 24. };
        let col = r.shrink2(vec2(pad, 0.));
        let head = Rect::from_min_size(col.min, vec2(col.width(), HEADER));
        heading(ui, head, l.t("键位映射", "Key mappings"), 21.);
        let (name, kind, action) = match (&self.editor, self.recording) {
            (Editor::Text(_), _) => (
                l.t("返回映射表", "Back to table"),
                Kind::Secondary,
                Action::Repair,
            ),
            (_, Some(_)) => (l.t("取消录入", "Cancel"), Kind::Secondary, Action::Cancel),
            _ => (l.t("添加映射", "Add key"), Kind::Primary, Action::Add),
        };
        let top = Rect::from_center_size(head.right_center() - vec2(54., 0.), vec2(108., 36.));
        let mut next = button(ui, top, name, kind).then_some(action);
        if matches!(kind, Kind::Primary) {
            label(
                ui,
                Rect::from_center_size(top.left_center() + vec2(15., 0.), vec2(18., 20.)),
                "+",
                14.,
                WHITE,
                false,
            );
        }
        let table = Rect::from_min_max(head.left_bottom(), col.max - vec2(0., FOOTER + 16.));
        card(ui, table);
        match &mut self.editor {
            Editor::Text(text) => {
                ui.scope_builder(UiBuilder::new().max_rect(table.shrink(10.)), |ui| {
                    ScrollArea::vertical().show(ui, |ui| {
                        if ui
                            .add(
                                TextEdit::multiline(text)
                                    .code_editor()
                                    .desired_width(f32::INFINITY),
                            )
                            .changed()
                        {
                            self.dirty = true;
                            self.status = None;
                        }
                    });
                });
            }
            Editor::Table(lines) => {
                let header = Rect::from_min_size(table.min, vec2(table.width(), 36.));
                let [src, _, dst, action] = cells(header);
                for (cell, text) in [
                    (src, l.t("触发组合", "Shortcut")),
                    (dst, l.t("目标键", "Target")),
                    (action, l.t("操作", "Action")),
                ] {
                    label(ui, cell, text, 12., SUB, false);
                }
                let area = Rect::from_min_max(header.left_bottom(), table.max).shrink(1.);
                ui.scope_builder(UiBuilder::new().max_rect(area), |ui| {
                    ui.spacing_mut().item_spacing.y = 0.;
                    ScrollArea::vertical()
                        .id_salt("rows")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            for (i, line) in lines.iter().enumerate() {
                                let Line::Mapping(m) = line else { continue };
                                if m.removed {
                                    continue;
                                }
                                let (row, _) = ui.allocate_exact_size(
                                    vec2(ui.available_width(), ROW),
                                    Sense::hover(),
                                );
                                let recording = self.recording.is_some_and(|(j, _)| j == i);
                                if recording {
                                    ui.painter().rect_filled(row.shrink(1.), 7, PALE);
                                    ui.scroll_to_rect(row, None);
                                }
                                if !ui.is_rect_visible(row) {
                                    continue;
                                }
                                ui.painter().hline(
                                    row.x_range(),
                                    row.top(),
                                    Stroke::new(1_f32, LINE),
                                );
                                let [source, arrow, target, delete] = cells(row);
                                label(ui, arrow, "→", 17., SUB, false);
                                ui.push_id(i, |ui| {
                                    for (column, cell, value) in [
                                        (Column::Source, source, &m.source),
                                        (Column::Target, target, &m.target),
                                    ] {
                                        let active = self.recording == Some((i, column));
                                        if !active && value.is_empty() {
                                            continue;
                                        }
                                        let key = if active {
                                            let preview = self.capture.preview();
                                            if preview == "请按键…" {
                                                l.t("请按键…", "Press key…").to_owned()
                                            } else {
                                                preview
                                            }
                                        } else {
                                            display_key(value, l)
                                        };
                                        if keycap(ui, cell, &key, column == Column::Source, active)
                                        {
                                            next = Some(if active {
                                                Action::Cancel
                                            } else {
                                                Action::Record(i, column)
                                            });
                                        }
                                    }
                                    let text = if recording {
                                        l.t("取消", "Cancel")
                                    } else {
                                        l.t("删除", "Delete")
                                    };
                                    if button(ui, centered(delete, 60., 32.), text, Kind::Plain) {
                                        next = Some(if recording {
                                            Action::Cancel
                                        } else {
                                            Action::Delete(i)
                                        });
                                    }
                                });
                            }
                        });
                });
            }
        }
        if let Some(action) = next {
            self.act(ui.ctx(), action);
        }
        self.footer(
            ui,
            Rect::from_min_max(pos2(r.left(), r.bottom() - FOOTER), r.max),
            pad,
        );
    }

    fn act(&mut self, ctx: &Context, action: Action) {
        // Re-selecting the source while choosing a target keeps the draft row.
        if let Action::Record(index, Column::Source) = action
            && self.pending == Some(index)
        {
            self.recording = Some((index, Column::Source));
            self.capture.begin(ctx, Column::Source);
            ctx.request_repaint();
            return;
        }
        self.cancel_capture();
        self.status = None;
        let next = match action {
            Action::Repair => {
                if let Editor::Text(text) = &self.editor {
                    match parse_config(text) {
                        Ok(_) => self.editor = Editor::from_config(text),
                        Err(err) => self.status = Some(Err(err)),
                    }
                }
                None
            }
            Action::Add => {
                let Editor::Table(lines) = &mut self.editor else {
                    return;
                };
                self.pending = Some(lines.len());
                lines.push(Line::Mapping(Mapping {
                    original: String::new(),
                    source: String::new(),
                    target: String::new(),
                    removed: false,
                }));
                Some((lines.len() - 1, Column::Source))
            }
            Action::Delete(index) => {
                if let Editor::Table(lines) = &mut self.editor
                    && let Some(Line::Mapping(row)) = lines.get_mut(index)
                {
                    row.removed = true;
                    self.dirty = true;
                }
                None
            }
            Action::Cancel => None,
            Action::Record(index, column) => {
                if let Editor::Table(lines) = &self.editor
                    && index < lines.len()
                {
                    Some((index, column))
                } else {
                    None
                }
            }
        };
        if let Some((_, column)) = next {
            self.recording = next;
            self.capture.begin(ctx, column);
        }
        ctx.request_repaint();
    }
    fn footer(&mut self, ui: &mut Ui, r: Rect, pad: f32) {
        let l = self.language;
        ui.painter().rect_filled(r, 0, WHITE);
        let apply = Rect::from_center_size(r.right_center() - vec2(pad + 52., 0.), vec2(104., 36.));
        let save = Rect::from_center_size(apply.left_center() - vec2(51., 0.), vec2(82., 36.));
        let busy = self.recording.is_some();
        for (rect, title, kind, mode) in [
            (
                save,
                l.t("仅保存", "Save only"),
                Kind::Secondary,
                SaveMode::DiskOnly,
            ),
            (
                apply,
                l.t("应用配置", "Apply"),
                Kind::Apply,
                SaveMode::Apply,
            ),
        ] {
            if button(ui, rect, title, if busy { Kind::Disabled } else { kind }) {
                self.status = Some(self.save(mode));
            }
        }
        if busy {
            return;
        }
        let count = match &self.editor {
            Editor::Table(lines) => lines
                .iter()
                .filter(|line| matches!(line,Line::Mapping(m) if !m.removed))
                .count(),
            _ => 0,
        };
        let (msg, color) = match &self.status {
            Some(Err(e)) => (l.error(e), Color32::from_rgb(181, 43, 51)),
            Some(Ok(s)) => (l.success(s).to_owned(), Color32::from_rgb(8, 119, 89)),
            None if self.dirty => (l.t("有未保存的更改", "Unsaved changes").to_owned(), BLUE),
            None => (
                l.pick(format!("{count} 条映射"), format!("{count} mappings")),
                SUB,
            ),
        };
        let status = Rect::from_min_max(
            r.min + vec2(pad, 4.),
            pos2(save.left() - 8., r.bottom() - 4.),
        );
        let detail = match &self.status {
            Some(Err(e)) => e.as_str(),
            _ => &msg,
        };
        let hint = format!("{detail}\n{}", self.path.display());
        ui.scope_builder(
            UiBuilder::new()
                .max_rect(status)
                .layout(Layout::left_to_right(Align::Center)),
            |ui| {
                ui.set_clip_rect(status);
                ui.add(Label::new(RichText::new(msg).size(13.).color(color)).wrap())
                    .on_hover_text(hint);
            },
        );
    }
}
impl Language {
    fn success(self, s: &str) -> &str {
        self.pick(
            s,
            if s.starts_with("已保存到文件") {
                "Saved to disk. Select Apply to update mappings."
            } else if s.contains("另有后台") {
                "Applied. Another instance may intercept keys."
            } else {
                "Saved and applied."
            },
        )
    }
    fn error(self, s: &str) -> String {
        if self == Self::Chinese {
            return s.into();
        }
        if s.starts_with("配置已保存。未找到") {
            return "Saved. Start CapsLock Plus to activate mappings.".into();
        }
        if s.starts_with("配置文件已被修改") {
            return "File changed. Reopen settings before saving.".into();
        }
        if s.starts_with("Caps Lock") {
            return "Caps Lock is reserved. Choose another key.".into();
        }
        if s.starts_with("配置已保存。有多个") {
            return "Saved. Keep only one instance running and retry.".into();
        }
        if s.starts_with("配置已保存") {
            return "Saved. Could not confirm activation. Please retry.".into();
        }
        if let Some((number, _)) = s.strip_prefix("第 ").and_then(|s| s.split_once(" 行")) {
            return format!("Invalid configuration on line {number}.");
        }
        if let Some((number, _)) = s.strip_prefix("第 ").and_then(|s| s.split_once(" 条映射")) {
            return format!("Check mapping {number}.");
        }
        "Unable to save. Hover for details.".into()
    }
}
