//! S086: the keys of history mode: their default bindings in both keymaps, where they apply
//! (the commit list and the message panel take the sidebar's keys, the review keys work
//! everywhere) and the History topic of the keys overlay (D036, D046, D050, D070, D076).

use mend_core::config::{KeySection, KeymapName};
use mend_core::keymap::{
    Action, Focus, KeyEvent, KeySequence, Keymap, Matcher, Output, Situation, Topic, VimMode,
};

const HISTORY_ACTIONS: [Action; 5] = [
    Action::ToggleHistory,
    Action::NextCommit,
    Action::PreviousCommit,
    Action::ToggleNavigator,
    Action::ToggleDetails,
];

const REGIONS: [Focus; 5] = [
    Focus::Sidebar,
    Focus::CommitList,
    Focus::MessagePanel,
    Focus::LeftPane,
    Focus::RightPane,
];

fn k(text: &str) -> KeyEvent {
    KeyEvent::parse(text).unwrap_or_else(|e| panic!("{text:?} should parse: {e}"))
}

fn sequence(text: &str) -> KeySequence {
    KeySequence::parse(text).unwrap_or_else(|e| panic!("{text:?} should parse: {e}"))
}

fn section(name: KeymapName) -> KeySection {
    match name {
        KeymapName::Meld => KeySection::Meld,
        KeymapName::Vim => KeySection::VimNormal,
    }
}

/// Every key sequence the default table of `name` binds to `action`, in any context.
fn keys_of(name: KeymapName, action: Action) -> Vec<KeySequence> {
    let keymap = Keymap::defaults(name);
    let table = keymap.table(section(name)).expect("the table");
    table
        .listing()
        .into_iter()
        .flat_map(|context| context.bindings)
        .filter(|binding| binding.action == Some(action))
        .map(|binding| binding.keys)
        .collect()
}

fn matcher(name: KeymapName) -> Matcher {
    Matcher::new(&Keymap::defaults(name))
}

fn at(focus: Focus) -> Situation {
    Situation {
        focus,
        mode: VimMode::Normal,
    }
}

fn act(action: Action) -> Vec<Output> {
    vec![Output::Action(action)]
}

// AC5: next-commit and previous-commit

#[test]
fn ac5_next_and_previous_commit_have_the_meld_keys() {
    assert_eq!(
        keys_of(KeymapName::Meld, Action::NextCommit),
        [sequence("ctrl+shift+down")]
    );
    assert_eq!(
        keys_of(KeymapName::Meld, Action::PreviousCommit),
        [sequence("ctrl+shift+up")]
    );
}

#[test]
fn ac5_next_and_previous_commit_have_the_vim_keys() {
    assert_eq!(
        keys_of(KeymapName::Vim, Action::NextCommit),
        [sequence("] l")]
    );
    assert_eq!(
        keys_of(KeymapName::Vim, Action::PreviousCommit),
        [sequence("[ l")]
    );
}

#[test]
fn ac5_the_commit_keys_work_from_every_region() {
    for (name, next, previous) in [
        (KeymapName::Meld, "ctrl+shift+down", "ctrl+shift+up"),
        (KeymapName::Vim, "] l", "[ l"),
    ] {
        for focus in REGIONS {
            for (text, action) in [
                (next, Action::NextCommit),
                (previous, Action::PreviousCommit),
            ] {
                let mut m = matcher(name);
                let outputs: Vec<Output> = text
                    .split(' ')
                    .flat_map(|key| m.key(k(key), at(focus)))
                    .collect();
                assert_eq!(outputs, act(action), "{name:?} {text} in {focus:?}");
            }
        }
    }
}

// AC7: toggle-navigator and toggle-details

#[test]
fn ac7_toggle_navigator_has_its_keys() {
    assert_eq!(
        keys_of(KeymapName::Meld, Action::ToggleNavigator),
        [sequence("ctrl+shift+b")]
    );
    assert_eq!(
        keys_of(KeymapName::Vim, Action::ToggleNavigator),
        [sequence("_")]
    );
}

#[test]
fn ac7_toggle_navigator_works_from_every_region() {
    for (name, key) in [(KeymapName::Meld, "ctrl+shift+b"), (KeymapName::Vim, "_")] {
        for focus in REGIONS {
            let mut m = matcher(name);
            assert_eq!(
                m.key(k(key), at(focus)),
                act(Action::ToggleNavigator),
                "{name:?} in {focus:?}"
            );
        }
    }
}

#[test]
fn ac7_toggle_details_is_i_in_both_keymaps() {
    for name in [KeymapName::Meld, KeymapName::Vim] {
        assert_eq!(
            keys_of(name, Action::ToggleDetails),
            [sequence("i")],
            "{name:?}"
        );
    }
}

#[test]
fn ac7_toggle_details_acts_with_the_commit_list_or_the_message_panel_focused() {
    for name in [KeymapName::Meld, KeymapName::Vim] {
        for focus in [Focus::CommitList, Focus::MessagePanel] {
            let mut m = matcher(name);
            assert_eq!(
                m.key(k("i"), at(focus)),
                act(Action::ToggleDetails),
                "{name:?} in {focus:?}"
            );
        }
    }
}

#[test]
fn ac7_i_still_reaches_the_editor_in_a_pane() {
    for name in [KeymapName::Meld, KeymapName::Vim] {
        for focus in [Focus::LeftPane, Focus::RightPane] {
            let mut m = matcher(name);
            assert_eq!(
                m.key(k("i"), at(focus)),
                vec![Output::Editor(k("i"))],
                "{name:?} in {focus:?}"
            );
        }
    }
}

// AC2: the sidebar's keys move the commit list and scroll the message

#[test]
fn ac2_the_sidebar_keys_work_in_the_commit_list_and_the_message_panel() {
    for name in [KeymapName::Meld, KeymapName::Vim] {
        for focus in [Focus::CommitList, Focus::MessagePanel] {
            for (key, action) in [
                ("up", Action::SidebarUp),
                ("k", Action::SidebarUp),
                ("down", Action::SidebarDown),
                ("j", Action::SidebarDown),
                ("home", Action::SidebarFirst),
                ("end", Action::SidebarLast),
                ("G", Action::SidebarLast),
            ] {
                let mut m = matcher(name);
                assert_eq!(
                    m.key(k(key), at(focus)),
                    act(action),
                    "{name:?} {key} in {focus:?}"
                );
            }
        }
    }
}

// AC8: the review keys work in every region of history mode

#[test]
fn ac8_the_review_keys_work_with_the_commit_list_focused() {
    for (name, keys) in [
        (
            KeymapName::Meld,
            [
                ("alt+shift+down", Action::NextFile),
                ("alt+shift+up", Action::PreviousFile),
                ("ctrl+p", Action::ShowKeys),
            ],
        ),
        (
            KeymapName::Vim,
            [
                ("] f", Action::NextFile),
                ("[ f", Action::PreviousFile),
                ("?", Action::ShowKeys),
            ],
        ),
    ] {
        for (text, action) in keys {
            let mut m = matcher(name);
            let outputs: Vec<Output> = text
                .split(' ')
                .flat_map(|key| m.key(k(key), at(Focus::CommitList)))
                .collect();
            assert_eq!(outputs, act(action), "{name:?} {text}");
        }
    }
}

// AC10: the History topic

#[test]
fn ac10_toggle_history_has_its_keys() {
    assert_eq!(
        keys_of(KeymapName::Meld, Action::ToggleHistory),
        [sequence("ctrl+n")]
    );
    assert_eq!(
        keys_of(KeymapName::Vim, Action::ToggleHistory),
        [sequence("g l")]
    );
}

#[test]
fn ac10_the_history_actions_are_listed_under_the_history_topic() {
    for action in HISTORY_ACTIONS {
        assert_eq!(action.topic(), Topic::History, "{}", action.name());
    }
    assert_eq!(Topic::History.title(), "History");
}

#[test]
fn ac10_the_history_actions_have_their_names() {
    for (name, action) in [
        ("toggle-history", Action::ToggleHistory),
        ("next-commit", Action::NextCommit),
        ("previous-commit", Action::PreviousCommit),
        ("toggle-navigator", Action::ToggleNavigator),
        ("toggle-details", Action::ToggleDetails),
    ] {
        assert_eq!(Action::parse(name), Ok(action));
        assert_eq!(action.name(), name);
    }
}

#[test]
fn ac10_the_history_topic_is_one_of_the_overlays_topics() {
    assert!(Topic::ALL.contains(&Topic::History));
}
