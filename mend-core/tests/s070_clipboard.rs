//! S070: the `clipboard` setting (D031, D073).

use std::path::Path;

use mend_core::config::{CLIPBOARD_MODES, ClipboardMode, Config, ConfigError, parse_config};

const FILE: &str = "/cfg/mend/config.toml";

fn ok(text: &str) -> Config {
    parse_config(Path::new(FILE), Some(text))
        .unwrap_or_else(|e| panic!("{text:?} should be valid: {e:?}"))
}

fn err(text: &str) -> ConfigError {
    match parse_config(Path::new(FILE), Some(text)) {
        Ok(c) => panic!("{text:?} should be an error, got {c:?}"),
        Err(e) => e,
    }
}

#[test]
fn ac1_the_default_mode_is_auto() {
    assert_eq!(Config::default().clipboard, ClipboardMode::Auto);
    assert_eq!(ok("").clipboard, ClipboardMode::Auto);
    assert_eq!(
        parse_config(Path::new(FILE), None).unwrap().clipboard,
        ClipboardMode::Auto
    );
}

#[test]
fn ac1_auto_and_terminal_are_accepted() {
    assert_eq!(ok("clipboard = \"auto\"\n").clipboard, ClipboardMode::Auto);
    assert_eq!(
        ok("clipboard = \"terminal\"\n").clipboard,
        ClipboardMode::Terminal
    );
}

#[test]
fn ac1_the_names_are_auto_then_terminal() {
    assert_eq!(
        CLIPBOARD_MODES,
        [
            ("auto", ClipboardMode::Auto),
            ("terminal", ClipboardMode::Terminal)
        ]
    );
}

#[test]
fn ac1_the_setting_changes_nothing_else() {
    let want = Config {
        clipboard: ClipboardMode::Terminal,
        ..Config::default()
    };
    assert_eq!(ok("clipboard = \"terminal\"\n"), want);
}

#[test]
fn ac1_any_other_value_is_an_error_naming_the_line() {
    // The setting exists: only its value is wrong below.
    ok("clipboard = \"terminal\"\n");
    let e = err("# comment\nmouse = true\nclipboard = \"system\"\n");
    assert_eq!(e.path(), Path::new(FILE));
    assert_eq!(e.line(), Some(3), "{e:?}");
    let message = e.message().to_lowercase();
    assert!(
        message.contains("clipboard"),
        "{message:?} names the setting"
    );
    assert!(
        message.contains("auto") && message.contains("terminal"),
        "{message:?} lists the two values"
    );
}

#[test]
fn ac1_wrong_spellings_and_types_are_errors() {
    ok("clipboard = \"auto\"\n");
    for value in [
        "\"Auto\"",
        "\"TERMINAL\"",
        "\"\"",
        "\"auto \"",
        "1",
        "true",
        "[\"auto\"]",
    ] {
        let text = format!("clipboard = {value}\n");
        assert_eq!(err(&text).line(), Some(1), "{text:?}");
    }
}
