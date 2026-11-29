//! S043 tests: the keys overlay (D050, D055, D063).
//!
//! The overlay is drawn into plain buffers. Where the story leaves the look open (the border, the
//! width of the box inside the 80% limit, how far a page or a wheel step scrolls) the tests assert
//! only what the story states: where text lies, in what order, and that a step moves the list.
//! The expected keys and labels come from S033's live tables, and the literal ones (`alt+down`,
//! `next change`, `ctrl+w l`, the fixed prompt and find labels) were checked against a dump of
//! those tables made with the real code and against D050, D055 and D063.

use crossterm::event::{
    KeyCode as CtKey, KeyEvent as CtEvent, KeyModifiers as CtMods, MouseButton, MouseEventKind,
};
use mend_core::config::{KeyOverride, KeySection, KeymapName};
use mend_core::keymap::{Action, Context, KeySequence, Keymap};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

use super::{KeysOverlay, Outcome, Row, Section};

/// A screen tall and wide enough for the whole list to fit in the box.
fn tall() -> Rect {
    Rect::new(0, 0, 200, 200)
}

/// A screen whose box is far shorter than the list.
fn short() -> Rect {
    Rect::new(0, 0, 100, 16)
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

fn overlay_with(name: KeymapName, overrides: &[KeyOverride], kitty: bool) -> KeysOverlay {
    KeysOverlay::new(&keymap(name, overrides), name, kitty)
}

fn overlay(name: KeymapName) -> KeysOverlay {
    overlay_with(name, &[], false)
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

/// The text of each screen row with the blanks and box-drawing characters at its ends removed,
/// as (row, first column, text). Rows with nothing else are left out. Every character the
/// overlay draws is one column wide.
fn lines(buf: &Buffer) -> Vec<(u16, usize, String)> {
    let area = buf.area;
    let mut out = Vec::new();
    for y in area.y..area.y + area.height {
        let row: String = (area.x..area.x + area.width)
            .map(|x| buf[(x, y)].symbol())
            .collect();
        let left = usize::from(area.x) + row.chars().take_while(|c| is_edge(*c)).count();
        let text = row.trim_matches(is_edge);
        if !text.is_empty() {
            out.push((y, left, text.to_string()));
        }
    }
    out
}

/// Where a row of keys and label is drawn: (row, column of the keys, column of the label). The
/// line must be the keys, blanks, then the label and nothing else.
fn find_row(buf: &Buffer, keys: &str, label: &str) -> Option<(u16, usize, usize)> {
    lines(buf).into_iter().find_map(|(y, left, text)| {
        let middle = text.strip_prefix(keys)?.strip_suffix(label)?;
        if middle.is_empty() || !middle.chars().all(|c| c == ' ') {
            return None;
        }
        Some((y, left, left + text.chars().count() - label.chars().count()))
    })
}

fn find_heading(buf: &Buffer, title: &str) -> Option<u16> {
    lines(buf)
        .into_iter()
        .find(|(_, _, text)| text == title)
        .map(|(y, _, _)| y)
}

fn rows_of<'a>(overlay: &'a KeysOverlay, title: &str) -> &'a [Row] {
    &overlay
        .sections()
        .iter()
        .find(|s| s.title == title)
        .unwrap_or_else(|| panic!("no section {title}"))
        .rows
}

fn has_row(overlay: &KeysOverlay, keys: &str, label: &str) -> bool {
    overlay
        .sections()
        .iter()
        .flat_map(|s| &s.rows)
        .any(|r| r.keys == keys && r.label == label)
}

fn has_keys(overlay: &KeysOverlay, keys: &str) -> bool {
    overlay
        .sections()
        .iter()
        .flat_map(|s| &s.rows)
        .any(|r| r.keys == keys)
}

const ORDER: [&str; 6] = [
    "Comparison",
    "Sidebar",
    "Conflicts",
    "Prompts",
    "Find",
    "Command line",
];

fn titles(overlay: &KeysOverlay) -> Vec<&'static str> {
    overlay.sections().iter().map(|s| s.title).collect()
}

fn title_of(context: Context) -> &'static str {
    match context {
        Context::Comparison => "Comparison",
        Context::Sidebar => "Sidebar",
        Context::Conflicts => "Conflicts",
        Context::Prompts => "Prompts",
        Context::FindBar => "Find",
        Context::CommandLine => "Command line",
    }
}

/// The rows the live table lists, as (title, keys, label), without the kitty-only bindings
/// unless `kitty`.
fn expected_rows(
    km: &Keymap,
    name: KeymapName,
    kitty: bool,
) -> Vec<(&'static str, String, String)> {
    let mut out = Vec::new();
    for listing in km.table(section_of(name)).unwrap().listing() {
        let title = title_of(listing.context);
        for b in listing.bindings {
            if kitty || !b.kitty_only {
                out.push((title, b.keys.to_string(), b.label().to_string()));
            }
        }
        for c in listing.commands {
            let label = c
                .actions
                .iter()
                .map(|a| a.label())
                .collect::<Vec<_>>()
                .join(" ");
            out.push((title, c.name, label));
        }
    }
    out
}

// AC1
#[test]
fn ac1_sections_follow_the_order_of_the_contexts() {
    let vim = overlay(KeymapName::Vim);
    assert_eq!(titles(&vim), ORDER);
    // The meld table has no command-line commands, so S033's listing leaves that context out.
    let meld = overlay(KeymapName::Meld);
    assert_eq!(
        titles(&meld),
        ["Comparison", "Sidebar", "Conflicts", "Prompts", "Find"]
    );
}

// AC1
#[test]
fn ac1_headings_are_drawn_in_order_down_the_box() {
    for name in [KeymapName::Meld, KeymapName::Vim] {
        let o = overlay(name);
        let buf = draw(&o, tall());
        let ys: Vec<u16> = titles(&o)
            .into_iter()
            .map(|t| find_heading(&buf, t).unwrap_or_else(|| panic!("no heading {t}")))
            .collect();
        assert!(ys.windows(2).all(|w| w[0] < w[1]), "{name:?}: {ys:?}");
    }
}

// AC1
#[test]
fn ac1_every_binding_of_the_live_table_is_listed_under_its_context() {
    for name in [KeymapName::Meld, KeymapName::Vim] {
        let km = keymap(name, &[]);
        let o = KeysOverlay::new(&km, name, true);
        let got: Vec<(&str, String, String)> = o
            .sections()
            .iter()
            .flat_map(|s| {
                s.rows
                    .iter()
                    .map(|r| (s.title, r.keys.clone(), r.label.clone()))
            })
            .collect();
        assert_eq!(got, expected_rows(&km, name, true), "{name:?}");
    }
}

// AC1
#[test]
fn ac1_each_section_holds_literal_rows_of_its_context() {
    let cases = [
        (
            KeymapName::Meld,
            vec![
                ("Comparison", "alt+down", "next change"),
                ("Comparison", "ctrl+p", "show keys"),
                ("Sidebar", "r", "restore deleted file"),
                ("Sidebar", "?", "show keys"),
                ("Conflicts", "ctrl+k", "next conflict"),
                ("Prompts", "s", "save all"),
                ("Find", "up", "previous match"),
            ],
        ),
        (
            KeymapName::Vim,
            vec![
                ("Comparison", "] c", "next change"),
                ("Comparison", "ctrl+w l", "focus the region on the right"),
                ("Sidebar", "r", "restore deleted file"),
                ("Conflicts", "] n", "next conflict"),
                ("Prompts", "o", "overwrite"),
                ("Find", "esc", "close"),
                ("Command line", ":help", "show keys"),
            ],
        ),
    ];
    for (name, rows) in cases {
        let o = overlay(name);
        for (title, keys, label) in rows {
            assert!(
                rows_of(&o, title)
                    .iter()
                    .any(|r| r.keys == keys && r.label == label),
                "{name:?}: no row {keys:?} {label:?} under {title}"
            );
        }
    }
}

// AC1
#[test]
fn ac1_a_row_is_drawn_under_the_heading_of_its_context() {
    let o = overlay(KeymapName::Meld);
    let buf = draw(&o, tall());
    let comparison = find_heading(&buf, "Comparison").unwrap();
    let sidebar = find_heading(&buf, "Sidebar").unwrap();
    let conflicts = find_heading(&buf, "Conflicts").unwrap();
    let (y, _, _) = find_row(&buf, "alt+down", "next change").expect("alt+down row");
    assert!(comparison < y && y < sidebar);
    let (y, _, _) = find_row(&buf, "r", "restore deleted file").expect("sidebar r row");
    assert!(sidebar < y && y < conflicts);
}

// AC2
#[test]
fn ac2_rows_show_config_notation_and_the_human_label() {
    let o = overlay(KeymapName::Meld);
    assert!(has_row(&o, "alt+down", "next change"));
    assert!(has_row(&o, "ctrl+s", "save"));
    assert!(has_row(&o, "alt+shift+right", "take change from the left"));
    let o = overlay(KeymapName::Vim);
    assert!(has_row(&o, "ctrl+w l", "focus the region on the right"));
    assert!(has_row(&o, "] c", "next change"));
    let buf = draw(&o, tall());
    assert!(find_row(&buf, "ctrl+w l", "focus the region on the right").is_some());
}

// AC2
#[test]
fn ac2_no_row_shows_a_kebab_case_action_name() {
    for name in [KeymapName::Meld, KeymapName::Vim] {
        let o = overlay_with(name, &[], true);
        for row in o.sections().iter().flat_map(|s| &s.rows) {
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

// AC3
#[test]
fn ac3_a_key_removed_with_none_is_not_listed() {
    let o = overlay_with(
        KeymapName::Meld,
        &[ov(KeySection::Meld, "ctrl+s", "none")],
        false,
    );
    assert!(!has_keys(&o, "ctrl+s"));
    assert!(!has_row(&o, "ctrl+s", "save"));
    // The other bindings stay.
    assert!(has_row(&o, "ctrl+shift+l", "save all"));
    let buf = draw(&o, tall());
    assert!(find_row(&buf, "ctrl+s", "save").is_none());
}

// AC3
#[test]
fn ac3_an_overridden_binding_shows_the_users_action() {
    let o = overlay_with(
        KeymapName::Meld,
        &[ov(KeySection::Meld, "ctrl+s", "refresh")],
        false,
    );
    assert!(has_row(&o, "ctrl+s", "refresh"));
    assert!(!has_row(&o, "ctrl+s", "save"));
}

// AC3
#[test]
fn ac3_an_added_binding_appears_with_the_users_key() {
    let o = overlay_with(
        KeymapName::Meld,
        &[ov(KeySection::Meld, "f9", "undo")],
        false,
    );
    assert!(has_row(&o, "f9", "undo"));
    let buf = draw(&o, tall());
    assert!(find_row(&buf, "f9", "undo").is_some());
}

// AC3
#[test]
fn ac3_the_vim_overlay_follows_overrides_of_the_normal_table() {
    let o = overlay_with(
        KeymapName::Vim,
        &[
            ov(KeySection::VimNormal, "ctrl+w h", "none"),
            ov(KeySection::VimNormal, "g n", "next-file"),
        ],
        false,
    );
    assert!(!has_keys(&o, "ctrl+w h"));
    assert!(has_row(&o, "ctrl+w l", "focus the region on the right"));
    assert!(has_row(&o, "g n", "next file"));
}

// AC4
#[test]
fn ac4_the_vim_overlay_lists_the_vim_bindings_only() {
    let o = overlay(KeymapName::Vim);
    for keys in ["] c", "d o", "ctrl+w l", ":help"] {
        assert!(has_keys(&o, keys), "missing {keys}");
    }
    assert!(has_row(&o, ":help", "show keys"));
    for keys in ["alt+down", "alt+shift+right", "ctrl+p"] {
        assert!(!has_keys(&o, keys), "meld key {keys} listed in vim");
    }
    let buf = draw(&o, tall());
    for (keys, label) in [("] c", "next change"), ("d o", "take change from the left")] {
        assert!(find_row(&buf, keys, label).is_some(), "{keys} not drawn");
    }
}

// AC4
#[test]
fn ac4_the_meld_overlay_lists_the_meld_bindings_only() {
    let o = overlay(KeymapName::Meld);
    for keys in ["alt+down", "alt+shift+right", "ctrl+p"] {
        assert!(has_keys(&o, keys), "missing {keys}");
    }
    for keys in ["] c", "d o", "ctrl+w l", ":help"] {
        assert!(!has_keys(&o, keys), "vim key {keys} listed in meld");
    }
    let buf = draw(&o, tall());
    assert!(find_row(&buf, "alt+down", "next change").is_some());
    assert!(find_row(&buf, "ctrl+p", "show keys").is_some());
}

// AC5
#[test]
fn ac5_the_close_hint_names_esc_and_the_key_of_the_keymap() {
    let meld = overlay(KeymapName::Meld).close_hint().to_string();
    assert!(meld.contains("esc") && meld.contains("ctrl+p") && meld.contains("close"));
    assert!(!meld.contains('?'));
    let vim = overlay(KeymapName::Vim).close_hint().to_string();
    assert!(vim.contains("esc") && vim.contains('?') && vim.contains("close"));
    assert!(!vim.contains("ctrl+p"));
}

// AC5
#[test]
fn ac5_the_close_hint_follows_an_override_of_show_keys() {
    let o = overlay_with(
        KeymapName::Meld,
        &[
            ov(KeySection::Meld, "ctrl+p", "none"),
            ov(KeySection::Meld, "ctrl+n", "show-keys"),
        ],
        false,
    );
    let hint = o.close_hint();
    assert!(hint.contains("esc") && hint.contains("ctrl+n"), "{hint}");
    assert!(!hint.contains("ctrl+p"), "{hint}");
    let o = overlay_with(
        KeymapName::Vim,
        &[ov(KeySection::VimNormal, "f1", "show-keys")],
        false,
    );
    let hint = o.close_hint();
    assert!(hint.contains("f1") && hint.contains('?'), "{hint}");
}

// AC5
#[test]
fn ac5_the_hint_is_drawn_in_the_box() {
    for name in [KeymapName::Meld, KeymapName::Vim] {
        let o = overlay(name);
        let hint = o.close_hint();
        let buf = draw(&o, tall());
        assert!(
            lines(&buf).iter().any(|(_, _, text)| text.contains(hint)),
            "{name:?}: hint {hint:?} not drawn"
        );
    }
}

// AC6
#[test]
fn ac6_the_box_is_centred_and_at_most_80_percent() {
    for name in [KeymapName::Meld, KeymapName::Vim] {
        let o = overlay(name);
        for screen in [
            Rect::new(0, 0, 100, 40),
            Rect::new(0, 0, 200, 200),
            Rect::new(0, 0, 60, 20),
            Rect::new(0, 0, 41, 9),
            Rect::new(7, 5, 100, 40),
            Rect::new(30, 12, 61, 21),
        ] {
            let f = o.frame(screen);
            assert!(f.width > 0 && f.height > 0, "{screen:?}: empty box");
            assert!(
                u32::from(f.width) * 10 <= u32::from(screen.width) * 8,
                "{screen:?} {f:?}"
            );
            assert!(
                u32::from(f.height) * 10 <= u32::from(screen.height) * 8,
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

// AC6
#[test]
fn ac6_nothing_is_drawn_outside_the_box() {
    let o = overlay(KeymapName::Meld);
    for screen in [
        Rect::new(0, 0, 100, 40),
        short(),
        tall(),
        Rect::new(9, 4, 100, 30),
    ] {
        let f = o.frame(screen);
        let buf = draw(&o, screen);
        for (y, left, text) in lines(&buf) {
            let right = left + text.chars().count();
            assert!(
                y >= f.y
                    && y < f.bottom()
                    && left >= usize::from(f.x)
                    && right <= usize::from(f.right()),
                "{screen:?}: line {text:?} at ({left}, {y}) outside {f:?}"
            );
        }
    }
}

// AC6
#[test]
fn ac6_keys_and_labels_each_start_in_one_column() {
    for name in [KeymapName::Meld, KeymapName::Vim] {
        let o = overlay(name);
        let buf = draw(&o, tall());
        let mut key_cols = Vec::new();
        let mut label_cols = Vec::new();
        for row in o.sections().iter().flat_map(|s| &s.rows) {
            // A binding may be listed more than once (meld's alt+right); any drawn row will do.
            let (_, k, l) = find_row(&buf, &row.keys, &row.label)
                .unwrap_or_else(|| panic!("{name:?}: row {row:?} not drawn"));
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
        assert!(label_cols[0] > key_cols[0]);
    }
}

// AC6
#[test]
fn ac6_each_section_has_a_heading_with_its_rows_below() {
    let o = overlay(KeymapName::Vim);
    let buf = draw(&o, tall());
    for Section { title, rows } in o.sections() {
        let heading = find_heading(&buf, title).unwrap();
        let first = rows.first().unwrap();
        let (y, _, _) = find_row(&buf, &first.keys, &first.label).unwrap();
        assert!(y > heading, "{title}");
    }
}

// AC7
#[test]
fn ac7_down_and_j_scroll_one_line_and_up_and_k_scroll_back() {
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

// AC7
#[test]
fn ac7_scrolling_moves_the_drawn_list() {
    let mut o = overlay(KeymapName::Meld);
    assert!(find_heading(&draw(&o, short()), "Comparison").is_some());
    o.key(plain(CtKey::Down), short());
    assert!(
        find_heading(&draw(&o, short()), "Comparison").is_none(),
        "the first heading scrolled out after one line down"
    );
}

// AC7
#[test]
fn ac7_page_keys_scroll_by_more_than_a_line_and_back() {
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

// AC7
#[test]
fn ac7_the_wheel_scrolls() {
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

// AC7
#[test]
fn ac7_the_list_stops_scrolling_at_its_last_line() {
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

// AC7
#[test]
fn ac7_mouse_events_other_than_the_wheel_do_not_scroll() {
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

// AC7
#[test]
fn ac7_a_list_that_fits_does_not_scroll() {
    let mut o = overlay(KeymapName::Meld);
    for key in [plain(CtKey::Down), ch('j'), plain(CtKey::PageDown)] {
        assert_eq!(o.key(key, tall()), Outcome::Consumed);
    }
    o.wheel(MouseEventKind::ScrollDown, tall());
    assert_eq!(o.scroll(), 0);
}

// AC7
#[test]
fn ac7_esc_closes() {
    for name in [KeymapName::Meld, KeymapName::Vim] {
        let mut o = overlay(name);
        assert_eq!(o.key(plain(CtKey::Esc), short()), Outcome::Closed);
    }
}

// AC7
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

// AC7
#[test]
fn ac7_the_key_of_show_keys_is_the_one_of_the_active_keymap() {
    let mut vim = overlay(KeymapName::Vim);
    assert_eq!(vim.key(ctrl('p'), short()), Outcome::Consumed);
}

// AC11
#[test]
fn ac11_meld_closes_on_ctrl_p_and_on_the_sidebar_question_mark() {
    let mut o = overlay(KeymapName::Meld);
    assert_eq!(o.key(ctrl('p'), short()), Outcome::Closed);
    let mut o = overlay(KeymapName::Meld);
    assert_eq!(o.key(ch('?'), short()), Outcome::Closed);
}

// AC11
#[test]
fn ac11_vim_closes_on_question_mark_and_consumes_ctrl_p() {
    let mut o = overlay(KeymapName::Vim);
    assert_eq!(o.key(ch('?'), short()), Outcome::Closed);
    let mut o = overlay(KeymapName::Vim);
    assert_eq!(o.key(ctrl('p'), short()), Outcome::Consumed);
}

// AC11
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
    let mut o = KeysOverlay::new(&km, KeymapName::Meld, false);
    assert_eq!(o.key(ctrl('p'), short()), Outcome::Consumed);
    assert_eq!(o.key(ch('?'), short()), Outcome::Closed);
}

// AC7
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

// AC8
#[test]
fn ac8_kitty_only_bindings_are_listed_only_with_the_protocol() {
    let without = overlay_with(KeymapName::Meld, &[], false);
    let with = overlay_with(KeymapName::Meld, &[], true);
    assert!(!has_keys(&without, "ctrl+i"));
    assert!(has_row(&with, "ctrl+i", "go to line"));
    assert!(
        has_row(&without, "ctrl+l", "go to line"),
        "ctrl+l is always listed"
    );
    let count = |o: &KeysOverlay| o.sections().iter().map(|s| s.rows.len()).sum::<usize>();
    let kitty_only = keymap(KeymapName::Meld, &[])
        .table(KeySection::Meld)
        .unwrap()
        .listing()
        .into_iter()
        .flat_map(|l| l.bindings)
        .filter(|b| b.kitty_only)
        .count();
    assert!(kitty_only > 0);
    assert_eq!(count(&with), count(&without) + kitty_only);
    assert!(find_row(&draw(&with, tall()), "ctrl+i", "go to line").is_some());
    assert!(find_row(&draw(&without, tall()), "ctrl+i", "go to line").is_none());
}

// AC8
#[test]
fn ac8_the_vim_overlay_is_the_same_with_or_without_the_protocol() {
    let without = overlay_with(KeymapName::Vim, &[], false);
    let with = overlay_with(KeymapName::Vim, &[], true);
    assert_eq!(without.sections(), with.sections());
}

// AC9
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
            assert_eq!(o.key(key, tall()), Outcome::Consumed, "{name:?}: {key:?}");
            assert_eq!(o.scroll(), 0, "{name:?}: {key:?} scrolled a list that fits");
        }
    }
}

// AC9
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

// AC10
#[test]
fn ac10_prompt_answers_carry_their_fixed_labels() {
    let expected: Vec<(&str, &str)> = vec![
        ("s", "save all"),
        ("d", "discard"),
        ("o", "overwrite"),
        ("r", "reload"),
        ("c", "cancel"),
        ("esc", "cancel"),
    ];
    for name in [KeymapName::Meld, KeymapName::Vim] {
        let o = overlay(name);
        let got: Vec<(&str, &str)> = rows_of(&o, "Prompts")
            .iter()
            .map(|r| (r.keys.as_str(), r.label.as_str()))
            .collect();
        assert_eq!(got, expected, "{name:?}");
    }
}

// AC10
#[test]
fn ac10_find_bar_keys_carry_their_fixed_labels() {
    let expected: Vec<(&str, &str)> = vec![
        ("enter", "next match"),
        ("up", "previous match"),
        ("down", "next match"),
        ("esc", "close"),
    ];
    for name in [KeymapName::Meld, KeymapName::Vim] {
        let o = overlay(name);
        let got: Vec<(&str, &str)> = rows_of(&o, "Find")
            .iter()
            .map(|r| (r.keys.as_str(), r.label.as_str()))
            .collect();
        assert_eq!(got, expected, "{name:?}");
    }
}

// AC10
#[test]
fn ac10_the_fixed_labels_are_drawn_beside_their_keys() {
    let o = overlay(KeymapName::Meld);
    let buf = draw(&o, tall());
    let prompts = find_heading(&buf, "Prompts").unwrap();
    let find = find_heading(&buf, "Find").unwrap();
    let (y, _, _) = find_row(&buf, "s", "save all").expect("s row");
    assert!(prompts < y && y < find);
    let (y, _, _) = find_row(&buf, "up", "previous match").expect("up row");
    assert!(find < y);
}
