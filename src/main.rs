#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::fs;
use std::mem::size_of;
use std::path::PathBuf;
use std::ptr::null_mut;
use std::sync::RwLock;
use std::sync::atomic::{AtomicBool, Ordering};

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput, VIRTUAL_KEY,
    VK_CAPITAL, VK_DOWN, VK_LEFT, VK_RIGHT, VK_UP,
};
use windows::Win32::UI::Shell::{
    NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW, Shell_NotifyIconW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CallNextHookEx, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu,
    DestroyWindow, DispatchMessageW, GetCursorPos, GetMessageW, HC_ACTION, HHOOK, KBDLLHOOKSTRUCT,
    LLKHF_INJECTED, LoadIconW, MB_ICONERROR, MB_OK, MF_SEPARATOR, MF_STRING, MSG, MessageBoxW,
    PostQuitMessage, RegisterClassW, SW_HIDE, SetForegroundWindow, SetWindowsHookExW, ShowWindow,
    TPM_BOTTOMALIGN, TPM_LEFTALIGN, TrackPopupMenu, TranslateMessage, UnhookWindowsHookEx,
    WH_KEYBOARD_LL, WM_APP, WM_COMMAND, WM_CONTEXTMENU, WM_DESTROY, WM_KEYDOWN, WM_KEYUP,
    WM_RBUTTONUP, WM_SYSKEYDOWN, WM_SYSKEYUP, WNDCLASSW,
};
use windows::core::{Error, PCWSTR, Result, w};

const TRAY_ICON_ID: u32 = 1;
const TRAY_RELOAD_CONFIG_ID: usize = 1001;
const TRAY_EXIT_ID: usize = 1002;
const WM_TRAYICON: u32 = WM_APP + 1;
const CONFIG_FILE_NAME: &str = "capslock-plus.conf";
const DEFAULT_CONFIG_CONTENT: &str = "\
# CapsLock Plus key mappings.
# Each mapping is used while CapsLock is held: source = target

[mappings]
h = left
j = down
k = up
l = right
";

static CAPS_HELD: AtomicBool = AtomicBool::new(false);
static CAPS_USED_AS_MODIFIER: AtomicBool = AtomicBool::new(false);
static KEY_MAPPINGS: RwLock<[Option<u16>; 256]> = RwLock::new([None; 256]);
static mut KEYBOARD_HOOK: HHOOK = HHOOK(null_mut());

fn default_key_mappings() -> [Option<u16>; 256] {
    let mut mappings = [None; 256];
    mappings[b'H' as usize] = Some(VK_LEFT.0);
    mappings[b'J' as usize] = Some(VK_DOWN.0);
    mappings[b'K' as usize] = Some(VK_UP.0);
    mappings[b'L' as usize] = Some(VK_RIGHT.0);
    mappings
}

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

fn config_path_for_message() -> String {
    config_path_candidates()
        .into_iter()
        .next()
        .map(|path| path.display().to_string())
        .unwrap_or_else(|| CONFIG_FILE_NAME.to_string())
}

fn ensure_default_config_file() {
    let Some(path) = config_path_candidates().into_iter().next() else {
        return;
    };

    if path.exists() {
        return;
    }

    let _ = fs::write(path, DEFAULT_CONFIG_CONTENT);
}

fn parse_key_name(name: &str) -> std::result::Result<u16, String> {
    let normalized = name
        .trim()
        .trim_matches('"')
        .trim_matches('\'')
        .to_ascii_uppercase()
        .replace(['-', ' '], "_");
    let key = normalized.strip_prefix("VK_").unwrap_or(&normalized);

    if key.len() == 1 {
        let byte = key.as_bytes()[0];
        if byte.is_ascii_alphanumeric() {
            return Ok(byte as u16);
        }
    }

    if let Some(number) = key.strip_prefix('F') {
        if let Ok(number) = number.parse::<u16>() {
            if (1..=24).contains(&number) {
                return Ok(111 + number);
            }
        }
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
        "LWIN" | "LEFT_WIN" => 0x5B,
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
        "VOLUME_MUTE" => 0xAD,
        "VOLUME_DOWN" => 0xAE,
        "VOLUME_UP" => 0xAF,
        "MEDIA_NEXT" | "MEDIA_NEXT_TRACK" => 0xB0,
        "MEDIA_PREV" | "MEDIA_PREV_TRACK" => 0xB1,
        "MEDIA_STOP" => 0xB2,
        "MEDIA_PLAY_PAUSE" => 0xB3,
        _ => {
            if let Some(hex) = key.strip_prefix("0X") {
                u16::from_str_radix(hex, 16).map_err(|_| format!("unknown key `{name}`"))?
            } else {
                key.parse::<u16>()
                    .map_err(|_| format!("unknown key `{name}`"))?
            }
        }
    };

    if vk <= 0xFF {
        Ok(vk)
    } else {
        Err(format!("key `{name}` is outside the virtual-key range"))
    }
}

fn parse_config(contents: &str) -> std::result::Result<[Option<u16>; 256], String> {
    let mut mappings = [None; 256];

    for (index, raw_line) in contents.lines().enumerate() {
        let line_without_comment = raw_line
            .split_once('#')
            .map(|(line, _)| line)
            .unwrap_or(raw_line);
        let line = line_without_comment.trim();

        if line.is_empty() || (line.starts_with('[') && line.ends_with(']')) {
            continue;
        }

        let (source, target) = line
            .split_once('=')
            .ok_or_else(|| format!("line {}: expected `source = target`", index + 1))?;
        let source_vk =
            parse_key_name(source).map_err(|err| format!("line {}: {err}", index + 1))?;
        let target_vk =
            parse_key_name(target).map_err(|err| format!("line {}: {err}", index + 1))?;
        mappings[source_vk as usize] = Some(target_vk);
    }

    Ok(mappings)
}

fn load_key_mappings() -> std::result::Result<(), String> {
    ensure_default_config_file();

    for path in config_path_candidates() {
        if path.exists() {
            let contents = fs::read_to_string(&path)
                .map_err(|err| format!("failed to read {}: {err}", path.display()))?;
            let mappings = parse_config(&contents)
                .map_err(|err| format!("failed to parse {}: {err}", path.display()))?;
            *KEY_MAPPINGS
                .write()
                .map_err(|_| "failed to update key mappings".to_string())? = mappings;
            return Ok(());
        }
    }

    *KEY_MAPPINGS
        .write()
        .map_err(|_| "failed to update key mappings".to_string())? = default_key_mappings();
    Ok(())
}

fn map_configured_key(vk: u32) -> Option<VIRTUAL_KEY> {
    if vk > 0xFF {
        return None;
    }

    let mappings = KEY_MAPPINGS.read().ok()?;
    mappings[vk as usize].map(VIRTUAL_KEY)
}

fn wide_null(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

unsafe fn show_error_message(hwnd: HWND, message: &str) {
    let text = wide_null(message);
    let title = wide_null("CapsLock Plus");
    let _ = unsafe {
        MessageBoxW(
            hwnd,
            PCWSTR(text.as_ptr()),
            PCWSTR(title.as_ptr()),
            MB_OK | MB_ICONERROR,
        )
    };
}

fn send_key_tap(vk: VIRTUAL_KEY) {
    unsafe {
        let inputs = [
            INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: vk,
                        wScan: 0,
                        dwFlags: Default::default(),
                        time: 0,
                        dwExtraInfo: 0,
                    },
                },
            },
            INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: vk,
                        wScan: 0,
                        dwFlags: KEYEVENTF_KEYUP,
                        time: 0,
                        dwExtraInfo: 0,
                    },
                },
            },
        ];

        let _ = SendInput(&inputs, size_of::<INPUT>() as i32);
    }
}

unsafe extern "system" fn keyboard_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        let kb = unsafe { *(lparam.0 as *const KBDLLHOOKSTRUCT) };
        let msg = wparam.0 as u32;
        let is_key_down = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;
        let is_key_up = msg == WM_KEYUP || msg == WM_SYSKEYUP;

        let is_injected = (kb.flags & LLKHF_INJECTED).0 != 0;
        if is_injected {
            return unsafe { CallNextHookEx(HHOOK(null_mut()), code, wparam, lparam) };
        }

        if kb.vkCode == VK_CAPITAL.0 as u32 {
            if is_key_down {
                CAPS_HELD.store(true, Ordering::SeqCst);
                CAPS_USED_AS_MODIFIER.store(false, Ordering::SeqCst);
            } else if is_key_up {
                CAPS_HELD.store(false, Ordering::SeqCst);

                if !CAPS_USED_AS_MODIFIER.load(Ordering::SeqCst) {
                    send_key_tap(VK_CAPITAL);
                }
            }

            // Block native CapsLock handling and replay it ourselves on tap.
            return LRESULT(1);
        }

        if CAPS_HELD.load(Ordering::SeqCst) {
            if is_key_down {
                CAPS_USED_AS_MODIFIER.store(true, Ordering::SeqCst);
            }

            if let Some(mapped_vk) = map_configured_key(kb.vkCode) {
                if is_key_down {
                    send_key_tap(mapped_vk);
                }

                // Block mapped keys while CapsLock is held.
                if is_key_down || is_key_up {
                    return LRESULT(1);
                }
            }
        }
    }

    unsafe { CallNextHookEx(HHOOK(null_mut()), code, wparam, lparam) }
}

unsafe fn add_tray_icon(hwnd: HWND) -> Result<()> {
    let hinstance = unsafe { GetModuleHandleW(None)? };
    let mut nid = NOTIFYICONDATAW::default();
    nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    nid.hWnd = hwnd;
    nid.uID = TRAY_ICON_ID;
    nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    nid.uCallbackMessage = WM_TRAYICON;
    nid.hIcon = unsafe { LoadIconW(hinstance, PCWSTR(1 as _))? };

    let tip: Vec<u16> = "CapsLock Plus"
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let max = tip.len().min(nid.szTip.len());
    nid.szTip[..max].copy_from_slice(&tip[..max]);

    let res = unsafe { Shell_NotifyIconW(NIM_ADD, &nid) };
    if res.as_bool() {
        Ok(())
    } else {
        Err(Error::from_win32())
    }
}

unsafe fn remove_tray_icon(hwnd: HWND) {
    let mut nid = NOTIFYICONDATAW::default();
    nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    nid.hWnd = hwnd;
    nid.uID = TRAY_ICON_ID;
    let _ = unsafe { Shell_NotifyIconW(NIM_DELETE, &nid) };
}

unsafe fn show_tray_menu(hwnd: HWND) {
    let menu = match unsafe { CreatePopupMenu() } {
        Ok(m) => m,
        Err(_) => return,
    };

    let _ = unsafe { AppendMenuW(menu, MF_STRING, TRAY_RELOAD_CONFIG_ID, w!("Reload Config")) };
    let _ = unsafe { AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null()) };
    let _ = unsafe { AppendMenuW(menu, MF_STRING, TRAY_EXIT_ID, w!("Exit")) };

    let mut pt = POINT::default();
    let _ = unsafe { GetCursorPos(&mut pt) };
    let _ = unsafe { SetForegroundWindow(hwnd) };
    let _ = unsafe {
        TrackPopupMenu(
            menu,
            TPM_LEFTALIGN | TPM_BOTTOMALIGN,
            pt.x,
            pt.y,
            0,
            hwnd,
            None,
        )
    };
    let _ = unsafe { DestroyMenu(menu) };
}

unsafe extern "system" fn window_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_COMMAND => {
            let command_id = (wparam.0 & 0xFFFF) as usize;
            match command_id {
                TRAY_RELOAD_CONFIG_ID => {
                    if let Err(err) = load_key_mappings() {
                        unsafe { show_error_message(hwnd, &err) };
                    }
                    return LRESULT(0);
                }
                TRAY_EXIT_ID => {
                    let _ = unsafe { DestroyWindow(hwnd) };
                    return LRESULT(0);
                }
                _ => {}
            }
        }
        WM_TRAYICON => {
            let event = lparam.0 as u32;
            if event == WM_RBUTTONUP || event == WM_CONTEXTMENU {
                let _ = unsafe { show_tray_menu(hwnd) };
                return LRESULT(0);
            }
        }
        WM_DESTROY => {
            let _ = unsafe { remove_tray_icon(hwnd) };
            let _ = unsafe { PostQuitMessage(0) };
            return LRESULT(0);
        }
        _ => {}
    }

    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

fn main() -> Result<()> {
    unsafe {
        if let Err(err) = load_key_mappings() {
            show_error_message(
                HWND(null_mut()),
                &format!(
                    "{err}\n\nUsing the built-in default mappings. Config path: {}",
                    config_path_for_message()
                ),
            );
            let _ = KEY_MAPPINGS
                .write()
                .map(|mut mappings| *mappings = default_key_mappings());
        }

        let hinstance = HINSTANCE(GetModuleHandleW(None)?.0);
        let class_name = w!("CapsLockPlusHiddenWindow");

        let wc = WNDCLASSW {
            hInstance: hinstance,
            lpfnWndProc: Some(window_proc),
            lpszClassName: class_name,
            ..Default::default()
        };

        if RegisterClassW(&wc) == 0 {
            return Err(Error::from_win32());
        }

        let hwnd = CreateWindowExW(
            Default::default(),
            class_name,
            w!("capsLock-plus"),
            Default::default(),
            0,
            0,
            0,
            0,
            None,
            None,
            hinstance,
            None,
        )?;

        let _ = ShowWindow(hwnd, SW_HIDE);
        let _ = add_tray_icon(hwnd);

        let hook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_proc), HINSTANCE::default(), 0)?;
        KEYBOARD_HOOK = hook;

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).into() {
            let _ = TranslateMessage(&msg);
            let _ = DispatchMessageW(&msg);
        }

        if !KEYBOARD_HOOK.0.is_null() {
            let _ = UnhookWindowsHookEx(KEYBOARD_HOOK);
            KEYBOARD_HOOK = HHOOK(null_mut());
        }
    }

    Ok(())
}
