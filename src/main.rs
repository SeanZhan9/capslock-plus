#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::mem::size_of;
use std::process::Command;
use std::ptr::null_mut;
use std::sync::RwLock;
use std::sync::atomic::{AtomicBool, Ordering};

use capslock_plus::{KeyMappings, config_path, default_key_mappings, load_config};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput, VIRTUAL_KEY, VK_CAPITAL,
};
use windows::Win32::UI::Shell::{
    NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW, Shell_NotifyIconW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CallNextHookEx, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu,
    DestroyWindow, DispatchMessageW, GetCursorPos, GetMessageW, HC_ACTION, HHOOK, IDI_APPLICATION,
    KBDLLHOOKSTRUCT, LLKHF_INJECTED, LoadIconW, MB_ICONERROR, MB_OK, MF_SEPARATOR, MF_STRING, MSG,
    MessageBoxW, PostQuitMessage, RegisterClassW, SW_HIDE, SetForegroundWindow, SetWindowsHookExW,
    ShowWindow, TPM_BOTTOMALIGN, TPM_LEFTALIGN, TrackPopupMenu, TranslateMessage,
    UnhookWindowsHookEx, WH_KEYBOARD_LL, WM_APP, WM_COMMAND, WM_CONTEXTMENU, WM_DESTROY,
    WM_KEYDOWN, WM_KEYUP, WM_RBUTTONUP, WM_SYSKEYDOWN, WM_SYSKEYUP, WNDCLASSW,
};
use windows::core::{Error, PCWSTR, Result, w};

const TRAY_ICON_ID: u32 = 1;
const TRAY_RELOAD_CONFIG_ID: usize = 1001;
const TRAY_EXIT_ID: usize = 1002;
const TRAY_SETTINGS_ID: usize = 1003;
const WM_TRAYICON: u32 = WM_APP + 1;
static CAPS_HELD: AtomicBool = AtomicBool::new(false);
static CAPS_USED_AS_MODIFIER: AtomicBool = AtomicBool::new(false);
static KEY_MAPPINGS: RwLock<KeyMappings> = RwLock::new([None; 256]);
static mut KEYBOARD_HOOK: HHOOK = HHOOK(null_mut());

fn load_key_mappings() -> std::result::Result<(), String> {
    let path = config_path().map_err(|err| err.to_string())?;
    let mappings = load_config(&path)?;
    *KEY_MAPPINGS
        .write()
        .map_err(|_| "failed to update key mappings")? = mappings;
    Ok(())
}

fn open_settings() -> std::io::Result<()> {
    let settings = std::env::current_exe()?.with_file_name("capslock-plus-settings.exe");
    Command::new(settings)
        .arg("--config")
        .arg(config_path()?)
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
    nid.hIcon = unsafe {
        LoadIconW(hinstance, PCWSTR(1 as _)).or_else(|_| LoadIconW(None, IDI_APPLICATION))?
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

    let _ = unsafe { AppendMenuW(menu, MF_STRING, TRAY_SETTINGS_ID, w!("Settings…")) };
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
                TRAY_SETTINGS_ID => {
                    if let Err(err) = open_settings() {
                        unsafe {
                            show_error_message(hwnd, &format!("Could not open Settings: {err}"))
                        };
                    }
                    return LRESULT(0);
                }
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
                &format!("{err}\n\nUsing the built-in default mappings."),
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
