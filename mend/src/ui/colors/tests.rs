//! S037 tests: colour depth, palettes, themes and underline support (D011, D013, D030, D031,
//! D042, D044, D053, D060, D063).

use std::path::Path;

use mend_core::config::{ColorSetting, Config, UnderlineColor, parse_config};
use ratatui::style::{Color, Modifier, Style};

use super::*;

const CONFIG: &str = "cfg/config.toml";

fn env(vars: &[(&str, &str)]) -> Env {
    let mut env = Env::default();
    for (key, value) in vars {
        let value = Some((*value).to_string());
        match *key {
            "COLORTERM" => env.colorterm = value,
            "TERM" => env.term = value,
            "TERM_PROGRAM" => env.term_program = value,
            "NO_COLOR" => env.no_color = value,
            "COLORFGBG" => env.colorfgbg = value,
            "TMUX" => env.tmux = value,
            "VTE_VERSION" => env.vte_version = value,
            other => panic!("unknown variable {other}"),
        }
    }
    env
}

fn config(text: &str) -> Config {
    parse_config(Path::new(CONFIG), Some(text)).expect("the test configuration is valid")
}

fn resolve_with(
    env: &Env,
    config: &Config,
    terminfo: Terminfo,
    background: Option<Rgb>,
) -> Result<Resolved, ThemeError> {
    resolve(&Inputs {
        env,
        config,
        config_path: Path::new(CONFIG),
        terminfo,
        background,
    })
}

fn resolved(vars: &[(&str, &str)], config_text: &str, background: Option<Rgb>) -> Resolved {
    resolve_with(
        &env(vars),
        &config(config_text),
        Terminfo::default(),
        background,
    )
    .expect("resolves")
}

const TRUECOLOR: &[(&str, &str)] = &[("COLORTERM", "truecolor")];
const DARK_BG: Rgb = Rgb(0x1e, 0x1e, 0x1e);
const LIGHT_BG: Rgb = Rgb(0xff, 0xff, 0xff);

fn rgb(hex: u32) -> Option<Color> {
    Some(Color::Rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8))
}

fn idx(hex: u32) -> Option<Color> {
    let n = rgb_to_256(Rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8));
    Some(Color::Indexed(n))
}

fn styles(depth: Depth, set: Background) -> Styles {
    Styles::new(depth, set, true)
}

fn has_colour(style: Style) -> bool {
    style.fg.is_some() || style.bg.is_some() || style.underline_color.is_some()
}

fn is_ansi16(color: Option<Color>) -> bool {
    match color {
        Some(Color::Rgb(..)) | None => false,
        Some(Color::Indexed(n)) => n < 16,
        Some(_) => true,
    }
}

const CHANGES: [Change; 3] = [Change::Changed, Change::Added, Change::Removed];
const SECTIONS: [Section; 3] = [Section::Ours, Section::Ancestor, Section::Theirs];
const CODES: [char; 10] = ['M', 'A', 'D', 'R', 'C', 'T', '?', 'U', '!', '✓'];

// AC1 (D053): detection.

#[test]
fn ac1_colorterm_truecolor_or_24bit_is_truecolor() {
    for value in ["truecolor", "24bit"] {
        let e = env(&[("COLORTERM", value), ("TERM", "xterm-256color")]);
        assert_eq!(detect_depth(&e), Depth::Truecolor, "COLORTERM={value}");
    }
    assert_eq!(
        detect_depth(&env(&[("COLORTERM", "truecolor")])),
        Depth::Truecolor
    );
}

#[test]
fn ac1_term_with_256color_is_256() {
    for term in ["xterm-256color", "screen-256color", "tmux-256color"] {
        assert_eq!(
            detect_depth(&env(&[("TERM", term)])),
            Depth::Colors256,
            "TERM={term}"
        );
    }
}

#[test]
fn ac1_anything_else_is_16() {
    assert_eq!(detect_depth(&env(&[])), Depth::Colors16);
    assert_eq!(detect_depth(&env(&[("TERM", "xterm")])), Depth::Colors16);
    assert_eq!(detect_depth(&env(&[("TERM", "linux")])), Depth::Colors16);
    let other = env(&[("COLORTERM", "yes"), ("TERM", "vt100")]);
    assert_eq!(detect_depth(&other), Depth::Colors16);
}

#[test]
fn ac1_non_empty_no_color_is_none() {
    let e = env(&[
        ("NO_COLOR", "1"),
        ("COLORTERM", "truecolor"),
        ("TERM", "xterm-256color"),
    ]);
    assert_eq!(detect_depth(&e), Depth::None);
}

// AC2 (D053, D031): precedence.

#[test]
fn ac2_no_color_wins_over_the_setting() {
    let e = env(&[("NO_COLOR", "1"), ("COLORTERM", "truecolor")]);
    assert_eq!(resolve_depth(&e, ColorSetting::Colors256), Depth::None);
    assert_eq!(resolve_depth(&e, ColorSetting::Truecolor), Depth::None);
    assert_eq!(resolve_depth(&e, ColorSetting::Auto), Depth::None);
}

#[test]
fn ac2_a_setting_other_than_auto_wins_over_detection() {
    let e = env(&[("COLORTERM", "truecolor"), ("TERM", "xterm-256color")]);
    assert_eq!(resolve_depth(&e, ColorSetting::Colors256), Depth::Colors256);
    assert_eq!(resolve_depth(&e, ColorSetting::Colors16), Depth::Colors16);
    assert_eq!(resolve_depth(&e, ColorSetting::None), Depth::None);
    let plain = env(&[("TERM", "xterm")]);
    assert_eq!(
        resolve_depth(&plain, ColorSetting::Truecolor),
        Depth::Truecolor
    );
}

#[test]
fn ac2_auto_detects() {
    let e = env(&[("TERM", "xterm-256color")]);
    assert_eq!(resolve_depth(&e, ColorSetting::Auto), Depth::Colors256);
}

#[test]
fn ac2_empty_no_color_is_ignored() {
    let e = env(&[("NO_COLOR", ""), ("COLORTERM", "truecolor")]);
    assert_eq!(resolve_depth(&e, ColorSetting::Auto), Depth::Truecolor);
    assert_eq!(resolve_depth(&e, ColorSetting::Colors256), Depth::Colors256);
    assert_eq!(detect_depth(&e), Depth::Truecolor);
}

#[test]
fn ac2_resolve_uses_the_precedence() {
    let r = resolved(
        &[("NO_COLOR", "1"), ("COLORTERM", "truecolor")],
        "color = \"256\"\n",
        None,
    );
    assert_eq!(r.depth, Depth::None);
    let r = resolved(TRUECOLOR, "color = \"16\"\n", None);
    assert_eq!(r.depth, Depth::Colors16);
}

// AC3 (D053, D063): 256 and 16 colours.

#[test]
fn ac3_mapping_stays_within_16_to_255() {
    assert_eq!(rgb_to_256(Rgb(0, 0, 0)), 16);
    assert_eq!(rgb_to_256(Rgb(255, 255, 255)), 231);
    assert_eq!(rgb_to_256(Rgb(255, 0, 0)), 196);
    assert_eq!(rgb_to_256(Rgb(0, 255, 0)), 46);
    assert_eq!(rgb_to_256(Rgb(0, 0, 255)), 21);
}

#[test]
fn ac3_mapping_never_picks_an_ansi_16_index_over_an_rgb_grid() {
    let steps = (0..=255u8).step_by(15);
    for r in steps.clone() {
        for g in steps.clone() {
            for b in steps.clone() {
                let n = rgb_to_256(Rgb(r, g, b));
                assert!(n >= 16, "#{r:02x}{g:02x}{b:02x} -> {n}");
            }
        }
    }
}

#[test]
fn ac3_mapping_picks_the_nearest_by_euclidean_distance() {
    // Brute-forced over indices 16..=255 of the xterm palette (cube levels 0, 95, 135, 175, 215,
    // 255; greys 8 + 10 n); the ANSI 16 are never chosen: #800000 would be 1 there, not 88.
    assert_eq!(rgb_to_256(Rgb(0x80, 0x80, 0x80)), 244);
    assert_eq!(rgb_to_256(Rgb(0x80, 0, 0)), 88);
    assert_eq!(rgb_to_256(Rgb(0x1f, 0x2f, 0x4a)), 236);
    assert_eq!(rgb_to_256(Rgb(0x33, 0x50, 0x7d)), 60);
    assert_eq!(rgb_to_256(Rgb(0xdd, 0xe8, 0xfb)), 189);
    assert_eq!(rgb_to_256(Rgb(0x6e, 0xa8, 0xfe)), 75);
    assert_eq!(rgb_to_256(Rgb(0xe0, 0x8a, 0xe0)), 176);
    assert_eq!(rgb_to_256(Rgb(0xc0, 0xc0, 0xc0)), 250);
    assert_eq!(rgb_to_256(Rgb(0x10, 0x10, 0x10)), 233);
}

#[test]
fn ac3_256_mode_maps_every_rgb_colour_of_the_palette() {
    // The diff and conflict backgrounds are fixed indices instead (AC18); everything else is mapped.
    let s = styles(Depth::Colors256, Background::Dark);
    assert_eq!(s.status('M').fg, Some(Color::Indexed(75)));
    let l = styles(Depth::Colors256, Background::Light);
    assert_eq!(l.status('D').fg, Some(Color::Indexed(90)));
    // Every status hue of AC13, dark then light: blue, green, magenta, cyan, grey, orange, yellow.
    for (set, hues) in [
        (
            Background::Dark,
            [
                0x6ea8fe, 0x7ee2a8, 0xe08ae0, 0x6fd6e0, 0x9aa0a6, 0xf0a35e, 0xe6d36a,
            ],
        ),
        (
            Background::Light,
            [
                0x1f5fbf, 0x1b7f3b, 0x9b2f9b, 0x1b7f8a, 0x5f6368, 0xb35900, 0x8a7400,
            ],
        ),
    ] {
        let s = styles(Depth::Colors256, set);
        let [blue, green, magenta, cyan, grey, orange, yellow] = hues;
        for (code, hex) in [
            ('M', blue),
            ('T', blue),
            ('A', green),
            ('✓', green),
            ('D', magenta),
            ('R', cyan),
            ('C', cyan),
            ('?', grey),
            ('U', orange),
            ('!', yellow),
        ] {
            assert_eq!(s.status(code).fg, idx(hex), "{set:?} {code}");
        }
    }
}

#[test]
fn ac3_16_mode_uses_the_ansi_theme_and_ansi_colours() {
    let r = resolved(
        &[("TERM", "xterm")],
        "theme_dark = \"Nord\"\ntheme_light = \"GitHub\"\n",
        Some(DARK_BG),
    );
    assert_eq!(r.depth, Depth::Colors16);
    assert_eq!(r.syntax_theme, "ansi");
    let r = resolved(
        &[("TERM", "xterm")],
        "theme_light = \"GitHub\"\n",
        Some(LIGHT_BG),
    );
    assert_eq!(r.syntax_theme, "ansi");
    // Words are the bright variant on a dark background and the normal one on a light background.
    for (set, line, word) in [
        (
            Background::Dark,
            [Color::Blue, Color::Green, Color::Magenta],
            [Color::LightBlue, Color::LightGreen, Color::LightMagenta],
        ),
        (
            Background::Light,
            [Color::LightBlue, Color::LightGreen, Color::LightMagenta],
            [Color::Blue, Color::Green, Color::Magenta],
        ),
    ] {
        let s = styles(Depth::Colors16, set);
        for (i, change) in CHANGES.into_iter().enumerate() {
            assert_eq!(s.line(change).bg, Some(line[i]), "{set:?} {change:?} line");
            assert_eq!(s.word(change).bg, Some(word[i]), "{set:?} {change:?} word");
        }
    }
    for set in [Background::Dark, Background::Light] {
        let s = styles(Depth::Colors16, set);
        for change in CHANGES {
            assert!(
                is_ansi16(s.line(change).bg),
                "{change:?} line {:?}",
                s.line(change)
            );
            assert!(
                is_ansi16(s.word(change).bg),
                "{change:?} word {:?}",
                s.word(change)
            );
            assert_ne!(
                s.line(change).bg,
                s.word(change).bg,
                "{change:?} word is stronger"
            );
        }
        assert_ne!(s.line(Change::Changed).bg, s.line(Change::Added).bg);
        assert_ne!(s.line(Change::Added).bg, s.line(Change::Removed).bg);
        assert_ne!(s.line(Change::Changed).bg, s.line(Change::Removed).bg);
        for code in CODES {
            assert!(is_ansi16(s.status(code).fg), "status {code}");
        }
        for section in SECTIONS {
            assert!(is_ansi16(s.conflict(section).bg), "{section:?}");
        }
    }
}

#[test]
fn ac3_16_mode_still_honours_theme() {
    let r = resolved(&[("TERM", "xterm")], "theme = \"Nord\"\n", Some(LIGHT_BG));
    assert_eq!(r.depth, Depth::Colors16);
    assert_eq!(r.syntax_theme, "Nord");
    assert_eq!(r.set, Background::Dark);
    let r = resolved(&[("TERM", "xterm")], "theme = \"GitHub\"\n", Some(DARK_BG));
    assert_eq!(r.syntax_theme, "GitHub");
    assert_eq!(r.set, Background::Light);
}

// AC4 (D053, D013): no colour.

#[test]
fn ac4_none_mode_sets_no_colour_anywhere() {
    for set in [Background::Dark, Background::Light] {
        let s = styles(Depth::None, set);
        for change in CHANGES {
            assert!(!has_colour(s.line(change)), "line {change:?}");
            assert!(!has_colour(s.word(change)), "word {change:?}");
            assert!(!has_colour(s.empty_side(change)), "empty side {change:?}");
        }
        for code in CODES {
            assert!(!has_colour(s.status(code)), "status {code}");
        }
        for section in SECTIONS {
            assert!(!has_colour(s.conflict(section)), "{section:?}");
        }
    }
}

#[test]
fn ac4_changed_line_is_bold_and_changed_word_is_reversed() {
    for set in [Background::Dark, Background::Light] {
        let s = styles(Depth::None, set);
        for change in CHANGES {
            assert!(
                s.line(change).add_modifier.contains(Modifier::BOLD),
                "{set:?} {change:?} line"
            );
            assert!(
                s.word(change).add_modifier.contains(Modifier::REVERSED),
                "{set:?} {change:?} word"
            );
        }
    }
}

#[test]
fn ac4_empty_side_keeps_a_plain_underline() {
    for coloured in [false, true] {
        let s = Styles::new(Depth::None, Background::Dark, coloured);
        for change in [Change::Added, Change::Removed] {
            let style = s.empty_side(change);
            assert!(
                style.add_modifier.contains(Modifier::UNDERLINED),
                "{change:?}"
            );
            assert_eq!(
                style.underline_color, None,
                "{change:?} coloured={coloured}"
            );
        }
    }
}

#[test]
fn ac4_resolve_gives_none_mode_with_a_plain_underline_even_when_on() {
    let r = resolved(
        &[("NO_COLOR", "1"), ("COLORTERM", "truecolor")],
        "underline_color = \"on\"\n",
        Some(DARK_BG),
    );
    assert_eq!(r.depth, Depth::None);
    let style = r.styles.empty_side(Change::Added);
    assert!(style.add_modifier.contains(Modifier::UNDERLINED));
    assert_eq!(style.underline_color, None);
}

// AC5 (D053, D030): the sets.

fn channels(color: Option<Color>) -> (i32, i32, i32) {
    match color {
        Some(Color::Rgb(r, g, b)) => (r as i32, g as i32, b as i32),
        other => panic!("expected an RGB colour, got {other:?}"),
    }
}

fn luma(color: Option<Color>) -> f64 {
    let (r, g, b) = channels(color);
    0.2126 * r as f64 + 0.7152 * g as f64 + 0.0722 * b as f64
}

#[test]
fn ac5_lines_are_blue_green_and_magenta_in_both_sets() {
    for set in [Background::Dark, Background::Light] {
        let s = styles(Depth::Truecolor, set);
        let (r, g, b) = channels(s.line(Change::Changed).bg);
        assert!(b > r && b > g, "{set:?} changed is blue: {r},{g},{b}");
        let (r, g, b) = channels(s.line(Change::Added).bg);
        assert!(g > r && g > b, "{set:?} added is green: {r},{g},{b}");
        let (r, g, b) = channels(s.line(Change::Removed).bg);
        assert!(
            r > g && b > g,
            "{set:?} removed is a magenta tint: {r},{g},{b}"
        );
    }
}

#[test]
fn ac5_words_use_a_stronger_shade_of_the_line_colour() {
    for change in CHANGES {
        let dark = styles(Depth::Truecolor, Background::Dark);
        assert!(
            luma(dark.word(change).bg) > luma(dark.line(change).bg),
            "dark {change:?}"
        );
        let light = styles(Depth::Truecolor, Background::Light);
        assert!(
            luma(light.word(change).bg) < luma(light.line(change).bg),
            "light {change:?}"
        );
    }
}

// AC6 (D030): theme selection.

#[test]
fn ac6_defaults_follow_the_background() {
    let dark = resolved(TRUECOLOR, "", Some(DARK_BG));
    assert_eq!(dark.syntax_theme, "Monokai Extended");
    assert_eq!(dark.set, Background::Dark);
    let light = resolved(TRUECOLOR, "", Some(LIGHT_BG));
    assert_eq!(light.syntax_theme, "Monokai Extended Light");
    assert_eq!(light.set, Background::Light);
}

#[test]
fn ac6_theme_dark_and_theme_light_are_used_on_their_background() {
    let text = "theme_dark = \"Nord\"\ntheme_light = \"OneHalfLight\"\n";
    assert_eq!(
        resolved(TRUECOLOR, text, Some(DARK_BG)).syntax_theme,
        "Nord"
    );
    assert_eq!(
        resolved(TRUECOLOR, text, Some(LIGHT_BG)).syntax_theme,
        "OneHalfLight"
    );
}

#[test]
fn ac6_theme_is_used_on_any_background() {
    let text = "theme = \"Nord\"\ntheme_light = \"GitHub\"\n";
    assert_eq!(
        resolved(TRUECOLOR, text, Some(DARK_BG)).syntax_theme,
        "Nord"
    );
    assert_eq!(
        resolved(TRUECOLOR, text, Some(LIGHT_BG)).syntax_theme,
        "Nord"
    );
    assert_eq!(resolved(TRUECOLOR, text, None).syntax_theme, "Nord");
}

#[test]
fn ac6_background_detection_is_requested_only_without_theme() {
    assert!(needs_background_query(&config("")));
    assert!(needs_background_query(&config("theme_dark = \"Nord\"\n")));
    assert!(!needs_background_query(&config("theme = \"Nord\"\n")));
}

// AC7 (D030, D060): no answer from the terminal.

#[test]
fn ac7_colorfgbg_decides_without_an_answer_inside_and_outside_tmux() {
    for tmux in [None, Some("/tmp/tmux-501/default,1234,0")] {
        let mut vars = vec![("COLORTERM", "truecolor"), ("COLORFGBG", "0;15")];
        if let Some(value) = tmux {
            vars.push(("TMUX", value));
        }
        let r = resolved(&vars, "", None);
        assert_eq!(r.set, Background::Light, "tmux={tmux:?}");
        assert_eq!(r.syntax_theme, "Monokai Extended Light", "tmux={tmux:?}");

        let mut vars = vec![("COLORTERM", "truecolor"), ("COLORFGBG", "15;0")];
        if let Some(value) = tmux {
            vars.push(("TMUX", value));
        }
        let r = resolved(&vars, "", None);
        assert_eq!(r.set, Background::Dark, "tmux={tmux:?}");
        assert_eq!(r.syntax_theme, "Monokai Extended", "tmux={tmux:?}");
    }
}

#[test]
fn ac7_dark_is_assumed_without_answer_or_colorfgbg() {
    for tmux in [None, Some("/tmp/tmux-501/default,1234,0")] {
        let mut vars = vec![("COLORTERM", "truecolor")];
        if let Some(value) = tmux {
            vars.push(("TMUX", value));
        }
        let r = resolved(&vars, "", None);
        assert_eq!(r.set, Background::Dark, "tmux={tmux:?}");
        assert_eq!(r.syntax_theme, "Monokai Extended");
    }
}

#[test]
fn ac7_an_answer_wins_over_colorfgbg() {
    let r = resolved(
        &[("COLORTERM", "truecolor"), ("COLORFGBG", "0;15")],
        "",
        Some(DARK_BG),
    );
    assert_eq!(r.set, Background::Dark);
    let r = resolved(
        &[("COLORTERM", "truecolor"), ("COLORFGBG", "15;0")],
        "",
        Some(LIGHT_BG),
    );
    assert_eq!(r.set, Background::Light);
}

#[test]
fn ac7_an_ignored_colorfgbg_means_dark() {
    let r = resolved(
        &[("COLORTERM", "truecolor"), ("COLORFGBG", "0;16")],
        "",
        None,
    );
    assert_eq!(r.set, Background::Dark);
}

// AC8 (D011): status colours exist per palette.

#[test]
fn ac8_every_status_code_has_a_foreground_in_each_palette() {
    for depth in [Depth::Truecolor, Depth::Colors256, Depth::Colors16] {
        for set in [Background::Dark, Background::Light] {
            let s = styles(depth, set);
            for code in CODES {
                assert!(s.status(code).fg.is_some(), "{depth:?} {set:?} {code}");
            }
        }
    }
}

#[test]
fn ac8_status_codes_have_no_colour_in_none_mode() {
    let s = styles(Depth::None, Background::Dark);
    for code in CODES {
        assert_eq!(s.status(code).fg, None, "{code}");
    }
}

// AC9 (D042): conflict sections.

fn assert_three_distinct(s: &Styles, label: &str) {
    let ours = s.conflict(Section::Ours).bg;
    let ancestor = s.conflict(Section::Ancestor).bg;
    let theirs = s.conflict(Section::Theirs).bg;
    assert!(
        ours.is_some() && ancestor.is_some() && theirs.is_some(),
        "{label}: all set"
    );
    assert_ne!(ours, ancestor, "{label}: ours vs ancestor");
    assert_ne!(ours, theirs, "{label}: ours vs theirs");
    assert_ne!(ancestor, theirs, "{label}: ancestor vs theirs");
}

#[test]
fn ac9_conflict_sections_have_three_distinct_backgrounds() {
    for (depth, set) in [
        (Depth::Truecolor, Background::Dark),
        (Depth::Truecolor, Background::Light),
        (Depth::Colors256, Background::Dark),
        (Depth::Colors256, Background::Light),
        (Depth::Colors16, Background::Dark),
        (Depth::Colors16, Background::Light),
    ] {
        assert_three_distinct(&styles(depth, set), &format!("{depth:?} {set:?}"));
    }
}

// AC10 (D031, D013, D063): underline colour.

fn coloured(setting: UnderlineColor, terminfo: Terminfo, env: &Env) -> bool {
    coloured_underlines(setting, &terminfo, env)
}

const SMULX: Terminfo = Terminfo {
    smulx: true,
    setulc: false,
};
const SETULC: Terminfo = Terminfo {
    smulx: false,
    setulc: true,
};
const SILENT: Terminfo = Terminfo {
    smulx: false,
    setulc: false,
};

#[test]
fn ac10_off_is_never_coloured_and_on_always() {
    let known = env(&[
        ("TERM_PROGRAM", "iTerm.app"),
        ("TMUX", "/tmp/tmux-501/default,1,0"),
    ]);
    for terminfo in [SMULX, SETULC, SILENT] {
        assert!(!coloured(UnderlineColor::Off, terminfo, &known));
        assert!(coloured(
            UnderlineColor::On,
            terminfo,
            &env(&[("TERM", "xterm")])
        ));
    }
}

#[test]
fn ac10_auto_follows_terminfo() {
    let plain = env(&[("TERM", "xterm-256color")]);
    assert!(coloured(UnderlineColor::Auto, SMULX, &plain));
    assert!(coloured(UnderlineColor::Auto, SETULC, &plain));
    assert!(!coloured(UnderlineColor::Auto, SILENT, &plain));
}

#[test]
fn ac10_styles_carry_the_stronger_shade_when_coloured() {
    let on = resolved(TRUECOLOR, "underline_color = \"on\"\n", Some(DARK_BG));
    for change in [Change::Added, Change::Removed] {
        let style = on.styles.empty_side(change);
        assert!(style.add_modifier.contains(Modifier::UNDERLINED));
        assert_eq!(
            style.underline_color,
            on.styles.word(change).bg,
            "{change:?}"
        );
    }
    let off = resolved(TRUECOLOR, "underline_color = \"off\"\n", Some(DARK_BG));
    let style = off.styles.empty_side(Change::Added);
    assert!(style.add_modifier.contains(Modifier::UNDERLINED));
    assert_eq!(style.underline_color, None);
}

#[test]
fn ac10_auto_resolves_from_terminfo() {
    let e = env(TRUECOLOR);
    let c = config("");
    let with = resolve_with(&e, &c, SMULX, Some(DARK_BG)).expect("resolves");
    assert!(
        with.styles
            .empty_side(Change::Added)
            .underline_color
            .is_some()
    );
    let without = resolve_with(&e, &c, SILENT, Some(DARK_BG)).expect("resolves");
    assert_eq!(
        without.styles.empty_side(Change::Added).underline_color,
        None
    );
}

// AC11 (D060): tmux.

#[test]
fn ac11_tmux_counts_as_supported_in_auto() {
    let tmux = env(&[
        ("TERM", "tmux-256color"),
        ("TMUX", "/tmp/tmux-501/default,1234,0"),
    ]);
    assert!(coloured(UnderlineColor::Auto, SILENT, &tmux));
    let outside = env(&[("TERM", "tmux-256color")]);
    assert!(!coloured(UnderlineColor::Auto, SILENT, &outside));
}

#[test]
fn ac11_tmux_does_not_override_off() {
    let tmux = env(&[("TMUX", "/tmp/tmux-501/default,1234,0")]);
    assert!(!coloured(UnderlineColor::Off, SILENT, &tmux));
}

#[test]
fn ac11_resolve_inside_tmux_colours_the_underline() {
    let r = resolved(
        &[
            ("COLORTERM", "truecolor"),
            ("TERM", "tmux-256color"),
            ("TMUX", "/tmp/t,1,0"),
        ],
        "",
        Some(DARK_BG),
    );
    assert!(
        r.styles
            .empty_side(Change::Removed)
            .underline_color
            .is_some()
    );
}

// AC12 (D053, D063): the truecolor palette.

#[test]
fn ac12_dark_truecolor_palette() {
    let s = styles(Depth::Truecolor, Background::Dark);
    assert_eq!(s.line(Change::Changed).bg, rgb(0x1f2f4a));
    assert_eq!(s.word(Change::Changed).bg, rgb(0x33507d));
    assert_eq!(s.line(Change::Added).bg, rgb(0x1e3a28));
    assert_eq!(s.word(Change::Added).bg, rgb(0x2f6a43));
    assert_eq!(s.line(Change::Removed).bg, rgb(0x3a1f3a));
    assert_eq!(s.word(Change::Removed).bg, rgb(0x6a2f6a));
}

#[test]
fn ac12_light_truecolor_palette() {
    let s = styles(Depth::Truecolor, Background::Light);
    assert_eq!(s.line(Change::Changed).bg, rgb(0xdde8fb));
    assert_eq!(s.word(Change::Changed).bg, rgb(0xb9cff5));
    assert_eq!(s.line(Change::Added).bg, rgb(0xddf3e3));
    assert_eq!(s.word(Change::Added).bg, rgb(0xb2e2bf));
    assert_eq!(s.line(Change::Removed).bg, rgb(0xf5dff3));
    assert_eq!(s.word(Change::Removed).bg, rgb(0xe8b9e3));
}

// AC13 (D011, D042, D044, D053, D063): status, conflict and underline colours.

#[test]
fn ac13_dark_status_colours() {
    let s = styles(Depth::Truecolor, Background::Dark);
    let blue = rgb(0x6ea8fe);
    let green = rgb(0x7ee2a8);
    let cyan = rgb(0x6fd6e0);
    for (code, want) in [
        ('M', blue),
        ('T', blue),
        ('A', green),
        ('✓', green),
        ('D', rgb(0xe08ae0)),
        ('R', cyan),
        ('C', cyan),
        ('?', rgb(0x9aa0a6)),
        ('U', rgb(0xf0a35e)),
        ('!', rgb(0xe6d36a)),
    ] {
        assert_eq!(s.status(code).fg, want, "dark {code}");
    }
}

#[test]
fn ac13_light_status_colours() {
    let s = styles(Depth::Truecolor, Background::Light);
    let blue = rgb(0x1f5fbf);
    let green = rgb(0x1b7f3b);
    let cyan = rgb(0x1b7f8a);
    for (code, want) in [
        ('M', blue),
        ('T', blue),
        ('A', green),
        ('✓', green),
        ('D', rgb(0x9b2f9b)),
        ('R', cyan),
        ('C', cyan),
        ('?', rgb(0x5f6368)),
        ('U', rgb(0xb35900)),
        ('!', rgb(0x8a7400)),
    ] {
        assert_eq!(s.status(code).fg, want, "light {code}");
    }
}

#[test]
fn ac13_conflict_sections_are_tinted() {
    let dark = styles(Depth::Truecolor, Background::Dark);
    assert_eq!(dark.conflict(Section::Ours).bg, rgb(0x1f2f4a));
    assert_eq!(
        dark.conflict(Section::Ours).bg,
        dark.line(Change::Changed).bg
    );
    assert_eq!(dark.conflict(Section::Theirs).bg, rgb(0x4a341f));
    assert_eq!(dark.conflict(Section::Ancestor).bg, rgb(0x2e2e2e));
    let light = styles(Depth::Truecolor, Background::Light);
    assert_eq!(light.conflict(Section::Ours).bg, rgb(0xdde8fb));
    assert_eq!(light.conflict(Section::Theirs).bg, rgb(0xfbe8d6));
    assert_eq!(light.conflict(Section::Ancestor).bg, rgb(0xececec));
}

#[test]
fn ac13_status_colours_are_mapped_in_256_mode() {
    let s = styles(Depth::Colors256, Background::Dark);
    assert_eq!(s.status('U').fg, idx(0xf0a35e));
    assert_eq!(s.status('?').fg, Some(Color::Indexed(247)));
}

#[test]
fn ac13_empty_side_underline_uses_the_words_colour() {
    for (set, added, removed) in [
        (Background::Dark, 0x2f6a43, 0x6a2f6a),
        (Background::Light, 0xb2e2bf, 0xe8b9e3),
    ] {
        let s = styles(Depth::Truecolor, set);
        let a = s.empty_side(Change::Added);
        assert!(a.add_modifier.contains(Modifier::UNDERLINED));
        assert_eq!(a.underline_color, rgb(added), "{set:?} added");
        assert_eq!(
            s.empty_side(Change::Removed).underline_color,
            rgb(removed),
            "{set:?}"
        );
    }
}

// AC18 (D042, D053, D063): fixed 256-colour backgrounds.

#[test]
fn ac18_dark_256_backgrounds_are_fixed_indices() {
    let s = styles(Depth::Colors256, Background::Dark);
    let want = |n: u8| Some(Color::Indexed(n));
    assert_eq!(s.line(Change::Changed).bg, want(17));
    assert_eq!(s.word(Change::Changed).bg, want(25));
    assert_eq!(s.line(Change::Added).bg, want(22));
    assert_eq!(s.word(Change::Added).bg, want(28));
    assert_eq!(s.line(Change::Removed).bg, want(53));
    assert_eq!(s.word(Change::Removed).bg, want(90));
    assert_eq!(s.conflict(Section::Ours).bg, want(17));
    assert_eq!(s.conflict(Section::Theirs).bg, want(58));
    assert_eq!(s.conflict(Section::Ancestor).bg, want(236));
}

#[test]
fn ac18_light_256_backgrounds_are_fixed_indices() {
    let s = styles(Depth::Colors256, Background::Light);
    let want = |n: u8| Some(Color::Indexed(n));
    assert_eq!(s.line(Change::Changed).bg, want(189));
    assert_eq!(s.word(Change::Changed).bg, want(153));
    assert_eq!(s.line(Change::Added).bg, want(194));
    assert_eq!(s.word(Change::Added).bg, want(151));
    assert_eq!(s.line(Change::Removed).bg, want(225));
    assert_eq!(s.word(Change::Removed).bg, want(182));
    assert_eq!(s.conflict(Section::Ours).bg, want(189));
    assert_eq!(s.conflict(Section::Theirs).bg, want(224));
    assert_eq!(s.conflict(Section::Ancestor).bg, want(254));
}

#[test]
fn ac18_empty_side_underline_uses_the_words_index() {
    let want = |n: u8| Some(Color::Indexed(n));
    let dark = styles(Depth::Colors256, Background::Dark);
    assert_eq!(dark.empty_side(Change::Added).underline_color, want(28));
    assert_eq!(dark.empty_side(Change::Removed).underline_color, want(90));
    let light = styles(Depth::Colors256, Background::Light);
    assert_eq!(light.empty_side(Change::Added).underline_color, want(151));
    assert_eq!(light.empty_side(Change::Removed).underline_color, want(182));
}

#[test]
fn ac18_resolve_in_256_mode_uses_the_fixed_indices() {
    let r = resolved(&[("TERM", "xterm-256color")], "", Some(DARK_BG));
    assert_eq!(r.depth, Depth::Colors256);
    assert_eq!(r.styles.line(Change::Changed).bg, Some(Color::Indexed(17)));
    let r = resolved(&[("TERM", "xterm-256color")], "", Some(LIGHT_BG));
    assert_eq!(
        r.styles.conflict(Section::Ancestor).bg,
        Some(Color::Indexed(254))
    );
}

// AC14 (D030, D060, D063): COLORFGBG.

#[test]
fn ac14_last_field_decides() {
    for value in [
        "15;0",
        "0;0",
        "7;1",
        "0;default;3",
        "15;2",
        "0;4",
        "0;5",
        "0;6",
        "0;8",
    ] {
        assert_eq!(
            background_from_colorfgbg(value),
            Some(Background::Dark),
            "{value}"
        );
    }
    for value in [
        "0;7",
        "0;9",
        "0;10",
        "0;11",
        "0;12",
        "0;13",
        "0;14",
        "0;15",
        "0;default;15",
    ] {
        assert_eq!(
            background_from_colorfgbg(value),
            Some(Background::Light),
            "{value}"
        );
    }
    assert_eq!(background_from_colorfgbg("7"), Some(Background::Light));
}

#[test]
fn ac14_other_values_are_ignored() {
    for value in [
        "",
        "0;16",
        "0;-1",
        "0;",
        "0;default",
        "0;abc",
        "0;255",
        "x",
        "0;1x",
        ";",
    ] {
        assert_eq!(background_from_colorfgbg(value), None, "{value:?}");
    }
}

// AC15 (D030, D053, D063): luminance.

#[test]
fn ac15_is_dark_uses_linearised_rec_709_luminance() {
    assert!(is_dark(Rgb(0, 0, 0)));
    assert!(!is_dark(Rgb(255, 255, 255)));
    // Mid grey #808080 has luminance 0.216: dark, where an unlinearised average would say light.
    assert!(is_dark(Rgb(0x80, 0x80, 0x80)));
    assert!(!is_dark(Rgb(0xc0, 0xc0, 0xc0)));
    // Rec. 709 weights: green 0.7152 and yellow 0.9278 are light; red 0.2126 and blue 0.0722 are
    // dark.
    assert!(!is_dark(Rgb(0, 255, 0)));
    assert!(!is_dark(Rgb(255, 255, 0)));
    assert!(is_dark(Rgb(255, 0, 0)));
    assert!(is_dark(Rgb(0, 0, 255)));
}

#[test]
fn ac15_the_threshold_is_half() {
    // Luminance 0.4969 and 0.5029.
    assert!(is_dark(Rgb(187, 187, 187)));
    assert!(!is_dark(Rgb(188, 188, 188)));
}

#[test]
fn ac15_the_terminal_answer_is_judged_by_luminance() {
    let r = resolved(TRUECOLOR, "", Some(Rgb(0x80, 0x80, 0x80)));
    assert_eq!(r.set, Background::Dark);
    let r = resolved(TRUECOLOR, "", Some(Rgb(0xc0, 0xc0, 0xc0)));
    assert_eq!(r.set, Background::Light);
}

#[test]
fn ac15_the_diff_set_follows_the_themes_own_background() {
    // Solarized (dark) has background #002b36, Solarized (light) #fdf6e3, whatever the terminal
    // says.
    for answer in [Some(DARK_BG), Some(LIGHT_BG), None] {
        let dark = resolved(TRUECOLOR, "theme = \"Solarized (dark)\"\n", answer);
        assert_eq!(dark.set, Background::Dark, "{answer:?}");
        assert_eq!(dark.styles.line(Change::Changed).bg, rgb(0x1f2f4a));
        let light = resolved(TRUECOLOR, "theme = \"Solarized (light)\"\n", answer);
        assert_eq!(light.set, Background::Light, "{answer:?}");
        assert_eq!(light.styles.line(Change::Changed).bg, rgb(0xdde8fb));
    }
}

#[test]
fn ac15_a_theme_without_a_background_colour_takes_the_light_set() {
    // Every bundled `two-face` theme has a background colour, so this rule is reached only
    // through the helper that applies it.
    assert_eq!(set_of_theme(None), Background::Light);
    assert_eq!(set_of_theme(Some(DARK_BG)), Background::Dark);
    assert_eq!(set_of_theme(Some(LIGHT_BG)), Background::Light);
}

// AC16 (D031, D063): known terminals.

#[test]
fn ac16_known_terminals_are_assumed_to_colour_underlines() {
    for vars in [
        vec![("TERM_PROGRAM", "iTerm.app"), ("TERM", "xterm-256color")],
        vec![("TERM", "xterm-kitty")],
        vec![("TERM_PROGRAM", "WezTerm"), ("TERM", "xterm-256color")],
        vec![("TERM_PROGRAM", "ghostty"), ("TERM", "xterm-ghostty")],
        vec![("TERM_PROGRAM", "ghostty"), ("TERM", "xterm-256color")],
        vec![("TERM", "xterm-ghostty")],
        vec![("TERM", "foot")],
        vec![("TERM", "xterm-256color"), ("VTE_VERSION", "7600")],
    ] {
        assert!(
            coloured(UnderlineColor::Auto, SILENT, &env(&vars)),
            "{vars:?}"
        );
    }
}

#[test]
fn ac16_other_terminals_are_not() {
    for vars in [
        vec![],
        vec![("TERM", "xterm-256color")],
        vec![("TERM", "linux")],
        vec![
            ("TERM_PROGRAM", "Apple_Terminal"),
            ("TERM", "xterm-256color"),
        ],
        vec![("TERM", "screen-256color")],
    ] {
        assert!(
            !coloured(UnderlineColor::Auto, SILENT, &env(&vars)),
            "{vars:?}"
        );
    }
}

// AC17 (D030, D063): unknown theme names.

#[test]
fn ac17_unknown_theme_is_an_error_with_file_and_line() {
    let c = config("keymap = \"vim\"\ntheme = \"No Such Theme\"\n");
    let e = env(TRUECOLOR);
    let err = resolve_with(&e, &c, Terminfo::default(), Some(DARK_BG)).expect_err("rejected");
    assert_eq!(err.path(), Path::new(CONFIG));
    assert_eq!(err.line(), Some(2));
    assert!(err.message().contains("No Such Theme"), "{}", err.message());
    assert!(err.to_string().starts_with("cfg/config.toml:2: "), "{err}");
}

#[test]
fn ac17_unknown_theme_dark_and_theme_light_are_rejected() {
    let e = env(TRUECOLOR);
    let c = config("\n\ntheme_dark = \"Nope Dark\"\n");
    let err = resolve_with(&e, &c, Terminfo::default(), Some(DARK_BG)).expect_err("dark");
    assert_eq!(err.line(), Some(3));
    assert!(err.message().contains("Nope Dark"), "{}", err.message());
    let c = config("\n\n\ntheme_light = \"Nope Light\"\n");
    let err = resolve_with(&e, &c, Terminfo::default(), Some(LIGHT_BG)).expect_err("light");
    assert_eq!(err.line(), Some(4));
    assert!(err.message().contains("Nope Light"), "{}", err.message());
}

// AC19 (D030, D063): every configured theme name is checked on every run.

#[test]
fn ac19_unknown_theme_light_on_a_dark_background_is_an_error() {
    let c = config("\n\ntheme_light = \"Nope Light\"\n");
    let e = env(TRUECOLOR);
    let err = resolve_with(&e, &c, Terminfo::default(), Some(DARK_BG)).expect_err("rejected");
    assert_eq!(err.path(), Path::new(CONFIG));
    assert_eq!(err.line(), Some(3));
    assert!(err.message().contains("Nope Light"), "{}", err.message());
    assert!(err.to_string().starts_with("cfg/config.toml:3: "), "{err}");
}

#[test]
fn ac19_unknown_theme_dark_on_a_light_background_is_an_error() {
    let c = config("theme_dark = \"Nope Dark\"\n");
    let e = env(TRUECOLOR);
    let err = resolve_with(&e, &c, Terminfo::default(), Some(LIGHT_BG)).expect_err("rejected");
    assert_eq!(err.line(), Some(1));
    assert!(err.message().contains("Nope Dark"), "{}", err.message());
}

#[test]
fn ac19_unknown_theme_dark_with_theme_set_is_an_error() {
    let c = config("theme = \"Solarized (dark)\"\ntheme_dark = \"Nope Dark\"\n");
    let e = env(TRUECOLOR);
    let err = resolve_with(&e, &c, Terminfo::default(), Some(DARK_BG)).expect_err("rejected");
    assert_eq!(err.path(), Path::new(CONFIG));
    assert_eq!(err.line(), Some(2));
    assert!(err.message().contains("Nope Dark"), "{}", err.message());
}

#[test]
fn ac19_unknown_theme_dark_in_16_colour_mode_is_an_error() {
    let c = config("theme_dark = \"Nope Dark\"\n");
    let e = env(&[("TERM", "xterm")]);
    let err = resolve_with(&e, &c, Terminfo::default(), Some(DARK_BG)).expect_err("rejected");
    assert_eq!(err.line(), Some(1));
    assert!(err.message().contains("Nope Dark"), "{}", err.message());
}

#[test]
fn ac17_known_theme_names_are_accepted() {
    let r = resolved(TRUECOLOR, "theme = \"Solarized (dark)\"\n", None);
    assert_eq!(r.syntax_theme, "Solarized (dark)");
}
