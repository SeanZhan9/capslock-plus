#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod keyboard;
#[cfg(test)]
mod reload_tests;

use keyboard::{Action, Keyboard};
use std::cell::RefCell;
use std::mem::size_of;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::ptr::null_mut;
use std::sync::{LazyLock, OnceLock, RwLock};

use capslock_plus::{Config, DEFAULT_CONFIG, config_path, load_config, reload};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput, VIRTUAL_KEY,
};
use windows::Win32::UI::Shell::{
    NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW,
    Shell_NotifyIconW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CallNextHookEx, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu,
    DestroyWindow, DispatchMessageW, GetCursorPos, GetMessageW, HC_ACTION, HHOOK, IDI_APPLICATION,
    KBDLLHOOKSTRUCT, LoadIconW, MB_ICONERROR, MB_OK, MF_SEPARATOR, MF_STRING, MSG, MessageBoxW,
    PostMessageW, PostQuitMessage, RegisterClassW, SW_HIDE, SetForegroundWindow, SetWindowsHookExW,
    ShowWindow, TPM_BOTTOMALIGN, TPM_LEFTALIGN, TrackPopupMenu, TranslateMessage,
    UnhookWindowsHookEx, WH_KEYBOARD_LL, WM_APP, WM_COMMAND, WM_CONTEXTMENU, WM_DESTROY,
    WM_LBUTTONDBLCLK, WM_RBUTTONUP, WNDCLASSW,
};
use windows::core::{Error, HSTRING, PCWSTR, Result};

const TRAY_ICON_ID: u32 = 1;
const TRAY_RESTART_ID: usize = 1001;
const TRAY_EXIT_ID: usize = 1002;
const TRAY_SETTINGS_ID: usize = 1003;
const WM_TRAYICON: u32 = WM_APP + 1;
thread_local! { static KEYBOARD: RefCell<Keyboard> = RefCell::new(Keyboard::default()); }

static ACTIVE_CONFIG: LazyLock<RwLock<Config>> =
    LazyLock::new(|| RwLock::new(DEFAULT_CONFIG.clone()));
static CONFIG_PATH: OnceLock<PathBuf> = OnceLock::new();

// Stick to the same file for the lifetime of the tray process, even if a
// different search candidate appears or the original file is deleted.
fn active_path() -> std::io::Result<&'static Path> {
    if let Some(path) = CONFIG_PATH.get() {
        return Ok(path);
    }
    let path = config_path()?;
    Ok(CONFIG_PATH.get_or_init(|| path))
}

fn load_initial_config() -> std::result::Result<(), String> {
    let path = active_path().map_err(|err| format!("找不到配置文件路径，{err}"))?;
    let config = load_config(path)?;
    *ACTIVE_CONFIG.write().map_err(|_| "无法更新配置")? = config;
    Ok(())
}

fn open_settings() -> std::io::Result<()> {
    let settings = std::env::current_exe()?.with_file_name("capslock-plus-settings.exe");
    Command::new(settings)
        .arg("--config")
        .arg(active_path()?)
        .spawn()?;
    Ok(())
}

fn map_configured_key(vk: u32) -> Option<VIRTUAL_KEY> {
    if vk > 0xFF {
        return None;
    }

    ACTIVE_CONFIG.read().ok()?.mappings[vk as usize].map(VIRTUAL_KEY)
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
        // Windows delivers low-level hook callbacks on the installing thread.
        // Release the borrow before SendInput can re-enter the hook.
        let action =
            KEYBOARD.with_borrow_mut(|keys| keys.handle(wparam.0 as u32, &kb, map_configured_key));
        match action {
            Action::Tap(vk) => {
                send_key_tap(vk);
                return LRESULT(1);
            }
            Action::Block => return LRESULT(1),
            Action::Pass => {}
        }
    }
    unsafe { CallNextHookEx(HHOOK(null_mut()), code, wparam, lparam) }
}

fn tray_data(hwnd: HWND, tooltip: &str) -> NOTIFYICONDATAW {
    let mut data = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: TRAY_ICON_ID,
        uFlags: NIF_TIP,
        ..Default::default()
    };
    for (unit, ch) in data.szTip.iter_mut().take(127).zip(tooltip.encode_utf16()) {
        *unit = ch;
    }
    data
}

unsafe fn add_tray_icon(hwnd: HWND) -> Result<()> {
    let hinstance = unsafe { GetModuleHandleW(None)? };
    let tray = current_tray();
    let nid = NOTIFYICONDATAW {
        uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
        uCallbackMessage: WM_TRAYICON,
        hIcon: unsafe {
            LoadIconW(hinstance, PCWSTR(1 as _)).or_else(|_| LoadIconW(None, IDI_APPLICATION))?
        },
        ..tray_data(hwnd, &tray.tooltip)
    };

    let res = unsafe { Shell_NotifyIconW(NIM_ADD, &nid) };
    if res.as_bool() {
        Ok(())
    } else {
        Err(Error::from_win32())
    }
}

unsafe fn remove_tray_icon(hwnd: HWND) {
    let nid = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: TRAY_ICON_ID,
        ..Default::default()
    };
    let _ = unsafe { Shell_NotifyIconW(NIM_DELETE, &nid) };
}

fn current_tray() -> capslock_plus::TrayText {
    // Do not keep the config lock while the menu runs its nested message loop.
    ACTIVE_CONFIG
        .read()
        .unwrap_or_else(|err| err.into_inner())
        .tray
        .clone()
}

unsafe fn show_tray_menu(hwnd: HWND) {
    let menu = match unsafe { CreatePopupMenu() } {
        Ok(m) => m,
        Err(_) => return,
    };

    let tray = current_tray();
    let append = |id, label: &str| {
        let label = HSTRING::from(label.replace('&', "&&"));
        let _ = unsafe { AppendMenuW(menu, MF_STRING, id, &label) };
    };
    append(TRAY_SETTINGS_ID, &tray.settings);
    append(TRAY_RESTART_ID, &tray.restart);
    let _ = unsafe { AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null()) };
    append(TRAY_EXIT_ID, &tray.exit);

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
        reload::MESSAGE => {
            return match CONFIG_PATH.get() {
                Some(path) => reload::handle(path, &ACTIVE_CONFIG, wparam, lparam, |tip| unsafe {
                    Shell_NotifyIconW(NIM_MODIFY, &tray_data(hwnd, tip)).as_bool()
                }),
                None => LRESULT(0),
            };
        }
        WM_COMMAND => match wparam.0 & 0xFFFF {
            TRAY_SETTINGS_ID => {
                if let Err(err) = open_settings() {
                    unsafe { show_error_message(hwnd, &format!("无法打开设置，{err}")) };
                }
                return LRESULT(0);
            }
            TRAY_RESTART_ID => {
                unsafe { PostQuitMessage(TRAY_RESTART_ID as i32) };
                return LRESULT(0);
            }
            TRAY_EXIT_ID => {
                let _ = unsafe { DestroyWindow(hwnd) };
                return LRESULT(0);
            }
            _ => {}
        },
        WM_TRAYICON => {
            let event = lparam.0 as u32;
            match event {
                WM_LBUTTONDBLCLK => {
                    // Route both ways of opening settings through the same menu command.
                    let _ = unsafe {
                        PostMessageW(hwnd, WM_COMMAND, WPARAM(TRAY_SETTINGS_ID), LPARAM(0))
                    };
                }
                WM_RBUTTONUP | WM_CONTEXTMENU => unsafe { show_tray_menu(hwnd) },
                _ => {}
            }
            return LRESULT(0);
        }
        WM_DESTROY => {
            unsafe { remove_tray_icon(hwnd) };
            unsafe { PostQuitMessage(0) };
            return LRESULT(0);
        }
        _ => {}
    }

    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

fn create_background_window() -> Result<HWND> {
    unsafe {
        let hinstance = HINSTANCE(GetModuleHandleW(None)?.0);
        let title = active_path()
            .map(reload::window_title)
            .unwrap_or_else(|_| HSTRING::from("CapsLock Plus"));

        let wc = WNDCLASSW {
            hInstance: hinstance,
            lpfnWndProc: Some(window_proc),
            lpszClassName: reload::CLASS,
            ..Default::default()
        };

        if RegisterClassW(&wc) == 0 {
            return Err(Error::from_win32());
        }

        CreateWindowExW(
            Default::default(),
            reload::CLASS,
            &title,
            Default::default(),
            0,
            0,
            0,
            0,
            None,
            None,
            hinstance,
            None,
        )
    }
}

fn wait_for_restart() -> Result<bool> {
    let mut msg = MSG::default();
    loop {
        match unsafe { GetMessageW(&mut msg, None, 0, 0) }.0 {
            -1 => return Err(Error::from_win32()),
            0 => return Ok(msg.wParam.0 == TRAY_RESTART_ID),
            _ => unsafe {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            },
        }
    }
}

fn restart(exe: &Path) -> std::io::Result<std::process::Child> {
    Command::new(exe).args(std::env::args_os().skip(1)).spawn()
}

fn main() -> Result<()> {
    unsafe {
        if let Err(err) = load_initial_config() {
            show_error_message(
                HWND(null_mut()),
                &format!("{err}\n\n已使用内置的默认映射。"),
            );
        }
        let hwnd = create_background_window()?;
        if let Err(err) = reload::allow_requests(hwnd) {
            show_error_message(hwnd, &format!("无法接收较低权限设置窗口的应用请求，{err}"));
        }
        let _ = ShowWindow(hwnd, SW_HIDE);
        add_tray_icon(hwnd)?;

        loop {
            let hook =
                SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_proc), HINSTANCE::default(), 0)?;
            let requested = wait_for_restart();
            // Never install two copies of the hook during a restart. Keep this
            // tray window alive until the replacement was actually spawned.
            UnhookWindowsHookEx(hook)?;
            if !requested? {
                break;
            }
            if let Err(err) = std::env::current_exe().and_then(|exe| restart(&exe)) {
                KEYBOARD.with_borrow_mut(|keys| *keys = Keyboard::default());
                show_error_message(hwnd, &format!("无法重启应用，{err}"));
                continue;
            }
            DestroyWindow(hwnd)?;
            break;
        }
    }

    Ok(())
}

#[cfg(test)]
mod tray_tests {
    use super::*;

    #[test]
    fn tooltip_fits_and_is_nul_terminated() {
        let tip = format!("{}字", "🔑".repeat(63));
        let data = tray_data(HWND::default(), &tip);
        assert_eq!(String::from_utf16(&data.szTip[..127]).unwrap(), tip);
        assert_eq!(data.szTip[127], 0);
    }

    #[test]
    fn restart_distinguishes_quit_and_reports_a_missing_executable() {
        unsafe {
            window_proc(
                HWND::default(),
                WM_COMMAND,
                WPARAM(TRAY_RESTART_ID),
                LPARAM(0),
            )
        };
        assert!(wait_for_restart().unwrap());
        let dir = tempfile::tempdir().unwrap();
        assert!(restart(&dir.path().join("missing.exe")).is_err());
        unsafe { PostQuitMessage(0) };
        assert!(!wait_for_restart().unwrap());
    }
}
