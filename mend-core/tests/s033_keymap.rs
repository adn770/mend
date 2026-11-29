//! S033: actions and the default vim and meld tables (D003, D017, D018, D031, D033, D036, D041,
//! D042, D044, D046, D050, D054, D055, D059, D061, D063).

use std::collections::HashSet;

use mend_core::config::{KeyOverride, KeySection, KeymapName};
use mend_core::keymap::{
    Action, Binding, Command, Context, KeyCode, KeySequence, Keymap, PaneScope, Table,
};

const REVIEW_NAMES: [&str; 30] = [
    "next-change",
    "previous-change",
    "next-file",
    "previous-file",
    "focus-left",
    "focus-right",
    "focus-next",
    "focus-previous",
    "take-change",
    "put-change",
    "toggle-sidebar",
    "restore-file",
    "discard-recovery",
    "show-keys",
    "filter-files",
    "next-conflict",
    "previous-conflict",
    "take-both",
    "cycle-conflict-side",
    "save",
    "save-all",
    "refresh",
    "quit",
    "quit-discard",
    "find",
    "find-next",
    "find-previous",
    "go-to-line",
    "undo",
    "redo",
];

const SIDEBAR_NAMES: [&str; 6] = [
    "sidebar-up",
    "sidebar-down",
    "sidebar-first",
    "sidebar-last",
    "open-file",
    "close-sidebar",
];

const EDITING_NAMES: [&str; 9] = [
    "move-word-left",
    "select-all",
    "copy",
    "cut",
    "paste",
    "delete-word-before",
    "indent",
    "unindent",
    "delete-line",
];

const MELD_SECTIONS: [KeySection; 1] = [KeySection::Meld];
const VIM_SECTIONS: [KeySection; 3] = [
    KeySection::VimNormal,
    KeySection::VimInsert,
    KeySection::VimVisual,
];

fn seq(text: &str) -> KeySequence {
    KeySequence::parse(text).unwrap_or_else(|e| panic!("{text:?} should parse: {e}"))
}

fn meld_map() -> Keymap {
    Keymap::defaults(KeymapName::Meld)
}

fn vim_map() -> Keymap {
    Keymap::defaults(KeymapName::Vim)
}

fn table(map: &Keymap, section: KeySection) -> &Table {
    map.table(section)
        .unwrap_or_else(|| panic!("{section:?} should have a table"))
}

fn meld_table(map: &Keymap) -> &Table {
    table(map, KeySection::Meld)
}

fn vim_normal(map: &Keymap) -> &Table {
    table(map, KeySection::VimNormal)
}

fn bindings(t: &Table, context: Context) -> Vec<Binding> {
    t.listing()
        .into_iter()
        .filter(|l| l.context == context)
        .flat_map(|l| l.bindings)
        .collect()
}

fn commands(t: &Table, context: Context) -> Vec<Command> {
    t.listing()
        .into_iter()
        .filter(|l| l.context == context)
        .flat_map(|l| l.commands)
        .collect()
}

fn all_bindings(t: &Table) -> Vec<Binding> {
    t.listing().into_iter().flat_map(|l| l.bindings).collect()
}

fn action_name(b: &Binding) -> Option<&'static str> {
    b.action.map(|a| a.name())
}

/// The key sequences bound to the action `name` in `context`.
fn keys_of(t: &Table, context: Context, name: &str) -> Vec<KeySequence> {
    bindings(t, context)
        .into_iter()
        .filter(|b| action_name(b) == Some(name))
        .map(|b| b.keys)
        .collect()
}

/// Asserts that exactly the key sequences `expected` are bound to `name` in `context`.
fn assert_keys(t: &Table, context: Context, name: &str, expected: &[&str]) {
    let mut got: Vec<String> = keys_of(t, context, name)
        .iter()
        .map(|k| k.to_string())
        .collect();
    let mut want: Vec<String> = expected.iter().map(|k| seq(k).to_string()).collect();
    got.sort();
    want.sort();
    assert_eq!(got, want, "keys of {name} in {context:?}");
}

fn is_bound(t: &Table, context: Context, keys: &str) -> bool {
    bindings(t, context).iter().any(|b| b.keys == seq(keys))
}

/// Every action a table binds, by key or by command, in any context.
fn bound_actions(t: &Table) -> HashSet<Action> {
    let mut set = HashSet::new();
    for l in t.listing() {
        set.extend(l.bindings.iter().filter_map(|b| b.action));
        for c in &l.commands {
            set.extend(c.actions.iter().copied());
        }
    }
    set
}

fn ov(section: KeySection, keys: &str, action: &str, line: usize) -> KeyOverride {
    KeyOverride {
        section,
        keys: seq(keys),
        action: action.to_string(),
        line,
    }
}

fn merged(name: KeymapName, overrides: &[KeyOverride]) -> Keymap {
    Keymap::with_overrides(name, overrides)
        .unwrap_or_else(|e| panic!("{overrides:?} should merge: {e}"))
}

fn all_sections() -> Vec<(KeymapName, KeySection)> {
    let mut v: Vec<(KeymapName, KeySection)> = MELD_SECTIONS
        .iter()
        .map(|s| (KeymapName::Meld, *s))
        .collect();
    v.extend(VIM_SECTIONS.iter().map(|s| (KeymapName::Vim, *s)));
    v
}

/// The Alt-with-letter-or-Tab rule of D036, applied to one key sequence.
fn uses_alt_letter_or_tab(keys: &KeySequence) -> bool {
    keys.events().iter().any(|e| {
        e.modifiers.alt
            && match e.code {
                KeyCode::Char(c) => c.is_alphabetic(),
                KeyCode::Tab => true,
                _ => false,
            }
    })
}

fn uses_page_or_function_key(keys: &KeySequence) -> bool {
    keys.events()
        .iter()
        .any(|e| matches!(e.code, KeyCode::PageUp | KeyCode::PageDown | KeyCode::F(_)))
}

// AC1

#[test]
fn ac1_review_action_names_parse_and_print_back() {
    for name in REVIEW_NAMES {
        let action = Action::parse(name).unwrap_or_else(|e| panic!("{name} should parse: {e}"));
        assert_eq!(action.name(), name);
        assert!(action.is_review(), "{name} is a review action");
    }
}

#[test]
fn ac1_review_actions_are_exactly_the_listed_ones() {
    let review: Vec<&str> = Action::all()
        .iter()
        .filter(|a| a.is_review())
        .map(|a| a.name())
        .collect();
    let mut got = review.clone();
    got.sort();
    let mut want = REVIEW_NAMES.to_vec();
    want.sort();
    assert_eq!(got, want);
}

#[test]
fn ac1_unknown_names_none_and_wrong_spellings_are_errors() {
    for name in [
        "none",
        "",
        "frobnicate",
        "Next-Change",
        "next_change",
        "nextchange",
        " save",
        "save ",
        "next-change-please",
    ] {
        assert!(Action::parse(name).is_err(), "{name:?} should be an error");
    }
}

#[test]
fn ac1_unknown_name_error_names_it() {
    let e = Action::parse("frobnicate").unwrap_err();
    assert!(e.to_string().contains("frobnicate"), "{e}");
}

// AC2

#[test]
fn ac2_meld_comparison_review_keys() {
    let map = meld_map();
    let t = meld_table(&map);
    let c = Context::Comparison;
    assert_keys(t, c, "next-change", &["alt+down", "ctrl+d"]);
    assert_keys(t, c, "previous-change", &["alt+up", "ctrl+e"]);
    assert_keys(t, c, "next-file", &["alt+shift+down"]);
    assert_keys(t, c, "previous-file", &["alt+shift+up"]);
    assert_keys(t, c, "focus-next", &["ctrl+o"]);
    assert_keys(t, c, "focus-previous", &["ctrl+shift+o"]);
    assert_keys(t, c, "take-change", &["alt+shift+right"]);
    assert_keys(t, c, "put-change", &["alt+right"]);
    assert_keys(t, c, "toggle-sidebar", &["ctrl+b"]);
}

#[test]
fn ac2_meld_conflict_keys() {
    let map = meld_map();
    let t = meld_table(&map);
    let c = Context::Conflicts;
    assert_keys(t, c, "next-conflict", &["ctrl+k"]);
    assert_keys(t, c, "previous-conflict", &["ctrl+j"]);
    assert_keys(t, c, "take-both", &["ctrl+u"]);
    assert_keys(t, c, "cycle-conflict-side", &["ctrl+t"]);
}

// AC3

#[test]
fn ac3_meld_file_find_and_history_keys() {
    let map = meld_map();
    let t = meld_table(&map);
    let c = Context::Comparison;
    assert_keys(t, c, "save", &["ctrl+s"]);
    assert_keys(t, c, "save-all", &["ctrl+shift+l"]);
    assert_keys(t, c, "refresh", &["ctrl+r", "f5"]);
    assert_keys(t, c, "quit", &["ctrl+q"]);
    assert_keys(t, c, "find", &["ctrl+f"]);
    assert_keys(t, c, "find-next", &["ctrl+g", "f3"]);
    assert_keys(t, c, "find-previous", &["ctrl+shift+g", "shift+f3"]);
    assert_keys(t, c, "go-to-line", &["ctrl+i", "ctrl+l"]);
    assert_keys(t, c, "undo", &["ctrl+z"]);
    assert_keys(t, c, "redo", &["ctrl+shift+z", "ctrl+y"]);
    assert_keys(t, c, "show-keys", &["ctrl+p"]);
}

#[test]
fn ac3_meld_sidebar_keys() {
    let map = meld_map();
    let t = meld_table(&map);
    let c = Context::Sidebar;
    assert_keys(t, c, "restore-file", &["r"]);
    assert_keys(t, c, "discard-recovery", &["x"]);
    assert_keys(t, c, "show-keys", &["?"]);
    assert_keys(t, c, "filter-files", &["/"]);
}

#[test]
fn ac3_meld_has_no_focus_left_focus_right_or_quit_discard() {
    let map = meld_map();
    let actions = bound_actions(meld_table(&map));
    for name in ["focus-left", "focus-right", "quit-discard"] {
        let action = Action::parse(name).unwrap();
        assert!(!actions.contains(&action), "meld must not bind {name}");
    }
}

// AC4

#[test]
fn ac4_vim_normal_review_keys() {
    let map = vim_map();
    let t = vim_normal(&map);
    let c = Context::Comparison;
    assert_keys(t, c, "next-change", &["] c"]);
    assert_keys(t, c, "previous-change", &["[ c"]);
    assert_keys(t, c, "next-file", &["] f"]);
    assert_keys(t, c, "previous-file", &["[ f"]);
    assert_keys(t, c, "focus-left", &["ctrl+w h"]);
    assert_keys(t, c, "focus-right", &["ctrl+w l"]);
    assert_keys(t, c, "focus-next", &["ctrl+w w"]);
    assert_keys(t, c, "focus-previous", &["ctrl+w shift+w"]);
    assert_keys(t, c, "take-change", &["d o"]);
    assert_keys(t, c, "put-change", &["d p"]);
    assert_keys(t, c, "toggle-sidebar", &["-"]);
    assert_keys(t, c, "find", &["/"]);
    assert_keys(t, c, "find-next", &["n"]);
    assert_keys(t, c, "find-previous", &["shift+n"]);
    assert_keys(t, c, "undo", &["u"]);
    assert_keys(t, c, "redo", &["ctrl+r"]);
    assert_keys(t, c, "show-keys", &["?"]);
}

#[test]
fn ac4_vim_normal_conflict_keys() {
    let map = vim_map();
    let t = vim_normal(&map);
    let c = Context::Conflicts;
    assert_keys(t, c, "next-conflict", &["] n"]);
    assert_keys(t, c, "previous-conflict", &["[ n"]);
    assert_keys(t, c, "take-both", &["g b"]);
    assert_keys(t, c, "cycle-conflict-side", &["g s"]);
}

// AC5

#[test]
fn ac5_vim_sidebar_keys() {
    let map = vim_map();
    let t = vim_normal(&map);
    let c = Context::Sidebar;
    assert_keys(t, c, "restore-file", &["r"]);
    assert_keys(t, c, "discard-recovery", &["x"]);
    assert_keys(t, c, "show-keys", &["?"]);
    assert_keys(t, c, "filter-files", &["/"]);
}

#[test]
fn ac5_vim_command_line_commands() {
    let map = vim_map();
    let t = vim_normal(&map);
    let mut got: Vec<(String, Vec<&str>)> = commands(t, Context::CommandLine)
        .into_iter()
        .map(|c| (c.name, c.actions.iter().map(|a| a.name()).collect()))
        .collect();
    got.sort();
    let mut want: Vec<(String, Vec<&str>)> = [
        (":w", vec!["save"]),
        (":wa", vec!["save-all"]),
        (":e", vec!["refresh"]),
        (":q", vec!["quit"]),
        (":qa", vec!["quit"]),
        (":q!", vec!["quit-discard"]),
        (":qa!", vec!["quit-discard"]),
        (":help", vec!["show-keys"]),
        (":<n>", vec!["go-to-line"]),
        (":wq", vec!["save", "quit"]),
        (":x", vec!["save", "quit"]),
        (":wqa", vec!["save-all", "quit"]),
        (":xa", vec!["save-all", "quit"]),
    ]
    .into_iter()
    .map(|(n, a)| (n.to_string(), a))
    .collect();
    want.sort();
    assert_eq!(got, want);
}

// AC6

fn assert_sidebar_and_prompt_keys(t: &Table) {
    let c = Context::Sidebar;
    assert_keys(t, c, "sidebar-up", &["up", "k"]);
    assert_keys(t, c, "sidebar-down", &["down", "j"]);
    assert_keys(t, c, "sidebar-first", &["home", "g"]);
    assert_keys(t, c, "sidebar-last", &["end", "G"]);
    assert_keys(t, c, "open-file", &["enter"]);
    assert_keys(t, c, "close-sidebar", &["esc"]);
    for (keys, name) in [
        ("r", "restore-file"),
        ("x", "discard-recovery"),
        ("?", "show-keys"),
        ("/", "filter-files"),
    ] {
        assert_keys(t, c, name, &[keys]);
    }
    for keys in ["s", "d", "c", "o", "r", "esc"] {
        assert!(is_bound(t, Context::Prompts, keys), "prompts bind {keys}");
    }
    assert!(
        !is_bound(t, Context::Prompts, "enter"),
        "enter alone never selects a prompt choice"
    );
    for keys in ["enter", "up", "down", "esc"] {
        assert!(is_bound(t, Context::FindBar, keys), "find bar binds {keys}");
    }
}

#[test]
fn ac6_meld_sidebar_prompt_and_find_bar_keys() {
    let map = meld_map();
    assert_sidebar_and_prompt_keys(meld_table(&map));
}

#[test]
fn ac6_vim_sidebar_prompt_and_find_bar_keys() {
    let map = vim_map();
    assert_sidebar_and_prompt_keys(vim_normal(&map));
}

// AC7

#[test]
fn ac7_meld_editing_keys_are_bound() {
    let map = meld_map();
    let t = meld_table(&map);
    let keys = [
        "up",
        "down",
        "left",
        "right",
        "alt+left",
        "alt+right",
        "ctrl+left",
        "ctrl+right",
        "home",
        "end",
        "ctrl+home",
        "ctrl+end",
        "pageup",
        "pagedown",
        "shift+up",
        "shift+down",
        "shift+left",
        "shift+right",
        "shift+home",
        "shift+end",
        "shift+pageup",
        "shift+pagedown",
        "ctrl+shift+left",
        "ctrl+shift+right",
        "ctrl+a",
        "ctrl+c",
        "ctrl+x",
        "ctrl+v",
        "backspace",
        "delete",
        "ctrl+w",
        "enter",
        "tab",
        "shift+tab",
        "esc",
    ];
    for k in keys {
        assert!(is_bound(t, Context::Comparison, k), "meld binds {k}");
    }
}

#[test]
fn ac7_meld_editing_keys_have_their_actions() {
    let map = meld_map();
    let t = meld_table(&map);
    let c = Context::Comparison;
    assert_keys(t, c, "select-all", &["ctrl+a"]);
    assert_keys(t, c, "copy", &["ctrl+c"]);
    assert_keys(t, c, "cut", &["ctrl+x"]);
    assert_keys(t, c, "paste", &["ctrl+v"]);
    assert_keys(t, c, "delete-word-before", &["ctrl+w"]);
    assert_keys(t, c, "indent", &["tab"]);
    assert_keys(t, c, "unindent", &["shift+tab"]);
    assert!(
        keys_of(t, c, "move-word-left").contains(&seq("ctrl+left")),
        "ctrl+left moves a word left"
    );
}

#[test]
fn ac7_alt_right_puts_a_change_from_the_left_pane() {
    let map = meld_map();
    let found: Vec<Binding> = bindings(meld_table(&map), Context::Comparison)
        .into_iter()
        .filter(|b| b.keys == seq("alt+right") && action_name(b) == Some("put-change"))
        .collect();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].scope, Some(PaneScope::Left));
}

// AC8

#[test]
fn ac8_only_take_and_put_change_carry_a_pane_scope() {
    for (name, section) in all_sections() {
        let map = Keymap::defaults(name);
        let t = table(&map, section);
        let mut take = 0;
        let mut put = 0;
        for b in all_bindings(t) {
            match (action_name(&b), b.scope) {
                (Some("take-change"), Some(PaneScope::Right)) => take += 1,
                (Some("put-change"), Some(PaneScope::Left)) => put += 1,
                (_, None) => {}
                other => panic!("{name:?} {section:?}: {} has {other:?}", b.keys),
            }
        }
        if section == KeySection::VimNormal || section == KeySection::Meld {
            assert!(take >= 1 && put >= 1, "{name:?} binds take and put change");
        }
    }
}

// AC9

#[test]
fn ac9_no_default_binding_uses_alt_with_a_letter_or_tab() {
    // The rule itself first: it must catch Alt with a letter or Tab, and allow Alt with arrows.
    assert!(uses_alt_letter_or_tab(&seq("alt+g")));
    assert!(uses_alt_letter_or_tab(&seq("alt+tab")));
    assert!(uses_alt_letter_or_tab(&seq("ctrl+w alt+g")));
    assert!(!uses_alt_letter_or_tab(&seq("alt+down")));
    assert!(!uses_alt_letter_or_tab(&seq("alt+shift+right")));
    for (name, section) in all_sections() {
        let map = Keymap::defaults(name);
        for l in table(&map, section).listing() {
            for b in l.bindings {
                assert!(
                    !uses_alt_letter_or_tab(&b.keys),
                    "{name:?} {section:?} {:?}: {}",
                    l.context,
                    b.keys
                );
            }
        }
    }
}

// AC10

fn assert_review_actions_have_a_plain_key(t: &Table, label: &str) {
    let mut seen = 0;
    for action in Action::all().iter().filter(|a| a.is_review()) {
        let keys: Vec<KeySequence> = t
            .listing()
            .into_iter()
            .flat_map(|l| l.bindings)
            .filter(|b| b.action == Some(*action))
            .map(|b| b.keys)
            .collect();
        if keys.is_empty() {
            continue;
        }
        seen += 1;
        assert!(
            keys.iter().any(|k| !uses_page_or_function_key(k)),
            "{label}: {} has only page or function keys",
            action.name()
        );
    }
    assert!(seen > 0, "{label} binds review actions");
}

#[test]
fn ac10_review_actions_keep_a_key_without_page_or_function_keys() {
    let meld = meld_map();
    assert_review_actions_have_a_plain_key(meld_table(&meld), "meld");
    let vim = vim_map();
    assert_review_actions_have_a_plain_key(vim_normal(&vim), "vim");
}

#[test]
fn ac10_function_keys_appear_only_beside_another_binding() {
    let map = meld_map();
    let t = meld_table(&map);
    for name in ["refresh", "find-next", "find-previous"] {
        let keys = keys_of(t, Context::Comparison, name);
        assert!(
            keys.iter().any(uses_page_or_function_key),
            "{name} has f-key"
        );
        assert!(
            keys.iter().any(|k| !uses_page_or_function_key(k)),
            "{name} has plain key"
        );
    }
}

// AC11

#[test]
fn ac11_vim_binds_every_review_action() {
    let map = vim_map();
    let actions = bound_actions(vim_normal(&map));
    for action in Action::all().iter().filter(|a| a.is_review()) {
        assert!(actions.contains(action), "vim binds {}", action.name());
    }
}

#[test]
fn ac11_meld_binds_every_review_action_but_three() {
    let map = meld_map();
    let actions = bound_actions(meld_table(&map));
    let exempt = ["focus-left", "focus-right", "quit-discard"];
    for action in Action::all().iter().filter(|a| a.is_review()) {
        let bound = actions.contains(action);
        if exempt.contains(&action.name()) {
            assert!(!bound, "meld must not bind {}", action.name());
        } else {
            assert!(bound, "meld binds {}", action.name());
        }
    }
}

#[test]
fn ac11_both_keymaps_bind_every_sidebar_action() {
    for name in [KeymapName::Meld, KeymapName::Vim] {
        let map = Keymap::defaults(name);
        let section = if name == KeymapName::Meld {
            KeySection::Meld
        } else {
            KeySection::VimNormal
        };
        let actions = bound_actions(table(&map, section));
        for sidebar in SIDEBAR_NAMES {
            assert!(
                actions.contains(&Action::parse(sidebar).unwrap()),
                "{name:?} binds {sidebar}"
            );
        }
    }
}

// AC12

#[test]
fn ac12_only_ctrl_i_is_marked_kitty_only() {
    for (name, section) in all_sections() {
        let map = Keymap::defaults(name);
        for b in all_bindings(table(&map, section)) {
            let expected = name == KeymapName::Meld && b.keys == seq("ctrl+i");
            assert_eq!(b.kitty_only, expected, "{name:?} {section:?}: {}", b.keys);
        }
    }
}

#[test]
fn ac12_meld_ctrl_i_goes_to_a_line_and_is_marked() {
    let map = meld_map();
    let found: Vec<Binding> = bindings(meld_table(&map), Context::Comparison)
        .into_iter()
        .filter(|b| b.keys == seq("ctrl+i"))
        .collect();
    assert_eq!(found.len(), 1);
    assert_eq!(action_name(&found[0]), Some("go-to-line"));
    assert!(found[0].kitty_only);
}

// AC13

#[test]
fn ac13_an_override_adds_a_binding() {
    let map = merged(KeymapName::Meld, &[ov(KeySection::Meld, "f2", "find", 3)]);
    let t = meld_table(&map);
    assert!(keys_of(t, Context::Comparison, "find").contains(&seq("f2")));
    assert!(keys_of(t, Context::Comparison, "find").contains(&seq("ctrl+f")));
    assert_eq!(
        t.lookup(Context::Comparison, &seq("f2")).action,
        Some(Action::parse("find").unwrap())
    );
}

#[test]
fn ac13_an_override_replaces_the_action_of_an_existing_binding() {
    let map = merged(
        KeymapName::Meld,
        &[ov(KeySection::Meld, "ctrl+b", "quit", 2)],
    );
    let t = meld_table(&map);
    assert_eq!(
        t.lookup(Context::Comparison, &seq("ctrl+b")).action,
        Some(Action::parse("quit").unwrap())
    );
    assert!(keys_of(t, Context::Comparison, "toggle-sidebar").is_empty());
    assert_keys(t, Context::Comparison, "save", &["ctrl+s"]);
}

#[test]
fn ac13_none_removes_a_binding_and_leaves_the_others() {
    let map = merged(KeymapName::Meld, &[ov(KeySection::Meld, "f5", "none", 4)]);
    let t = meld_table(&map);
    assert_keys(t, Context::Comparison, "refresh", &["ctrl+r"]);
    let lookup = t.lookup(Context::Comparison, &seq("f5"));
    assert_eq!(lookup.action, None);
    assert!(!lookup.prefix);
    assert_keys(t, Context::Comparison, "save", &["ctrl+s"]);
}

#[test]
fn ac13_vim_overrides_apply_to_the_normal_table() {
    let map = merged(
        KeymapName::Vim,
        &[
            ov(KeySection::VimNormal, "ctrl+w l", "focus-right", 2),
            ov(KeySection::VimNormal, "ctrl+w h", "none", 3),
        ],
    );
    let t = vim_normal(&map);
    assert_keys(t, Context::Comparison, "focus-right", &["ctrl+w l"]);
    assert!(keys_of(t, Context::Comparison, "focus-left").is_empty());
    assert!(!is_bound(t, Context::Comparison, "ctrl+w h"));
    assert_keys(t, Context::Comparison, "focus-next", &["ctrl+w w"]);
}

#[test]
fn ac13_replacing_a_take_change_binding_drops_its_pane_scope() {
    let map = merged(
        KeymapName::Meld,
        &[ov(KeySection::Meld, "alt+shift+right", "save", 2)],
    );
    let found: Vec<Binding> = bindings(meld_table(&map), Context::Comparison)
        .into_iter()
        .filter(|b| b.keys == seq("alt+shift+right"))
        .collect();
    assert_eq!(found.len(), 1);
    assert_eq!(action_name(&found[0]), Some("save"));
    assert_eq!(found[0].scope, None);
}

#[test]
fn ac13_a_key_rebound_to_put_change_takes_its_pane_scope() {
    let map = merged(
        KeymapName::Vim,
        &[ov(KeySection::VimNormal, "] c", "put-change", 2)],
    );
    let found: Vec<Binding> = bindings(vim_normal(&map), Context::Comparison)
        .into_iter()
        .filter(|b| b.keys == seq("] c"))
        .collect();
    assert_eq!(found.len(), 1);
    assert_eq!(action_name(&found[0]), Some("put-change"));
    assert_eq!(found[0].scope, Some(PaneScope::Left));
}

#[test]
fn ac13_rebinding_alt_right_names_one_binding_for_both_panes() {
    // alt+right is put-change in the left pane and a word move in the right one (D046, D055):
    // one key of the pane, so an override rebinds it in both.
    let map = merged(
        KeymapName::Meld,
        &[ov(KeySection::Meld, "alt+right", "save", 2)],
    );
    let found: Vec<Binding> = bindings(meld_table(&map), Context::Comparison)
        .into_iter()
        .filter(|b| b.keys == seq("alt+right"))
        .collect();
    assert_eq!(found.len(), 1);
    assert_eq!(action_name(&found[0]), Some("save"));
    assert_eq!(found[0].scope, None);
}

#[test]
fn ac13_none_on_an_unbound_key_changes_nothing() {
    let map = merged(KeymapName::Meld, &[ov(KeySection::Meld, "f2", "none", 3)]);
    assert_eq!(
        meld_table(&map).listing(),
        meld_table(&meld_map()).listing()
    );
}

#[test]
fn ac13_a_prefix_survives_removing_one_of_its_bindings() {
    let map = merged(
        KeymapName::Vim,
        &[ov(KeySection::VimNormal, "d o", "none", 3)],
    );
    let t = vim_normal(&map);
    let l = t.lookup(Context::Comparison, &seq("d"));
    assert_eq!(l.action, None);
    assert!(l.prefix, "d is still a prefix of d p");
    assert!(!is_bound(t, Context::Comparison, "d o"));
    assert_keys(t, Context::Comparison, "put-change", &["d p"]);
}

#[test]
fn ac13_an_unknown_action_is_an_error_naming_the_line() {
    let e = Keymap::with_overrides(
        KeymapName::Meld,
        &[
            ov(KeySection::Meld, "f2", "find", 3),
            ov(KeySection::Meld, "f6", "frobnicate", 7),
        ],
    )
    .unwrap_err();
    assert_eq!(e.line(), 7);
    assert!(e.to_string().contains("frobnicate"), "{e}");
}

#[test]
fn ac13_a_mend_action_in_vim_insert_is_an_error_naming_the_line() {
    let e = Keymap::with_overrides(
        KeymapName::Vim,
        &[
            ov(KeySection::VimNormal, "ctrl+x", "save", 2),
            ov(KeySection::VimInsert, "ctrl+x", "save", 5),
        ],
    )
    .unwrap_err();
    assert_eq!(e.line(), 5);
}

#[test]
fn ac13_a_mend_action_in_vim_visual_is_an_error_naming_the_line() {
    let e = Keymap::with_overrides(
        KeymapName::Vim,
        &[
            ov(KeySection::VimNormal, "g b", "take-both", 4),
            ov(KeySection::VimVisual, "g b", "take-both", 9),
        ],
    )
    .unwrap_err();
    assert_eq!(e.line(), 9);
}

#[test]
fn ac13_a_mend_action_in_vim_normal_is_allowed() {
    let map = merged(
        KeymapName::Vim,
        &[ov(KeySection::VimNormal, "ctrl+x", "save", 5)],
    );
    assert_eq!(
        vim_normal(&map)
            .lookup(Context::Comparison, &seq("ctrl+x"))
            .action,
        Some(Action::parse("save").unwrap())
    );
}

// AC14

#[test]
fn ac14_listing_is_grouped_in_context_order() {
    let order = [
        Context::Comparison,
        Context::Sidebar,
        Context::Conflicts,
        Context::Prompts,
        Context::CommandLine,
    ];
    for map in [meld_map(), vim_map()] {
        let section = if map.table(KeySection::Meld).is_some() {
            KeySection::Meld
        } else {
            KeySection::VimNormal
        };
        let listing = table(&map, section).listing();
        let contexts: Vec<Context> = listing
            .iter()
            .map(|l| l.context)
            .filter(|c| *c != Context::FindBar)
            .collect();
        let expected: Vec<Context> = order
            .iter()
            .copied()
            .filter(|c| contexts.contains(c))
            .collect();
        assert_eq!(contexts, expected, "contexts in order, each once");
        for c in [
            Context::Comparison,
            Context::Sidebar,
            Context::Conflicts,
            Context::Prompts,
        ] {
            assert!(contexts.contains(&c), "{section:?} lists {c:?}");
        }
    }
    let vim = vim_map();
    assert!(
        vim_normal(&vim)
            .listing()
            .iter()
            .any(|l| l.context == Context::CommandLine && !l.commands.is_empty())
    );
}

#[test]
fn ac14_listing_gives_keys_in_notation_action_and_scope() {
    let map = meld_map();
    let found: Vec<Binding> = bindings(meld_table(&map), Context::Comparison)
        .into_iter()
        .filter(|b| action_name(b) == Some("take-change"))
        .collect();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].keys.to_string(), "alt+shift+right");
    assert_eq!(found[0].scope, Some(PaneScope::Right));
}

#[test]
fn ac14_listing_reflects_added_and_removed_bindings() {
    let map = merged(
        KeymapName::Vim,
        &[
            ov(KeySection::VimNormal, "ctrl+w l", "focus-right", 2),
            ov(KeySection::VimNormal, "ctrl+w h", "none", 3),
            ov(KeySection::VimNormal, "ctrl+x", "save", 4),
        ],
    );
    let listed: Vec<String> = bindings(vim_normal(&map), Context::Comparison)
        .iter()
        .map(|b| b.keys.to_string())
        .collect();
    assert!(listed.contains(&"ctrl+w l".to_string()));
    assert!(!listed.contains(&"ctrl+w h".to_string()));
    assert!(listed.contains(&"ctrl+x".to_string()));
}

// AC15

#[test]
fn ac15_a_bound_sequence_answers_with_its_action() {
    let map = meld_map();
    let t = meld_table(&map);
    let l = t.lookup(Context::Comparison, &seq("ctrl+s"));
    assert_eq!(l.action, Some(Action::parse("save").unwrap()));
    assert!(!l.prefix);
}

#[test]
fn ac15_a_prefix_is_bound_to_nothing() {
    let map = vim_map();
    let t = vim_normal(&map);
    for keys in ["d", "ctrl+w", "[", "]", "g"] {
        let l = t.lookup(Context::Comparison, &seq(keys));
        assert_eq!(l.action, None, "{keys} is bound to nothing");
        assert!(l.prefix, "{keys} is a prefix");
    }
}

#[test]
fn ac15_a_full_binding_is_not_a_prefix() {
    let map = vim_map();
    let l = vim_normal(&map).lookup(Context::Comparison, &seq("d o"));
    assert_eq!(l.action, Some(Action::parse("take-change").unwrap()));
    assert!(!l.prefix);
}

#[test]
fn ac15_an_unrelated_sequence_is_neither() {
    let map = vim_map();
    let t = vim_normal(&map);
    for keys in ["z z", "d z", "ctrl+w ctrl+w ctrl+w"] {
        let l = t.lookup(Context::Comparison, &seq(keys));
        assert_eq!(l.action, None, "{keys}");
        assert!(!l.prefix, "{keys}");
    }
}

#[test]
fn ac15_a_key_both_bound_and_a_prefix_answers_with_both() {
    let map = merged(
        KeymapName::Vim,
        &[ov(KeySection::VimNormal, "d", "save", 1)],
    );
    let l = vim_normal(&map).lookup(Context::Comparison, &seq("d"));
    assert_eq!(l.action, Some(Action::parse("save").unwrap()));
    assert!(l.prefix);
}

// AC16

#[test]
fn ac16_listed_editing_and_sidebar_names_parse_and_print_back() {
    for name in SIDEBAR_NAMES.iter().chain(EDITING_NAMES.iter()) {
        let action = Action::parse(name).unwrap_or_else(|e| panic!("{name} should parse: {e}"));
        assert_eq!(action.name(), *name);
        assert!(!action.is_review(), "{name} is not a review action");
    }
}

#[test]
fn ac16_every_action_has_a_unique_kebab_case_name_that_parses_back() {
    let mut seen = HashSet::new();
    for action in Action::all() {
        let name = action.name();
        assert!(
            !name.is_empty()
                && !name.starts_with('-')
                && !name.ends_with('-')
                && !name.contains("--")
                && name
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'),
            "{name:?} is kebab-case"
        );
        assert!(seen.insert(name), "{name} is listed twice");
        assert_eq!(Action::parse(name), Ok(*action));
    }
    for name in REVIEW_NAMES
        .iter()
        .chain(SIDEBAR_NAMES.iter())
        .chain(EDITING_NAMES.iter())
    {
        assert!(seen.contains(name), "{name} is in the table");
    }
}

// AC17

#[test]
fn ac17_prompt_and_find_bar_keys_have_no_action_names() {
    for map in [meld_map(), vim_map()] {
        let section = if map.table(KeySection::Meld).is_some() {
            KeySection::Meld
        } else {
            KeySection::VimNormal
        };
        let t = table(&map, section);
        for context in [Context::Prompts, Context::FindBar] {
            let b = bindings(t, context);
            assert!(!b.is_empty(), "{section:?} has {context:?} keys");
            assert!(b.iter().all(|b| b.action.is_none()), "{context:?} is fixed");
        }
    }
}

#[test]
fn ac17_overrides_cannot_change_prompt_or_find_bar_keys() {
    let before = meld_map();
    let overrides = [
        ov(KeySection::Meld, "s", "save", 1),
        ov(KeySection::Meld, "esc", "none", 2),
        ov(KeySection::Meld, "enter", "quit", 3),
    ];
    // Either the override is refused or it leaves these contexts unchanged.
    if let Ok(after) = Keymap::with_overrides(KeymapName::Meld, &overrides) {
        for context in [Context::Prompts, Context::FindBar] {
            assert_eq!(
                bindings(meld_table(&after), context),
                bindings(meld_table(&before), context),
                "{context:?}"
            );
        }
    }
}

#[test]
fn ac17_overrides_cannot_change_the_command_line() {
    let before = vim_map();
    let overrides = [ov(KeySection::VimNormal, "ctrl+x", "save", 1)];
    let after = merged(KeymapName::Vim, &overrides);
    assert_eq!(
        commands(vim_normal(&after), Context::CommandLine),
        commands(vim_normal(&before), Context::CommandLine)
    );
}

// AC18

#[test]
fn ac18_global_actions_apply_with_the_sidebar_focused() {
    for name in [
        "focus-next",
        "focus-previous",
        "focus-left",
        "focus-right",
        "toggle-sidebar",
        "next-file",
        "previous-file",
        "save",
        "save-all",
        "refresh",
        "quit",
        "show-keys",
    ] {
        assert!(
            Action::parse(name).unwrap().applies_in_sidebar(),
            "{name} applies in the sidebar"
        );
    }
}

#[test]
fn ac18_editing_and_change_actions_do_not_apply_in_the_sidebar() {
    for name in [
        "take-change",
        "put-change",
        "next-change",
        "previous-change",
        "take-both",
        "undo",
        "redo",
        "copy",
        "cut",
        "paste",
        "select-all",
        "delete-line",
    ] {
        assert!(
            !Action::parse(name).unwrap().applies_in_sidebar(),
            "{name} does not apply in the sidebar"
        );
    }
}

// AC19

#[test]
fn ac19_meld_page_keys_are_extra_bindings_of_editing_actions() {
    let map = meld_map();
    let t = meld_table(&map);
    for keys in ["pageup", "pagedown"] {
        let found: Vec<Binding> = bindings(t, Context::Comparison)
            .into_iter()
            .filter(|b| b.keys == seq(keys))
            .collect();
        assert!(!found.is_empty(), "{keys} is bound");
        assert!(
            found
                .iter()
                .all(|b| b.action.is_none_or(|a| !a.is_review())),
            "{keys} is not a review action"
        );
    }
}

#[test]
fn ac19_no_review_action_depends_on_page_or_function_keys() {
    for (name, section) in all_sections() {
        let map = Keymap::defaults(name);
        assert_review_actions_have_a_plain_key_if_bound(table(&map, section));
    }
}

fn assert_review_actions_have_a_plain_key_if_bound(t: &Table) {
    let bindings = all_bindings(t);
    for action in Action::all().iter().filter(|a| a.is_review()) {
        let keys: Vec<&Binding> = bindings
            .iter()
            .filter(|b| b.action == Some(*action))
            .collect();
        if !keys.is_empty() {
            assert!(
                keys.iter().any(|b| !uses_page_or_function_key(&b.keys)),
                "{} needs a plain key",
                action.name()
            );
        }
    }
}

// AC20

#[test]
fn ac20_vim_visual_has_no_show_keys_binding() {
    let map = vim_map();
    let show_keys = Action::parse("show-keys").unwrap();
    assert!(!bound_actions(table(&map, KeySection::VimVisual)).contains(&show_keys));
    assert!(bound_actions(vim_normal(&map)).contains(&show_keys));
}

// AC21

#[test]
fn ac21_every_action_has_a_non_empty_label() {
    for action in Action::all() {
        assert!(
            !action.label().trim().is_empty(),
            "{} has a label",
            action.name()
        );
    }
}

#[test]
fn ac21_labels_are_unique_within_each_keymap() {
    for (name, sections) in [
        (KeymapName::Meld, MELD_SECTIONS.to_vec()),
        (KeymapName::Vim, VIM_SECTIONS.to_vec()),
    ] {
        let map = Keymap::defaults(name);
        let mut actions: HashSet<Action> = HashSet::new();
        for s in sections {
            actions.extend(bound_actions(table(&map, s)));
        }
        let mut labels = HashSet::new();
        for action in actions {
            assert!(
                labels.insert(action.label()),
                "{name:?}: label {:?} of {} is not unique",
                action.label(),
                action.name()
            );
        }
    }
}

#[test]
fn ac21_labels_are_unique_over_the_whole_table() {
    let mut labels = HashSet::new();
    for action in Action::all() {
        assert!(
            labels.insert(action.label()),
            "label {:?} of {} is not unique",
            action.label(),
            action.name()
        );
    }
}

#[test]
fn ac21_labels_read_as_the_story_gives_them() {
    assert_eq!(Action::parse("next-change").unwrap().label(), "next change");
    assert_eq!(
        Action::parse("take-change").unwrap().label(),
        "take change from the left"
    );
}

#[test]
fn ac22_meld_esc_none_removes_clear_selection_and_keeps_close_sidebar() {
    let map = merged(KeymapName::Meld, &[ov(KeySection::Meld, "esc", "none", 2)]);
    let t = meld_table(&map);
    assert!(!is_bound(t, Context::Comparison, "esc"));
    assert!(keys_of(t, Context::Comparison, "clear-selection").is_empty());
    assert_keys(t, Context::Sidebar, "close-sidebar", &["esc"]);
}

#[test]
fn ac22_vim_slash_none_removes_find_and_keeps_filter_files() {
    let map = merged(
        KeymapName::Vim,
        &[ov(KeySection::VimNormal, "/", "none", 2)],
    );
    let t = vim_normal(&map);
    assert!(!is_bound(t, Context::Comparison, "/"));
    assert!(keys_of(t, Context::Comparison, "find").is_empty());
    assert_keys(t, Context::Sidebar, "filter-files", &["/"]);
}

#[test]
fn ac22_none_on_a_sidebar_only_key_removes_the_sidebar_binding() {
    let map = merged(
        KeymapName::Vim,
        &[ov(KeySection::VimNormal, "r", "none", 2)],
    );
    let t = vim_normal(&map);
    assert!(!is_bound(t, Context::Sidebar, "r"));
    assert!(keys_of(t, Context::Sidebar, "restore-file").is_empty());
    assert_keys(t, Context::Sidebar, "discard-recovery", &["x"]);
}
