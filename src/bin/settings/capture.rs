//! Capture a single virtual key before winit turns it into text or navigation.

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
#[derive(Default)]
struct State {
    waiting: Option<egui::Context>,
    captured: Option<u8>,
    held: HashSet<u8>,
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

    pub(super) fn begin(&self, context: &egui::Context) {
        let mut state = self.0.borrow_mut();
        state.captured = None;
        state.waiting = Some(context.clone());
    }

    pub(super) fn cancel(&self) {
        let mut state = self.0.borrow_mut();
        state.waiting = None;
        state.captured = None;
    }

    pub(super) fn take(&self) -> Option<String> {
        self.0.borrow_mut().captured.take().map(key_name)
    }

    #[cfg(test)]
    pub(super) fn press(&self, key: u8) -> bool {
        let mut state = self.0.borrow_mut();
        let captured = state.handle(key, true, false);
        state.handle(key, false, false);
        captured
    }
}

#[cfg(windows)]
impl State {
    fn handle(&mut self, key: u8, down: bool, repeat: bool) -> bool {
        if !down {
            return self.held.remove(&key);
        }
        // A held Enter or Space must not activate a button after the first frame.
        if repeat {
            return self.waiting.is_some() || self.held.contains(&key);
        }
        // Release may have happened in another window.
        self.held.remove(&key);
        let Some(context) = self.waiting.take() else {
            return false;
        };
        self.held.insert(key);
        self.captured = Some(key);
        context.request_repaint();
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

    #[cfg(windows)]
    #[test]
    fn captures_one_fresh_press_and_swallows_repeats_until_release() {
        let capture = Capture::default();
        let context = egui::Context::default();
        let press = |key, repeat| capture.0.borrow_mut().handle(key, true, repeat);
        capture.begin(&context);
        assert!(press(0x0D, true));
        assert!(capture.take().is_none());
        assert!(press(0x08, false));
        assert!(!press(0x09, false));
        assert_eq!(capture.take().as_deref(), Some("Backspace"));
        assert!(press(0x08, true));
        assert!(capture.0.borrow_mut().handle(0x08, false, false));
        assert!(!press(0x08, false));
        capture.begin(&context);
        capture.cancel();
        assert!(!press(b'H', false));
        assert!(capture.take().is_none());
    }
}
