//! Settings and the background program ship together. Only the background
//! program reads its own file. No path, pointer or command crosses the UIPI filter.
use std::fs;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::Path;
use std::sync::RwLock;

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    ChangeWindowMessageFilterEx, FindWindowExW, FindWindowW, MSGFLT_ALLOW, SMTO_ABORTIFHUNG,
    SMTO_BLOCK, SMTO_ERRORONEXIT, SendMessageTimeoutW, WM_APP,
};
use windows::core::{HSTRING, PCWSTR, w};

use crate::{Config, parse_config};

pub const CLASS: PCWSTR = w!("CapsLockPlusHiddenWindow");
pub const MESSAGE: u32 = WM_APP + 2;

// Zero also comes from DefWindowProc, so it must never mean success.
const APPLIED: isize = 0x4301;
const READ_FAILED: isize = 0x4302;
const INVALID: isize = 0x4303;
const CHANGED: isize = 0x4304;
const UPDATE_FAILED: isize = 0x4305;
const TIP_FAILED: isize = 0x4306;

// These fingerprints identify a paired build's config and saved snapshot.
// They are not credentials. Every request is treated as untrusted.
fn fingerprint(value: impl Hash) -> u64 {
    let mut hash = DefaultHasher::new();
    value.hash(&mut hash);
    hash.finish()
}

pub fn window_title(path: &Path) -> HSTRING {
    // Resolve the directory, not the file: an atomic save replaces the file,
    // and the initial write can fail in a read-only installation.
    let absolute = std::path::absolute(path).unwrap_or_else(|_| path.to_owned());
    let path = match (absolute.parent(), absolute.file_name()) {
        (Some(dir), Some(name)) => dir
            .canonicalize()
            .unwrap_or_else(|_| dir.to_owned())
            .join(name),
        _ => absolute,
    };
    let id = fingerprint(path.to_string_lossy().to_lowercase());
    HSTRING::from(format!("CapsLock Plus v1 {id:016x}"))
}

pub fn allow_requests(hwnd: HWND) -> windows::core::Result<()> {
    // In particular, do not allow WM_COMMAND from a lower integrity process.
    unsafe { ChangeWindowMessageFilterEx(hwnd, MESSAGE, MSGFLT_ALLOW, None) }
}

pub fn request(path: &Path, saved: &str) -> Result<&'static str, String> {
    let title = window_title(path);
    let hwnd = unsafe { FindWindowW(CLASS, &title) }
        .map_err(|_| "未找到使用此配置的后台。请启动同一目录中的新版 CapsLock Plus。")?;
    if unsafe { FindWindowExW(None, hwnd, CLASS, &title) }.is_ok() {
        return Err("有多个后台使用此配置。请仅保留一个后台再应用。".into());
    }

    let expected = fingerprint(saved);
    let mut reply = 0;
    let sent = unsafe {
        SendMessageTimeoutW(
            hwnd,
            MESSAGE,
            WPARAM(expected as u32 as usize),
            LPARAM((expected >> 32) as isize),
            SMTO_ABORTIFHUNG | SMTO_BLOCK | SMTO_ERRORONEXIT,
            1500,
            Some(&mut reply),
        )
    };
    if sent.0 == 0 {
        return Err("后台未响应或拒绝了请求，无法确认是否生效。请稍后重试。".into());
    }
    let reason = match reply as isize {
        APPLIED => {
            // Two different installs can both hook Caps Lock. Acknowledge only
            // this instance, and never send a reload to the other installation.
            if unsafe { FindWindowW(CLASS, PCWSTR::null()) }.is_ok_and(|first| first != hwnd)
                || unsafe { FindWindowExW(None, hwnd, CLASS, PCWSTR::null()) }.is_ok()
            {
                return Ok("此后台已应用配置。另有后台运行，可能拦截组合键。");
            }
            return Ok("已保存并应用配置，关闭设置后映射仍然生效。");
        }
        READ_FAILED => "后台无法读取配置文件",
        INVALID => "后台检测到配置格式有误",
        CHANGED => "配置文件已再次变更，请重新打开设置",
        UPDATE_FAILED => "后台无法更新映射",
        TIP_FAILED => "后台无法更新托盘提示",
        _ => return Err("后台返回了未知结果，无法确认是否生效。".into()),
    };
    Err(format!("{reason}。仍使用上一次生效的映射。"))
}

pub fn handle(
    path: &Path,
    config: &RwLock<Config>,
    low: WPARAM,
    high: LPARAM,
    update_tip: impl FnOnce(&str) -> bool,
) -> LRESULT {
    let expected = low.0 as u32 as u64 | ((high.0 as u32 as u64) << 32);
    // Do not create a missing file or fall back to defaults during a reload.
    // Parse exactly the bytes being acknowledged before touching the live map.
    let Ok(contents) = fs::read_to_string(path) else {
        return LRESULT(READ_FAILED);
    };
    let Ok(updated) = parse_config(&contents) else {
        return LRESULT(INVALID);
    };
    if fingerprint(&contents) != expected {
        return LRESULT(CHANGED);
    }
    // Shell calls can dispatch messages. Never hold the config lock across one.
    let tip_changed = match config.read() {
        Ok(current) => current.tray.tooltip != updated.tray.tooltip,
        Err(_) => return LRESULT(UPDATE_FAILED),
    };
    if tip_changed && !update_tip(&updated.tray.tooltip) {
        return LRESULT(TIP_FAILED);
    }
    let Ok(mut current) = config.write() else {
        return LRESULT(UPDATE_FAILED);
    };
    *current = updated;
    LRESULT(APPLIED)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::DEFAULT_CONFIG;

    #[test]
    fn applies_key_and_tray_changes_together_and_reports_shell_errors() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("test.conf");
        let config = RwLock::new(DEFAULT_CONFIG.clone());
        let apply = |contents: &str, refresh: fn(&str) -> bool| {
            fs::write(&path, contents).unwrap();
            let hash = fingerprint(contents);
            handle(
                &path,
                &config,
                WPARAM(hash as u32 as usize),
                LPARAM((hash >> 32) as isize),
                refresh,
            )
            .0
        };
        let saved = "tray.tooltip = 新提示\ntray.restart = 重启\nH = Backspace";
        assert_eq!(apply(saved, |tip| tip == "新提示"), APPLIED);
        let before = parse_config(saved).unwrap();
        assert_eq!(*config.read().unwrap(), before);
        assert_eq!(
            apply("tray.tooltip = 其他\nH = error", |_| panic!()),
            INVALID
        );
        assert_eq!(apply("tray.tooltip = \nH = Down", |_| panic!()), INVALID);
        assert_eq!(*config.read().unwrap(), before);
        assert_eq!(apply("H = Right", |_| false), TIP_FAILED);
        assert_eq!(*config.read().unwrap(), before);
        assert_eq!(apply("H = Right", |_| true), APPLIED);
        assert_eq!(*config.read().unwrap(), parse_config("H = Right").unwrap());
    }
}
