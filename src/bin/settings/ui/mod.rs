use super::{Column, Editor, Line, Mapping, SaveMode, Settings, Window, parse_config};
use eframe::egui::*;
mod components;
mod general;
mod mappings;
mod sidebar;
mod theme;
pub(super) use general::Language;
pub(super) use theme::configure_ui;
#[derive(PartialEq, Clone, Copy)]
pub(super) enum Page {
    Mappings,
    General,
}
impl Window {
    pub(super) fn show(&mut self, ctx: &Context) {
        CentralPanel::default()
            .frame(Frame::NONE.fill(theme::BG))
            .show(ctx, |ui| {
                let state = match &mut self.0 {
                    Ok(s) => s,
                    Err(e) => {
                        ui.heading("无法打开设置 / Cannot open settings");
                        ui.label(e.as_str());
                        return;
                    }
                };
                state.receive_key(ctx);
                let r = ui.max_rect();
                let width = if r.width() < 690. { 54. } else { 200. };
                let side = Rect::from_min_size(r.min, vec2(width, r.height()));
                let body = Rect::from_min_max(side.right_top(), r.max);
                state.sidebar(ui, side);
                match state.page {
                    Page::Mappings => state.mappings(ui, body),
                    Page::General => state.general(ui, body),
                }
            });
    }
}
