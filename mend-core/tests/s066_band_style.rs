//! S066: the `band_style` setting (D031, D069).

use std::path::Path;

use mend_core::config::{BandStyle, Config, ConfigError, parse_config};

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
fn ac1_the_default_style_is_smooth() {
    assert_eq!(Config::default().band_style, BandStyle::Smooth);
    assert_eq!(ok("").band_style, BandStyle::Smooth);
    assert_eq!(
        parse_config(Path::new(FILE), None).unwrap().band_style,
        BandStyle::Smooth
    );
}

#[test]
fn ac1_smooth_and_blocks_are_accepted() {
    assert_eq!(
        ok("band_style = \"smooth\"\n").band_style,
        BandStyle::Smooth
    );
    assert_eq!(
        ok("band_style = \"blocks\"\n").band_style,
        BandStyle::Blocks
    );
}

#[test]
fn ac1_the_setting_changes_nothing_else() {
    let want = Config {
        band_style: BandStyle::Blocks,
        ..Config::default()
    };
    assert_eq!(ok("band_style = \"blocks\"\n"), want);
}

#[test]
fn ac1_any_other_value_is_an_error_naming_the_line() {
    let e = err("# comment\nmouse = true\nband_style = \"wedge\"\n");
    assert_eq!(e.path(), Path::new(FILE));
    assert_eq!(e.line(), Some(3), "{e:?}");
    let message = e.message().to_lowercase();
    assert!(
        message.contains("band_style"),
        "{message:?} names the setting"
    );
    assert!(
        message.contains("smooth") && message.contains("blocks"),
        "{message:?} lists the two values"
    );
}

#[test]
fn ac1_wrong_spellings_and_types_are_errors() {
    // The setting exists: only its value is wrong below.
    ok("band_style = \"smooth\"\n");
    for value in [
        "\"Smooth\"",
        "\"BLOCKS\"",
        "\"\"",
        "\"smooth \"",
        "1",
        "true",
        "[\"smooth\"]",
    ] {
        let text = format!("band_style = {value}\n");
        assert_eq!(err(&text).line(), Some(1), "{text:?}");
    }
}
