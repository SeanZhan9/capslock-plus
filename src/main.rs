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
use std::sync::{OnceLock, RwLock};

use capslock_plus::{
    KeyMappings, config_path, default_key_mappings, load_config, parse_config, reload,
};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput, VIRTUAL_KEY,
};
use windows::Win32::UI::Shell::{
    NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW, Shell_NotifyIconW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CallNextHookEx, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu,
    DestroyWindow, DispatchMessageW, GetCursorPos, GetMessageW, HC_ACTION, HHOOK, IDI_APPLICATION,
    KBDLLHOOKSTRUCT, LoadIconW, MB_ICONERROR, MB_OK, MF_SEPARATOR, MF_STRING, MSG, MessageBoxW,
    PostQuitMessage, RegisterClassW, SW_HIDE, SetForegroundWindow, SetWindowsHookExW, ShowWindow,
    TPM_BOTTOMALIGN, TPM_LEFTALIGN, TrackPopupMenu, TranslateMessage, UnhookWindowsHookEx,
    WH_KEYBOARD_LL, WM_APP, WM_COMMAND, WM_CONTEXTMENU, WM_DESTROY, WM_RBUTTONUP, WNDCLASSW,
};
use windows::core::{Error, HSTRING, PCWSTR, Result, w};

const TRAY_ICON_ID: u32 = 1;
const TRAY_RELOAD_CONFIG_ID: usize = 1001;
const TRAY_EXIT_ID: usize = 1002;
const TRAY_SETTINGS_ID: usize = 1003;
const WM_TRAYICON: u32 = WM_APP + 1;
thread_local! { static KEYBOARD: RefCell<Keyboard> = RefCell::new(Keyboard::default()); }

static KEY_MAPPINGS: RwLock<KeyMappings> = RwLock::new([None; 256]);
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

fn load_key_mappings(startup: bool) -> std::result::Result<(), String> {
    let path = active_path().map_err(|err| format!("找不到配置文件路径，{err}"))?;
    let mappings = if startup {
        load_config(path)?
    } else {
        let contents = std::fs::read_to_string(path)
            .map_err(|err| format!("无法读取 {}，{err}", path.display()))?;
        parse_config(&contents)?
    };
    *KEY_MAPPINGS.write().map_err(|_| "无法更新按键映射")? = mappings;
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

unsafe fn add_tray_icon(hwnd: HWND) -> Result<()> {
    let hinstance = unsafe { GetModuleHandleW(None)? };
    let mut nid = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: TRAY_ICON_ID,
        uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
        uCallbackMessage: WM_TRAYICON,
        hIcon: unsafe {
            LoadIconW(hinstance, PCWSTR(1 as _)).or_else(|_| LoadIconW(None, IDI_APPLICATION))?
        },
        ..Default::default()
    };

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
    let nid = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: TRAY_ICON_ID,
        ..Default::default()
    };
    let _ = unsafe { Shell_NotifyIconW(NIM_DELETE, &nid) };
}

unsafe fn show_tray_menu(hwnd: HWND) {
    let menu = match unsafe { CreatePopupMenu() } {
        Ok(m) => m,
        Err(_) => return,
    };

    let _ = unsafe { AppendMenuW(menu, MF_STRING, TRAY_SETTINGS_ID, w!("设置…")) };
    let _ =
        unsafe { AppendMenuW(menu, MF_STRING, TRAY_RELOAD_CONFIG_ID, w!("重新加载配置")) };
    let _ = unsafe { AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null()) };
    let _ = unsafe { AppendMenuW(menu, MF_STRING, TRAY_EXIT_ID, w!("退出")) };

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
                Some(path) => reload::handle(path, &KEY_MAPPINGS, wparam, lparam),
                None => LRESULT(0),
            };
        }
        WM_COMMAND => {
            let command_id = wparam.0 & 0xFFFF;
            match command_id {
                TRAY_SETTINGS_ID => {
                    if let Err(err) = open_settings() {
                        unsafe { show_error_message(hwnd, &format!("无法打开设置，{err}")) };
                    }
                    return LRESULT(0);
                }
                TRAY_RELOAD_CONFIG_ID => {
                    if let Err(err) = load_key_mappings(false) {
                        unsafe {
                            show_error_message(hwnd, &format!("{err}\n\n仍使用上一次生效的映射。"))
                        };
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
                unsafe { show_tray_menu(hwnd) };
                return LRESULT(0);
            }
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

fn main() -> Result<()> {
    unsafe {
        if let Err(err) = load_key_mappings(true) {
            show_error_message(
                HWND(null_mut()),
                &format!("{err}\n\n已使用内置的默认映射。"),
            );
            let _ = KEY_MAPPINGS
                .write()
                .map(|mut mappings| *mappings = default_key_mappings());
        }
        let hwnd = create_background_window()?;
        if let Err(err) = reload::allow_requests(hwnd) {
            show_error_message(hwnd, &format!("无法接收较低权限设置窗口的应用请求，{err}"));
        }
        let _ = ShowWindow(hwnd, SW_HIDE);
        let _ = add_tray_icon(hwnd);

        let hook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_proc), HINSTANCE::default(), 0)?;

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).into() {
            let _ = TranslateMessage(&msg);
            let _ = DispatchMessageW(&msg);
        }

        let _ = UnhookWindowsHookEx(hook);
    }

    Ok(())
}
