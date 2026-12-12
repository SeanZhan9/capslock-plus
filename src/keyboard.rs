use capslock_plus::Shortcut;
use windows::Win32::UI::Input::KeyboardAndMouse::VK_CAPITAL;
use windows::Win32::UI::WindowsAndMessaging::{
    KBDLLHOOKSTRUCT, LLKHF_INJECTED, WM_KEYDOWN, WM_KEYUP, WM_SYSKEYDOWN, WM_SYSKEYUP,
};

pub(super) struct Keyboard {
    caps: Caps,
    pressed: [Option<Action>; 256],
}

impl Default for Keyboard {
    fn default() -> Self {
        Self {
            caps: Caps::Idle,
            pressed: [None; 256],
        }
    }
}

#[derive(Default)]
enum Caps {
    #[default]
    Idle,
    Held,
    UsedAsModifier,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Action {
    Pass,
    Block,
    Tap(Shortcut),
}

impl Keyboard {
    pub(super) fn handle(
        &mut self,
        message: u32,
        event: &KBDLLHOOKSTRUCT,
        lookup: impl FnOnce(u32) -> Option<Shortcut>,
    ) -> Action {
        if (event.flags & LLKHF_INJECTED).0 != 0 {
            return Action::Pass;
        }
        let down = match message {
            WM_KEYDOWN | WM_SYSKEYDOWN => true,
            WM_KEYUP | WM_SYSKEYUP => false,
            _ => return Action::Pass,
        };
        if event.vkCode == u32::from(VK_CAPITAL.0) {
            if down {
                // Auto-repeat must not turn a completed chord back into a tap.
                if matches!(self.caps, Caps::Idle) {
                    self.caps = Caps::Held;
                }
            } else if matches!(std::mem::take(&mut self.caps), Caps::Held) {
                return Action::Tap(Shortcut::single(VK_CAPITAL.0));
            }
            return Action::Block;
        }
        let Some(press) = self.pressed.get_mut(event.vkCode as usize) else {
            return Action::Pass;
        };
        // Match each release to the first physical press, even across config
        // reloads or a change in the order in which the keys are released.
        if !down {
            return match press.take() {
                Some(Action::Tap(_)) => Action::Block,
                _ => Action::Pass,
            };
        }
        if matches!(self.caps, Caps::Idle) {
            return match press.get_or_insert(Action::Pass) {
                Action::Tap(_) => Action::Block,
                _ => Action::Pass,
            };
        }
        self.caps = Caps::UsedAsModifier;
        *press.get_or_insert_with(|| lookup(event.vkCode).map_or(Action::Pass, Action::Tap))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use capslock_plus::{DEFAULT_CONFIG, KeyMappings, parse_config};
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        VIRTUAL_KEY, VK_BACK, VK_CONTROL, VK_DOWN, VK_H, VK_I, VK_J, VK_K, VK_L, VK_LCONTROL,
        VK_LEFT, VK_RIGHT, VK_U, VK_UP,
    };

    fn keyboard(mappings: KeyMappings) -> impl FnMut(u32, VIRTUAL_KEY) -> Action {
        let mut keyboard = Keyboard::default();
        move |message, key| {
            let event = KBDLLHOOKSTRUCT {
                vkCode: u32::from(key.0),
                ..Default::default()
            };
            keyboard.handle(message, &event, |vk| mappings[vk as usize])
        }
    }

    #[test]
    fn caps_u_repeats_the_whole_shortcut_until_caps_is_released() {
        let mut key = keyboard(parse_config("U = Ctrl + Left").unwrap().mappings);
        assert_eq!(key(WM_KEYDOWN, VK_CAPITAL), Action::Block);
        for _ in 0..3 {
            let Action::Tap(shortcut) = key(WM_KEYDOWN, VK_U) else {
                panic!("expected Ctrl + Left");
            };
            assert_eq!(shortcut.key, VK_LEFT.0);
            assert!(shortcut.modifiers().eq([VK_CONTROL.0]));
        }
        assert_eq!(key(WM_KEYUP, VK_CAPITAL), Action::Block);
        assert_eq!(key(WM_KEYDOWN, VK_U), Action::Block);
        assert_eq!(key(WM_KEYUP, VK_U), Action::Block);
        assert_eq!(key(WM_KEYDOWN, VK_U), Action::Pass);
    }

    #[test]
    fn custom_mapping_only_applies_while_caps_lock_is_held() {
        let mut key = keyboard(parse_config("H = Backspace").unwrap().mappings);
        assert_eq!(key(WM_KEYDOWN, VK_H), Action::Pass);
        assert_eq!(key(WM_KEYUP, VK_H), Action::Pass);
        assert_eq!(key(WM_KEYDOWN, VK_CAPITAL), Action::Block);
        assert_eq!(
            key(WM_KEYDOWN, VK_H),
            Action::Tap(Shortcut::single(VK_BACK.0))
        );
        assert_eq!(key(WM_KEYUP, VK_H), Action::Block);
        assert_eq!(key(WM_KEYDOWN, VK_CAPITAL), Action::Block);
        assert_eq!(key(WM_KEYUP, VK_CAPITAL), Action::Block);
        assert_eq!(key(WM_KEYDOWN, VK_H), Action::Pass);
    }

    #[test]
    fn a_modifier_pressed_before_caps_must_be_released_normally() {
        let mut key = keyboard(parse_config("LCtrl = Backspace").unwrap().mappings);
        assert_eq!(key(WM_KEYDOWN, VK_LCONTROL), Action::Pass);
        assert_eq!(key(WM_KEYDOWN, VK_CAPITAL), Action::Block);
        assert_eq!(key(WM_KEYDOWN, VK_LCONTROL), Action::Pass);
        assert_eq!(key(WM_KEYUP, VK_LCONTROL), Action::Pass);
        assert_eq!(
            key(WM_KEYDOWN, VK_LCONTROL),
            Action::Tap(Shortcut::single(VK_BACK.0))
        );
        assert_eq!(key(WM_KEYUP, VK_CAPITAL), Action::Block);
        assert_eq!(key(WM_KEYDOWN, VK_LCONTROL), Action::Block);
        assert_eq!(key(WM_KEYUP, VK_LCONTROL), Action::Block);
        assert_eq!(key(WM_KEYDOWN, VK_LCONTROL), Action::Pass);
    }

    #[test]
    fn reloading_and_injected_releases_do_not_change_a_held_key() {
        let mut keyboard = Keyboard::default();
        let caps = KBDLLHOOKSTRUCT {
            vkCode: u32::from(VK_CAPITAL.0),
            ..Default::default()
        };
        let h = KBDLLHOOKSTRUCT {
            vkCode: u32::from(VK_H.0),
            ..Default::default()
        };
        let injected = KBDLLHOOKSTRUCT {
            flags: LLKHF_INJECTED,
            ..h
        };
        assert_eq!(keyboard.handle(WM_KEYDOWN, &caps, |_| None), Action::Block);
        assert_eq!(
            keyboard.handle(WM_KEYDOWN, &h, |_| Some(Shortcut::single(VK_BACK.0))),
            Action::Tap(Shortcut::single(VK_BACK.0))
        );
        assert_eq!(keyboard.handle(WM_KEYUP, &injected, |_| None), Action::Pass);
        assert_eq!(
            keyboard.handle(WM_KEYDOWN, &h, |_| None),
            Action::Tap(Shortcut::single(VK_BACK.0))
        );
        assert_eq!(keyboard.handle(WM_KEYUP, &h, |_| None), Action::Block);
        assert_eq!(keyboard.handle(WM_KEYDOWN, &h, |_| None), Action::Pass);
        assert_eq!(
            keyboard.handle(WM_KEYUP, &h, |_| Some(Shortcut::single(VK_BACK.0))),
            Action::Pass
        );
    }

    #[test]
    fn defaults_map_directions_and_pass_unmapped_keys() {
        let mut key = keyboard(DEFAULT_CONFIG.mappings);
        assert_eq!(key(WM_KEYDOWN, VK_CAPITAL), Action::Block);
        for (source, target) in [
            (VK_I, VK_UP),
            (VK_K, VK_DOWN),
            (VK_J, VK_LEFT),
            (VK_L, VK_RIGHT),
        ] {
            assert_eq!(
                key(WM_KEYDOWN, source),
                Action::Tap(Shortcut::single(target.0))
            );
            assert_eq!(key(WM_KEYUP, source), Action::Block);
        }
        assert_eq!(key(WM_KEYUP, VK_CAPITAL), Action::Block);
        assert_eq!(key(WM_SYSKEYDOWN, VK_CAPITAL), Action::Block);
        assert_eq!(key(WM_SYSKEYDOWN, VK_H), Action::Pass);
        assert_eq!(key(WM_SYSKEYUP, VK_CAPITAL), Action::Block);
    }

    #[test]
    fn tap_replays_once_and_injected_events_do_not_change_state() {
        let mut keyboard = Keyboard::default();
        let caps = KBDLLHOOKSTRUCT {
            vkCode: u32::from(VK_CAPITAL.0),
            ..Default::default()
        };
        let injected = KBDLLHOOKSTRUCT {
            flags: LLKHF_INJECTED,
            ..caps
        };
        let mut key = |msg, event| keyboard.handle(msg, event, |_| None);
        assert_eq!(key(WM_KEYDOWN, &caps), Action::Block);
        assert_eq!(key(WM_KEYDOWN, &injected), Action::Pass);
        assert_eq!(key(WM_KEYUP, &injected), Action::Pass);
        assert_eq!(
            key(WM_KEYUP, &caps),
            Action::Tap(Shortcut::single(VK_CAPITAL.0))
        );
        assert_eq!(key(WM_KEYUP, &caps), Action::Block);
    }
}
