//! Cross-process Windows test with the real message handler, but no tray icon,
//! global hook, input injection or changes to the user's configuration.
use super::*;
use capslock_plus::save_config;
use std::{fs, thread, time::Duration};
use windows::Win32::UI::Input::KeyboardAndMouse::{VK_BACK, VK_H, VK_LEFT};
use windows::Win32::UI::WindowsAndMessaging::{PM_NOREMOVE, PeekMessageW};

const SNAPSHOT: &str = "[mappings]\r\nH = Backspace # 退格\r\n";

#[test]
fn reload_across_processes() {
    const CLIENT: &str = "CAPSLOCK_PLUS_TEST_CLIENT";
    if let Some(path) = std::env::var_os(CLIENT) {
        let result = reload::request(Path::new(&path), SNAPSHOT);
        let expected = std::env::var("CAPSLOCK_PLUS_EXPECTED").unwrap();
        if expected.is_empty() {
            result.unwrap();
        } else {
            let message = result.unwrap_err();
            assert!(message.contains(&expected), "{message}");
        }
        return;
    }

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("测试配置.conf");
    let legacy = "h = left";
    save_config(&path, None, legacy).unwrap();
    CONFIG_PATH.set(path.clone()).unwrap();
    load_key_mappings(true).unwrap();
    assert_eq!(map_configured_key(VK_H.0.into()), Some(VK_LEFT));
    assert!(
        reload::request(&path, SNAPSHOT)
            .unwrap_err()
            .contains("未找到")
    );

    let hwnd = create_background_window().unwrap();
    reload::allow_requests(hwnd).unwrap();
    let check = |expected: &str| {
        let mut client = Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "reload_tests::reload_across_processes",
                "--quiet",
            ])
            .env(CLIENT, &path)
            .env("CAPSLOCK_PLUS_EXPECTED", expected)
            .spawn()
            .unwrap();
        // PeekMessage dispatches synchronous messages sent to this thread.
        while client.try_wait().unwrap().is_none() {
            let mut msg = MSG::default();
            let _ = unsafe { PeekMessageW(&mut msg, hwnd, 0, 0, PM_NOREMOVE) };
            thread::sleep(Duration::from_millis(2));
        }
        assert!(client.wait().unwrap().success());
        // The client has exited. The updated map must remain in the background.
        assert_eq!(map_configured_key(VK_H.0.into()), Some(VK_BACK));
    };

    save_config(&path, Some(legacy), SNAPSHOT).unwrap();
    check("");
    assert!(reload::request(&dir.path().join("other.conf"), SNAPSHOT).is_err());
    fs::write(&path, "h = right").unwrap();
    check("再次变更");
    fs::write(&path, "h = unknown").unwrap();
    check("格式有误");
    assert!(load_key_mappings(false).is_err());
    fs::remove_file(&path).unwrap();
    check("无法读取");
    assert!(!path.exists());
    unsafe { DestroyWindow(hwnd).unwrap() };
}
