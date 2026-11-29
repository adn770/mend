//! S032: configuration parsing and validation (D028, D029, D030, D031, D035, D037, D051, D053,
//! D057, D063).

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use mend_core::config::{
    ColorSetting, Config, ConfigError, GutterWidth, IndentSetting, KeyOverride, KeySection,
    KeymapName, ThemeName, UnderlineColor, config_path, load_config, parse_config,
};
use mend_core::keymap::KeySequence;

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

/// An error that names the file, the given line and (case-insensitively) every word.
fn assert_error(text: &str, line: usize, words: &[&str]) {
    let e = err(text);
    assert_eq!(e.path(), Path::new(FILE), "path for {text:?}");
    assert_eq!(e.line(), Some(line), "line for {text:?}: {e:?}");
    let msg = e.message().to_lowercase();
    for w in words {
        assert!(msg.contains(&w.to_lowercase()), "{msg:?} should name {w:?}");
    }
}

fn seq(text: &str) -> KeySequence {
    KeySequence::parse(text).unwrap()
}

fn theme(name: &str, line: Option<usize>) -> ThemeName {
    ThemeName {
        name: name.to_string(),
        line,
    }
}

/// A throwaway directory, removed when the test ends.
struct ScratchDir(PathBuf);

impl ScratchDir {
    fn join(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl std::ops::Deref for ScratchDir {
    type Target = Path;
    fn deref(&self) -> &Path {
        &self.0
    }
}

impl Drop for ScratchDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn scratch_dir(name: &str) -> ScratchDir {
    let dir = std::env::temp_dir().join(format!("mend-s032-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    ScratchDir(dir)
}

// AC1

#[test]
fn ac1_xdg_config_home_when_set() {
    let p = config_path(Some(OsStr::new("/x")), Path::new("/home/u"));
    assert_eq!(p, PathBuf::from("/x/mend/config.toml"));
}

#[test]
fn ac1_home_config_when_unset() {
    let p = config_path(None, Path::new("/Users/u"));
    assert_eq!(p, PathBuf::from("/Users/u/.config/mend/config.toml"));
}

#[test]
fn ac1_home_config_when_empty() {
    let p = config_path(Some(OsStr::new("")), Path::new("/Users/u"));
    assert_eq!(p, PathBuf::from("/Users/u/.config/mend/config.toml"));
}

// AC2

#[test]
fn ac2_missing_file_gives_defaults() {
    let c = parse_config(Path::new(FILE), None).expect("a missing file is not an error");
    assert_eq!(c, ok(""));
    assert_eq!(c.keymap, KeymapName::Meld);
}

#[test]
fn ac2_empty_file_gives_defaults() {
    assert_eq!(ok(""), parse_config(Path::new(FILE), None).unwrap());
    assert_eq!(ok("\n\n"), ok(""));
}

// AC3

#[test]
fn ac3_defaults() {
    let c = ok("");
    assert_eq!(c.keymap, KeymapName::Meld);
    assert_eq!(c.theme_dark, theme("Monokai Extended", None));
    assert_eq!(c.theme_light, theme("Monokai Extended Light", None));
    assert_eq!(c.theme, None);
    assert_eq!(c.underline_color, UnderlineColor::Auto);
    assert_eq!(c.gutter_width, GutterWidth::Auto);
    assert_eq!(c.color, ColorSetting::Auto);
    assert_eq!(c.indent, IndentSetting::Auto);
    assert_eq!(c.indent_width, 2);
    assert_eq!(c.tab_width, 4);
    assert!(c.mouse);
    assert!(c.key_overrides.is_empty());
}

// AC4

#[test]
fn ac4_keymap_accepts_vim_and_meld() {
    assert_eq!(ok("keymap = \"vim\"").keymap, KeymapName::Vim);
    assert_eq!(ok("keymap = \"meld\"").keymap, KeymapName::Meld);
}

#[test]
fn ac4_keymap_rejects_anything_else() {
    for bad in ["\"emacs\"", "\"Vim\"", "\"\"", "1", "true"] {
        assert_error(&format!("keymap = {bad}"), 1, &["keymap"]);
    }
}

// AC5

#[test]
fn ac5_underline_color_values() {
    assert_eq!(
        ok("underline_color = \"auto\"").underline_color,
        UnderlineColor::Auto
    );
    assert_eq!(
        ok("underline_color = \"on\"").underline_color,
        UnderlineColor::On
    );
    assert_eq!(
        ok("underline_color = \"off\"").underline_color,
        UnderlineColor::Off
    );
    for bad in ["\"yes\"", "true", "1"] {
        assert_error(&format!("underline_color = {bad}"), 1, &["underline_color"]);
    }
}

#[test]
fn ac5_gutter_width_values() {
    assert_eq!(
        ok("gutter_width = \"auto\"").gutter_width,
        GutterWidth::Auto
    );
    for n in 3..=9u8 {
        assert_eq!(
            ok(&format!("gutter_width = {n}")).gutter_width,
            GutterWidth::Columns(n)
        );
    }
}

#[test]
fn ac5_gutter_width_out_of_range_names_the_rule() {
    for bad in ["2", "10", "0", "-1", "12"] {
        let text = format!("# comment\n\n\ngutter_width = {bad}\n");
        assert_error(&text, 4, &["gutter_width", "auto", "3 to 9"]);
    }
}

#[test]
fn ac5_gutter_width_wrong_value_or_type() {
    for bad in ["\"wide\"", "\"5\"", "5.5", "true"] {
        assert_error(&format!("gutter_width = {bad}"), 1, &["gutter_width"]);
    }
}

#[test]
fn ac5_color_values() {
    let cases = [
        ("auto", ColorSetting::Auto),
        ("truecolor", ColorSetting::Truecolor),
        ("256", ColorSetting::Colors256),
        ("16", ColorSetting::Colors16),
        ("none", ColorSetting::None),
    ];
    for (text, want) in cases {
        assert_eq!(ok(&format!("color = \"{text}\"")).color, want, "{text}");
    }
    for bad in ["\"24bit\"", "\"rgb\"", "256", "true"] {
        assert_error(&format!("color = {bad}"), 1, &["color"]);
    }
}

#[test]
fn ac5_indent_values() {
    assert_eq!(ok("indent = \"auto\"").indent, IndentSetting::Auto);
    assert_eq!(ok("indent = \"spaces\"").indent, IndentSetting::Spaces);
    assert_eq!(ok("indent = \"tabs\"").indent, IndentSetting::Tabs);
    for bad in ["\"space\"", "\"tab\"", "4", "false"] {
        assert_error(&format!("indent = {bad}"), 1, &["indent"]);
    }
}

#[test]
fn ac5_indent_width_and_tab_width_accept_integers() {
    let c = ok("indent_width = 3\ntab_width = 8\n");
    assert_eq!(c.indent_width, 3);
    assert_eq!(c.tab_width, 8);
    for bad in ["\"4\"", "2.5", "true"] {
        assert_error(&format!("indent_width = {bad}"), 1, &["indent_width"]);
        assert_error(&format!("tab_width = {bad}"), 1, &["tab_width"]);
    }
}

#[test]
fn ac5_mouse_accepts_booleans() {
    assert!(ok("mouse = true").mouse);
    assert!(!ok("mouse = false").mouse);
    for bad in ["\"true\"", "1", "\"off\""] {
        assert_error(&format!("mouse = {bad}"), 1, &["mouse"]);
    }
}

// AC6

#[test]
fn ac6_theme_names_kept_exactly() {
    let c = ok("theme_dark = \"  Odd  Name \"\ntheme_light = \"\"\ntheme = \"ansi\"\n");
    assert_eq!(c.theme_dark.name, "  Odd  Name ");
    assert_eq!(c.theme_light.name, "");
    assert_eq!(c.theme.map(|t| t.name), Some("ansi".to_string()));
}

#[test]
fn ac6_theme_keeps_other_defaults() {
    let c = ok("theme = \"Solarized (dark)\"");
    assert_eq!(c.theme.unwrap().name, "Solarized (dark)");
    assert_eq!(c.theme_dark.name, "Monokai Extended");
    assert_eq!(c.theme_light.name, "Monokai Extended Light");
}

#[test]
fn ac6_theme_settings_must_be_strings() {
    assert_error("theme = 3", 1, &["theme"]);
    assert_error("\ntheme_dark = true", 2, &["theme_dark"]);
    assert_error("theme_light = [\"a\"]", 1, &["theme_light"]);
}

// AC7

#[test]
fn ac7_invalid_toml() {
    let e = err("keymap = \"vim\"\nmouse = = true\n");
    assert_eq!(e.path(), Path::new(FILE));
    assert_eq!(e.line(), Some(2));
    assert!(!e.message().is_empty());
}

#[test]
fn ac7_unterminated_string_reports_its_line() {
    let e = err("mouse = true\n\ntheme = \"abc\ncolor = \"16\"\n");
    assert_eq!(e.line(), Some(3), "{e:?}");
}

#[test]
fn ac7_unknown_setting() {
    assert_error("keymap = \"vim\"\n\ncolour = \"16\"\n", 3, &["colour"]);
}

#[test]
fn ac7_unknown_table() {
    assert_error("mouse = true\n[theme_extra]\nx = 1\n", 2, &["theme_extra"]);
}

#[test]
fn ac7_wrong_type_reports_the_value_line() {
    assert_error("keymap = \"vim\"\nmouse = \"yes\"\n", 2, &["mouse"]);
}

#[test]
fn ac7_key_value_of_wrong_type() {
    assert_error("[keys.meld]\n\"ctrl+s\" = 5\n", 2, &["ctrl+s"]);
}

#[test]
fn ac7_malformed_key_sequence() {
    let text = "[keys.meld]\n\"ctrl+s\" = \"save\"\n\"hyper+x\" = \"quit\"\n";
    assert_error(text, 3, &["hyper"]);
    assert_error("[keys.vim.normal]\n\"\" = \"quit\"\n", 2, &["empty"]);
    assert_error("[keys.meld]\n\"ctrl+\" = \"quit\"\n", 2, &["ctrl+"]);
}

#[test]
fn ac7_keys_sections_must_be_tables() {
    assert_error("keys = 5\n", 1, &["[keys]", "table"]);
    assert_error("mouse = true\nkeys.vim = 5\n", 2, &["[keys.vim]", "table"]);
    assert_error("[keys]\nmeld = 3\n", 2, &["[keys.meld]", "table"]);
    assert_error("[keys]\nvim = 5\n", 2, &["[keys.vim]", "table"]);
    assert_error(
        "[keys.vim]\nnormal = 5\n",
        2,
        &["[keys.vim.normal]", "table"],
    );
}

#[test]
fn ac7_binding_directly_under_keys_vim_says_where_bindings_belong() {
    assert_error(
        "[keys.vim]\n\"a\" = \"b\"\n",
        2,
        &[
            "binding",
            "[keys.vim.normal]",
            "[keys.vim.insert]",
            "[keys.vim.visual]",
        ],
    );
}

#[test]
fn ac7_crlf_and_multiline_values_keep_line_numbers() {
    let text = "mouse = true\r\ntheme = \"\"\"a\r\nb\"\"\"\r\ngutter_width = 12\r\n";
    assert_error(text, 4, &["gutter_width"]);
    let c = ok("theme_dark = \"\"\"\r\nA\"\"\"\r\ntheme_light = \"B\"\r\n");
    assert_eq!(c.theme_dark.line, Some(1));
    assert_eq!(c.theme_light, theme("B", Some(3)));
}

// AC8

#[test]
fn ac8_meld_overrides_with_lines_and_removal() {
    let c = ok("[keys.meld]\n\"ctrl+s\" = \"save\"\n\"f2\" = \"none\"\n");
    assert_eq!(
        c.key_overrides,
        vec![
            KeyOverride {
                section: KeySection::Meld,
                keys: seq("ctrl+s"),
                action: "save".to_string(),
                line: 2,
            },
            KeyOverride {
                section: KeySection::Meld,
                keys: seq("f2"),
                action: "none".to_string(),
                line: 3,
            },
        ]
    );
}

#[test]
fn ac8_vim_sections_and_sequences() {
    let text = "\
keymap = \"vim\"

[keys.vim.normal]
\"ctrl+w l\" = \"focus-right\"

[keys.vim.insert]
\"alt+down\" = \"next-change\"

[keys.vim.visual]
\"y\" = \"none\"
";
    let c = ok(text);
    let got: Vec<(KeySection, KeySequence, &str, usize)> = c
        .key_overrides
        .iter()
        .map(|o| (o.section, o.keys.clone(), o.action.as_str(), o.line))
        .collect();
    assert_eq!(
        got,
        vec![
            (KeySection::VimNormal, seq("ctrl+w l"), "focus-right", 4),
            (KeySection::VimInsert, seq("alt+down"), "next-change", 7),
            (KeySection::VimVisual, seq("y"), "none", 10),
        ]
    );
}

#[test]
fn ac8_overrides_keep_file_order_across_interleaved_sections() {
    let text = "\
[keys.vim.visual]
\"y\" = \"none\"

[keys.vim.normal]
\"g g\" = \"first-change\"

[keys.meld]
\"f2\" = \"none\"

[keys.vim.insert]
\"alt+down\" = \"next-change\"
";
    let got: Vec<(KeySection, usize)> = ok(text)
        .key_overrides
        .iter()
        .map(|o| (o.section, o.line))
        .collect();
    assert_eq!(
        got,
        vec![
            (KeySection::VimVisual, 2),
            (KeySection::VimNormal, 5),
            (KeySection::Meld, 8),
            (KeySection::VimInsert, 11),
        ]
    );
}

#[test]
fn ac8_empty_sections_give_no_overrides() {
    let c = ok("[keys.meld]\n[keys.vim.normal]\n[keys.vim.insert]\n[keys.vim.visual]\n");
    assert!(c.key_overrides.is_empty());
}

// AC9

#[test]
fn ac9_vim_command_section_is_an_error() {
    assert_error("[keys.vim.command]\n\"x\" = \"quit\"\n", 1, &["command"]);
}

#[test]
fn ac9_meld_normal_section_is_an_error() {
    assert_error(
        "[keys.meld]\n\"f2\" = \"none\"\n\n[keys.meld.normal]\n\"x\" = \"quit\"\n",
        4,
        &["normal"],
    );
}

#[test]
fn ac9_emacs_section_is_an_error() {
    assert_error(
        "mouse = true\n[keys.emacs]\n\"x\" = \"quit\"\n",
        2,
        &["emacs"],
    );
}

// AC10: the parse errors of the toml crate must carry the line (checked through AC7); the
// column of a TOML syntax error on a later line must not leak into the line number.

#[test]
fn ac10_syntax_error_on_a_later_line_names_that_line() {
    let e = err("# one\n# two\n# three\n[keys.meld\n\"f2\" = \"none\"\n");
    assert_eq!(e.line(), Some(4), "{e:?}");
    assert_eq!(e.path(), Path::new(FILE));
}

// AC11

#[test]
fn ac11_indent_and_tab_width_bounds() {
    for good in [1u8, 2, 16] {
        let c = ok(&format!("indent_width = {good}\ntab_width = {good}\n"));
        assert_eq!((c.indent_width, c.tab_width), (good, good));
    }
    for bad in ["0", "17", "-1", "300", "1000000"] {
        assert_error(
            &format!("\nindent_width = {bad}"),
            2,
            &["indent_width", "1", "16"],
        );
        assert_error(
            &format!("\n\ntab_width = {bad}"),
            3,
            &["tab_width", "1", "16"],
        );
    }
}

// AC12

#[test]
fn ac12_theme_names_carry_their_lines() {
    let c = ok("mouse = true\ntheme_dark = \"A\"\n\ntheme_light = \"B\"\ntheme = \"C\"\n");
    assert_eq!(c.theme_dark, theme("A", Some(2)));
    assert_eq!(c.theme_light, theme("B", Some(4)));
    assert_eq!(c.theme, Some(theme("C", Some(5))));
}

#[test]
fn ac12_unknown_theme_names_are_not_rejected_here() {
    let c = ok("theme = \"No Such Theme\"");
    assert_eq!(c.theme.unwrap().name, "No Such Theme");
}

#[test]
fn ac12_default_themes_have_no_line() {
    let c = ok("theme_dark = \"A\"");
    assert_eq!(c.theme_light.line, None);
}

// AC13

#[test]
fn ac13_action_names_are_returned_as_text_without_validation() {
    let c = ok("[keys.meld]\n\"f5\" = \"no-such-action\"\n\"f6\" = \"Not Kebab\"\n");
    let actions: Vec<(&str, usize)> = c
        .key_overrides
        .iter()
        .map(|o| (o.action.as_str(), o.line))
        .collect();
    assert_eq!(actions, vec![("no-such-action", 2), ("Not Kebab", 3)]);
}

#[test]
fn ac13_empty_action_name_is_returned_as_text() {
    let c = ok("[keys.meld]\n\"f2\" = \"\"\n");
    let actions: Vec<(&str, usize)> = c
        .key_overrides
        .iter()
        .map(|o| (o.action.as_str(), o.line))
        .collect();
    assert_eq!(actions, vec![("", 2)]);
}

#[test]
fn ac13_override_lines_follow_blank_lines_and_comments() {
    let text = "# top\n\n[keys.vim.normal]\n# note\n\n\"g g\" = \"first-change\"\n";
    let c = ok(text);
    assert_eq!(c.key_overrides.len(), 1);
    assert_eq!(c.key_overrides[0].line, 6);
    assert_eq!(c.key_overrides[0].section, KeySection::VimNormal);
}

// AC14

#[test]
fn ac14_explicit_missing_file_is_an_error() {
    let dir = scratch_dir("ac14-missing");
    let path = dir.join("nope.toml");
    let e = load_config(&path, true).expect_err("an explicit missing file is an error");
    let text = e.to_string();
    let prefix = format!("cannot read config {}: ", path.display());
    assert!(text.starts_with(&prefix), "{text:?}");
    assert!(text.len() > prefix.len(), "the reason is missing: {text:?}");
    assert_eq!(e.path(), path.as_path());
    assert_eq!(e.line(), None);
}

#[test]
fn ac14_explicit_unreadable_file_is_an_error() {
    // A directory cannot be read as a file.
    let dir = scratch_dir("ac14-dir");
    let e = load_config(&dir, true).expect_err("a directory is not a config file");
    assert!(
        e.to_string()
            .starts_with(&format!("cannot read config {}: ", dir.display()))
    );
}

#[test]
fn ac14_default_missing_file_gives_defaults() {
    let dir = scratch_dir("ac14-default");
    let c =
        load_config(&dir.join("mend/config.toml"), false).expect("only the default may be missing");
    assert_eq!(c, ok(""));
}

#[test]
fn ac14_existing_file_is_read_and_validated() {
    let dir = scratch_dir("ac14-read");
    let path = dir.join("config.toml");
    std::fs::write(&path, "keymap = \"vim\"\ngutter_width = 12\n").unwrap();
    let e = load_config(&path, true).expect_err("invalid");
    assert_eq!(e.path(), path.as_path());
    assert_eq!(e.line(), Some(2));
    std::fs::write(&path, "keymap = \"vim\"\n").unwrap();
    assert_eq!(load_config(&path, true).unwrap().keymap, KeymapName::Vim);
    assert_eq!(load_config(&path, false).unwrap().keymap, KeymapName::Vim);
}

#[test]
fn ac14_invalid_utf8_file_is_an_error() {
    let dir = scratch_dir("ac14-utf8");
    let path = dir.join("config.toml");
    std::fs::write(&path, [0xff, 0xfe, b'=']).unwrap();
    for explicit in [true, false] {
        let e = load_config(&path, explicit).expect_err("not UTF-8");
        let text = e.to_string();
        let prefix = format!("cannot read config {}: ", path.display());
        assert!(text.starts_with(&prefix), "{text:?}");
        assert!(text.len() > prefix.len(), "the reason is missing: {text:?}");
        assert_eq!(e.line(), None);
    }
}

#[test]
fn ac14_default_path_under_a_file_gives_defaults() {
    // A path component that is a file (say ~/.config) means the default file is missing too.
    let dir = scratch_dir("ac14-notdir");
    let blocker = dir.join("config-home");
    std::fs::write(&blocker, "").unwrap();
    let path = blocker.join("mend/config.toml");
    assert_eq!(load_config(&path, false).expect("defaults"), ok(""));
    let e = load_config(&path, true).expect_err("an explicit path must be readable");
    assert!(
        e.to_string()
            .starts_with(&format!("cannot read config {}: ", path.display()))
    );
}
