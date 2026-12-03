//! S085: the `navigator_height` setting (D029, D031, D051, D063, D076).

use std::path::Path;

use mend_core::config::{Config, ConfigError, parse_config};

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
fn ac7_the_navigator_takes_a_third_of_the_rows_by_default() {
    assert_eq!(Config::default().navigator_height, 33);
    assert_eq!(ok("").navigator_height, 33);
    assert_eq!(
        parse_config(Path::new(FILE), None)
            .unwrap()
            .navigator_height,
        33
    );
}

#[test]
fn ac7_navigator_height_accepts_20_to_80() {
    for percent in [20, 21, 33, 50, 79, 80] {
        assert_eq!(
            ok(&format!("navigator_height = {percent}\n")).navigator_height,
            percent,
            "{percent}"
        );
    }
}

#[test]
fn ac7_navigator_height_outside_20_to_80_names_the_line() {
    for bad in ["19", "81", "0", "100", "-33", "33.5", "\"third\"", "true"] {
        let text = format!("# a comment\nmouse = true\nnavigator_height = {bad}\n");
        let e = err(&text);
        assert_eq!(e.path(), Path::new(FILE), "path for {bad}");
        assert_eq!(e.line(), Some(3), "line for {bad}: {e:?}");
        assert!(
            e.message().contains("navigator_height"),
            "{:?} names the setting for {bad}",
            e.message()
        );
        assert!(
            e.message().contains("20") && e.message().contains("80"),
            "{:?} gives the range for {bad}",
            e.message()
        );
    }
}
