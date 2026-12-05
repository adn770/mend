//! S061 documentation tests: the README's key, settings and options tables, its tmux block, its
//! terminal-setup phrases and its key override example are checked against the code (AC2 to AC7,
//! AC15; D028, D036, D050, D051, D060, D063). The manual criteria (AC1, AC7 to AC14, AC16; Q246)
//! are in `debug/pipeline/S061/checklist.md`.
//!
//! The README's conventions, which these tests fix:
//!
//! - the four sections are the `##` headings `Installation`, `Use`, `Configuration` and
//!   `Terminal setup`, in that order (other headings may sit between or under them);
//! - the key tables are four, under the `####` headings `Review`, `Editing`, `Sidebar` and
//!   `History`, each with the header `| Action | Meld | Vim |` and one row per action of that kind
//!   in S033 (review, editing, sidebar actions) and D076 (the five history actions, S089), with the
//!   action's kebab-case name as the first cell's code span, and each key sequence of the keymap's default bindings (every context) as
//!   one code span in the cell; a cell without code spans (`-`) means no default key; vim's own
//!   motions and the vim command-line commands are text below the tables, not rows; any column
//!   after `Vim` (the README's `What it does`) is free text for the reader and is not tested;
//! - the settings table has the header `| Setting | Default |`, the setting's name as the first
//!   cell's code span, and a default cell that starts with the default written as in the
//!   configuration file (`"meld"`, `2`, `true`), or with `unset`; the key sections are rows of
//!   their own, `[keys.meld]` and either `[keys.vim.<mode>]` or one row per mode, with the
//!   default `empty`; no other row;
//! - the options table has the header `| Option | Meaning |`; the exit codes are a table with the
//!   header `| Exit code | Meaning |`, the code as a code span in the first cell and the meaning of
//!   D051 (`quit`, `runtime error`, `usage error`) in the second;
//! - the tmux block is the fenced block that contains `focus-events`.

use std::collections::BTreeSet;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::OnceLock;

use mend_core::config::{Config, KeySection, KeymapName, parse_config};
use mend_core::keymap::{Action, KeySequence, Keymap};

/// The README's text, read once.
fn readme() -> &'static str {
    static TEXT: OnceLock<String> = OnceLock::new();
    TEXT.get_or_init(|| {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../README.md");
        std::fs::read_to_string(&path).expect("read README.md")
    })
}

/// The lines of `text` outside fenced code blocks, with their indices.
fn prose_lines(text: &str) -> Vec<(usize, &str)> {
    let mut in_fence = false;
    let mut out = Vec::new();
    for (i, line) in text.lines().enumerate() {
        if line.trim_start().starts_with("```") {
            in_fence = !in_fence;
            continue;
        }
        if !in_fence {
            out.push((i, line));
        }
    }
    out
}

/// The `##` headings of the README as (line index, title), outside code blocks.
fn h2_headings(text: &str) -> Vec<(usize, String)> {
    prose_lines(text)
        .into_iter()
        .filter_map(|(i, l)| l.strip_prefix("## ").map(|t| (i, t.trim().to_string())))
        .collect()
}

/// The body of the `##` section titled `title` (case-insensitive), up to the next `##` heading,
/// subsections included. `None` if there is no such section.
fn section(text: &str, title: &str) -> Option<String> {
    let headings = h2_headings(text);
    let pos = headings
        .iter()
        .position(|(_, t)| t.eq_ignore_ascii_case(title))?;
    let lines: Vec<&str> = text.lines().collect();
    let start = headings[pos].0 + 1;
    let end = headings.get(pos + 1).map_or(lines.len(), |(i, _)| *i);
    Some(lines[start..end].join("\n"))
}

/// A section that must exist.
fn must_section(title: &str) -> String {
    section(readme(), title).unwrap_or_else(|| panic!("README has no `## {title}` section"))
}

/// A table of the README: its header cells and its rows of cells.
struct Table {
    header: Vec<String>,
    rows: Vec<Vec<String>>,
}

fn cells(line: &str) -> Vec<String> {
    let inner = line.trim().trim_start_matches('|').trim_end_matches('|');
    inner.split('|').map(|c| c.trim().to_string()).collect()
}

/// Every pipe table of `text` (outside code blocks).
fn tables(text: &str) -> Vec<Table> {
    let mut found = Vec::new();
    let mut current: Vec<&str> = Vec::new();
    let flush = |current: &mut Vec<&str>, found: &mut Vec<Table>| {
        if current.len() >= 2 {
            let header = cells(current[0]);
            let rows = current[2..].iter().map(|l| cells(l)).collect();
            found.push(Table { header, rows });
        }
        current.clear();
    };
    let mut last = None;
    for (i, line) in prose_lines(text) {
        let is_row = line.trim_start().starts_with('|');
        if is_row && last.is_none_or(|l| l + 1 == i) {
            current.push(line);
        } else if is_row {
            flush(&mut current, &mut found);
            current.push(line);
        } else {
            flush(&mut current, &mut found);
        }
        last = Some(i);
    }
    flush(&mut current, &mut found);
    found
}

/// The table whose header cells, lower-cased, start with `header`.
fn table_with_header(text: &str, header: &[&str]) -> Table {
    tables(text)
        .into_iter()
        .find(|t| {
            t.header.len() >= header.len()
                && header
                    .iter()
                    .zip(&t.header)
                    .all(|(want, got)| got.eq_ignore_ascii_case(want))
        })
        .unwrap_or_else(|| panic!("README has no table with the header {header:?}"))
}

/// The code spans (text between single backticks) of a cell.
fn code_spans(cell: &str) -> Vec<String> {
    cell.split('`')
        .enumerate()
        .filter(|(i, s)| i % 2 == 1 && !s.is_empty())
        .map(|(_, s)| s.to_string())
        .collect()
}

/// The rows of the README key table headed `title` (a `####` heading, case-insensitive) as
/// (action name, meld keys, vim keys).
fn readme_key_rows_of(title: &str) -> Vec<KeyRow> {
    let body = key_table_text(title);
    let table = table_with_header(&body, &["Action", "Meld", "Vim"]);
    table
        .rows
        .iter()
        .map(|row| {
            let name = code_spans(&row[0]).into_iter().next().unwrap_or_default();
            let keys = |i: usize| code_spans(row.get(i).map_or("", String::as_str)).into_iter();
            (name, keys(1).collect(), keys(2).collect())
        })
        .collect()
}

/// The prose of the README's `#### {title}` subsection (fenced blocks left out).
fn key_table_text(title: &str) -> String {
    let mut in_table_section = false;
    let mut body = String::new();
    for (_, line) in prose_lines(readme()) {
        if let Some(h) = line.strip_prefix("#### ") {
            in_table_section = h.trim().eq_ignore_ascii_case(title);
        } else if line.starts_with('#') {
            in_table_section = false;
        }
        if in_table_section {
            body.push_str(line);
            body.push('\n');
        }
    }
    assert!(!body.is_empty(), "README has no `#### {title}` heading");
    body
}

type KeyRow = (String, BTreeSet<String>, BTreeSet<String>);

/// The four key tables of the README: Review, Editing, Sidebar and History (S089 moved the five
/// history actions out of the Sidebar table into their own).
const KEY_TABLES: [&str; 4] = ["Review", "Editing", "Sidebar", "History"];

/// The five history actions (D076), the rows of the README's History table.
const HISTORY_ACTIONS: [&str; 5] = [
    "toggle-history",
    "next-commit",
    "previous-commit",
    "toggle-navigator",
    "toggle-details",
];

/// The README's key tables, all rows.
fn readme_key_rows() -> Vec<KeyRow> {
    KEY_TABLES
        .iter()
        .flat_map(|title| readme_key_rows_of(title))
        .collect()
}

/// The default keys of `action` in `keymap`, in the notation of S031, over every context of every
/// table of the keymap.
fn default_keys(keymap: KeymapName, action: Action) -> BTreeSet<String> {
    let sections: &[KeySection] = match keymap {
        KeymapName::Meld => &[KeySection::Meld],
        KeymapName::Vim => &[
            KeySection::VimNormal,
            KeySection::VimInsert,
            KeySection::VimVisual,
        ],
    };
    let map = Keymap::defaults(keymap);
    let mut keys = BTreeSet::new();
    for section in sections {
        let Some(table) = map.table(*section) else {
            continue;
        };
        for context in table.listing() {
            for binding in context.bindings {
                if binding.action == Some(action) {
                    keys.insert(binding.keys.to_string());
                }
            }
        }
    }
    keys
}

/// The actions of S033's table that belong to the key table headed `title` (AC16 of S033).
fn actions_of(title: &str) -> Vec<Action> {
    Action::all()
        .iter()
        .copied()
        .filter(|a| match title {
            "Review" => a.is_review(),
            "Editing" => a.is_editing(),
            "History" => HISTORY_ACTIONS.contains(&a.name()),
            _ => !a.is_review() && !a.is_editing() && !HISTORY_ACTIONS.contains(&a.name()),
        })
        .collect()
}

/// AC2 (D003, D036, D050, D063, D076; Q245): each of the four key tables, Review, Editing,
/// Sidebar and History, has one row per action of its kind in S033 and D076, and each row's meld
/// and vim keys equal the default tables' keys.
#[test]
fn ac2_key_tables_match_default_tables() {
    let mut problems = Vec::new();
    for title in KEY_TABLES {
        let rows = readme_key_rows_of(title);
        let actions = actions_of(title);
        assert!(!actions.is_empty(), "no {title} actions");
        for action in &actions {
            let Some((_, meld, vim)) = rows.iter().find(|(name, _, _)| name == action.name())
            else {
                problems.push(format!("{title}: no row for `{}`", action.name()));
                continue;
            };
            for (label, got, want) in [
                ("meld", meld, default_keys(KeymapName::Meld, *action)),
                ("vim", vim, default_keys(KeymapName::Vim, *action)),
            ] {
                if *got != want {
                    problems.push(format!(
                        "{title}: `{}` {label}: README {got:?}, default tables {want:?}",
                        action.name()
                    ));
                }
            }
        }
        for (i, (name, _, _)) in rows.iter().enumerate() {
            if !actions.iter().any(|a| a.name() == name) {
                problems.push(format!("{title}: row `{name}` is not a {title} action"));
            }
            if rows[..i].iter().any(|(n, _, _)| n == name) {
                problems.push(format!("{title}: row `{name}` is repeated"));
            }
        }
    }
    assert!(
        problems.is_empty(),
        "key tables differ:\n{}",
        problems.join("\n")
    );
}

/// AC2 (D036, D063): the key table writes every key in the configuration notation only: each code
/// span parses as a key sequence and prints back the same, and no `Ctrl+S` style appears.
#[test]
fn ac2_key_table_uses_configuration_notation() {
    let mut all_rows = Vec::new();
    for title in KEY_TABLES {
        let body = key_table_text(title);
        all_rows.extend(table_with_header(&body, &["Action", "Meld", "Vim"]).rows);
    }
    assert!(!all_rows.is_empty(), "the key tables have no rows");
    for row in &all_rows {
        for cell in &row[1..] {
            for span in code_spans(cell) {
                let parsed = KeySequence::parse(&span)
                    .unwrap_or_else(|e| panic!("`{span}` is not key notation: {e}"));
                assert_eq!(
                    parsed.to_string(),
                    span,
                    "`{span}` is not in canonical notation"
                );
            }
            for style in ["Ctrl+", "Alt+", "Shift+", "Option+", "Cmd+"] {
                assert!(!cell.contains(style), "cell `{cell}` uses `{style}`");
            }
        }
    }
}

/// AC15 (D063): the README's key tables use the configuration notation (`ctrl+s`,
/// `alt+shift+right`); the two example keys of the story appear in it.
#[test]
fn ac15_key_tables_show_example_notation() {
    let rows = readme_key_rows();
    let find = |action: &str| {
        rows.iter()
            .find(|(name, _, _)| name == action)
            .unwrap_or_else(|| panic!("no row for `{action}`"))
    };
    assert!(find("save").1.contains("ctrl+s"), "meld save is `ctrl+s`");
    assert!(
        find("take-change").1.contains("alt+shift+right"),
        "meld take-change is `alt+shift+right`"
    );
}

/// The settings of `design/mend.md` §9, as the configuration file names them.
const SETTINGS: [&str; 15] = [
    "keymap",
    "theme_dark",
    "theme_light",
    "theme",
    "underline_color",
    "gutter_width",
    "band_style",
    "clipboard",
    "key_symbols",
    "color",
    "indent",
    "indent_width",
    "tab_width",
    "mouse",
    "navigator_height",
];

/// The key sections' rows: `[keys.meld]`, and the vim modes either as the one generic row
/// `[keys.vim.<mode>]` or as one row per mode.
const KEY_SECTION_ROWS: [&[&str]; 2] = [
    &["[keys.meld]"],
    &[
        "[keys.vim.normal]",
        "[keys.vim.insert]",
        "[keys.vim.visual]",
    ],
];
const VIM_MODE_PLACEHOLDER: &str = "[keys.vim.<mode>]";

/// The configuration with the defaults of S032, theme lines cleared so that a parsed setting
/// compares equal to its default.
fn defaults_from(text: Option<&str>) -> Result<Config, String> {
    let mut config = parse_config(Path::new("config.toml"), text).map_err(|e| e.to_string())?;
    config.theme_dark.line = None;
    config.theme_light.line = None;
    if let Some(theme) = config.theme.as_mut() {
        theme.line = None;
    }
    Ok(config)
}

/// The default a README default cell starts with: its first code span when it starts with one,
/// else its first word (`unset`, `empty`).
fn default_value(cell: &str) -> String {
    let cell = cell.trim();
    if cell.starts_with('`') {
        return code_spans(cell).into_iter().next().unwrap_or_default();
    }
    cell.split(|c: char| !c.is_alphanumeric() && c != '_')
        .next()
        .unwrap_or_default()
        .to_string()
}

/// Whether the README's default `value` for `name` is the default of S032: the configuration
/// parser reads `name = value` into the default configuration, or `value` is `unset` for a
/// setting that has no default.
fn is_code_default(name: &str, value: &str, defaults: &Config) -> bool {
    if value == "unset" {
        return name == "theme" && defaults.theme.is_none();
    }
    defaults_from(Some(&format!("{name} = {value}"))).is_ok_and(|parsed| parsed == *defaults)
}

/// AC3 (D028, D031, D035, D037, D053, D057): every setting of §9 has a row, and its default equals
/// the default of S032; the key sections default to empty; no other row is listed.
#[test]
fn ac3_settings_table_matches_defaults() {
    let table = table_with_header(readme(), &["Setting", "Default"]);
    let defaults = defaults_from(None).expect("the defaults");
    let row_of = |name: &str| {
        table
            .rows
            .iter()
            .find(|r| code_spans(&r[0]).iter().any(|s| s == name))
    };
    let mut problems = Vec::new();
    for name in SETTINGS {
        match row_of(name) {
            None => problems.push(format!("no row for `{name}`")),
            Some(row) => {
                let value = default_value(&row[1]);
                if !is_code_default(name, &value, &defaults) {
                    problems.push(format!(
                        "`{name}`: README default `{value}` is not the code default"
                    ));
                }
            }
        }
    }
    let mut key_rows: Vec<&str> = KEY_SECTION_ROWS[0].to_vec();
    if row_of(VIM_MODE_PLACEHOLDER).is_some() {
        key_rows.push(VIM_MODE_PLACEHOLDER);
    } else {
        key_rows.extend(KEY_SECTION_ROWS[1]);
    }
    for section in &key_rows {
        match row_of(section) {
            None => problems.push(format!("no row for `{section}`")),
            Some(row) if default_value(&row[1]) != "empty" => problems.push(format!(
                "`{section}`: README default `{}`, not empty",
                row[1]
            )),
            Some(_) => {}
        }
    }
    for row in &table.rows {
        let spans = code_spans(&row[0]);
        if spans.is_empty() {
            problems.push(format!("row `{}` names no setting", row[0]));
        }
        for span in spans {
            if !SETTINGS.contains(&span.as_str()) && !key_rows.contains(&span.as_str()) {
                problems.push(format!("row `{span}` is not a setting of §9"));
            }
        }
    }
    assert!(
        problems.is_empty(),
        "settings table differs:\n{}",
        problems.join("\n")
    );
}

/// The output of `mend --help` on standard output, with exit status checked.
fn mend_help() -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_mend"))
        .arg("--help")
        .env_clear()
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .output()
        .expect("run mend --help");
    assert!(out.status.success(), "mend --help failed");
    String::from_utf8(out.stdout).expect("help is UTF-8")
}

/// AC4 (D051): the options table lists every option of the command line, and each option it
/// lists appears in the output of `mend --help`.
#[test]
fn ac4_options_table_lists_every_option_and_help_shows_each() {
    let table = table_with_header(readme(), &["Option", "Meaning"]);
    let option_text: String = table
        .rows
        .iter()
        .map(|r| r[0].as_str())
        .collect::<Vec<_>>()
        .join(" ");
    let required = [
        "--staged",
        "--cached",
        "--base",
        "--merge-base",
        "--untracked",
        "--no-index",
        "--log",
        "--keymap",
        "--band-style",
        "--clipboard",
        "--config",
        "-h",
        "--help",
        "-V",
        "--version",
    ];
    let spans: BTreeSet<String> = table
        .rows
        .iter()
        .flat_map(|r| code_spans(&r[0]))
        .flat_map(|s| {
            s.split_whitespace()
                .filter(|w| w.starts_with('-'))
                .map(|w| w.to_string())
                .collect::<Vec<_>>()
        })
        .collect();
    let missing: Vec<&str> = required
        .iter()
        .copied()
        .filter(|o| !spans.contains(*o))
        .collect();
    assert!(
        missing.is_empty(),
        "options table lacks {missing:?}; its first cells: {option_text}"
    );
    let help = mend_help();
    let help_options: BTreeSet<&str> = help
        .split_whitespace()
        .map(|w| w.trim_matches(|c| matches!(c, ',' | '[' | ']')))
        .filter(|w| w.starts_with('-'))
        .collect();
    for option in &spans {
        assert!(
            help_options.contains(option.as_str()),
            "`mend --help` does not show `{option}` as an option"
        );
    }
}

/// AC4 (D051): the README lists the exit codes `0`, `1` and `2` with their meanings.
#[test]
fn ac4_exit_codes_table_lists_0_1_2() {
    let table = table_with_header(readme(), &["Exit code", "Meaning"]);
    let codes: BTreeSet<String> = table.rows.iter().flat_map(|r| code_spans(&r[0])).collect();
    let want: BTreeSet<String> = ["0", "1", "2"].iter().map(|s| s.to_string()).collect();
    assert_eq!(codes, want, "exit codes in the README");
    for (code, meaning) in [("0", "quit"), ("1", "runtime error"), ("2", "usage error")] {
        let row = table
            .rows
            .iter()
            .find(|r| code_spans(&r[0]) == [code])
            .unwrap_or_else(|| panic!("no row of its own for exit code `{code}`"));
        let text = row.get(1).map_or(String::new(), |m| m.to_lowercase());
        assert!(
            text.contains(meaning),
            "exit code `{code}` is not described as {meaning:?}: `{text}`"
        );
    }
}

/// The lines of the fenced code block that contains `needle`, trimmed, without blank lines.
fn fenced_block_containing(text: &str, needle: &str) -> Vec<String> {
    let mut blocks: Vec<Vec<String>> = Vec::new();
    let mut open = false;
    for line in text.lines() {
        if line.trim_start().starts_with("```") {
            if !open {
                blocks.push(Vec::new());
            }
            open = !open;
        } else if open && let Some(block) = blocks.last_mut() {
            block.push(line.trim().to_string());
        }
    }
    blocks
        .into_iter()
        .find(|b| b.iter().any(|l| l.contains(needle)))
        .map(|b| b.into_iter().filter(|l| !l.is_empty()).collect())
        .unwrap_or_else(|| panic!("README has no fenced block containing `{needle}`"))
}

/// AC5 (D060): the tmux block holds exactly the three lines of D060.
#[test]
fn ac5_tmux_block_has_exactly_the_three_lines() {
    let block = fenced_block_containing(&must_section("Terminal setup"), "focus-events");
    assert_eq!(
        block,
        [
            "set -g focus-events on",
            "set -g set-clipboard on",
            "set -as terminal-features \",xterm*:RGB\"",
        ]
    );
}

/// The phrases of `phrases` that `text` lacks.
fn missing<'a>(text: &str, phrases: &[&'a str]) -> Vec<&'a str> {
    phrases
        .iter()
        .copied()
        .filter(|p| !text.contains(p))
        .collect()
}

/// AC6 (D036, D037, D049, D060): the terminal setup section states the iTerm2 clipboard setting,
/// Option as Esc+, Option-drag and Shift-drag with `mouse = false`.
#[test]
fn ac6_terminal_setup_states_iterm2_option_and_selection() {
    let section = must_section("Terminal setup");
    let absent = missing(
        &section,
        &[
            "Applications in terminal may access clipboard",
            "Option to send Esc+",
            "Option-drag",
            "Shift-drag",
            "mouse = false",
        ],
    );
    assert!(
        absent.is_empty(),
        "terminal setup lacks the phrases {absent:?}"
    );
}

/// AC6 (D060, D036, D055): the terminal setup section states the tmux fallbacks of D060: legacy
/// keys with the fallbacks of D036 and D055, and the background colour order `theme`,
/// `COLORFGBG`, dark.
#[test]
fn ac6_terminal_setup_states_tmux_fallbacks() {
    let section = must_section("Terminal setup");
    let absent = missing(
        &section,
        &[
            "ctrl+shift+l",
            "ctrl+l",
            "ctrl+shift+o",
            "ctrl+o",
            "COLORFGBG",
            "`theme`",
            "dark background",
        ],
    );
    assert!(
        absent.is_empty(),
        "terminal setup lacks the phrases {absent:?}"
    );
}

/// AC7 (D028, D031): the configuration section shows a key override example that the real
/// configuration parser and keymap accept, in the notation of S031.
#[test]
fn ac7_configuration_section_shows_valid_key_override_example() {
    let section = must_section("Configuration");
    let example = fenced_block_containing(&section, "[keys.");
    let text = example.join("\n");
    let config = parse_config(Path::new("config.toml"), Some(&text))
        .unwrap_or_else(|e| panic!("the example does not parse: {e}\n{text}"));
    assert!(
        config.key_overrides.iter().any(|o| o.action != "none"),
        "the example overrides no key:\n{text}"
    );
    Keymap::with_overrides(config.keymap, &config.key_overrides)
        .unwrap_or_else(|e| panic!("the example is not a valid override: {e}\n{text}"));
}

/// AC10 (D069): the settings table lists `band_style` with its default `"smooth"`, and the
/// options table lists `--band-style` with its two values.
#[test]
fn ac10_readme_lists_band_style_and_its_option() {
    let settings = table_with_header(readme(), &["Setting", "Default"]);
    let row = settings
        .rows
        .iter()
        .find(|r| code_spans(&r[0]).iter().any(|s| s == "band_style"))
        .expect("the settings table has a row for `band_style`");
    assert_eq!(
        default_value(&row[1]),
        "\"smooth\"",
        "its default: `{}`",
        row[1]
    );
    assert!(
        row[1..].iter().any(|cell| cell.contains("blocks")),
        "the row names the other option, `blocks`: {row:?}"
    );
    let options = table_with_header(readme(), &["Option", "Meaning"]);
    let row = options
        .rows
        .iter()
        .find(|r| code_spans(&r[0]).iter().any(|s| s.contains("--band-style")))
        .expect("the options table has a row for `--band-style`");
    let text = row.join(" ");
    assert!(
        text.contains("smooth") && text.contains("blocks"),
        "the row names both values: {row:?}"
    );
}

/// AC10 (D069): the `band_style` default the README gives is the default of the code.
#[test]
fn ac10_readme_default_of_band_style_is_the_code_default() {
    let table = table_with_header(readme(), &["Setting", "Default"]);
    let defaults = defaults_from(None).expect("the defaults");
    let row = table
        .rows
        .iter()
        .find(|r| code_spans(&r[0]).iter().any(|s| s == "band_style"))
        .expect("the settings table has a row for `band_style`");
    assert!(is_code_default(
        "band_style",
        &default_value(&row[1]),
        &defaults
    ));
}

/// AC12 (D070): the settings table lists `key_symbols` with its default `"auto"` and names the
/// other two values, `mac` and `plain`.
#[test]
fn ac12_readme_lists_key_symbols_with_its_default() {
    let settings = table_with_header(readme(), &["Setting", "Default"]);
    let row = settings
        .rows
        .iter()
        .find(|r| code_spans(&r[0]).iter().any(|s| s == "key_symbols"))
        .expect("the settings table has a row for `key_symbols`");
    assert_eq!(
        default_value(&row[1]),
        "\"auto\"",
        "its default: `{}`",
        row[1]
    );
    assert!(
        row[1..]
            .iter()
            .any(|cell| cell.contains("mac") && cell.contains("plain")),
        "the row names the other values, `mac` and `plain`: {row:?}"
    );
}

/// AC12 (D070): the `key_symbols` default the README gives is the default of the code.
#[test]
fn ac12_readme_default_of_key_symbols_is_the_code_default() {
    let table = table_with_header(readme(), &["Setting", "Default"]);
    let defaults = defaults_from(None).expect("the defaults");
    let row = table
        .rows
        .iter()
        .find(|r| code_spans(&r[0]).iter().any(|s| s == "key_symbols"))
        .expect("the settings table has a row for `key_symbols`");
    assert!(is_code_default(
        "key_symbols",
        &default_value(&row[1]),
        &defaults
    ));
}

/// AC2 (D076; Q300): the README has a `History` key table of exactly the five history actions,
/// and the Sidebar table no longer lists them.
#[test]
fn ac2_history_table_holds_the_five_actions_and_sidebar_table_none_of_them() {
    let history: Vec<String> = readme_key_rows_of("History")
        .into_iter()
        .map(|(name, _, _)| name)
        .collect();
    assert_eq!(
        history, HISTORY_ACTIONS,
        "the History table's rows, in order"
    );
    let sidebar: Vec<String> = readme_key_rows_of("Sidebar")
        .into_iter()
        .map(|(name, _, _)| name)
        .collect();
    for action in HISTORY_ACTIONS {
        assert!(
            !sidebar.iter().any(|n| n == action),
            "the Sidebar table still lists `{action}`"
        );
    }
}

/// AC2 (D076): the options table lists `--log [<rev-range>]` (that `mend --help` shows it is
/// AC4's test).
#[test]
fn ac2_options_table_lists_log_with_its_range() {
    let table = table_with_header(readme(), &["Option", "Meaning"]);
    let row = table
        .rows
        .iter()
        .find(|r| code_spans(&r[0]).iter().any(|s| s.starts_with("--log")))
        .expect("the options table has a row for `--log`");
    assert!(
        code_spans(&row[0])
            .iter()
            .any(|s| s == "--log [<rev-range>]"),
        "the option is written `--log [<rev-range>]`: {row:?}"
    );
}

/// AC2 (D076): the settings table lists `navigator_height` with the default of the code, 33, and
/// the range the configuration parser accepts (20 to 80) in the row.
#[test]
fn ac2_settings_table_lists_navigator_height_with_its_default() {
    let table = table_with_header(readme(), &["Setting", "Default"]);
    let row = table
        .rows
        .iter()
        .find(|r| code_spans(&r[0]).iter().any(|s| s == "navigator_height"))
        .expect("the settings table has a row for `navigator_height`");
    let defaults = defaults_from(None).expect("the defaults");
    assert_eq!(defaults.navigator_height, 33, "the code default");
    assert_eq!(default_value(&row[1]), "33", "its default: `{}`", row[1]);
    assert!(
        is_code_default("navigator_height", &default_value(&row[1]), &defaults),
        "the README default is the code default"
    );
    let accepted: Vec<u8> = (0..=u8::MAX)
        .filter(|n| defaults_from(Some(&format!("navigator_height = {n}"))).is_ok())
        .collect();
    let (Some(low), Some(high)) = (accepted.first(), accepted.last()) else {
        panic!("the parser accepts some `navigator_height`");
    };
    let text = row.join(" ");
    assert!(
        text.contains(&format!("{low} to {high}")),
        "the row gives the range {low} to {high}: {row:?}"
    );
}

/// S093 AC7 (D077): the Installation section holds the `curl` command of D077 in a fenced
/// block, broken after `curl -fsSL \` with its URL on a continuation line (each line within 80
/// columns), and a link to `BUILD.md`.
#[test]
fn ac7_installation_section_holds_curl_command_and_build_md_link() {
    let installation = must_section("Installation");
    let block = fenced_block_containing(&installation, "curl");
    assert!(
        block.iter().all(|line| line.chars().count() <= 80),
        "{block:?}"
    );
    // The helper trims each line, so the continuation is a backslash and a line break.
    let command = block.join("\n").replace(" \\\n", " ");
    assert_eq!(
        [command],
        [concat!(
            "/bin/sh -c \"$(curl -fsSL ",
            "https://raw.githubusercontent.com/adn770/mend/main/scripts/build.sh)\""
        )]
    );
    assert!(
        installation.contains("](BUILD.md)"),
        "the Installation section does not link to BUILD.md: `{installation}`"
    );
}
