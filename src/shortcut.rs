use crate::parse_key_name;

/// A modifier family can appear at most once, including left/right aliases.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Modifier {
    Ctrl,
    Alt,
    Shift,
    Win,
}

impl Modifier {
    pub const ALL: [Self; 4] = [Self::Ctrl, Self::Alt, Self::Shift, Self::Win];

    pub fn keys(self) -> &'static [u16] {
        match self {
            Self::Ctrl => &[0x11, 0xA2, 0xA3],
            Self::Alt => &[0x12, 0xA4, 0xA5],
            Self::Shift => &[0x10, 0xA0, 0xA1],
            Self::Win => &[0x5B, 0x5C],
        }
    }

    pub fn from_key(vk: u16) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|family| family.keys().contains(&vk))
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Ctrl => "Ctrl",
            Self::Alt => "Alt",
            Self::Shift => "Shift",
            Self::Win => "Win",
        }
    }
}

/// Fixed-size so that looking up a mapping or repeating it inside the hook
/// never needs an allocation or a borrow of the live configuration.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shortcut {
    pub key: u16,
    modifiers: [u16; Modifier::ALL.len()],
}

impl Shortcut {
    pub const fn single(key: u16) -> Self {
        Self {
            key,
            modifiers: [0; Modifier::ALL.len()],
        }
    }

    pub fn modifiers(self) -> impl Iterator<Item = u16> {
        self.modifiers.into_iter().filter(|&key| key != 0)
    }

    pub(crate) fn parse(text: &str) -> Result<Self, String> {
        let Some((prefix, main)) = text.rsplit_once('+') else {
            return parse_key_name(text).map(Self::single);
        };
        if main.trim().is_empty() {
            return Err("请在加号后填写主键，例如 Ctrl + Left".into());
        }
        let mut shortcut = Self::single(parse_key_name(main)?);
        if Modifier::from_key(shortcut.key).is_some() {
            return Err("组合键需要以非修饰键结尾，例如 Ctrl + Shift + Left".into());
        }
        for part in prefix.split('+').map(str::trim) {
            let vk = parse_key_name(part)?;
            let Some(family) = Modifier::from_key(vk) else {
                return Err(format!(
                    "「{part}」不能用作修饰键，请使用 Ctrl、Alt、Shift 或 Win"
                ));
            };
            let slot = &mut shortcut.modifiers[family as usize];
            if *slot != 0 {
                return Err(format!("修饰键 {} 重复", family.name()));
            }
            *slot = vk;
        }
        Ok(shortcut)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{parse_config, validate_mapping};

    #[test]
    fn accepts_legacy_keys_and_mixed_case_shortcuts() {
        let config = parse_config("[mappings]\r\nu = ctrl + Left # 上一个词\r\nI=VK_UP\r\nJ=Shift+Control+VK_LEFT\r\nK = RCTRL + 0x27").unwrap();
        let target = |key: u8| config.mappings[key as usize].unwrap();
        assert_eq!(target(b'U').key, 0x25);
        assert!(target(b'U').modifiers().eq([0x11]));
        assert_eq!(target(b'I'), Shortcut::single(0x26));
        assert!(target(b'J').modifiers().eq([0x11, 0x10]));
        assert!(target(b'K').modifiers().eq([0xA3]));
        assert_eq!(target(b'K').key, 0x27);
        assert_eq!(Shortcut::parse("LCtrl").unwrap(), Shortcut::single(0xA2));
        let all = Shortcut::parse("Win + Alt + Shift + Ctrl + F12").unwrap();
        assert!(all.modifiers().eq([0x11, 0x12, 0x10, 0x5B]));
        assert_eq!(all.key, 0x7B);
    }

    #[test]
    fn invalid_shortcuts_are_rejected_in_the_table_and_text() {
        for invalid in [
            "Ctrl+",
            "+Left",
            "Ctrl++Left",
            "Ctrl + Shift",
            "X+Left",
            "Ctrl+LCtrl+Left",
            "LWin+RWin+U",
            "Shift+BadKey",
            "Ctrl+256",
        ] {
            assert!(validate_mapping("U", invalid).is_err(), "{invalid}");
            let error = parse_config(&format!("H = Left\nU = {invalid}")).unwrap_err();
            assert!(error.starts_with("第 2 行，目标键有误"), "{error}");
        }
        assert!(validate_mapping("Ctrl+U", "Left").is_err());
        assert!(parse_config("CapsLock + U = Ctrl + Left").is_err());
    }
}
