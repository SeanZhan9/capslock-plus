use super::{components::*, theme::*, *};
impl Settings {
    pub(super) fn sidebar(&mut self, ui: &mut Ui, r: Rect) {
        let compact = r.width() < 100.;
        ui.painter()
            .rect_filled(r, 0, Color32::from_rgb(245, 245, 246));
        ui.painter()
            .vline(r.right() - 0.5, r.y_range(), Stroke::new(1_f32, LINE));
        let x = if compact {
            r.center().x
        } else {
            r.left() + 31.
        };
        icon(
            ui,
            "logo",
            include_bytes!(concat!(env!("OUT_DIR"), "/capslock-plus-icon.rgba")),
            Rect::from_center_size(pos2(x, r.top() + 39.), Vec2::splat(26.)),
        );
        if !compact {
            heading(
                ui,
                Rect::from_min_size(r.min + vec2(52., 0.), vec2(r.width() - 52., 78.)),
                "CapsLock Plus",
                16.,
            );
        }
        for (i, (page, name, data)) in [
            (
                Page::Mappings,
                self.language.t("键位映射", "Key mappings"),
                include_bytes!(concat!(env!("OUT_DIR"), "/keyboard.rgba")),
            ),
            (
                Page::General,
                self.language.t("设置", "Settings"),
                include_bytes!(concat!(env!("OUT_DIR"), "/settings.rgba")),
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let item = Rect::from_center_size(
                pos2(r.center().x, r.top() + 106. + 51. * i as f32),
                vec2(r.width() - if compact { 10. } else { 22. }, 46.),
            );
            let res = hit(ui, item);
            let selected = self.page == page;
            if selected || res.hovered() {
                ui.painter().rect_filled(
                    item,
                    9,
                    if selected {
                        Color32::from_rgb(213, 230, 250)
                    } else {
                        Color32::from_gray(233)
                    },
                );
            }
            let cx = if compact { x } else { r.left() + 39. };
            icon(
                ui,
                if i == 0 { "keyboard" } else { "settings" },
                data,
                Rect::from_center_size(pos2(cx, item.center().y), Vec2::splat(20.)),
            );
            if !compact {
                let left = self.language.pick(72., 61.);
                ui.painter().text(
                    pos2(r.left() + left, item.center().y),
                    Align2::LEFT_CENTER,
                    name,
                    FontId::new(
                        self.language.pick(15., 14.),
                        if selected {
                            bold_font()
                        } else {
                            FontFamily::Proportional
                        },
                    ),
                    INK,
                );
            }
            let res = if compact {
                res.on_hover_text(name)
            } else {
                res
            };
            if res.clicked() && !selected {
                self.cancel_capture();
                self.page = page;
            }
        }
    }
}
