use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

#[cfg(windows)]
pub mod reload;
mod shortcut;
pub use shortcut::{Modifier, Shortcut};

const CONFIG_FILE_NAME: &str = "capslock-plus.conf";
pub const DEFAULT_CONFIG_CONTENT: &str = include_str!("../assets/default-capslock-plus.conf");

pub type KeyMappings = [Option<Shortcut>; 256];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    pub mappings: KeyMappings,
    pub tray: TrayText,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TrayText {
    pub tooltip: String,
    pub settings: String,
    pub restart: String,
    pub exit: String,
}

impl TrayText {
    fn set(&mut self, name: &str, value: &str) -> Result<(), String> {
        let field = match name {
            "tray.tooltip" => &mut self.tooltip,
            "tray.settings" => &mut self.settings,
            "tray.restart" => &mut self.restart,
            "tray.exit" => &mut self.exit,
            _ => return Err(format!("未知的托盘文案「{name}」")),
        };
        if value.is_empty() || value.contains(char::is_control) {
            return Err(format!("「{name}」需要填写可显示的文字"));
        }
        // NOTIFYICONDATAW::szTip has space for 128 UTF-16 units including NUL.
        if name == "tray.tooltip" && value.encode_utf16().count() >= 128 {
            return Err("托盘提示过长，最多可填写 127 个 UTF-16 代码单元".into());
        }
        *field = value.to_owned();
        Ok(())
    }
}

pub static DEFAULT_CONFIG: LazyLock<Config> = LazyLock::new(|| {
    parse_with_tray(DEFAULT_CONFIG_CONTENT, TrayText::default())
        .expect("built-in configuration must be valid")
});

fn config_path_candidates() -> Vec<PathBuf> {
    let mut paths = Vec::new();

    if let Ok(mut path) = std::env::current_exe() {
        path.pop();
        path.push(CONFIG_FILE_NAME);
        paths.push(path);
    }

    if let Ok(mut path) = std::env::current_dir() {
        path.push(CONFIG_FILE_NAME);
        if !paths.iter().any(|existing| existing == &path) {
            paths.push(path);
        }
    }

    paths
}

fn parse_key_name(name: &str) -> std::result::Result<u16, String> {
    let normalized = name
        .trim()
        .trim_matches('"')
        .trim_matches('\'')
        .to_ascii_uppercase()
        .replace(['-', ' '], "_");
    let key = normalized.strip_prefix("VK_").unwrap_or(&normalized);
    if key.is_empty() {
        return Err("请填写键名".into());
    }

    if key.len() == 1 {
        let byte = key.as_bytes()[0];
        if byte.is_ascii_alphanumeric() {
            return Ok(byte as u16);
        }
    }

    if let Some(number) = key.strip_prefix('F')
        && let Ok(number) = number.parse::<u16>()
        && (1..=24).contains(&number)
    {
        return Ok(111 + number);
    }

    let vk = match key {
        "LEFT" | "ARROW_LEFT" => 0x25,
        "UP" | "ARROW_UP" => 0x26,
        "RIGHT" | "ARROW_RIGHT" => 0x27,
        "DOWN" | "ARROW_DOWN" => 0x28,
        "BACK" | "BACKSPACE" => 0x08,
        "TAB" => 0x09,
        "ENTER" | "RETURN" => 0x0D,
        "SHIFT" => 0x10,
        "CTRL" | "CONTROL" => 0x11,
        "ALT" | "MENU" => 0x12,
        "PAUSE" => 0x13,
        "CAPSLOCK" | "CAPS_LOCK" | "CAPITAL" => 0x14,
        "ESC" | "ESCAPE" => 0x1B,
        "SPACE" => 0x20,
        "PAGEUP" | "PAGE_UP" | "PGUP" | "PRIOR" => 0x21,
        "PAGEDOWN" | "PAGE_DOWN" | "PGDN" | "NEXT" => 0x22,
        "END" => 0x23,
        "HOME" => 0x24,
        "INSERT" | "INS" => 0x2D,
        "DELETE" | "DEL" => 0x2E,
        "WIN" | "LWIN" | "LEFT_WIN" => 0x5B,
        "RWIN" | "RIGHT_WIN" => 0x5C,
        "APPS" => 0x5D,
        "NUMPAD0" => 0x60,
        "NUMPAD1" => 0x61,
        "NUMPAD2" => 0x62,
        "NUMPAD3" => 0x63,
        "NUMPAD4" => 0x64,
        "NUMPAD5" => 0x65,
        "NUMPAD6" => 0x66,
        "NUMPAD7" => 0x67,
        "NUMPAD8" => 0x68,
        "NUMPAD9" => 0x69,
        "MULTIPLY" => 0x6A,
        "ADD" => 0x6B,
        "SUBTRACT" => 0x6D,
        "DECIMAL" => 0x6E,
        "DIVIDE" => 0x6F,
        "NUMLOCK" | "NUM_LOCK" => 0x90,
        "SCROLLLOCK" | "SCROLL_LOCK" => 0x91,
        "LSHIFT" => 0xA0,
        "RSHIFT" => 0xA1,
        "LCTRL" | "LCONTROL" => 0xA2,
        "RCTRL" | "RCONTROL" => 0xA3,
        "LALT" | "LMENU" => 0xA4,
        "RALT" | "RMENU" => 0xA5,
        "VOLUME_MUTE" => 0xAD,
        "VOLUME_DOWN" => 0xAE,
        "VOLUME_UP" => 0xAF,
        "MEDIA_NEXT" | "MEDIA_NEXT_TRACK" => 0xB0,
        "MEDIA_PREV" | "MEDIA_PREV_TRACK" => 0xB1,
        "MEDIA_STOP" => 0xB2,
        "MEDIA_PLAY_PAUSE" => 0xB3,
        _ => {
            if let Some(hex) = key.strip_prefix("0X") {
                u16::from_str_radix(hex, 16).map_err(|_| format!("无法识别键名「{name}」"))?
            } else {
                key.parse::<u16>()
                    .map_err(|_| format!("无法识别键名「{name}」"))?
            }
        }
    };

    if vk <= 0xFF {
        Ok(vk)
    } else {
        Err(format!("「{name}」超出了虚拟键码范围（0 到 255）"))
    }
}

pub fn parse_config(contents: &str) -> Result<Config, String> {
    parse_with_tray(contents, DEFAULT_CONFIG.tray.clone())
}

fn parse_with_tray(contents: &str, mut tray: TrayText) -> Result<Config, String> {
    let mut mappings = [None; 256];

    for (index, raw_line) in contents.lines().enumerate() {
        let Some((source, target)) =
            config_fields(raw_line).map_err(|err| format!("第 {} 行，{err}", index + 1))?
        else {
            continue;
        };
        if source.starts_with("tray.") {
            tray.set(source, target)
                .map_err(|err| format!("第 {} 行，{err}", index + 1))?;
            continue;
        }
        let (key, shortcut) =
            parse_mapping(source, target).map_err(|err| format!("第 {} 行，{err}", index + 1))?;
        mappings[key as usize] = Some(shortcut);
    }

    Ok(Config { mappings, tray })
}

pub fn mapping_fields(raw_line: &str) -> Result<Option<(&str, &str)>, &'static str> {
    Ok(config_fields(raw_line)?.filter(|(key, _)| !key.starts_with("tray.")))
}

fn config_fields(raw_line: &str) -> Result<Option<(&str, &str)>, &'static str> {
    let line = raw_line.split('#').next().unwrap_or_default().trim();
    if line.is_empty() || (line.starts_with('[') && line.ends_with(']')) {
        return Ok(None);
    }
    line.split_once('=')
        .map(|(source, target)| Some((source.trim(), target.trim())))
        .ok_or("请使用「源键 = 目标键」格式")
}

fn parse_mapping(source: &str, target: &str) -> Result<(u16, Shortcut), String> {
    if source.contains('+') {
        return Err("源键只需填写一个键，程序会自动加上 Caps Lock".into());
    }
    let source = parse_key_name(source).map_err(|err| format!("源键有误，{err}"))?;
    let target = Shortcut::parse(target).map_err(|err| format!("目标键有误，{err}"))?;
    Ok((source, target))
}

pub fn validate_mapping(source: &str, target: &str) -> Result<(), String> {
    parse_mapping(source, target).map(|_| ())
}

pub fn config_path() -> io::Result<PathBuf> {
    let candidates = config_path_candidates();
    for path in &candidates {
        if path.try_exists()? {
            return Ok(path.clone());
        }
    }
    candidates
        .into_iter()
        .next()
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "找不到配置文件目录"))
}

pub fn read_config(path: &Path) -> io::Result<Option<String>> {
    match fs::read_to_string(path) {
        Ok(contents) => Ok(Some(contents)),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(err) => Err(err),
    }
}

pub fn load_config(path: &Path) -> Result<Config, String> {
    let contents =
        read_config(path).map_err(|err| format!("无法读取 {}，{err}", path.display()))?;
    if let Some(contents) = contents {
        return parse_config(&contents)
            .map_err(|err| format!("无法解析 {}，{err}", path.display()));
    }

    // Keep the example config when the executable directory is writable.
    // A concurrent settings save must win over creating the example.
    let _ = write_config_temp(path, DEFAULT_CONFIG_CONTENT)
        .and_then(|temp| temp.persist_noclobber(path).map_err(|err| err.error));
    Ok(DEFAULT_CONFIG.clone())
}

pub fn save_config(path: &Path, expected: Option<&str>, contents: &str) -> Result<(), String> {
    parse_config(contents)?;
    let lock_path = path.with_extension("conf.lock");
    let lock = fs::OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(false)
        .open(lock_path)
        .map_err(|err| format!("无法打开配置锁文件，{err}"))?;
    lock.lock()
        .map_err(|err| format!("无法锁定配置文件，{err}"))?;

    let current = read_config(path).map_err(|err| format!("无法读取当前配置，{err}"))?;
    if current.as_deref() != expected {
        return Err("配置文件已被修改。请重新打开设置，加载最新版本。".into());
    }

    let temp = write_config_temp(path, contents).map_err(|err| format!("无法写入新配置，{err}"))?;
    let result = if expected.is_some() {
        temp.persist(path)
    } else {
        temp.persist_noclobber(path)
    };
    result.map_err(|err| format!("无法替换 {}，{}", path.display(), err.error))?;
    Ok(())
}

fn write_config_temp(path: &Path, contents: &str) -> io::Result<tempfile::NamedTempFile> {
    let directory = path.parent().filter(|dir| !dir.as_os_str().is_empty());
    let mut temp = tempfile::NamedTempFile::new_in(directory.unwrap_or(Path::new(".")))?;
    temp.write_all(contents.as_bytes())?;
    temp.as_file().sync_all()?;
    Ok(temp)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tray_text_is_overridable_without_changing_key_mappings() {
        let old = parse_config("H = Backspace").unwrap();
        assert_eq!(old.tray.tooltip, "双击打开设置面板");
        assert_eq!(old.tray.settings, "设置…");
        assert_eq!(old.tray.restart, "重启应用");
        assert_eq!(old.tray.exit, "退出");
        let custom =
            parse_config("tray.tooltip = 双击修改键位\nH = Backspace\ntray.exit = 关闭").unwrap();
        assert_eq!(custom.mappings, old.mappings);
        assert_eq!(custom.tray.tooltip, "双击修改键位");
        assert_eq!(custom.tray.exit, "关闭");
        assert_eq!(custom.tray.restart, old.tray.restart);
        assert!(parse_config("tray.settings = ").is_err());
        assert!(parse_config("tray.typo = 提示").is_err());
        assert!(parse_config("tray.restart = 重\0启").is_err());
        let limit = format!("tray.tooltip = {}字", "🔑".repeat(63));
        assert!(parse_config(&limit).is_ok());
        assert!(parse_config(&format!("{limit}字")).is_err());
    }

    #[test]
    fn reports_invalid_config_in_chinese_with_line_numbers() {
        assert_eq!(
            parse_config("# comment\nh = wrong").unwrap_err(),
            "第 2 行，目标键有误，无法识别键名「wrong」"
        );
        assert!(parse_config("x").unwrap_err().contains("源键 = 目标键"));
        assert!(
            parse_config("256 = Up")
                .unwrap_err()
                .contains("虚拟键码范围")
        );
    }

    #[test]
    fn missing_config_uses_the_installer_defaults_without_replacing_legacy_mappings() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join(CONFIG_FILE_NAME);
        let mut expected = [None; 256];
        expected[b'I' as usize] = Some(Shortcut::single(0x26));
        expected[b'K' as usize] = Some(Shortcut::single(0x28));
        expected[b'J' as usize] = Some(Shortcut::single(0x25));
        expected[b'L' as usize] = Some(Shortcut::single(0x27));
        assert_eq!(load_config(&path).unwrap().mappings, expected);
        assert_eq!(fs::read_to_string(&path).unwrap(), DEFAULT_CONFIG_CONTENT);

        let legacy = "h = left\nj = down\nk = up\nl = right\n";
        fs::write(&path, legacy).unwrap();
        assert_eq!(load_config(&path).unwrap(), parse_config(legacy).unwrap());
        assert_eq!(fs::read_to_string(&path).unwrap(), legacy);
    }

    #[test]
    fn accepts_existing_config_syntax() {
        let config = parse_config(
            "# legacy\r\n[mappings]\r\n'j' = VK_DOWN # comment\r\n0x41 = f24\r\nj = Page-Up\r\n",
        )
        .unwrap();
        assert_eq!(config.mappings[b'J' as usize], Some(Shortcut::single(0x21)));
        assert_eq!(config.mappings[b'A' as usize], Some(Shortcut::single(0x87)));
        assert_eq!(
            parse_config(DEFAULT_CONFIG_CONTENT).unwrap(),
            *DEFAULT_CONFIG
        );
    }

    #[test]
    fn saves_only_valid_config_based_on_the_current_file() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join(CONFIG_FILE_NAME);
        save_config(&path, None, "j = down\n").unwrap();
        assert!(save_config(&path, Some("j = down\n"), "j = unknown").is_err());
        assert!(save_config(&path, None, "j = up").is_err());
        assert_eq!(read_config(&path).unwrap().as_deref(), Some("j = down\n"));
        save_config(&path, Some("j = down\n"), "j = up\n").unwrap();
        assert_eq!(
            load_config(&path).unwrap().mappings[b'J' as usize],
            Some(Shortcut::single(0x26))
        );
    }
}
