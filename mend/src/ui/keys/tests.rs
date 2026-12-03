//! S043 and S067 tests: the keys overlay (D050, D055, D063, D070).
//!
//! The overlay is drawn into plain buffers. Where the story leaves the look open (the border, the
//! padding inside the box, how far a page or a wheel step scrolls) the tests assert only what the
//! story states: where text lies, in what order, and that a step moves the list.
//!
//! S067 groups the actions by topic, one line per action, and flows the topics into columns. The
//! expected keys and labels of the plain notation come from S033's live tables; the literal ones
//! (`alt+down, ctrl+d`, `next change`, `ctrl+w l`, the Mac strings) were checked against a dump of
//! those tables made with the real code and against D050, D055, D063 and D070. Where the story and
//! D070 leave a detail open, a test pins only what they state:
//!
//! - the order of the actions inside a topic is that of S033's action table (AC4), which is not
//!   always the order of D070's prose list (Files, Find, Editing);
//! - `clear selection` and `delete line` are in no topic of D070's table, so the tests only
//!   require them to be listed once;
//! - the space before `(sidebar)` and the blank lines between two topics of one column are not
//!   pinned;
//! - prompt answers and find-bar keys have no action, so the tests check which keys carry each
//!   fixed label, not how many lines hold them.

use crossterm::event::{
    KeyCode as CtKey, KeyEvent as CtEvent, KeyModifiers as CtMods, MouseButton, MouseEventKind,
};
use mend_core::config::{KeyOverride, KeySection, KeymapName};
use mend_core::keymap::{Action, Context, KeyNotation, KeySequence, Keymap};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

use super::{KeysOverlay, Outcome, Row, Section};
use crate::ui::text::text_width;

/// A screen whose box is 54 columns wide at most: one column of topics only, and tall enough
/// (180 lines) for the whole list.
fn column() -> Rect {
    Rect::new(0, 0, 60, 200)
}

/// A wide screen whose box holds the whole list in several columns.
fn wide() -> Rect {
    Rect::new(0, 0, 200, 50)
}

/// A screen whose box is one column and far shorter than the list.
fn short() -> Rect {
    Rect::new(0, 0, 60, 16)
}

fn section_of(name: KeymapName) -> KeySection {
    match name {
        KeymapName::Meld => KeySection::Meld,
        KeymapName::Vim => KeySection::VimNormal,
    }
}

fn ov(section: KeySection, keys: &str, action: &str) -> KeyOverride {
    KeyOverride {
        section,
        keys: KeySequence::parse(keys).unwrap(),
        action: action.to_string(),
        line: 1,
    }
}

fn keymap(name: KeymapName, overrides: &[KeyOverride]) -> Keymap {
    Keymap::with_overrides(name, overrides).unwrap()
}

fn overlay_in(
    name: KeymapName,
    overrides: &[KeyOverride],
    kitty: bool,
    notation: KeyNotation,
) -> KeysOverlay {
    KeysOverlay::new(&keymap(name, overrides), name, kitty, notation)
}

/// An overlay in the configuration notation.
fn overlay_with(name: KeymapName, overrides: &[KeyOverride], kitty: bool) -> KeysOverlay {
    overlay_in(name, overrides, kitty, KeyNotation::Plain)
}

fn overlay(name: KeymapName) -> KeysOverlay {
    overlay_with(name, &[], false)
}

/// An overlay with Mac symbols.
fn mac(name: KeymapName) -> KeysOverlay {
    overlay_in(name, &[], false, KeyNotation::Mac)
}

fn draw(overlay: &KeysOverlay, screen: Rect) -> Buffer {
    let mut buf = Buffer::empty(screen);
    overlay.render(screen, &mut buf);
    buf
}

fn ctrl(c: char) -> CtEvent {
    CtEvent::new(CtKey::Char(c), CtMods::CONTROL)
}

fn plain(code: CtKey) -> CtEvent {
    CtEvent::new(code, CtMods::NONE)
}

fn ch(c: char) -> CtEvent {
    plain(CtKey::Char(c))
}

fn is_edge(c: char) -> bool {
    c == ' ' || "│┃|─━┌┐└┘╭╮╰╯".contains(c)
}

/// The characters of screen row `y`, one per column (every character the overlay draws is one
/// column wide, which `mac_symbols_are_one_column_wide` checks).
fn row_chars(buf: &Buffer, y: u16) -> Vec<char> {
    let area = buf.area;
    if y < area.y || y >= area.bottom() {
        return Vec::new();
    }
    (area.x..area.x + area.width)
        .map(|x| buf[(x, y)].symbol().chars().next().unwrap_or(' '))
        .collect()
}

/// The text of each screen row with the blanks and box-drawing characters at its ends removed,
/// as (row, first column, text). Rows with nothing else are left out.
fn lines(buf: &Buffer) -> Vec<(u16, usize, String)> {
    let area = buf.area;
    let mut out = Vec::new();
    for y in area.y..area.y + area.height {
        let row: String = row_chars(buf, y).into_iter().collect();
        let left = usize::from(area.x) + row.chars().take_while(|c| is_edge(*c)).count();
        let text = row.trim_matches(is_edge);
        if !text.is_empty() {
            out.push((y, left, text.to_string()));
        }
    }
    out
}

/// Where a row of keys and label is drawn when the list has one column: (row, column of the
/// keys, column of the label). The line must be the keys, blanks, then the label and nothing
/// else.
fn find_row(buf: &Buffer, keys: &str, label: &str) -> Option<(u16, usize, usize)> {
    lines(buf).into_iter().find_map(|(y, left, text)| {
        let middle = text.strip_prefix(keys)?.strip_suffix(label)?;
        if middle.is_empty() || !middle.chars().all(|c| c == ' ') {
            return None;
        }
        Some((y, left, left + text.chars().count() - label.chars().count()))
    })
}

/// Whether the screen row `y` holds `text` starting at column `x`.
fn text_at(buf: &Buffer, x: usize, y: u16, text: &str) -> bool {
    let chars = row_chars(buf, y);
    let want: Vec<char> = text.chars().collect();
    chars.get(x..x + want.len()) == Some(&want[..])
}

/// Whether the line at (`x`, `y`) holds `keys`, then at least two blanks, then `label`: the
/// label's place depends on the widest keys of the column (AC5), so the gap is not fixed.
fn entry_at(buf: &Buffer, x: usize, y: u16, keys: &str, label: &str) -> bool {
    let chars = row_chars(buf, y);
    let rest: String = chars.get(x..).unwrap_or_default().iter().collect();
    let Some(after) = rest.strip_prefix(keys) else {
        return false;
    };
    let gap = after.len() - after.trim_start_matches(' ').len();
    gap >= 2 && after.trim_start_matches(' ').starts_with(label)
}

/// The headings of the overlay's topics drawn on the screen, as (title, column, row). A heading
/// stands at the start of a text (after a blank or the border) and is followed by a blank or the
/// border; of two titles that both match at one place the longer one is the heading (`Find bar`
/// against `Find`).
fn headings(o: &KeysOverlay, buf: &Buffer) -> Vec<(&'static str, usize, u16)> {
    let area = buf.area;
    let mut out = Vec::new();
    for y in area.y..area.y + area.height {
        let chars = row_chars(buf, y);
        for x in 0..chars.len() {
            let here: Vec<&'static str> = o
                .sections()
                .iter()
                .map(|s| s.title)
                .filter(|t| text_at(buf, x, y, t))
                .filter(|t| {
                    let n = t.chars().count();
                    let before = x.checked_sub(1).map(|b| chars[b]);
                    let after = chars.get(x + n).copied();
                    before.is_none_or(is_edge) && after.is_none_or(is_edge)
                })
                .collect();
            if let Some(title) = here.iter().max_by_key(|t| t.chars().count()) {
                out.push((*title, x, y));
            }
        }
    }
    out
}

fn find_heading(o: &KeysOverlay, buf: &Buffer, title: &str) -> Option<(usize, u16)> {
    headings(o, buf)
        .into_iter()
        .find(|(t, _, _)| *t == title)
        .map(|(_, x, y)| (x, y))
}

fn titles(overlay: &KeysOverlay) -> Vec<&'static str> {
    overlay.sections().iter().map(|s| s.title).collect()
}

fn section<'a>(overlay: &'a KeysOverlay, title: &str) -> &'a Section {
    overlay
        .sections()
        .iter()
        .find(|s| s.title == title)
        .unwrap_or_else(|| panic!("no topic {title}; the topics are {:?}", titles(overlay)))
}

fn rows_of<'a>(overlay: &'a KeysOverlay, title: &str) -> &'a [Row] {
    &section(overlay, title).rows
}

/// The keys the overlay shows for the action `label` under `title`.
fn keys_of(overlay: &KeysOverlay, title: &str, label: &str) -> String {
    let rows: Vec<&Row> = rows_of(overlay, title)
        .iter()
        .filter(|r| r.label == label)
        .collect();
    assert_eq!(rows.len(), 1, "{title}: {label:?} is listed once: {rows:?}");
    rows[0].keys.clone()
}

fn all_rows(overlay: &KeysOverlay) -> Vec<(&'static str, &Row)> {
    overlay
        .sections()
        .iter()
        .flat_map(|s| s.rows.iter().map(|r| (s.title, r)))
        .collect()
}

fn has_keys_anywhere(overlay: &KeysOverlay, keys: &str) -> bool {
    all_rows(overlay)
        .iter()
        .any(|(_, r)| r.keys.split(", ").any(|k| k == keys))
}

/// Without any blank, so that the space before `(sidebar)` is left open.
fn squeezed(text: &str) -> String {
    text.chars().filter(|c| *c != ' ').collect()
}

// ---- the topics, from D070's table ----

/// The topic of D070's table that lists `action`; `None` for the two actions the table does not
/// name (`clear-selection`, `delete-line`).
fn topic_of(action: Action) -> Option<&'static str> {
    let name = action.name();
    Some(match name {
        "next-change" | "previous-change" | "next-file" | "previous-file" | "take-change"
        | "put-change" => "Changes",
        "next-conflict" | "previous-conflict" | "take-both" | "cycle-conflict-side" => "Conflicts",
        "save" | "save-all" | "refresh" | "restore-file" | "discard-recovery" => "Files",
        "find" | "find-next" | "find-previous" | "go-to-line" | "filter-files" => "Find",
        "undo" | "redo" => "Undo",
        "focus-left" | "focus-right" | "focus-next" | "focus-previous" | "toggle-sidebar"
        | "show-keys" => "View",
        "toggle-history" | "next-commit" | "previous-commit" | "toggle-navigator"
        | "toggle-details" => "History",
        "copy" | "cut" | "paste" | "delete-before" | "delete-after" | "delete-word-before"
        | "indent" | "unindent" | "new-line" => "Editing",
        "open-file" | "close-sidebar" => "Sidebar list",
        "quit" | "quit-discard" => "Quit",
        _ if name.starts_with("move-") => "Cursor",
        _ if name.starts_with("select-") => "Selection",
        _ if name.starts_with("sidebar-") => "Sidebar list",
        _ => return None,
    })
}

/// The actions of D070's topics that are not in any topic of its table.
const UNPLACED: [&str; 2] = ["clear selection", "delete line"];

/// The topics of the meld keymap, in order.
const MELD_TOPICS: [&str; 14] = [
    "Changes",
    "Conflicts",
    "Files",
    "Find",
    "Undo",
    "View",
    "History",
    "Cursor",
    "Selection",
    "Editing",
    "Sidebar list",
    "Prompts",
    "Find bar",
    "Quit",
];

/// The topics of the vim keymap, in order.
const VIM_TOPICS: [&str; 12] = [
    "Changes",
    "Conflicts",
    "Files",
    "Find",
    "Undo",
    "View",
    "History",
    "Sidebar list",
    "Prompts",
    "Find bar",
    "Command line",
    "Quit",
];

/// How the live table writes the keys of `action` in the configuration notation, in table order:
/// every binding of every context, then the vim commands that run the action alone; each key
/// once, and `(sidebar)` after a key bound only in the sidebar when the action has another key.
fn expected_keys(km: &Keymap, name: KeymapName, action: Action, kitty: bool) -> Option<String> {
    let mut keys: Vec<(String, bool)> = Vec::new();
    let mut add = |key: String, in_sidebar: bool| match keys.iter_mut().find(|(k, _)| *k == key) {
        Some(entry) => entry.1 &= in_sidebar,
        None => keys.push((key, in_sidebar)),
    };
    for listing in km.table(section_of(name)).unwrap().listing() {
        for b in &listing.bindings {
            if b.action == Some(action) && (kitty || !b.kitty_only) {
                add(b.keys.to_string(), listing.context == Context::Sidebar);
            }
        }
        for c in &listing.commands {
            if c.actions == [action] {
                add(c.name.clone(), false);
            }
        }
    }
    if keys.is_empty() {
        return None;
    }
    let others = keys.iter().any(|(_, sidebar)| !sidebar);
    Some(
        keys.iter()
            .map(|(k, sidebar)| {
                if *sidebar && others {
                    format!("{k} (sidebar)")
                } else {
                    k.clone()
                }
            })
            .collect::<Vec<_>>()
            .join(", "),
    )
}

/// The rows the live table gives a topic of actions, as (keys, label), in the order of S033's
/// action table.
fn expected_topic(
    km: &Keymap,
    name: KeymapName,
    kitty: bool,
    title: &str,
) -> Vec<(String, &'static str)> {
    Action::all()
        .iter()
        .copied()
        .filter(|&a| topic_of(a) == Some(title))
        .filter_map(|a| expected_keys(km, name, a, kitty).map(|k| (k, a.label())))
        .collect()
}

fn got_topic(o: &KeysOverlay, title: &str) -> Vec<(String, String)> {
    rows_of(o, title)
        .iter()
        .filter(|r| !UNPLACED.contains(&r.label.as_str()))
        .map(|r| (r.keys.clone(), r.label.clone()))
        .collect()
}

/// The symbols of the Mac notation (D070 as D071 left it: the keys a MacBook types with `fn`
/// are written with `fn` and an arrow or `⌫`, so they add no symbol of their own).
const MAC_SYMBOLS: &str = "⌃⌥⇧↑↓←→⎋↩⌫⇥";

/// The characters D070 wrote for the keys a MacBook lacks; with D071 none is drawn.
const GONE: &str = "↖↘⇞⇟⌦";

#[test]
fn mac_symbols_are_one_column_wide() {
    // The tests read the screen one character per column.
    for c in MAC_SYMBOLS.chars() {
        assert_eq!(text_width(&c.to_string()), 1, "{c}");
    }
}

// ---- AC1: the box and the columns ----

/// The checks of AC1 on the topics drawn in `buf`: each topic stands whole in one column, the
/// topics flow top to bottom and then left to right in their order, the labels of a column are
/// aligned, and each column is as wide as its widest line, a blank column apart from the next.
fn check_columns(o: &KeysOverlay, buf: &Buffer) -> usize {
    let found = headings(o, buf);
    let mut placed = Vec::new();
    for s in o.sections() {
        let at: Vec<_> = found.iter().filter(|(t, _, _)| *t == s.title).collect();
        assert_eq!(at.len(), 1, "heading {} is drawn once: {found:?}", s.title);
        placed.push((at[0].1, at[0].2, s));
    }
    // The order of the flow: down a column, then the next column to its right.
    let mut flow = placed.clone();
    flow.sort_by_key(|&(x, y, _)| (x, y));
    let order: Vec<&str> = flow.iter().map(|(_, _, s)| s.title).collect();
    assert_eq!(
        order,
        titles(o),
        "the topics flow top to bottom, then left to right"
    );
    let mut columns: Vec<usize> = placed.iter().map(|&(x, _, _)| x).collect();
    columns.sort_unstable();
    columns.dedup();
    let mut widths = Vec::new();
    for &x in &columns {
        let topics: Vec<_> = placed.iter().filter(|&&(cx, _, _)| cx == x).collect();
        let keys_width = topics
            .iter()
            .flat_map(|(_, _, s)| &s.rows)
            .map(|r| text_width(&r.keys))
            .max()
            .unwrap_or(0);
        let label_width = topics
            .iter()
            .flat_map(|(_, _, s)| &s.rows)
            .map(|r| text_width(&r.label))
            .max()
            .unwrap_or(0);
        let heading_width = topics
            .iter()
            .map(|(_, _, s)| text_width(s.title))
            .max()
            .unwrap_or(0);
        widths.push((keys_width + 2 + label_width).max(heading_width));
        for &&(_, y, s) in &topics {
            for (i, row) in s.rows.iter().enumerate() {
                let line = y + 1 + u16::try_from(i).unwrap();
                assert!(
                    text_at(buf, x, line, &row.keys),
                    "{}: row {row:?} stands right under its heading, in the topic's column",
                    s.title
                );
                assert!(
                    text_at(buf, x + keys_width + 2, line, &row.label),
                    "{}: the label of {row:?} is aligned in column {x}",
                    s.title
                );
            }
        }
    }
    for (i, pair) in columns.windows(2).enumerate() {
        assert_eq!(
            pair[1],
            pair[0] + widths[i] + 1,
            "column {} is as wide as its widest line, with one blank column after it",
            pair[0]
        );
    }
    columns.len()
}

// AC1
#[test]
fn ac1_topics_flow_into_columns_on_a_wide_screen() {
    for (name, notation) in [
        (KeymapName::Meld, KeyNotation::Plain),
        (KeymapName::Meld, KeyNotation::Mac),
        (KeymapName::Vim, KeyNotation::Plain),
        (KeymapName::Vim, KeyNotation::Mac),
    ] {
        let o = overlay_in(name, &[], false, notation);
        let buf = draw(&o, wide());
        let n = check_columns(&o, &buf);
        assert!(n >= 2, "{name:?} {notation:?}: {n} column on 200 columns");
    }
}

// AC1
#[test]
fn ac1_the_whole_list_shows_in_columns_without_scrolling() {
    // Three columns of the meld list in the configuration notation take about 140 columns, so
    // on 200 the whole list is shown without scrolling.
    let o = overlay(KeymapName::Meld);
    let buf = draw(&o, wide());
    for s in o.sections() {
        let last = s.rows.last().unwrap();
        let (x, y) = find_heading(&o, &buf, s.title).unwrap();
        let line = y + u16::try_from(s.rows.len()).unwrap();
        assert!(text_at(&buf, x, line, &last.keys), "{}", s.title);
    }
}

// AC1
#[test]
fn ac1_the_changes_topic_starts_the_first_column() {
    let o = mac(KeymapName::Meld);
    let buf = draw(&o, wide());
    let (x, y) = find_heading(&o, &buf, "Changes").unwrap();
    let others: Vec<_> = headings(&o, &buf);
    assert!(
        others.iter().all(|&(_, hx, hy)| (hx, hy) >= (x, y)),
        "no heading before Changes: {others:?}"
    );
    // The scenario of the story: the first line of Changes.
    assert!(entry_at(&buf, x, y + 1, "⌥↓, ⌃D", "next change"));
}

// AC1
#[test]
fn ac1_the_box_is_centred_and_at_most_90_percent() {
    for name in [KeymapName::Meld, KeymapName::Vim] {
        let o = overlay(name);
        for screen in [
            Rect::new(0, 0, 100, 40),
            Rect::new(0, 0, 200, 200),
            wide(),
            Rect::new(0, 0, 60, 20),
            Rect::new(0, 0, 41, 9),
            Rect::new(7, 5, 100, 40),
            Rect::new(30, 12, 61, 21),
        ] {
            let f = o.frame(screen);
            assert!(f.width > 0 && f.height > 0, "{screen:?}: empty box");
            assert!(
                u32::from(f.width) * 10 <= u32::from(screen.width) * 9,
                "{screen:?} {f:?}"
            );
            assert!(
                u32::from(f.height) * 10 <= u32::from(screen.height) * 9,
                "{screen:?} {f:?}"
            );
            let left = i32::from(f.x - screen.x);
            let right = i32::from(screen.right() - f.right());
            let above = i32::from(f.y - screen.y);
            let below = i32::from(screen.bottom() - f.bottom());
            assert!((left - right).abs() <= 1, "{screen:?} {f:?}");
            assert!((above - below).abs() <= 1, "{screen:?} {f:?}");
        }
    }
}

// AC1
#[test]
fn ac1_the_box_takes_the_whole_90_percent_when_the_list_needs_it() {
    for name in [KeymapName::Meld, KeymapName::Vim] {
        let o = overlay(name);
        // One column of about 100 lines against a box of 18 lines.
        let f = o.frame(Rect::new(0, 0, 60, 20));
        assert_eq!(f.height, 18, "{name:?}");
        // Lines wider than 90% of 41 columns.
        let f = o.frame(Rect::new(0, 0, 41, 20));
        assert_eq!(f.width, 36, "{name:?}");
    }
}

// AC1
#[test]
fn ac1_nothing_is_drawn_outside_the_box() {
    for name in [KeymapName::Meld, KeymapName::Vim] {
        let o = overlay(name);
        for screen in [
            Rect::new(0, 0, 100, 40),
            short(),
            wide(),
            column(),
            Rect::new(9, 4, 100, 30),
        ] {
            let f = o.frame(screen);
            let buf = draw(&o, screen);
            for y in screen.y..screen.bottom() {
                for x in screen.x..screen.right() {
                    let inside = x >= f.x && x < f.right() && y >= f.y && y < f.bottom();
                    assert!(
                        inside || buf[(x, y)].symbol() == " ",
                        "{name:?} {screen:?}: {:?} at ({x}, {y}) outside {f:?}",
                        buf[(x, y)].symbol()
                    );
                }
            }
        }
    }
}

// AC1
#[test]
fn ac1_a_60_by_20_terminal_shows_one_column() {
    let screen = Rect::new(0, 0, 60, 20);
    for name in [KeymapName::Meld, KeymapName::Vim] {
        for notation in [KeyNotation::Plain, KeyNotation::Mac] {
            let o = overlay_in(name, &[], false, notation);
            let buf = draw(&o, screen);
            let found = headings(&o, &buf);
            assert!(
                found.iter().any(|(t, _, _)| *t == "Changes"),
                "{name:?} {notation:?}: the first topic is drawn: {found:?}"
            );
            let x = found[0].1;
            assert!(
                found.iter().all(|&(_, hx, _)| hx == x),
                "{name:?} {notation:?}: one column: {found:?}"
            );
            // The list is longer than the box.
            let mut o = o;
            o.key(plain(CtKey::PageDown), screen);
            assert!(o.scroll() > 0, "{name:?} {notation:?}: the list scrolls");
        }
    }
}

// AC1
#[test]
fn ac1_a_narrow_box_never_splits_a_topic() {
    // On a screen of 100 columns the columns that fit may be one or two; whichever, the
    // topics stand whole under their headings.
    for name in [KeymapName::Meld, KeymapName::Vim] {
        let o = overlay(name);
        let screen = Rect::new(0, 0, 100, 200);
        let buf = draw(&o, screen);
        let topics: &[&str] = match name {
            KeymapName::Meld => &MELD_TOPICS,
            KeymapName::Vim => &VIM_TOPICS,
        };
        assert_eq!(titles(&o), topics);
        check_columns(&o, &buf);
    }
}

// ---- AC3: the topics ----

// AC3
#[test]
fn ac3_the_meld_topics_are_in_order() {
    assert_eq!(titles(&overlay(KeymapName::Meld)), MELD_TOPICS);
}

// AC3
#[test]
fn ac3_the_vim_topics_are_in_order_without_cursor_selection_and_editing() {
    let vim = overlay(KeymapName::Vim);
    assert_eq!(titles(&vim), VIM_TOPICS);
    for absent in ["Cursor", "Selection", "Editing"] {
        assert!(!titles(&vim).contains(&absent), "{absent} in vim");
    }
}

// AC3
#[test]
fn ac3_a_heading_is_the_name_of_its_topic() {
    for name in [KeymapName::Meld, KeymapName::Vim] {
        let o = overlay(name);
        let buf = draw(&o, wide());
        for title in titles(&o) {
            assert!(
                find_heading(&o, &buf, title).is_some(),
                "{name:?}: heading {title} is not drawn"
            );
        }
        // No heading of the old contexts.
        for old in ["Comparison", "Sidebar"] {
            assert!(!titles(&o).contains(&old), "{name:?}: old section {old}");
        }
    }
}

/// A topic and the labels of its lines.
type TopicLabels<'a> = (&'a str, &'a [&'a str]);

// AC3
#[test]
fn ac3_each_topic_holds_the_actions_of_d070s_table() {
    let cases: [(KeymapName, &[TopicLabels]); 2] = [
        (
            KeymapName::Meld,
            &[
                (
                    "Changes",
                    &[
                        "next change",
                        "previous change",
                        "next file",
                        "previous file",
                        "take change from the left",
                        "put change to the right",
                    ],
                ),
                (
                    "Conflicts",
                    &[
                        "next conflict",
                        "previous conflict",
                        "take both sides",
                        "cycle conflict side",
                    ],
                ),
                (
                    "Files",
                    &[
                        "restore deleted file",
                        "discard recovery copy",
                        "save",
                        "save all",
                        "refresh",
                    ],
                ),
                (
                    "Find",
                    &[
                        "filter files",
                        "find",
                        "next match",
                        "previous match",
                        "go to line",
                    ],
                ),
                ("Undo", &["undo", "redo"]),
                (
                    "View",
                    &[
                        "focus the next region",
                        "focus the previous region",
                        "show or hide the sidebar",
                        "show keys",
                    ],
                ),
                (
                    "Cursor",
                    &[
                        "cursor up",
                        "cursor down",
                        "cursor left",
                        "cursor right",
                        "word left",
                        "word right",
                        "line start",
                        "line end",
                        "file start",
                        "file end",
                        "page up",
                        "page down",
                    ],
                ),
                (
                    "Selection",
                    &[
                        "select up",
                        "select down",
                        "select left",
                        "select right",
                        "select word left",
                        "select word right",
                        "select to line start",
                        "select to line end",
                        "select to file start",
                        "select to file end",
                        "select page up",
                        "select page down",
                        "select all",
                    ],
                ),
                (
                    "Editing",
                    &[
                        "copy",
                        "cut",
                        "paste",
                        "delete before cursor",
                        "delete after cursor",
                        "delete word before cursor",
                        "new line",
                        "indent",
                        "un-indent",
                    ],
                ),
                (
                    "Sidebar list",
                    &[
                        "select previous file",
                        "select next file",
                        "select first file",
                        "select last file",
                        "open file",
                        "close floating sidebar",
                    ],
                ),
                ("Quit", &["quit"]),
            ],
        ),
        (
            KeymapName::Vim,
            &[
                (
                    "Changes",
                    &[
                        "next change",
                        "previous change",
                        "next file",
                        "previous file",
                        "take change from the left",
                        "put change to the right",
                    ],
                ),
                (
                    "Conflicts",
                    &[
                        "next conflict",
                        "previous conflict",
                        "take both sides",
                        "cycle conflict side",
                    ],
                ),
                (
                    "Files",
                    &[
                        "restore deleted file",
                        "discard recovery copy",
                        "save",
                        "save all",
                        "refresh",
                    ],
                ),
                (
                    "Find",
                    &[
                        "filter files",
                        "find",
                        "next match",
                        "previous match",
                        "go to line",
                    ],
                ),
                ("Undo", &["undo", "redo"]),
                (
                    "View",
                    &[
                        "focus the region on the left",
                        "focus the region on the right",
                        "focus the next region",
                        "focus the previous region",
                        "show or hide the sidebar",
                        "show keys",
                    ],
                ),
                (
                    "Sidebar list",
                    &[
                        "select previous file",
                        "select next file",
                        "select first file",
                        "select last file",
                        "open file",
                        "close floating sidebar",
                    ],
                ),
                ("Quit", &["quit", "quit discarding edits"]),
            ],
        ),
    ];
    for (name, topics) in cases {
        let o = overlay(name);
        for (title, labels) in topics {
            let got: Vec<&str> = rows_of(&o, title)
                .iter()
                .map(|r| r.label.as_str())
                .filter(|l| !UNPLACED.contains(l))
                .collect();
            assert_eq!(&got, labels, "{name:?}: {title}");
        }
    }
}

// AC3
#[test]
fn ac3_a_topic_whose_bindings_are_all_removed_is_left_out() {
    let o = overlay_with(
        KeymapName::Meld,
        &[ov(KeySection::Meld, "ctrl+q", "none")],
        false,
    );
    assert!(!titles(&o).contains(&"Quit"), "{:?}", titles(&o));
    assert!(titles(&o).contains(&"Undo"));
    let o = overlay_with(
        KeymapName::Meld,
        &[
            ov(KeySection::Meld, "ctrl+z", "none"),
            ov(KeySection::Meld, "ctrl+shift+z", "none"),
            ov(KeySection::Meld, "ctrl+y", "none"),
        ],
        false,
    );
    assert!(!titles(&o).contains(&"Undo"), "{:?}", titles(&o));
    assert!(titles(&o).contains(&"Quit"));
}

// ---- AC4: every action once, with all its keys ----

// AC4
#[test]
fn ac4_every_topic_lists_the_live_tables_actions_in_the_order_of_the_action_table() {
    for name in [KeymapName::Meld, KeymapName::Vim] {
        let km = keymap(name, &[]);
        let o = KeysOverlay::new(&km, name, true, KeyNotation::Plain);
        for title in titles(&o) {
            if ["Prompts", "Find bar", "Command line"].contains(&title) {
                continue;
            }
            let want: Vec<(String, String)> = expected_topic(&km, name, true, title)
                .into_iter()
                .map(|(k, l)| (k, l.to_string()))
                .collect();
            let got: Vec<(String, String)> = got_topic(&o, title)
                .into_iter()
                .map(|(k, l)| (squeezed(&k), l))
                .collect();
            let want: Vec<(String, String)> =
                want.into_iter().map(|(k, l)| (squeezed(&k), l)).collect();
            assert_eq!(got, want, "{name:?}: {title}");
        }
    }
}

// AC4
#[test]
fn ac4_every_bound_action_is_listed_exactly_once() {
    for name in [KeymapName::Meld, KeymapName::Vim] {
        let km = keymap(name, &[]);
        let o = KeysOverlay::new(&km, name, true, KeyNotation::Plain);
        let action_topics = [
            "Changes",
            "Conflicts",
            "Files",
            "Find",
            "Undo",
            "View",
            "History",
            "Cursor",
            "Selection",
            "Editing",
            "Sidebar list",
            "Quit",
        ];
        let listed: Vec<&str> = o
            .sections()
            .iter()
            .filter(|s| action_topics.contains(&s.title))
            .flat_map(|s| s.rows.iter().map(|r| r.label.as_str()))
            .collect();
        let mut bound = 0;
        for &action in Action::all() {
            if expected_keys(&km, name, action, true).is_none() {
                continue;
            }
            bound += 1;
            let n = listed.iter().filter(|l| **l == action.label()).count();
            assert_eq!(
                n,
                1,
                "{name:?}: {} is listed once, not {n} times",
                action.name()
            );
        }
        assert_eq!(
            listed.len(),
            bound,
            "{name:?}: one line per bound action: {listed:?}"
        );
    }
}

// AC4
#[test]
fn ac4_a_vim_command_that_runs_one_action_is_among_its_keys() {
    let o = overlay(KeymapName::Vim);
    let cases = [
        ("Files", "save", ":w"),
        ("Files", "save all", ":wa"),
        ("Files", "refresh", ":e"),
        ("Quit", "quit", ":q, :qa"),
        ("Quit", "quit discarding edits", ":q!, :qa!"),
        ("Find", "go to line", ":<n>"),
        ("View", "show keys", "?, :help"),
    ];
    for (title, label, keys) in cases {
        assert_eq!(keys_of(&o, title, label), keys, "{title}: {label}");
    }
}

// AC4
#[test]
fn ac4_the_command_line_topic_holds_only_the_four_save_and_quit_commands() {
    let o = overlay(KeymapName::Vim);
    let mut commands: Vec<&str> = rows_of(&o, "Command line")
        .iter()
        .flat_map(|r| r.keys.split(", "))
        .collect();
    commands.sort_unstable();
    assert_eq!(commands, [":wq", ":wqa", ":x", ":xa"]);
    // No other topic lists any of them.
    for (title, row) in all_rows(&o) {
        if title != "Command line" {
            assert!(
                !row.keys
                    .split(", ")
                    .any(|k| [":wq", ":wqa", ":x", ":xa"].contains(&k)),
                "{title}: {row:?}"
            );
        }
    }
}

// AC4
#[test]
fn ac4_meld_has_no_command_line_topic() {
    assert!(!titles(&overlay(KeymapName::Meld)).contains(&"Command line"));
}

// AC4
#[test]
fn ac4_clear_selection_is_listed_once() {
    let o = overlay(KeymapName::Meld);
    let n = all_rows(&o)
        .iter()
        .filter(|(_, r)| r.label == "clear selection")
        .count();
    assert_eq!(n, 1);
}

// AC4
#[test]
fn ac4_keys_not_in_the_active_keymap_are_not_listed() {
    let meld = overlay(KeymapName::Meld);
    for keys in ["] c", "d o", "ctrl+w l", ":help"] {
        assert!(!has_keys_anywhere(&meld, keys), "vim key {keys} in meld");
    }
    let vim = overlay(KeymapName::Vim);
    for keys in ["alt+down", "alt+shift+right", "ctrl+p", "ctrl+d"] {
        assert!(!has_keys_anywhere(&vim, keys), "meld key {keys} in vim");
    }
}

// ---- AC5: one line per action ----

// AC5
#[test]
fn ac5_the_keys_of_an_action_share_its_line_joined_by_comma_and_space() {
    let o = overlay(KeymapName::Meld);
    let cases = [
        ("Changes", "next change", "alt+down, ctrl+d"),
        ("Changes", "previous change", "alt+up, ctrl+e"),
        ("Changes", "next file", "alt+shift+down"),
        ("Files", "refresh", "ctrl+r, f5"),
        ("Find", "next match", "ctrl+g, f3"),
        ("Find", "previous match", "ctrl+shift+g, shift+f3"),
        ("Undo", "redo", "ctrl+shift+z, ctrl+y"),
        ("Cursor", "word left", "alt+left, ctrl+left"),
        ("Sidebar list", "select previous file", "up, k"),
        ("Sidebar list", "select last file", "end, shift+g"),
    ];
    for (title, label, keys) in cases {
        assert_eq!(keys_of(&o, title, label), keys, "{title}: {label}");
    }
}

// AC5
#[test]
fn ac5_the_changes_topic_starts_with_the_next_change_line() {
    let o = overlay(KeymapName::Meld);
    let first = &rows_of(&o, "Changes")[0];
    assert_eq!(first.keys, "alt+down, ctrl+d");
    assert_eq!(first.label, "next change");
    let buf = draw(&o, wide());
    let (x, y) = find_heading(&o, &buf, "Changes").unwrap();
    assert!(entry_at(&buf, x, y + 1, "alt+down, ctrl+d", "next change"));
}

// AC5
#[test]
fn ac5_keys_and_label_are_drawn_with_two_blank_columns_between() {
    let o = overlay(KeymapName::Meld);
    let buf = draw(&o, column());
    let (y, k, l) = find_row(&buf, "alt+down, ctrl+d", "next change").expect("the row is drawn");
    assert!(y > 0 && l > k);
    assert!(l - k >= text_width("alt+down, ctrl+d") + 2);
}

// AC5
#[test]
fn ac5_labels_of_a_column_are_aligned_and_two_blanks_follow_the_widest_keys() {
    for name in [KeymapName::Meld, KeymapName::Vim] {
        let o = overlay(name);
        assert!(titles(&o).contains(&"Changes"), "{:?}", titles(&o));
        let buf = draw(&o, column());
        let mut key_cols = Vec::new();
        let mut label_cols = Vec::new();
        for (title, row) in all_rows(&o) {
            let (_, k, l) = find_row(&buf, &row.keys, &row.label)
                .unwrap_or_else(|| panic!("{name:?}: {title}: row {row:?} not drawn"));
            key_cols.push(k);
            label_cols.push(l);
        }
        assert!(
            key_cols.windows(2).all(|w| w[0] == w[1]),
            "{name:?}: {key_cols:?}"
        );
        assert!(
            label_cols.windows(2).all(|w| w[0] == w[1]),
            "{name:?}: {label_cols:?}"
        );
        let widest = all_rows(&o)
            .iter()
            .map(|(_, r)| text_width(&r.keys))
            .max()
            .unwrap();
        assert_eq!(label_cols[0] - key_cols[0], widest + 2, "{name:?}");
    }
}

// AC5
#[test]
fn ac5_a_key_bound_only_in_the_sidebar_is_marked_when_the_action_has_other_keys() {
    let o = overlay(KeymapName::Meld);
    let keys = keys_of(&o, "View", "show keys");
    assert!(keys.starts_with("ctrl+p, ?"), "{keys}");
    assert!(keys.ends_with("(sidebar)"), "{keys}");
    assert_eq!(squeezed(&keys), "ctrl+p,?(sidebar)");
    // An action whose keys are all in the sidebar has no mark.
    for (title, label) in [
        ("Files", "restore deleted file"),
        ("Files", "discard recovery copy"),
        ("Find", "filter files"),
        ("Sidebar list", "open file"),
        ("Sidebar list", "select next file"),
    ] {
        let keys = keys_of(&o, title, label);
        assert!(!keys.contains("sidebar"), "{label}: {keys}");
    }
    assert_eq!(keys_of(&o, "Files", "restore deleted file"), "r");
    assert_eq!(keys_of(&o, "Sidebar list", "open file"), "enter");
}

// AC5
#[test]
fn ac5_vims_question_mark_in_the_sidebar_is_not_marked_when_the_comparison_has_it_too() {
    let o = overlay(KeymapName::Vim);
    assert_eq!(keys_of(&o, "View", "show keys"), "?, :help");
}

// ---- AC6: the live tables ----

// AC6
#[test]
fn ac6_an_added_key_is_on_its_actions_line() {
    let km = keymap(
        KeymapName::Meld,
        &[ov(KeySection::Meld, "ctrl+n", "next-change")],
    );
    let o = KeysOverlay::new(&km, KeymapName::Meld, false, KeyNotation::Plain);
    let keys = keys_of(&o, "Changes", "next change");
    assert!(keys.split(", ").any(|k| k == "ctrl+n"), "{keys}");
    assert!(
        keys.starts_with("alt+down, ctrl+d"),
        "the others stay: {keys}"
    );
    assert_eq!(
        keys,
        expected_keys(&km, KeymapName::Meld, Action::NextChange, false).unwrap()
    );
    let buf = draw(&o, wide());
    let (x, y) = find_heading(&o, &buf, "Changes").unwrap();
    assert!(text_at(&buf, x, y + 1, &format!("{keys}  next change")));
}

// AC6
#[test]
fn ac6_a_moved_key_leaves_one_line_and_joins_another() {
    let o = overlay_with(
        KeymapName::Meld,
        &[ov(KeySection::Meld, "ctrl+d", "previous-change")],
        false,
    );
    assert_eq!(keys_of(&o, "Changes", "next change"), "alt+down");
    let keys = keys_of(&o, "Changes", "previous change");
    assert!(keys.split(", ").any(|k| k == "ctrl+d"), "{keys}");
    assert!(keys.starts_with("alt+up, ctrl+e"), "{keys}");
}

// AC6
#[test]
fn ac6_a_removed_key_leaves_its_line() {
    let o = overlay_with(
        KeymapName::Meld,
        &[ov(KeySection::Meld, "ctrl+d", "none")],
        false,
    );
    assert_eq!(keys_of(&o, "Changes", "next change"), "alt+down");
    assert!(!has_keys_anywhere(&o, "ctrl+d"));
}

// AC6
#[test]
fn ac6_an_action_left_without_keys_has_no_line() {
    let o = overlay_with(
        KeymapName::Meld,
        &[ov(KeySection::Meld, "ctrl+s", "none")],
        false,
    );
    assert!(!rows_of(&o, "Files").iter().any(|r| r.label == "save"));
    assert!(rows_of(&o, "Files").iter().any(|r| r.label == "save all"));
    let o = overlay_with(
        KeymapName::Vim,
        &[ov(KeySection::VimNormal, "ctrl+w h", "none")],
        false,
    );
    assert!(!has_keys_anywhere(&o, "ctrl+w h"));
    assert!(
        !rows_of(&o, "View")
            .iter()
            .any(|r| r.label == "focus the region on the left")
    );
    assert_eq!(
        keys_of(&o, "View", "focus the region on the right"),
        "ctrl+w l"
    );
}

// AC6
#[test]
fn ac6_an_override_of_one_action_by_another_key_follows_in_vim() {
    let km = keymap(
        KeymapName::Vim,
        &[ov(KeySection::VimNormal, "g n", "next-file")],
    );
    let o = KeysOverlay::new(&km, KeymapName::Vim, false, KeyNotation::Plain);
    let keys = keys_of(&o, "Changes", "next file");
    assert!(keys.starts_with("] f"), "{keys}");
    assert!(keys.split(", ").any(|k| k == "g n"), "{keys}");
}

// AC6
#[test]
fn ac6_an_overridden_binding_shows_the_users_action() {
    let o = overlay_with(
        KeymapName::Meld,
        &[ov(KeySection::Meld, "ctrl+s", "refresh")],
        false,
    );
    assert!(
        keys_of(&o, "Files", "refresh")
            .split(", ")
            .any(|k| k == "ctrl+s")
    );
    assert!(!rows_of(&o, "Files").iter().any(|r| r.label == "save"));
}

// AC6
#[test]
fn ac6_kitty_only_bindings_are_listed_only_with_the_protocol() {
    for (notation, without, with) in [
        (KeyNotation::Plain, "ctrl+l", "ctrl+i, ctrl+l"),
        (KeyNotation::Mac, "⌃L", "⌃I, ⌃L"),
    ] {
        let off = overlay_in(KeymapName::Meld, &[], false, notation);
        let on = overlay_in(KeymapName::Meld, &[], true, notation);
        assert_eq!(keys_of(&off, "Find", "go to line"), without, "{notation:?}");
        assert_eq!(keys_of(&on, "Find", "go to line"), with, "{notation:?}");
    }
    let off = overlay_with(KeymapName::Meld, &[], false);
    assert!(!has_keys_anywhere(&off, "ctrl+i"));
}

// AC6
#[test]
fn ac6_the_vim_overlay_is_the_same_with_or_without_the_protocol() {
    let without = overlay_with(KeymapName::Vim, &[], false);
    let with = overlay_with(KeymapName::Vim, &[], true);
    assert_eq!(without.sections(), with.sections());
}

// ---- AC8, AC9, AC11: the notation in the overlay ----

// AC8
#[test]
fn ac8_the_meld_overlay_in_mac_symbols() {
    let o = mac(KeymapName::Meld);
    let cases = [
        ("Changes", "next change", "⌥↓, ⌃D"),
        ("Changes", "previous change", "⌥↑, ⌃E"),
        ("Changes", "next file", "⌥⇧↓"),
        ("Changes", "take change from the left", "⌥⇧→"),
        ("Changes", "put change to the right", "⌥→"),
        ("Files", "save", "⌃S"),
        ("Files", "save all", "⌃⇧L"),
        ("Files", "refresh", "⌃R, F5"),
        ("Find", "previous match", "⌃⇧G, ⇧F3"),
        ("Undo", "redo", "⌃⇧Z, ⌃Y"),
        ("View", "focus the previous region", "⌃⇧O"),
        ("Cursor", "word left", "⌥←, ⌃←"),
        ("Cursor", "line start", "fn←"),
        ("Cursor", "file end", "⌃fn→"),
        ("Cursor", "page up", "fn↑"),
        ("Selection", "select page down", "⇧fn↓"),
        ("Editing", "delete before cursor", "⌫"),
        ("Editing", "delete after cursor", "fn⌫"),
        ("Editing", "new line", "↩"),
        ("Editing", "indent", "⇥"),
        ("Editing", "un-indent", "⇧⇥"),
        ("Sidebar list", "select previous file", "↑, k"),
        ("Sidebar list", "select last file", "fn→, ⇧G"),
        ("Quit", "quit", "⌃Q"),
    ];
    for (title, label, keys) in cases {
        assert_eq!(keys_of(&o, title, label), keys, "{title}: {label}");
    }
    assert_eq!(squeezed(&keys_of(&o, "View", "show keys")), "⌃P,?(sidebar)");
}

// AC8
#[test]
fn ac8_the_vim_overlay_in_mac_symbols() {
    let o = mac(KeymapName::Vim);
    let cases = [
        ("Changes", "next change", "] c"),
        ("Changes", "take change from the left", "d o"),
        ("Conflicts", "take both sides", "g b"),
        ("View", "focus the region on the right", "⌃W l"),
        ("View", "focus the previous region", "⌃W ⇧W"),
        ("View", "show or hide the sidebar", "-"),
        ("Find", "next match", "n"),
        ("Find", "previous match", "⇧N"),
        ("Undo", "undo", "u"),
        ("Undo", "redo", "⌃R"),
        ("Files", "save", ":w"),
        ("Quit", "quit", ":q, :qa"),
    ];
    for (title, label, keys) in cases {
        assert_eq!(keys_of(&o, title, label), keys, "{title}: {label}");
    }
}

// AC8
#[test]
fn ac8_the_mac_overlay_draws_the_symbols_in_columns() {
    let o = mac(KeymapName::Meld);
    let buf = draw(&o, wide());
    check_columns(&o, &buf);
    let (x, y) = find_heading(&o, &buf, "Changes").unwrap();
    assert!(entry_at(&buf, x, y + 1, "⌥↓, ⌃D", "next change"));
}

// AC9
#[test]
fn ac9_the_plain_overlay_writes_the_configuration_notation() {
    let o = overlay(KeymapName::Meld);
    assert_eq!(keys_of(&o, "Changes", "next change"), "alt+down, ctrl+d");
    assert_eq!(keys_of(&o, "Changes", "next file"), "alt+shift+down");
    for (_, row) in all_rows(&o) {
        assert!(
            !row.keys
                .chars()
                .any(|c| MAC_SYMBOLS.contains(c) || GONE.contains(c)),
            "{row:?}"
        );
    }
}

// AC9 (scenario)
#[test]
fn ac9_the_changes_topic_in_plain_notation_starts_with_alt_down() {
    let o = overlay(KeymapName::Meld);
    let buf = draw(&o, wide());
    let (x, y) = find_heading(&o, &buf, "Changes").unwrap();
    assert!(entry_at(&buf, x, y + 1, "alt+down, ctrl+d", "next change"));
}

// AC4 (scenario): vim's save line holds `:w`
#[test]
fn ac4_the_vim_overlay_drops_cursor_selection_and_editing_and_lists_w_with_save() {
    let o = overlay(KeymapName::Vim);
    assert!(
        !titles(&o)
            .iter()
            .any(|t| ["Cursor", "Selection", "Editing"].contains(t))
    );
    assert!(keys_of(&o, "Files", "save").split(", ").any(|k| k == ":w"));
}

// ---- the close hint, in the footer ----

// AC11
#[test]
fn ac11_the_footer_writes_its_keys_in_the_chosen_notation() {
    let cases = [
        (
            KeymapName::Meld,
            KeyNotation::Plain,
            "esc or ctrl+p to close",
        ),
        (KeymapName::Meld, KeyNotation::Mac, "⎋ or ⌃P to close"),
        (KeymapName::Vim, KeyNotation::Plain, "esc or ? to close"),
        (KeymapName::Vim, KeyNotation::Mac, "⎋ or ? to close"),
    ];
    for (name, notation, hint) in cases {
        let o = overlay_in(name, &[], false, notation);
        assert_eq!(o.close_hint(), hint, "{name:?} {notation:?}");
        let buf = draw(&o, wide());
        assert!(
            lines(&buf).iter().any(|(_, _, text)| text.contains(hint)),
            "{name:?} {notation:?}: hint {hint:?} not drawn"
        );
    }
}

// AC11
#[test]
fn ac11_the_footer_follows_an_override_of_show_keys() {
    let o = overlay_in(
        KeymapName::Meld,
        &[
            ov(KeySection::Meld, "ctrl+p", "none"),
            ov(KeySection::Meld, "ctrl+n", "show-keys"),
        ],
        false,
        KeyNotation::Mac,
    );
    let hint = o.close_hint();
    assert!(hint.contains('⎋') && hint.contains("⌃N"), "{hint}");
    assert!(!hint.contains("⌃P"), "{hint}");
    let o = overlay_with(
        KeymapName::Vim,
        &[ov(KeySection::VimNormal, "f1", "show-keys")],
        false,
    );
    let hint = o.close_hint();
    assert!(hint.contains("f1") && hint.contains('?'), "{hint}");
}

// ---- AC2: scrolling ----

// AC2
#[test]
fn ac2_down_and_j_scroll_one_line_and_up_and_k_scroll_back() {
    for (down, up) in [(plain(CtKey::Down), plain(CtKey::Up)), (ch('j'), ch('k'))] {
        let mut o = overlay(KeymapName::Meld);
        assert_eq!(o.scroll(), 0);
        assert_eq!(o.key(up, short()), Outcome::Consumed);
        assert_eq!(o.scroll(), 0, "no scrolling above the first line");
        assert_eq!(o.key(down, short()), Outcome::Consumed);
        assert_eq!(o.scroll(), 1);
        assert_eq!(o.key(down, short()), Outcome::Consumed);
        assert_eq!(o.scroll(), 2);
        o.key(up, short());
        assert_eq!(o.scroll(), 1);
    }
}

// AC2
#[test]
fn ac2_scrolling_moves_the_drawn_list() {
    let mut o = overlay(KeymapName::Meld);
    assert!(find_heading(&o, &draw(&o, short()), "Changes").is_some());
    o.key(plain(CtKey::Down), short());
    assert!(
        find_heading(&o, &draw(&o, short()), "Changes").is_none(),
        "the first heading scrolled out after one line down"
    );
}

// AC2
#[test]
fn ac2_page_keys_scroll_by_more_than_a_line_and_back() {
    let mut o = overlay(KeymapName::Meld);
    o.key(plain(CtKey::PageDown), short());
    let page = o.scroll();
    assert!(page > 1, "a page is more than one line, got {page}");
    assert!(
        page <= usize::from(o.frame(short()).height),
        "a page fits the box"
    );
    o.key(plain(CtKey::PageUp), short());
    assert_eq!(o.scroll(), 0);
    o.key(plain(CtKey::PageUp), short());
    assert_eq!(o.scroll(), 0);
}

// AC2
#[test]
fn ac2_the_wheel_scrolls() {
    let mut o = overlay(KeymapName::Meld);
    o.wheel(MouseEventKind::ScrollDown, short());
    assert!(o.scroll() > 0);
    let after_one = o.scroll();
    o.wheel(MouseEventKind::ScrollDown, short());
    assert!(o.scroll() > after_one);
    o.wheel(MouseEventKind::ScrollUp, short());
    assert_eq!(o.scroll(), after_one);
    o.wheel(MouseEventKind::ScrollUp, short());
    o.wheel(MouseEventKind::ScrollUp, short());
    assert_eq!(o.scroll(), 0);
}

// AC2
#[test]
fn ac2_the_list_stops_scrolling_at_its_last_line() {
    for name in [KeymapName::Meld, KeymapName::Vim] {
        let mut o = overlay(name);
        for _ in 0..500 {
            o.key(plain(CtKey::PageDown), short());
        }
        let end = o.scroll();
        o.key(plain(CtKey::Down), short());
        o.wheel(MouseEventKind::ScrollDown, short());
        assert_eq!(o.scroll(), end, "{name:?}: scrolled past the end");
        let last = o.sections().last().unwrap().rows.last().unwrap().clone();
        let buf = draw(&o, short());
        assert!(
            find_row(&buf, &last.keys, &last.label).is_some(),
            "{name:?}: last row {last:?} not visible at the end"
        );
    }
}

// AC2
#[test]
fn ac2_mouse_events_other_than_the_wheel_do_not_scroll() {
    let mut o = overlay(KeymapName::Meld);
    o.key(plain(CtKey::Down), short());
    let before = draw(&o, short());
    for kind in [
        MouseEventKind::Down(MouseButton::Left),
        MouseEventKind::Up(MouseButton::Left),
        MouseEventKind::Drag(MouseButton::Left),
        MouseEventKind::Down(MouseButton::Right),
        MouseEventKind::Moved,
        MouseEventKind::ScrollLeft,
        MouseEventKind::ScrollRight,
    ] {
        o.wheel(kind, short());
        assert_eq!(o.scroll(), 1, "{kind:?}");
    }
    assert_eq!(draw(&o, short()), before);
}

// AC2
#[test]
fn ac2_when_the_columns_fit_the_scroll_keys_do_nothing() {
    for name in [KeymapName::Meld, KeymapName::Vim] {
        for notation in [KeyNotation::Plain, KeyNotation::Mac] {
            let mut o = overlay_in(name, &[], false, notation);
            let before = draw(&o, wide());
            for key in [
                plain(CtKey::Down),
                ch('j'),
                plain(CtKey::PageDown),
                plain(CtKey::Up),
                ch('k'),
                plain(CtKey::PageUp),
            ] {
                assert_eq!(o.key(key, wide()), Outcome::Consumed);
                assert_eq!(o.scroll(), 0, "{name:?} {notation:?}: {key:?}");
            }
            o.wheel(MouseEventKind::ScrollDown, wide());
            o.wheel(MouseEventKind::ScrollUp, wide());
            assert_eq!(o.scroll(), 0, "{name:?} {notation:?}: the wheel");
            assert_eq!(draw(&o, wide()), before, "{name:?} {notation:?}");
        }
    }
}

// AC2
#[test]
fn ac2_a_list_that_fits_in_one_tall_column_does_not_scroll() {
    let mut o = overlay(KeymapName::Meld);
    for key in [plain(CtKey::Down), ch('j'), plain(CtKey::PageDown)] {
        assert_eq!(o.key(key, column()), Outcome::Consumed);
    }
    o.wheel(MouseEventKind::ScrollDown, column());
    assert_eq!(o.scroll(), 0);
}

// ---- closing, and the keys the overlay takes (S043, S060: unchanged) ----

#[test]
fn ac7_esc_closes() {
    for name in [KeymapName::Meld, KeymapName::Vim] {
        let mut o = overlay(name);
        assert_eq!(o.key(plain(CtKey::Esc), short()), Outcome::Closed);
    }
}

#[test]
fn ac7_the_key_of_show_keys_closes() {
    let mut meld = overlay(KeymapName::Meld);
    assert_eq!(meld.key(ctrl('p'), short()), Outcome::Closed);
    let mut vim = overlay(KeymapName::Vim);
    assert_eq!(vim.key(ch('?'), short()), Outcome::Closed);
    // A terminal reports `?` with shift.
    let mut vim = overlay(KeymapName::Vim);
    let shifted = CtEvent::new(CtKey::Char('?'), CtMods::SHIFT);
    assert_eq!(vim.key(shifted, short()), Outcome::Closed);
}

#[test]
fn ac7_the_key_of_show_keys_is_the_one_of_the_active_keymap() {
    let mut vim = overlay(KeymapName::Vim);
    assert_eq!(vim.key(ctrl('p'), short()), Outcome::Consumed);
}

#[test]
fn ac7_the_notation_does_not_change_the_closing_keys() {
    let mut o = mac(KeymapName::Meld);
    assert_eq!(o.key(ctrl('p'), short()), Outcome::Closed);
    let mut o = mac(KeymapName::Vim);
    assert_eq!(o.key(ch('?'), short()), Outcome::Closed);
    assert_eq!(o.key(plain(CtKey::Esc), short()), Outcome::Closed);
}

#[test]
fn ac11_meld_closes_on_ctrl_p_and_on_the_sidebar_question_mark() {
    let mut o = overlay(KeymapName::Meld);
    assert_eq!(o.key(ctrl('p'), short()), Outcome::Closed);
    let mut o = overlay(KeymapName::Meld);
    assert_eq!(o.key(ch('?'), short()), Outcome::Closed);
}

#[test]
fn ac11_vim_closes_on_question_mark_and_consumes_ctrl_p() {
    let mut o = overlay(KeymapName::Vim);
    assert_eq!(o.key(ch('?'), short()), Outcome::Closed);
    let mut o = overlay(KeymapName::Vim);
    assert_eq!(o.key(ctrl('p'), short()), Outcome::Consumed);
}

#[test]
fn ac11_a_show_keys_key_left_only_in_the_sidebar_closes() {
    // With ctrl+p removed, meld's `?` is bound to show-keys in the sidebar alone.
    let km = keymap(KeymapName::Meld, &[ov(KeySection::Meld, "ctrl+p", "none")]);
    let show_keys: Vec<(Context, String)> = km
        .table(KeySection::Meld)
        .unwrap()
        .listing()
        .into_iter()
        .flat_map(|l| {
            l.bindings
                .into_iter()
                .filter(|b| b.action == Some(Action::ShowKeys))
                .map(move |b| (l.context, b.keys.to_string()))
        })
        .collect();
    assert_eq!(show_keys, [(Context::Sidebar, "?".to_string())]);
    let mut o = KeysOverlay::new(&km, KeymapName::Meld, false, KeyNotation::Plain);
    assert_eq!(o.key(ctrl('p'), short()), Outcome::Consumed);
    assert_eq!(o.key(ch('?'), short()), Outcome::Closed);
}

#[test]
fn ac7_an_added_key_of_show_keys_closes() {
    let mut o = overlay_with(
        KeymapName::Meld,
        &[ov(KeySection::Meld, "ctrl+n", "show-keys")],
        false,
    );
    assert_eq!(o.key(ctrl('n'), short()), Outcome::Closed);
    assert_eq!(o.key(ctrl('p'), short()), Outcome::Closed);
}

#[test]
fn ac9_every_key_is_taken_by_the_overlay() {
    let keys = [
        ctrl('s'),
        ctrl('q'),
        ctrl('w'),
        CtEvent::new(CtKey::Down, CtMods::ALT),
        plain(CtKey::Enter),
        plain(CtKey::Tab),
        plain(CtKey::F(5)),
        plain(CtKey::Home),
        ch('x'),
        ch('q'),
        ch(':'),
        ch('d'),
        ch(']'),
        ch('/'),
    ];
    for name in [KeymapName::Meld, KeymapName::Vim] {
        let mut o = overlay(name);
        for key in keys {
            assert_eq!(o.key(key, column()), Outcome::Consumed, "{name:?}: {key:?}");
            assert_eq!(o.scroll(), 0, "{name:?}: {key:?} scrolled a list that fits");
        }
    }
}

#[test]
fn ac9_a_key_that_is_no_scroll_or_close_key_changes_nothing() {
    let mut o = overlay(KeymapName::Meld);
    o.key(plain(CtKey::Down), short());
    o.key(plain(CtKey::Down), short());
    let before = draw(&o, short());
    for key in [ctrl('s'), ch('x'), plain(CtKey::Enter), plain(CtKey::Tab)] {
        assert_eq!(o.key(key, short()), Outcome::Consumed);
    }
    assert_eq!(o.scroll(), 2);
    assert_eq!(draw(&o, short()), before);
}

// ---- the keys without an action: prompts and the find bar (S043) ----

/// The keys the rows of `title` give each label, per label in order of appearance. A label may
/// be on one line with all its keys or on several; both give the same sets.
fn keys_by_label(o: &KeysOverlay, title: &str) -> Vec<(String, Vec<String>)> {
    let mut out: Vec<(String, Vec<String>)> = Vec::new();
    for row in rows_of(o, title) {
        let keys = row.keys.split(", ").map(str::to_string);
        match out.iter_mut().find(|(l, _)| *l == row.label) {
            Some((_, have)) => have.extend(keys),
            None => out.push((row.label.clone(), keys.collect())),
        }
    }
    for (_, keys) in &mut out {
        keys.sort();
    }
    out
}

// AC3
#[test]
fn ac3_prompt_answers_carry_their_fixed_labels() {
    let expected: Vec<(&str, Vec<&str>)> = vec![
        ("save all", vec!["s"]),
        ("discard", vec!["d"]),
        ("overwrite", vec!["o"]),
        ("reload", vec!["r"]),
        ("cancel", vec!["c", "esc"]),
    ];
    for name in [KeymapName::Meld, KeymapName::Vim] {
        let o = overlay(name);
        let got = keys_by_label(&o, "Prompts");
        let got: Vec<(&str, Vec<&str>)> = got
            .iter()
            .map(|(l, k)| (l.as_str(), k.iter().map(String::as_str).collect()))
            .collect();
        assert_eq!(got, expected, "{name:?}");
    }
}

// AC3
#[test]
fn ac3_find_bar_keys_carry_their_fixed_labels() {
    let expected: Vec<(&str, Vec<&str>)> = vec![
        ("next match", vec!["down", "enter"]),
        ("previous match", vec!["up"]),
        ("close", vec!["esc"]),
    ];
    for name in [KeymapName::Meld, KeymapName::Vim] {
        let o = overlay(name);
        let got = keys_by_label(&o, "Find bar");
        let got: Vec<(&str, Vec<&str>)> = got
            .iter()
            .map(|(l, k)| (l.as_str(), k.iter().map(String::as_str).collect()))
            .collect();
        assert_eq!(got, expected, "{name:?}");
    }
}

// AC8
#[test]
fn ac8_the_fixed_keys_follow_the_notation_too() {
    let o = mac(KeymapName::Meld);
    let find_bar = keys_by_label(&o, "Find bar");
    let next = &find_bar.iter().find(|(l, _)| l == "next match").unwrap().1;
    assert_eq!(next, &["↓", "↩"], "down and enter");
    let prompts = keys_by_label(&o, "Prompts");
    let cancel = &prompts.iter().find(|(l, _)| l == "cancel").unwrap().1;
    assert_eq!(cancel, &["c", "⎋"], "c and esc");
}

// AC3
#[test]
fn ac3_the_fixed_labels_are_drawn_under_their_topics() {
    let o = overlay(KeymapName::Meld);
    let buf = draw(&o, wide());
    check_columns(&o, &buf);
    assert!(find_heading(&o, &buf, "Prompts").is_some());
    assert!(find_heading(&o, &buf, "Find bar").is_some());
}

// ---- the rows keep their labels ----

// AC4
#[test]
fn ac4_no_row_shows_a_kebab_case_action_name() {
    for name in [KeymapName::Meld, KeymapName::Vim] {
        let o = overlay_with(name, &[], true);
        for (_, row) in all_rows(&o) {
            // A label that differs from the kebab name it shares words with is the kebab name
            // leaking through (`next-change` instead of `next change`); one-word labels such as
            // `save` are the same in both forms (S033) and are allowed.
            assert!(
                Action::all()
                    .iter()
                    .all(|a| a.name() != row.label || a.name() == a.label()),
                "{name:?}: label {:?} is an action's kebab-case name",
                row.label
            );
            assert!(!row.label.is_empty());
        }
    }
}

// ---- S068: the keys a MacBook types with fn (D071) ----

/// The keys overlay of the meld and the vim keymap in the Mac notation, drawn on a wide screen,
/// a column and a short one, as the text of every row. The short screen is scrolled a line at a
/// time to the end of the list, so every line of the list is drawn at least once.
fn mac_screens() -> Vec<String> {
    let mut out = Vec::new();
    for name in [KeymapName::Meld, KeymapName::Vim] {
        for screen in [wide(), column(), short()] {
            let mut o = mac(name);
            loop {
                let buf = draw(&o, screen);
                out.extend(lines(&buf).into_iter().map(|(_, _, text)| text));
                let before = o.scroll();
                o.key(plain(CtKey::Down), screen);
                if o.scroll() == before {
                    break;
                }
            }
        }
    }
    out
}

// AC1, AC3
#[test]
fn ac3_the_cursor_topic_shows_the_fn_forms() {
    let o = mac(KeymapName::Meld);
    let cases = [
        ("line start", "fn←"),
        ("line end", "fn→"),
        ("file start", "⌃fn←"),
        ("file end", "⌃fn→"),
        ("page up", "fn↑"),
        ("page down", "fn↓"),
    ];
    for (label, keys) in cases {
        assert_eq!(keys_of(&o, "Cursor", label), keys, "Cursor: {label}");
    }
}

// AC1, AC3
#[test]
fn ac3_the_selection_topic_shows_the_fn_forms() {
    let o = mac(KeymapName::Meld);
    let cases = [
        ("select to line start", "⇧fn←"),
        ("select to line end", "⇧fn→"),
        ("select to file start", "⌃⇧fn←"),
        ("select to file end", "⌃⇧fn→"),
        ("select page up", "⇧fn↑"),
        ("select page down", "⇧fn↓"),
    ];
    for (label, keys) in cases {
        assert_eq!(keys_of(&o, "Selection", label), keys, "Selection: {label}");
    }
}

// AC3
#[test]
fn ac3_the_editing_topic_shows_forward_delete_as_fn_backspace() {
    let o = mac(KeymapName::Meld);
    assert_eq!(keys_of(&o, "Editing", "delete after cursor"), "fn⌫");
    // Backspace itself is not a fn key: D070's symbol stays.
    assert_eq!(keys_of(&o, "Editing", "delete before cursor"), "⌫");
}

// AC3
#[test]
fn ac3_the_sidebar_first_and_last_keys_show_the_fn_forms() {
    let o = mac(KeymapName::Meld);
    assert_eq!(keys_of(&o, "Sidebar list", "select first file"), "fn←, g");
    assert_eq!(keys_of(&o, "Sidebar list", "select last file"), "fn→, ⇧G");
}

// AC3
#[test]
fn ac3_no_screen_shows_the_old_symbols() {
    let screens = mac_screens();
    assert!(
        screens.iter().any(|t| t.contains("fn←")),
        "the screens show the fn forms at all"
    );
    for text in screens {
        assert!(
            !text.chars().any(|c| GONE.contains(c)),
            "{text:?} holds a symbol D071 retired"
        );
    }
}

// AC3
#[test]
fn ac3_no_row_of_any_section_holds_the_old_symbols() {
    for name in [KeymapName::Meld, KeymapName::Vim] {
        for (title, row) in all_rows(&mac(name)) {
            assert!(
                !row.keys.chars().any(|c| GONE.contains(c)),
                "{title}: {row:?}"
            );
        }
    }
}

// AC1, AC3 (scenario)
#[test]
fn ac3_the_scenario_file_start_and_page_down_lines() {
    let o = mac(KeymapName::Meld);
    let buf = draw(&o, wide());
    check_columns(&o, &buf);
    let (x, y) = find_heading(&o, &buf, "Cursor").unwrap();
    let rows = rows_of(&o, "Cursor");
    let line = |label: &str, keys: &str| {
        let at = rows.iter().position(|r| r.label == label).unwrap() as u16;
        entry_at(&buf, x, y + 1 + at, keys, label)
    };
    assert!(line("file start", "⌃fn←"));
    assert!(line("page down", "fn↓"));
}

// AC2 (scenario)
#[test]
fn ac2_the_plain_overlay_keeps_the_configuration_notation() {
    let o = overlay(KeymapName::Meld);
    assert_eq!(keys_of(&o, "Cursor", "line start"), "home");
    assert_eq!(keys_of(&o, "Cursor", "file end"), "ctrl+end");
    assert_eq!(keys_of(&o, "Selection", "select page up"), "shift+pageup");
    assert_eq!(keys_of(&o, "Editing", "delete after cursor"), "delete");
    for (title, row) in all_rows(&o) {
        assert!(!row.keys.contains("fn"), "{title}: {row:?}");
    }
}

// AC2
#[test]
fn ac2_other_mac_keys_keep_their_symbols() {
    let o = mac(KeymapName::Meld);
    assert_eq!(keys_of(&o, "Cursor", "word left"), "⌥←, ⌃←");
    assert_eq!(keys_of(&o, "Editing", "new line"), "↩");
    assert_eq!(keys_of(&o, "Editing", "indent"), "⇥");
    assert_eq!(keys_of(&o, "Sidebar list", "select previous file"), "↑, k");
}
