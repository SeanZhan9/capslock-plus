use super::*;
use egui::{Event, Modifiers, PointerButton, RawInput};
fn click_label(draw: &mut dyn FnMut(Vec<Event>) -> egui::FullOutput, label: &str) {
    draw(vec![]);
    let frame = draw(vec![]);
    let pos = frame
        .shapes
        .iter()
        .find_map(|shape| {
            let egui::Shape::Text(text) = &shape.shape else {
                return None;
            };
            (text.galley.text() == label).then(|| text.pos + text.galley.rect.center().to_vec2())
        })
        .unwrap_or_else(|| panic!("missing button {label}"));
    for pressed in [true, false] {
        draw(vec![
            Event::PointerMoved(pos),
            Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::default(),
            },
        ]);
    }
}

// Drive just the egui model. Never send input to the Windows desktop.
#[test]
fn recording_rows_handles_cancel_focus_loss_and_shortcuts() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("capslock-plus.conf");
    std::fs::write(&path, "[mappings]\r\n").unwrap();
    let mut window = Window(Settings::open(path.clone()));
    let capture = window.0.as_ref().unwrap().capture.clone();
    let context = egui::Context::default();
    configure_ui(&context);
    let mut draw = |events| {
        context.run(
            RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(600.0, 500.0),
                )),
                events,
                ..Default::default()
            },
            |ctx| window.show(ctx),
        )
    };

    click_label(&mut draw, "添加映射");
    assert!(capture.press(b'H'));
    draw(vec![]);
    assert!(capture.press(8));
    click_label(&mut draw, "H");
    click_label(&mut draw, "取消录入");
    assert!(!capture.press(b'X'));
    click_label(&mut draw, "H");
    draw(vec![Event::WindowFocused(false)]);
    assert!(!capture.press(b'X'));
    draw(vec![Event::WindowFocused(true)]);
    click_label(&mut draw, "仅保存");
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        "[mappings]\r\nH = Backspace\r\n"
    );

    click_label(&mut draw, "添加映射");
    assert!(capture.press(b'U'));
    draw(vec![]);
    assert!(capture.event(0xA2, true));
    let frame = draw(vec![]);
    assert!(frame.shapes.iter().any(|shape| matches!(&shape.shape,
        egui::Shape::Text(text) if text.galley.text() == "Ctrl + …")));
    assert!(capture.press(0x25));
    assert!(capture.event(0xA2, false));
    click_label(&mut draw, "Ctrl + Left");
    assert!(capture.event(0xA0, true));
    draw(vec![Event::WindowFocused(false)]);
    assert!(capture.event(0xA0, false));
    draw(vec![Event::WindowFocused(true)]);
    click_label(&mut draw, "应用配置");
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        "[mappings]\r\nH = Backspace\r\nU = Ctrl + Left\r\n"
    );
    let saved = capslock_plus::load_config(&path).unwrap();
    let shortcut = saved.mappings[b'U' as usize].unwrap();
    assert_eq!(shortcut.key, 0x25);
    assert!(shortcut.modifiers().eq([0x11]));
}

#[test]
fn labels_fit_at_minimum_and_default_window_sizes() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("capslock-plus.conf");
    std::fs::write(
        &path,
        "U = Ctrl + Shift + Left\nH = Backspace\nI = Up\nK = Down",
    )
    .unwrap();
    let mut window = Window(Settings::open(path));
    let context = egui::Context::default();
    configure_ui(&context);
    for size in [
        egui::vec2(420.0, 360.0),
        egui::vec2(600.0, 500.0),
        egui::vec2(800., 500.),
    ] {
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
        let draw = |window: &mut Window| {
            context.run(
                egui::RawInput {
                    screen_rect: Some(screen),
                    ..Default::default()
                },
                |ctx| window.show(ctx),
            )
        };
        // Panels and grids measure the content on the first frame.
        draw(&mut window);
        let frame = draw(&mut window);
        for label in [
            "键位映射",
            "操作",
            "触发组合",
            "目标键",
            "Ctrl + Shift + Left",
            "删除",
            "添加映射",
            "应用配置",
            "仅保存",
        ] {
            assert!(
                frame.shapes.iter().any(|shape| {
                    let egui::Shape::Text(text) = &shape.shape else {
                        return false;
                    };
                    let bounds = text.galley.rect.translate(text.pos.to_vec2());
                    text.galley.text() == label
                        && screen
                            .intersect(shape.clip_rect)
                            .expand(1.0)
                            .contains_rect(bounds)
                }),
                "label {label} clipped at {size:?}"
            );
        }
    }
}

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
    settings.save(SaveMode::DiskOnly).unwrap();
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        "[mappings]\r\n'h' = Backspace # 旧键位\r\nj=DOWN"
    );
    let mappings = capslock_plus::load_config(&path).unwrap().mappings;
    assert_eq!(
        mappings[b'H' as usize],
        Some(capslock_plus::Shortcut::single(8))
    );
    assert_eq!(
        mappings[b'J' as usize],
        Some(capslock_plus::Shortcut::single(0x28))
    );
}

#[test]
fn apply_distinguishes_bad_input_missing_background_and_external_changes() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("capslock-plus.conf");
    let mut settings = Settings::open(path.clone()).unwrap();
    settings.editor = Editor::Text("h = unknown".into());
    let error = settings.save(SaveMode::Apply).unwrap_err();
    assert!(error.contains("目标键有误"));
    assert!(!path.exists());
    settings.editor = Editor::Text("h = Backspace".into());
    for _ in 0..2 {
        let error = settings.save(SaveMode::Apply).unwrap_err();
        assert!(error.starts_with("配置已保存。未找到"));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "h = Backspace");
    }
    std::fs::write(&path, "h = Left").unwrap();
    let error = settings.save(SaveMode::Apply).unwrap_err();
    assert!(error.contains("配置文件已被修改"));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "h = Left");
}
#[test]
fn switching_pages_cancels_incomplete_rows_and_language_is_independent() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("test.conf");
    let prefs = dir.path().join("preferences/language");
    std::fs::write(&path, "i = up\n").unwrap();
    let mut settings = Settings::open(path.clone()).unwrap();
    settings.language_path = Some(prefs.clone());
    let capture = settings.capture.clone();
    let mut window = Window(Ok(settings));
    let ctx = egui::Context::default();
    configure_ui(&ctx);
    let mut draw = |events| {
        ctx.run(
            RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(800., 500.),
                )),
                events,
                ..Default::default()
            },
            |ctx| window.show(ctx),
        )
    };
    click_label(&mut draw, "添加映射");
    assert!(capture.press(b'U'));
    click_label(&mut draw, "设置");
    assert!(!capture.press(b'K'));
    click_label(&mut draw, "浅色");
    assert!(!prefs.exists());
    click_label(&mut draw, "中文");
    click_label(&mut draw, "English");
    click_label(&mut draw, "Key mappings");
    assert_eq!(Language::load(Some(&prefs)), Language::English);
    assert_eq!(
        window.0.as_ref().unwrap().editor.contents().unwrap(),
        "i = up\n"
    );
    assert_eq!(std::fs::read_to_string(path).unwrap(), "i = up\n");
}
