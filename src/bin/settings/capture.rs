//! Record a source key or target shortcut before winit interprets it as text
//! or navigation. The message hook only runs in the settings event loop.

use capslock_plus::Modifier;

#[cfg(windows)]
use std::{cell::RefCell, collections::HashSet, rc::Rc};

#[cfg(windows)]
use eframe::egui;
#[cfg(windows)]
use windows::Win32::UI::{
    Input::{Ime::ImmGetVirtualKey, KeyboardAndMouse::GetFocus},
    WindowsAndMessaging::{MSG, WM_KEYDOWN, WM_KEYUP, WM_SYSKEYDOWN, WM_SYSKEYUP},
};
#[cfg(windows)]
use winit::platform::windows::EventLoopBuilderExtWindows;

#[cfg(windows)]
#[derive(Default, Clone)]
pub(super) struct Capture(Rc<RefCell<State>>);

#[cfg(windows)]
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Column {
    Source,
    Target,
}

#[cfg(windows)]
#[derive(Default)]
struct State {
    waiting: Option<(egui::Context, Column)>,
    captured: Option<String>,
    pending: Pending,
    // Keep consuming repeats and releases even after the cell has been filled.
    held: HashSet<u8>,
}

#[derive(Default)]
struct Pending {
    modifiers: Vec<u8>,
    standalone: Option<u8>,
}

impl Pending {
    fn prefix(&self) -> String {
        let mut prefix = String::new();
        for family in Modifier::ALL {
            if self
                .modifiers
                .iter()
                .any(|&key| family.keys().contains(&u16::from(key)))
            {
                prefix.push_str(family.name());
                prefix.push_str(" + ");
            }
        }
        prefix
    }

    fn target(&mut self, key: u8, down: bool) -> Option<String> {
        if !down {
            self.modifiers.retain(|&held| held != key);
            // Only a modifier pressed and released by itself is a single key.
            // Releasing several modifiers without a main key keeps recording.
            return (self.standalone == Some(key)).then(|| key_name(key));
        }
        if Modifier::from_key(u16::from(key)).is_some() {
            self.standalone = self.modifiers.is_empty().then_some(key);
            self.modifiers.push(key);
            return None;
        }
        Some(self.prefix() + &key_name(key))
    }
}

#[cfg(windows)]
impl Capture {
    pub(super) fn hook(&self) -> eframe::EventLoopBuilderHook {
        let capture = self.clone();
        Box::new(move |builder| {
            builder.with_msg_hook(move |ptr| {
                // winit lends its MSG to this callback before TranslateMessage.
                let msg = unsafe { &*ptr.cast::<MSG>() };
                if !matches!(
                    msg.message,
                    WM_KEYDOWN | WM_SYSKEYDOWN | WM_KEYUP | WM_SYSKEYUP
                ) || msg.hwnd.0.is_null()
                    || msg.hwnd != unsafe { GetFocus() }
                {
                    return false;
                }
                let Ok(mut key) = u8::try_from(msg.wParam.0) else {
                    return false;
                };
                if key == 0xE5 {
                    // VK_PROCESSKEY from an input method
                    key = unsafe { ImmGetVirtualKey(msg.hwnd) } as u8;
                }
                if matches!(key, 0 | 0xE5 | 0xE7) {
                    // No physical virtual key available (e.g. Unicode text input).
                    return false;
                }
                let key = distinguish_modifier(key, msg.lParam.0);
                let down = matches!(msg.message, WM_KEYDOWN | WM_SYSKEYDOWN);
                let repeat = msg.lParam.0 & (1 << 30) != 0;
                capture.0.borrow_mut().handle(key, down, repeat)
            });
        })
    }

    pub(super) fn begin(&self, context: &egui::Context, column: Column) {
        let mut state = self.0.borrow_mut();
        state.captured = None;
        state.pending = Pending::default();
        state.waiting = Some((context.clone(), column));
    }

    pub(super) fn cancel(&self) {
        let mut state = self.0.borrow_mut();
        state.waiting = None;
        state.captured = None;
        state.pending = Pending::default();
    }

    pub(super) fn take(&self) -> Option<String> {
        self.0.borrow_mut().captured.take()
    }

    pub(super) fn preview(&self) -> String {
        let prefix = self.0.borrow().pending.prefix();
        if prefix.is_empty() {
            "请按键…".into()
        } else {
            prefix + "…"
        }
    }

    #[cfg(test)]
    pub(super) fn event(&self, key: u8, down: bool) -> bool {
        self.0.borrow_mut().handle(key, down, false)
    }

    #[cfg(test)]
    pub(super) fn press(&self, key: u8) -> bool {
        let captured = self.event(key, true);
        self.event(key, false);
        captured
    }
}

#[cfg(windows)]
impl State {
    fn handle(&mut self, key: u8, down: bool, repeat: bool) -> bool {
        // A held Enter or Space must not activate a button after the first frame.
        if down && repeat {
            return self.waiting.is_some() || self.held.contains(&key);
        }
        // Release may have happened in another window.
        let was_held = self.held.remove(&key);
        if !down && !was_held {
            return false;
        }
        let Some((context, column)) = &self.waiting else {
            return !down && was_held;
        };
        if down {
            self.held.insert(key);
        }
        self.captured = match column {
            Column::Source => down.then(|| key_name(key)),
            Column::Target => self.pending.target(key, down),
        };
        context.request_repaint();
        if self.captured.is_some() {
            self.waiting = None;
        }
        true
    }
}

// WM_KEYDOWN folds left and right modifiers together. The background hook
// receives distinct keys, so recover the side from the scan code and E0 flag.
fn distinguish_modifier(key: u8, flags: isize) -> u8 {
    let extended = flags & (1 << 24) != 0;
    match key {
        0x10 if (flags >> 16) & 0xFF == 0x36 => 0xA1,
        0x10 => 0xA0,
        0x11 => 0xA2 + u8::from(extended),
        0x12 => 0xA4 + u8::from(extended),
        _ => key,
    }
}

fn key_name(key: u8) -> String {
    match key {
        b'0'..=b'9' | b'A'..=b'Z' => return char::from(key).to_string(),
        0x60..=0x69 => return format!("Numpad{}", key - 0x60),
        0x70..=0x87 => return format!("F{}", key - 0x6F),
        0x08 => "Backspace",
        0x09 => "Tab",
        0x0D => "Enter",
        0x10 => "Shift",
        0x11 => "Ctrl",
        0x12 => "Alt",
        0x13 => "Pause",
        0x14 => "CapsLock",
        0x1B => "Esc",
        0x20 => "Space",
        0x21 => "PageUp",
        0x22 => "PageDown",
        0x23 => "End",
        0x24 => "Home",
        0x25 => "Left",
        0x26 => "Up",
        0x27 => "Right",
        0x28 => "Down",
        0x2D => "Insert",
        0x2E => "Delete",
        0x5B => "LWin",
        0x5C => "RWin",
        0x5D => "Apps",
        0x6A => "Multiply",
        0x6B => "Add",
        0x6D => "Subtract",
        0x6E => "Decimal",
        0x6F => "Divide",
        0x90 => "NumLock",
        0x91 => "ScrollLock",
        0xA0 => "LShift",
        0xA1 => "RShift",
        0xA2 => "LCtrl",
        0xA3 => "RCtrl",
        0xA4 => "LAlt",
        0xA5 => "RAlt",
        0xAD => "Volume_Mute",
        0xAE => "Volume_Down",
        0xAF => "Volume_Up",
        0xB0 => "Media_Next",
        0xB1 => "Media_Prev",
        0xB2 => "Media_Stop",
        0xB3 => "Media_Play_Pause",
        _ => return format!("0x{key:02X}"),
    }
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_recorded_name_round_trips_in_both_columns() {
        for key in 0..=u8::MAX {
            let name = key_name(key);
            let mappings = capslock_plus::parse_config(&format!("{name} = {name}"))
                .unwrap()
                .mappings;
            assert_eq!(
                mappings[key as usize],
                Some(capslock_plus::Shortcut::single(u16::from(key))),
                "{name}"
            );
        }
        assert_eq!(key_name(b'H'), "H");
        assert_eq!(key_name(0x08), "Backspace");
        assert_eq!(key_name(0x65), "Numpad5");
        assert_eq!(key_name(0xBB), "0xBB");
    }

    #[test]
    fn modifiers_match_the_background_hook() {
        assert_eq!(distinguish_modifier(0x10, 0x2A0001), 0xA0);
        assert_eq!(distinguish_modifier(0x10, 0x360001), 0xA1);
        assert_eq!(distinguish_modifier(0x11, 0x11D0001), 0xA3);
        assert_eq!(distinguish_modifier(0x12, 0x380001), 0xA4);
        assert_eq!(distinguish_modifier(0x25, 0x14B0001), 0x25);
    }

    #[test]
    fn pending_modifiers_wait_for_the_main_key_and_collapse_left_and_right() {
        let mut pending = Pending::default();
        assert_eq!(pending.target(0xA1, true), None);
        assert_eq!(pending.target(0xA2, true), None);
        assert_eq!(pending.target(0xA3, true), None);
        assert_eq!(pending.prefix(), "Ctrl + Shift + ");
        assert_eq!(pending.target(0xA2, false), None);
        let chord = pending.target(0x25, true).unwrap();
        assert_eq!(chord, "Ctrl + Shift + Left");
        assert!(capslock_plus::validate_mapping("U", &chord).is_ok());
    }

    #[test]
    fn releasing_multiple_modifiers_without_a_main_key_does_not_commit() {
        let mut pending = Pending::default();
        for (key, down) in [(0xA4, true), (0x5B, true), (0x5B, false), (0xA4, false)] {
            assert_eq!(pending.target(key, down), None);
        }
        assert_eq!(pending.prefix(), "");
        assert_eq!(pending.target(0xA3, true), None);
        assert_eq!(pending.target(0xA3, false).as_deref(), Some("RCtrl"));
    }

    #[cfg(windows)]
    #[test]
    fn target_preview_cancellation_and_release_do_not_leak_into_another_cell() {
        let capture = Capture::default();
        let context = egui::Context::default();
        capture.begin(&context, Column::Target);
        assert!(capture.event(0xA2, true));
        assert_eq!(capture.preview(), "Ctrl + …");
        assert!(capture.take().is_none());
        capture.cancel();
        capture.begin(&context, Column::Target);
        assert!(capture.event(0xA2, false));
        assert!(capture.take().is_none());
        assert!(capture.press(0x08));
        assert_eq!(capture.take().as_deref(), Some("Backspace"));
        capture.begin(&context, Column::Source);
        assert!(capture.event(0xA2, true));
        assert_eq!(capture.take().as_deref(), Some("LCtrl"));
        assert!(capture.event(0xA2, false));
    }

    #[cfg(windows)]
    #[test]
    fn captures_one_fresh_press_and_swallows_repeats_until_release() {
        let capture = Capture::default();
        let context = egui::Context::default();
        let press = |key, repeat| capture.0.borrow_mut().handle(key, true, repeat);
        capture.begin(&context, Column::Target);
        assert!(press(0x0D, true));
        assert!(capture.take().is_none());
        assert!(press(0x08, false));
        assert!(!press(0x09, false));
        assert_eq!(capture.take().as_deref(), Some("Backspace"));
        assert!(press(0x08, true));
        assert!(capture.0.borrow_mut().handle(0x08, false, false));
        assert!(!press(0x08, false));
        capture.begin(&context, Column::Source);
        capture.cancel();
        assert!(!press(b'H', false));
        assert!(capture.take().is_none());
    }
}
