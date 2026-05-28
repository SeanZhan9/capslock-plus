#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::mem::size_of;
use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, Ordering};

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput, VIRTUAL_KEY,
    VK_CAPITAL, VK_DOWN, VK_H, VK_J, VK_K, VK_L, VK_LEFT, VK_RIGHT, VK_UP,
};
use windows::Win32::UI::Shell::{
    NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW, Shell_NotifyIconW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DestroyWindow,
    DispatchMessageW, GetCursorPos, GetMessageW, HC_ACTION, HHOOK, KBDLLHOOKSTRUCT, LoadIconW,
    MF_STRING, MSG, PostQuitMessage, RegisterClassW, SW_HIDE, SetForegroundWindow,
    SetWindowsHookExW, ShowWindow, TPM_BOTTOMALIGN, TPM_LEFTALIGN, TrackPopupMenu,
    TranslateMessage, UnhookWindowsHookEx, WH_KEYBOARD_LL, WM_APP, WM_COMMAND, WM_CONTEXTMENU,
    WM_DESTROY, WM_KEYDOWN, WM_KEYUP, WM_RBUTTONUP, WM_SYSKEYDOWN, WM_SYSKEYUP, WNDCLASSW,
    CallNextHookEx, LLKHF_INJECTED,
};
use windows::core::{Error, PCWSTR, Result, w};

const TRAY_ICON_ID: u32 = 1;
const TRAY_EXIT_ID: usize = 1001;
const WM_TRAYICON: u32 = WM_APP + 1;

static CAPS_HELD: AtomicBool = AtomicBool::new(false);
static CAPS_USED_AS_MODIFIER: AtomicBool = AtomicBool::new(false);
static mut KEYBOARD_HOOK: HHOOK = HHOOK(null_mut());

fn map_hjkl(vk: u32) -> Option<VIRTUAL_KEY> {
    match vk {
        x if x == VK_H.0 as u32 => Some(VK_LEFT),
        x if x == VK_J.0 as u32 => Some(VK_DOWN),
        x if x == VK_K.0 as u32 => Some(VK_UP),
        x if x == VK_L.0 as u32 => Some(VK_RIGHT),
        _ => None,
    }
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

            if let Some(arrow_vk) = map_hjkl(kb.vkCode) {
                if is_key_down {
                    send_key_tap(arrow_vk);
                }

                // Block H/J/K/L while CapsLock is held.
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

    let tip: Vec<u16> = "CapsLock Plus".encode_utf16().chain(std::iter::once(0)).collect();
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
            if command_id == TRAY_EXIT_ID {
                let _ = unsafe { DestroyWindow(hwnd) };
                return LRESULT(0);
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
            w!("CapsLock Plus"),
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
