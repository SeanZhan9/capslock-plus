use super::theme::*;
use eframe::egui::*;

pub fn centered(r: Rect, w: f32, h: f32) -> Rect {
    Rect::from_center_size(r.center(), vec2(w, h))
}
pub fn label(ui: &Ui, r: Rect, s: &str, size: f32, c: Color32, bold: bool) {
    let font = if bold {
        FontId::new(size, bold_font())
    } else {
        FontId::proportional(size)
    };
    ui.painter()
        .with_clip_rect(r.intersect(ui.clip_rect()))
        .text(r.center(), Align2::CENTER_CENTER, s, font, c);
}
pub fn heading(ui: &Ui, r: Rect, s: &str, size: f32) {
    ui.painter().text(
        r.left_center(),
        Align2::LEFT_CENTER,
        s,
        FontId::new(size, bold_font()),
        INK,
    );
}
pub fn card(ui: &Ui, r: Rect) {
    ui.painter()
        .rect(r, 12, WHITE, Stroke::new(1_f32, LINE), StrokeKind::Inside);
}
pub fn hit(ui: &mut Ui, r: Rect) -> Response {
    let id = ui.next_auto_id();
    ui.skip_ahead_auto_ids(1);
    let res = ui
        .interact(r, id, Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    if res.has_focus() {
        ui.painter().rect_stroke(
            r.expand(2.),
            8,
            Stroke::new(1_f32, BLUE),
            StrokeKind::Outside,
        );
    }
    res
}
#[derive(Clone, Copy)]
pub enum Kind {
    Primary,
    Apply,
    Secondary,
    Plain,
    Disabled,
    Active,
}
pub fn button(ui: &mut Ui, r: Rect, s: &str, k: Kind) -> bool {
    let res = if matches!(k, Kind::Disabled) {
        None
    } else {
        Some(hit(ui, r))
    };
    let over = res.as_ref().is_some_and(|r| r.hovered());
    let (bg, fg, border) = match k {
        Kind::Primary => (if over { BLUE } else { INK }, WHITE, false),
        Kind::Apply | Kind::Active => (if over { INK } else { BLUE }, WHITE, false),
        Kind::Plain => (Color32::TRANSPARENT, if over { BLUE } else { SUB }, false),
        Kind::Disabled => (Color32::from_rgb(232, 236, 244), SUB, false),
        Kind::Secondary => (if over { PALE } else { WHITE }, INK, true),
    };
    let stroke = if border {
        Stroke::new(1_f32, if over { BLUE } else { LINE })
    } else {
        Stroke::NONE
    };
    ui.painter().rect(r, 7, bg, stroke, StrokeKind::Inside);
    let font = FontId::proportional(13.);
    let width = ui.painter().layout_no_wrap(s.into(), font, fg).size().x;
    let size = (13. * (r.width() - 6.) / width.max(1.)).clamp(11., 13.);
    label(ui, r, s, size, fg, false);
    res.is_some_and(|res| {
        if width > r.width() - 6. {
            res.on_hover_text(s)
        } else {
            res
        }
        .clicked()
    })
}
pub fn icon(ui: &Ui, name: &'static str, data: &[u8], r: Rect) {
    let id = Id::new(name);
    let tex = ui
        .ctx()
        .data_mut(|d| d.get_temp::<TextureHandle>(id))
        .unwrap_or_else(|| {
            let t = ui.ctx().load_texture(
                name,
                ColorImage::from_rgba_premultiplied([64, 64], data),
                TextureOptions::LINEAR,
            );
            ui.ctx().data_mut(|d| d.insert_temp(id, t.clone()));
            t
        });
    ui.painter().image(
        tex.id(),
        r,
        Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
        WHITE,
    );
}
