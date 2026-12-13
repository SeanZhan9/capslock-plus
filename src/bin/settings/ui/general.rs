use super::{components::*, theme::*, *};
use std::{fs, path::Path};
#[derive(Clone, Copy, PartialEq, Debug)]
pub(in crate::window) enum Language {
    Chinese,
    English,
}
impl Language {
    pub(super) fn pick<T>(self, cn: T, en: T) -> T {
        if self == Self::Chinese { cn } else { en }
    }
    pub(super) fn t(self, cn: &'static str, en: &'static str) -> &'static str {
        self.pick(cn, en)
    }
    pub(in crate::window) fn load(path: Option<&Path>) -> Self {
        match path.and_then(|p| fs::read_to_string(p).ok()).as_deref() {
            Some("en") => Self::English,
            _ => Self::Chinese,
        }
    }
    fn name(self) -> &'static str {
        self.t("中文", "English")
    }
    fn save(self, path: &Path) -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        fs::write(path, self.t("zh", "en"))
    }
}
fn select(ui: &mut Ui, r: Rect, s: &str, disabled: bool) -> Option<Response> {
    let res = (!disabled).then(|| hit(ui, r));
    let border = if res.as_ref().is_some_and(|r| r.hovered() || r.has_focus()) {
        BLUE
    } else {
        LINE
    };
    ui.painter().rect(
        r,
        7,
        if disabled {
            Color32::from_gray(244)
        } else {
            WHITE
        },
        Stroke::new(1_f32, border),
        StrokeKind::Inside,
    );
    let fg = if disabled {
        Color32::from_rgb(147, 155, 170)
    } else {
        INK
    };
    ui.painter().text(
        r.left_center() + vec2(12., 0.),
        Align2::LEFT_CENTER,
        s,
        FontId::proportional(13.),
        fg,
    );
    let p = r.right_center() - vec2(20., 0.);
    ui.painter().add(Shape::line(
        vec![p + vec2(-4., -2.), p + vec2(0., 2.), p + vec2(4., -2.)],
        Stroke::new(1.5_f32, fg),
    ));
    res
}
impl Settings {
    pub(super) fn general(&mut self, ui: &mut Ui, r: Rect) {
        let lang = self.language;
        let col = r.shrink2(vec2(24., 0.));
        heading(
            ui,
            Rect::from_min_size(col.min, vec2(col.width(), HEADER)),
            lang.t("设置", "Settings"),
            21.,
        );
        let group = Rect::from_min_size(col.min + vec2(0., HEADER), vec2(col.width(), 200.));
        card(ui, group);
        let inner = group.shrink2(vec2(20., 0.));
        heading(
            ui,
            Rect::from_min_size(inner.min, vec2(inner.width(), 56.)),
            lang.t("通用", "General"),
            16.,
        );
        ui.painter().hline(
            inner.x_range(),
            inner.top() + 128.,
            Stroke::new(1_f32, LINE),
        );
        for (i, title) in [lang.t("语言", "Language"), lang.t("外观", "Appearance")]
            .into_iter()
            .enumerate()
        {
            let disabled = i == 1;
            let p = inner.min + vec2(0., 92. + i as f32 * 72.);
            ui.painter().text(
                p,
                Align2::LEFT_CENTER,
                title,
                FontId::proportional(14.),
                if disabled { SUB } else { INK },
            );
            let width = 182_f32.min(inner.width() - 96.);
            let area =
                Rect::from_min_size(pos2(inner.right() - width, p.y - 18.), vec2(width, 36.));
            let text = if disabled {
                lang.t("浅色", "Light")
            } else {
                lang.name()
            };
            if let Some(res) = select(ui, area, text, disabled) {
                Popup::menu(&res)
                    .gap(4.)
                    .width(width)
                    .frame(
                        Frame::popup(ui.style())
                            .inner_margin(4)
                            .corner_radius(7)
                            .fill(WHITE),
                    )
                    .show(|ui| {
                        for option in [Language::Chinese, Language::English] {
                            let (rect, resp) =
                                ui.allocate_exact_size(vec2(width - 8., 33.), Sense::click());
                            if option == lang || resp.hovered() {
                                ui.painter().rect_filled(rect, 5, PALE);
                            }
                            ui.painter().text(
                                rect.left_center() + vec2(8., 0.),
                                Align2::LEFT_CENTER,
                                option.name(),
                                FontId::proportional(13.),
                                if option == lang { BLUE } else { INK },
                            );
                            if resp.clicked() {
                                self.language = option;
                                if let Some(path) = &self.language_path {
                                    self.language_error =
                                        option.save(path).err().map(|err| err.to_string());
                                }
                                ui.close();
                                ui.ctx().request_repaint();
                            }
                        }
                    });
            }
        }
        if let Some(err) = &self.language_error {
            ui.put(
                Rect::from_min_size(group.left_bottom(), vec2(group.width(), 48.)),
                Label::new(format!(
                    "{} {err}",
                    lang.t("无法保存语言偏好", "Could not save language preference")
                ))
                .wrap(),
            );
        }
    }
}
