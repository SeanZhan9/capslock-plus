//! Translate one mapping into one ordered batch of Windows keyboard events.

use capslock_plus::{Modifier, Shortcut};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_EXTENDEDKEY,
    KEYEVENTF_KEYUP, SendInput, VIRTUAL_KEY, VK_APPS, VK_DELETE, VK_DIVIDE, VK_DOWN, VK_END,
    VK_HOME, VK_INSERT, VK_LEFT, VK_LWIN, VK_NEXT, VK_NUMLOCK, VK_PRIOR, VK_RCONTROL, VK_RIGHT,
    VK_RMENU, VK_RWIN, VK_SNAPSHOT, VK_UP,
};

pub(super) fn send(shortcut: Shortcut) {
    send_with(
        shortcut,
        |vk| unsafe { GetAsyncKeyState(i32::from(vk)) < 0 },
        |events| unsafe { SendInput(events, size_of::<INPUT>() as i32) as usize },
    );
}

fn key_event(vk: VIRTUAL_KEY, up: bool) -> INPUT {
    // Extended navigation keys must not look like their numeric keypad counterparts.
    let mut flags = match vk {
        VK_LEFT | VK_UP | VK_RIGHT | VK_DOWN | VK_HOME | VK_END | VK_PRIOR | VK_NEXT
        | VK_INSERT | VK_DELETE | VK_RCONTROL | VK_RMENU | VK_LWIN | VK_RWIN | VK_APPS
        | VK_SNAPSHOT | VK_DIVIDE | VK_NUMLOCK => KEYEVENTF_EXTENDEDKEY,
        _ => Default::default(),
    };
    if up {
        flags |= KEYEVENTF_KEYUP;
    }
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                dwFlags: flags,
                ..Default::default()
            },
        },
    }
}

fn send_with(
    shortcut: Shortcut,
    is_down: impl Fn(u16) -> bool,
    mut inject: impl FnMut(&[INPUT]) -> usize,
) {
    const MAX_KEYS: usize = Modifier::ALL.len() + 1;
    let mut inputs = [INPUT::default(); MAX_KEYS * 2];
    let mut count = 0;
    for key in shortcut.modifiers().chain([shortcut.key]) {
        // Do not release a modifier the user was already holding, on either side.
        if let Some(family) = Modifier::from_key(key)
            && family.keys().iter().copied().any(&is_down)
        {
            continue;
        }
        inputs[count] = key_event(VIRTUAL_KEY(key), false);
        inputs[inputs.len() - 1 - count] = key_event(VIRTUAL_KEY(key), true);
        count += 1;
    }
    if count == 0 {
        return;
    }

    // Compact the reversed releases directly behind the presses.
    let release_start = inputs.len() - count;
    inputs.copy_within(release_start.., count);
    let batch = &inputs[..2 * count];
    let sent = inject(batch);
    if sent > 0 && sent < batch.len() {
        // A partial write must not leave a synthetic modifier down. Retry only
        // the releases corresponding to keys that were successfully pressed.
        let first_release = sent.max(batch.len() - sent);
        inject(&batch[first_release..]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use capslock_plus::parse_config;
    use windows::Win32::UI::Input::KeyboardAndMouse::{VK_CONTROL, VK_SHIFT};

    fn target(name: &str) -> Shortcut {
        parse_config(&format!("U = {name}")).unwrap().mappings[b'U' as usize].unwrap()
    }

    fn events(inputs: &[INPUT]) -> Vec<(VIRTUAL_KEY, bool)> {
        inputs
            .iter()
            .map(|input| {
                assert_eq!(input.r#type, INPUT_KEYBOARD);
                let key = unsafe { input.Anonymous.ki };
                (key.wVk, key.dwFlags.contains(KEYEVENTF_KEYUP))
            })
            .collect()
    }

    #[test]
    fn ctrl_left_is_one_batch_with_an_extended_arrow_and_reverse_releases() {
        let mut calls = 0;
        send_with(
            target("Ctrl + Left"),
            |_| false,
            |inputs| {
                calls += 1;
                assert_eq!(
                    events(inputs),
                    [
                        (VK_CONTROL, false),
                        (VK_LEFT, false),
                        (VK_LEFT, true),
                        (VK_CONTROL, true),
                    ]
                );
                for input in inputs {
                    let key = unsafe { input.Anonymous.ki };
                    assert_eq!(
                        key.dwFlags.contains(KEYEVENTF_EXTENDEDKEY),
                        key.wVk == VK_LEFT
                    );
                }
                inputs.len()
            },
        );
        assert_eq!(calls, 1);
    }

    #[test]
    fn physical_modifiers_are_not_released_by_a_shortcut() {
        let mut sent = Vec::new();
        send_with(
            target("Ctrl + Shift + Left"),
            |key| key == VK_RCONTROL.0,
            |inputs| {
                sent.extend(events(inputs));
                inputs.len()
            },
        );
        assert_eq!(
            sent,
            [
                (VK_SHIFT, false),
                (VK_LEFT, false),
                (VK_LEFT, true),
                (VK_SHIFT, true)
            ]
        );
        send_with(
            target("Ctrl"),
            |key| key == VK_RCONTROL.0,
            |_| panic!("Ctrl is held"),
        );
    }

    #[test]
    fn every_partial_batch_only_releases_outstanding_keys() {
        let shortcut = target("Ctrl + Shift + Win + Alt + Left");
        let mut expected = Vec::new();
        send_with(
            shortcut,
            |_| false,
            |inputs| {
                expected = events(inputs);
                inputs.len()
            },
        );
        assert_eq!(expected.len(), 10);
        for prefix in 0..=expected.len() {
            let mut seen = Vec::new();
            send_with(
                shortcut,
                |_| false,
                |inputs| {
                    let n = if seen.is_empty() {
                        prefix
                    } else {
                        inputs.len()
                    };
                    seen.extend(events(&inputs[..n]));
                    n
                },
            );
            let down = prefix.min(5);
            assert_eq!(seen[..down], expected[..down]);
            assert_eq!(seen[down..], expected[expected.len() - down..]);
        }
    }
}
