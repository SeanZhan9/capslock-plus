use capslock_plus::{DEFAULT_CONFIG, Shortcut, parse_config};

#[test]
fn readme_examples_form_a_usable_config() {
    let examples = include_str!("../README.md")
        .split("```ini")
        .skip(1)
        .map(|block| block.split_once("```").unwrap().0)
        .collect::<Vec<_>>()
        .join("\n");
    let config = parse_config(&examples).unwrap();
    let target = |key: u8| config.mappings[key as usize].unwrap();
    assert_eq!(target(b'U').key, 0x25);
    assert!(target(b'U').modifiers().eq([0x11]));
    assert!(target(b'Y').modifiers().eq([0x11, 0x10]));
    assert_eq!(target(b'H'), Shortcut::single(0x08));
    assert_eq!(config.tray, DEFAULT_CONFIG.tray);
    for key in b"IKJL" {
        assert_eq!(
            config.mappings[*key as usize],
            DEFAULT_CONFIG.mappings[*key as usize]
        );
    }
}
