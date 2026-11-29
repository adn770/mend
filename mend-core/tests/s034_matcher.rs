//! S034: key sequence matching: prefixes, replay, counts, modes, panes (D031, D033, D036, D046,
//! D055, D056, D061, D063).

use mend_core::config::{KeyOverride, KeySection, KeymapName};
use mend_core::keymap::{
    Action, Focus, Interrupt, KeyCode, KeyEvent, KeySequence, Keymap, Matcher, MatcherState,
    Modifiers, Output, Situation, VimMode,
};

fn k(text: &str) -> KeyEvent {
    KeyEvent::parse(text).unwrap_or_else(|e| panic!("{text:?} should parse: {e}"))
}

fn act(a: Action) -> Output {
    Output::Action(a)
}

fn ed(text: &str) -> Output {
    Output::Editor(k(text))
}

/// The editor outputs for the keys of `text`, space separated.
fn eds(text: &str) -> Vec<Output> {
    text.split(' ').map(ed).collect()
}

fn vim() -> Matcher {
    Matcher::new(&Keymap::defaults(KeymapName::Vim))
}

fn meld() -> Matcher {
    Matcher::new(&Keymap::defaults(KeymapName::Meld))
}

fn at(focus: Focus, mode: VimMode) -> Situation {
    Situation { focus, mode }
}

fn right() -> Situation {
    at(Focus::RightPane, VimMode::Normal)
}

fn left() -> Situation {
    at(Focus::LeftPane, VimMode::Normal)
}

fn sidebar() -> Situation {
    at(Focus::Sidebar, VimMode::Normal)
}

fn insert() -> Situation {
    at(Focus::RightPane, VimMode::Insert)
}

fn visual() -> Situation {
    at(Focus::RightPane, VimMode::Visual)
}

/// Feeds the keys of `text` (space separated notation) in `situation`, one output list per key.
fn steps(m: &mut Matcher, text: &str, situation: Situation) -> Vec<Vec<Output>> {
    text.split(' ')
        .map(|key| m.key(k(key), situation))
        .collect()
}

/// Feeds the keys of `text` and joins the outputs.
fn feed(m: &mut Matcher, text: &str, situation: Situation) -> Vec<Output> {
    steps(m, text, situation).into_iter().flatten().collect()
}

fn empty_state() -> MatcherState {
    MatcherState {
        held: Vec::new(),
        count: None,
    }
}

fn repeat(output: &[Output], times: usize) -> Vec<Output> {
    output
        .iter()
        .copied()
        .cycle()
        .take(output.len() * times)
        .collect()
}

fn override_of(section: KeySection, keys: &str, action: &str) -> KeyOverride {
    KeyOverride {
        section,
        keys: KeySequence::parse(keys).expect("test keys parse"),
        action: action.to_string(),
        line: 1,
    }
}

// AC1

#[test]
fn ac1_key_that_is_no_prefix_passes_to_the_editor_at_once() {
    let mut m = vim();
    assert_eq!(m.key(k("x"), right()), vec![ed("x")]);
    assert_eq!(m.state(), empty_state());
    assert_eq!(m.key(k("ctrl+c"), right()), vec![ed("ctrl+c")]);
    assert_eq!(m.state(), empty_state());
}

#[test]
fn ac1_meld_typed_character_passes_to_the_editor_at_once() {
    let mut m = meld();
    assert_eq!(m.key(k("a"), right()), vec![ed("a")]);
    assert_eq!(m.state(), empty_state());
}

#[test]
fn ac1_the_start_of_an_editor_command_is_held() {
    for key in ["c", "y"] {
        let mut m = vim();
        assert_eq!(m.key(k(key), right()), vec![], "key {key}");
        assert_eq!(m.state().held, vec![k(key)], "key {key}");
    }
}

#[test]
fn ac1_a_held_editor_command_passes_whole_once_complete() {
    let cases = [
        ("c w", eds("c w")),
        ("c 3 w", eds("c w")),
        ("y 3 y", eds("y y")),
    ];
    for (keys, want) in cases {
        let mut m = vim();
        assert_eq!(feed(&mut m, keys, right()), want, "keys {keys}");
        assert_eq!(m.state(), empty_state(), "keys {keys}");
    }
}

// AC2

#[test]
fn ac2_proper_prefixes_are_held_and_nothing_is_passed() {
    let mut m = vim();
    assert_eq!(m.key(k("d"), right()), vec![]);
    assert_eq!(m.state().held, vec![k("d")]);
    let mut m = vim();
    assert_eq!(m.key(k("ctrl+w"), right()), vec![]);
    assert_eq!(m.state().held, vec![k("ctrl+w")]);
}

// AC3

#[test]
fn ac3_full_match_returns_the_action_and_holds_nothing() {
    let cases = [
        ("d o", Action::TakeChange),
        ("] c", Action::NextChange),
        ("ctrl+w l", Action::FocusRight),
    ];
    for (keys, action) in cases {
        let mut m = vim();
        let outs = steps(&mut m, keys, right());
        assert_eq!(outs, vec![vec![], vec![act(action)]], "keys {keys}");
        assert_eq!(m.state(), empty_state(), "keys {keys}");
    }
}

// AC4

#[test]
fn ac4_failed_prefix_replays_the_held_keys_and_the_new_key_in_order() {
    let mut m = vim();
    assert_eq!(steps(&mut m, "d w", right()), vec![vec![], eds("d w")]);
    assert_eq!(m.state(), empty_state());
    assert_eq!(
        steps(&mut m, "ctrl+w x", right()),
        vec![vec![], eds("ctrl+w x")]
    );
    assert_eq!(m.state(), empty_state());
}

#[test]
fn ac4_replay_keeps_the_events_as_they_arrived() {
    let mut m = vim();
    let question = KeyEvent::new(
        KeyCode::Char('?'),
        Modifiers {
            shift: true,
            ..Modifiers::default()
        },
    );
    assert_eq!(m.key(k("d"), right()), vec![]);
    assert_eq!(
        m.key(question, right()),
        vec![ed("d"), Output::Editor(question)]
    );
}

#[test]
fn ac4_a_digit_after_a_held_mend_prefix_is_replayed_with_it() {
    // Only an operator pending in the editor drops digits (AC19); a held mend prefix does not.
    for keys in ["ctrl+w 3", "] 3"] {
        let mut m = vim();
        assert_eq!(steps(&mut m, keys, right())[1], eds(keys), "keys {keys}");
        assert_eq!(m.state(), empty_state(), "keys {keys}");
    }
}

// AC5

#[test]
fn ac5_interleaved_stream_gives_mend_its_actions_and_the_editor_the_rest() {
    let mut m = vim();
    let mut got = Vec::new();
    got.extend(feed(&mut m, "d d", right()));
    got.extend(feed(&mut m, "d o", right()));
    got.extend(feed(&mut m, "] c", right()));
    got.extend(feed(&mut m, "d w", right()));
    got.extend(feed(&mut m, "d o", insert()));
    got.extend(feed(&mut m, "a b c", insert()));
    let want = [
        eds("d d"),
        vec![act(Action::TakeChange)],
        vec![act(Action::NextChange)],
        eds("d w"),
        eds("d o"),
        eds("a b c"),
    ]
    .concat();
    assert_eq!(got, want);
    assert_eq!(m.state(), empty_state());
}

// AC6

#[test]
fn ac6_count_is_held_and_the_next_command_runs_that_many_times() {
    let mut m = vim();
    assert_eq!(m.key(k("3"), right()), vec![]);
    assert_eq!(m.state().count, Some(3));
    assert_eq!(m.key(k("]"), right()), vec![]);
    assert_eq!(m.key(k("c"), right()), vec![act(Action::NextChange); 3]);
    assert_eq!(m.state(), empty_state());
}

#[test]
fn ac6_count_repeats_editor_commands() {
    let cases = [
        ("3 j", eds("j"), 3),
        ("2 d d", eds("d d"), 2),
        ("5 x", eds("x"), 5),
        ("2 d w", eds("d w"), 2),
    ];
    for (keys, command, times) in cases {
        let mut m = vim();
        let got = feed(&mut m, keys, right());
        assert_eq!(got, repeat(&command, times), "keys {keys}");
        assert_eq!(m.state(), empty_state(), "keys {keys}");
    }
}

#[test]
fn ac6_count_repeats_mend_actions_of_two_keys_and_ctrl_sequences() {
    let mut m = vim();
    assert_eq!(
        feed(&mut m, "2 d o", right()),
        vec![act(Action::TakeChange); 2]
    );
    assert_eq!(
        feed(&mut m, "2 ctrl+w l", right()),
        vec![act(Action::FocusRight); 2]
    );
}

#[test]
fn ac6_multi_digit_count_and_zero_inside_a_count() {
    let mut m = vim();
    assert_eq!(feed(&mut m, "1 2 j", right()), vec![ed("j"); 12]);
    assert_eq!(feed(&mut m, "1 0 j", right()), vec![ed("j"); 10]);
}

#[test]
fn ac6_leading_zero_is_not_a_count() {
    let mut m = vim();
    assert_eq!(m.key(k("0"), right()), vec![ed("0")]);
    assert_eq!(m.state(), empty_state());
}

#[test]
fn ac6_a_digit_inside_a_mend_prefix_is_not_a_count() {
    let mut m = vim();
    let got = steps(&mut m, "] 3 c", right());
    assert_eq!(got[..2], [vec![], eds("] 3")]);
    assert!(
        !got.concat().contains(&act(Action::NextChange)),
        "got {got:?}"
    );
    assert_eq!(m.state().count, None);
}

#[test]
fn ac6_a_count_before_a_failed_sequence_replays_it_once() {
    for keys in ["3 ctrl+w x", "3 d z"] {
        let mut m = vim();
        let want = eds(keys.split_once(' ').map(|(_, rest)| rest).unwrap_or(keys));
        assert_eq!(feed(&mut m, keys, right()), want, "keys {keys}");
        assert_eq!(m.state(), empty_state(), "keys {keys}");
    }
}

#[test]
fn ac6_a_count_before_a_binding_of_the_other_pane_replays_it_once() {
    let mut m = vim();
    assert_eq!(feed(&mut m, "3 d o", left()), eds("d o"));
    assert_eq!(m.state(), empty_state());
}

// AC7

#[test]
fn ac7_count_of_one_thousand_or_more_is_reduced_to_999() {
    let mut m = vim();
    assert_eq!(feed(&mut m, "1 0 0 0 j", right()), vec![ed("j"); 999]);
    assert_eq!(feed(&mut m, "9 9 9 9 9 j", right()), vec![ed("j"); 999]);
    assert_eq!(feed(&mut m, "9 9 9 j", right()), vec![ed("j"); 999]);
}

#[test]
fn ac7_count_of_one_runs_the_command_once() {
    let mut m = vim();
    assert_eq!(feed(&mut m, "1 j", right()), vec![ed("j")]);
    assert_eq!(
        feed(&mut m, "1 ] c", right()),
        vec![act(Action::NextChange)]
    );
}

// AC8

#[test]
fn ac8_count_inside_an_operator_acts_as_without_the_count() {
    let mut m = vim();
    assert_eq!(
        steps(&mut m, "d 3 w", right()),
        vec![vec![], vec![], eds("d w")]
    );
    assert_eq!(m.state(), empty_state());
}

// AC9

#[test]
fn ac9_vim_insert_mode_passes_every_key_to_the_editor() {
    let mut m = vim();
    assert_eq!(feed(&mut m, "d o", insert()), eds("d o"));
    assert_eq!(feed(&mut m, "] c", insert()), eds("] c"));
    assert_eq!(feed(&mut m, "ctrl+w l", insert()), eds("ctrl+w l"));
    assert_eq!(m.key(k("3"), insert()), vec![ed("3")]);
    assert_eq!(m.state(), empty_state());
}

#[test]
fn ac9_vim_visual_mode_passes_every_key_to_the_editor() {
    let mut m = vim();
    assert_eq!(feed(&mut m, "d o", visual()), eds("d o"));
    assert_eq!(feed(&mut m, "] c", visual()), eds("] c"));
    assert_eq!(m.key(k("3"), visual()), vec![ed("3")]);
    assert_eq!(m.state(), empty_state());
}

#[test]
fn ac9_vim_mend_bindings_work_again_in_normal_mode() {
    let mut m = vim();
    assert_eq!(feed(&mut m, "d o", insert()), eds("d o"));
    assert_eq!(feed(&mut m, "d o", right()), vec![act(Action::TakeChange)]);
}

// AC10

#[test]
fn ac10_meld_bindings_match_in_both_panes_and_in_the_sidebar() {
    for situation in [left(), right(), sidebar()] {
        let mut m = meld();
        assert_eq!(
            m.key(k("ctrl+s"), situation),
            vec![act(Action::Save)],
            "{situation:?}"
        );
    }
}

#[test]
fn ac10_meld_keys_that_match_nothing_are_passed_on() {
    for situation in [left(), right()] {
        let mut m = meld();
        assert_eq!(m.key(k("a"), situation), vec![ed("a")]);
        assert_eq!(m.key(k("ctrl+c"), situation), vec![ed("ctrl+c")]);
        assert_eq!(m.key(k("up"), situation), vec![ed("up")]);
        assert_eq!(m.key(k("enter"), situation), vec![ed("enter")]);
        assert_eq!(m.state(), empty_state());
    }
}

#[test]
fn ac10_meld_has_no_counts() {
    let mut m = meld();
    assert_eq!(m.key(k("3"), right()), vec![ed("3")]);
    assert_eq!(m.state(), empty_state());
}

// AC11

#[test]
fn ac11_vim_take_change_matches_only_in_the_right_pane() {
    let mut m = vim();
    assert_eq!(feed(&mut m, "d o", right()), vec![act(Action::TakeChange)]);
    assert_eq!(feed(&mut m, "d o", left()), eds("d o"));
    assert_eq!(m.state(), empty_state());
}

#[test]
fn ac11_vim_put_change_matches_only_in_the_left_pane() {
    let mut m = vim();
    assert_eq!(feed(&mut m, "d p", left()), vec![act(Action::PutChange)]);
    assert_eq!(feed(&mut m, "d p", right()), eds("d p"));
    assert_eq!(m.state(), empty_state());
}

#[test]
fn ac11_meld_alt_right_is_put_change_in_the_left_pane_and_passed_on_in_the_right() {
    let mut m = meld();
    assert_eq!(m.key(k("alt+right"), left()), vec![act(Action::PutChange)]);
    assert_eq!(m.key(k("alt+right"), right()), vec![ed("alt+right")]);
}

#[test]
fn ac11_meld_take_change_matches_only_in_the_right_pane() {
    let mut m = meld();
    assert_eq!(
        m.key(k("alt+shift+right"), right()),
        vec![act(Action::TakeChange)]
    );
    assert_eq!(
        m.key(k("alt+shift+right"), left()),
        vec![ed("alt+shift+right")]
    );
}

// AC12

#[test]
fn ac12_matching_is_exact_on_modifiers() {
    let mut m = meld();
    assert_eq!(m.key(k("alt+down"), right()), vec![act(Action::NextChange)]);
    assert_eq!(
        m.key(k("alt+shift+down"), right()),
        vec![act(Action::NextFile)]
    );
    assert_eq!(m.key(k("ctrl+z"), right()), vec![act(Action::Undo)]);
    assert_eq!(m.key(k("ctrl+shift+z"), right()), vec![act(Action::Redo)]);
}

#[test]
fn ac12_a_missing_or_extra_modifier_does_not_match() {
    let mut m = meld();
    assert_eq!(
        m.key(k("alt+up"), right()),
        vec![act(Action::PreviousChange)]
    );
    assert_eq!(m.key(k("alt+ctrl+up"), right()), vec![ed("ctrl+alt+up")]);
    assert_eq!(m.key(k("shift+z"), right()), vec![ed("shift+z")]);
    assert_eq!(m.key(k("ctrl+alt+z"), right()), vec![ed("ctrl+alt+z")]);
}

#[test]
fn ac12_a_capital_letter_event_matches_its_shift_binding() {
    // Shift on a symbol or a capital is normalized before comparing (S031).
    let mut m = vim();
    let capital_n = KeyEvent::new(KeyCode::Char('N'), Modifiers::default());
    assert_eq!(m.key(capital_n, right()), vec![act(Action::FindPrevious)]);
    let shifted_question = KeyEvent::new(
        KeyCode::Char('?'),
        Modifiers {
            shift: true,
            ..Modifiers::default()
        },
    );
    assert_eq!(
        m.key(shifted_question, right()),
        vec![act(Action::ShowKeys)]
    );
}

// AC13

#[test]
fn ac13_a_binding_added_by_an_override_matches() {
    let map = Keymap::with_overrides(
        KeymapName::Vim,
        &[override_of(KeySection::VimNormal, "z z", "save")],
    )
    .expect("override is valid");
    let mut m = Matcher::new(&map);
    assert_eq!(
        steps(&mut m, "z z", right()),
        vec![vec![], vec![act(Action::Save)]]
    );
}

#[test]
fn ac13_meld_override_added_binding_matches() {
    let map = Keymap::with_overrides(
        KeymapName::Meld,
        &[override_of(KeySection::Meld, "ctrl+h", "next-file")],
    )
    .expect("override is valid");
    let mut m = Matcher::new(&map);
    assert_eq!(m.key(k("ctrl+h"), right()), vec![act(Action::NextFile)]);
}

#[test]
fn ac13_a_binding_removed_with_none_is_passed_to_the_editor() {
    let map = Keymap::with_overrides(
        KeymapName::Meld,
        &[override_of(KeySection::Meld, "ctrl+s", "none")],
    )
    .expect("override is valid");
    let mut m = Matcher::new(&map);
    assert_eq!(m.key(k("ctrl+s"), right()), vec![ed("ctrl+s")]);

    let map = Keymap::with_overrides(
        KeymapName::Vim,
        &[override_of(KeySection::VimNormal, "d o", "none")],
    )
    .expect("override is valid");
    let mut m = Matcher::new(&map);
    assert_eq!(feed(&mut m, "d o", right()), eds("d o"));
}

// AC14

#[test]
fn ac14_kitty_only_binding_matches_only_while_the_protocol_is_active() {
    let mut m = meld();
    assert_eq!(m.key(k("ctrl+i"), right()), vec![ed("ctrl+i")]);
    m.set_kitty(true);
    assert_eq!(m.key(k("ctrl+i"), right()), vec![act(Action::GoToLine)]);
    m.set_kitty(false);
    assert_eq!(m.key(k("ctrl+i"), right()), vec![ed("ctrl+i")]);
}

// AC15

#[test]
fn ac15_state_is_the_held_keys_and_the_count() {
    let mut m = vim();
    assert_eq!(m.state(), empty_state());
    m.key(k("3"), right());
    assert_eq!(
        m.state(),
        MatcherState {
            held: vec![],
            count: Some(3)
        }
    );
    m.key(k("d"), right());
    assert_eq!(
        m.state(),
        MatcherState {
            held: vec![k("d")],
            count: Some(3)
        }
    );
}

#[test]
fn ac15_the_same_event_stream_gives_the_same_outputs_and_state() {
    let stream = "d d d o 3 ] c d w ctrl+w x 2 d d u";
    let mut a = vim();
    let mut b = vim();
    assert_eq!(feed(&mut a, stream, right()), feed(&mut b, stream, right()));
    assert_eq!(a.state(), b.state());
}

#[test]
fn ac15_a_clone_continues_exactly_like_the_original() {
    let mut a = vim();
    feed(&mut a, "3 d", right());
    let mut b = a.clone();
    assert_eq!(a.state(), b.state());
    assert_eq!(feed(&mut a, "d", right()), feed(&mut b, "d", right()));
    assert_eq!(a.state(), b.state());
}

// AC16

#[test]
fn ac16_failed_sequence_is_replayed_whole_and_not_examined_again() {
    let mut m = vim();
    assert_eq!(
        steps(&mut m, "d d o", right()),
        vec![vec![], eds("d d"), eds("o")]
    );
    assert_eq!(m.state(), empty_state());
}

#[test]
fn ac16_the_key_after_a_replay_starts_afresh() {
    let mut m = vim();
    assert_eq!(
        steps(&mut m, "d d d o", right()),
        vec![vec![], eds("d d"), vec![], vec![act(Action::TakeChange)]]
    );
}

// AC17

#[test]
fn ac17_esc_discards_the_held_keys_and_still_reaches_the_editor() {
    let mut m = vim();
    assert_eq!(m.key(k("d"), right()), vec![]);
    assert_eq!(m.key(k("esc"), right()), vec![ed("esc")]);
    assert_eq!(m.state(), empty_state());
    assert_eq!(m.key(k("o"), right()), vec![ed("o")]);
}

#[test]
fn ac17_esc_discards_a_count() {
    let mut m = vim();
    m.key(k("3"), right());
    assert_eq!(m.key(k("esc"), right()), vec![ed("esc")]);
    assert_eq!(m.state(), empty_state());
    assert_eq!(m.key(k("j"), right()), vec![ed("j")]);
}

#[test]
fn ac17_other_events_discard_held_keys_and_send_the_editor_an_esc() {
    for event in [
        Interrupt::FocusChange,
        Interrupt::MouseClick,
        Interrupt::FileSwitch,
        Interrupt::Refresh,
    ] {
        let mut m = vim();
        m.key(k("d"), right());
        assert_eq!(m.interrupt(event), vec![ed("esc")], "{event:?}");
        assert_eq!(m.state(), empty_state(), "{event:?}");
        // The `d` is gone: `o` does not complete `d o`.
        assert_eq!(m.key(k("o"), right()), vec![ed("o")], "{event:?}");
    }
}

#[test]
fn ac17_interrupt_discards_a_count_and_sends_esc_even_when_nothing_is_held() {
    let mut m = vim();
    m.key(k("3"), right());
    assert_eq!(m.interrupt(Interrupt::FocusChange), vec![ed("esc")]);
    assert_eq!(m.state(), empty_state());
    assert_eq!(m.interrupt(Interrupt::Refresh), vec![ed("esc")]);
}

#[test]
fn ac17_interrupt_discards_a_held_mend_prefix_and_a_count_with_an_operator() {
    for keys in ["ctrl+w", "3 d", "]"] {
        let mut m = vim();
        feed(&mut m, keys, right());
        assert_eq!(
            m.interrupt(Interrupt::FileSwitch),
            vec![ed("esc")],
            "keys {keys}"
        );
        assert_eq!(m.state(), empty_state(), "keys {keys}");
        assert_eq!(m.key(k("l"), right()), vec![ed("l")], "keys {keys}");
    }
}

#[test]
fn ac17_meld_interrupt_sends_esc_and_leaves_nothing_held() {
    for event in [
        Interrupt::FocusChange,
        Interrupt::MouseClick,
        Interrupt::FileSwitch,
        Interrupt::Refresh,
    ] {
        let mut m = meld();
        assert_eq!(m.interrupt(event), vec![ed("esc")], "{event:?}");
        assert_eq!(m.state(), empty_state(), "{event:?}");
        assert_eq!(m.key(k("ctrl+s"), right()), vec![act(Action::Save)]);
    }
}

// AC18

#[test]
fn ac18_character_argument_commands_are_complete_after_one_more_key() {
    for keys in ["f x", "t x", "f 3"] {
        let mut m = vim();
        let got = steps(&mut m, keys, right());
        assert_eq!(got.concat(), eds(keys), "keys {keys}");
        assert_eq!(m.state(), empty_state(), "keys {keys}");
    }
}

#[test]
fn ac18_a_count_applies_to_the_whole_character_argument_command() {
    let mut m = vim();
    assert_eq!(feed(&mut m, "2 f x", right()), repeat(&eds("f x"), 2));
    assert_eq!(feed(&mut m, "3 t x", right()), repeat(&eds("t x"), 3));
    assert_eq!(m.state(), empty_state());
}

#[test]
fn ac18_a_command_is_not_complete_before_its_argument() {
    let mut m = vim();
    m.key(k("2"), right());
    assert_eq!(m.key(k("f"), right()), vec![]);
    assert_eq!(m.key(k("x"), right()), eds("f x f x"));
}

#[test]
fn ac18_a_count_waits_for_the_end_of_an_operator_command() {
    let mut m = vim();
    m.key(k("2"), right());
    assert_eq!(m.key(k("d"), right()), vec![]);
    assert_eq!(m.state().count, Some(2));
    assert_eq!(m.key(k("d"), right()), eds("d d d d"));
}

#[test]
fn ac18_r_takes_a_character_argument() {
    let mut m = vim();
    assert_eq!(feed(&mut m, "2 r x", right()), repeat(&eds("r x"), 2));
    assert_eq!(m.state(), empty_state());
}

// AC19

#[test]
fn ac19_digits_after_an_operator_are_discarded_and_the_command_continues() {
    let mut m = vim();
    assert_eq!(m.key(k("d"), right()), vec![]);
    assert_eq!(m.key(k("3"), right()), vec![]);
    assert_eq!(m.state().held, vec![k("d")]);
    assert_eq!(m.key(k("w"), right()), eds("d w"));
}

#[test]
fn ac19_several_digits_after_an_operator_are_all_discarded() {
    let mut m = vim();
    assert_eq!(feed(&mut m, "d 1 2 w", right()), eds("d w"));
}

#[test]
fn ac19_a_count_before_the_operator_still_applies() {
    let mut m = vim();
    assert_eq!(feed(&mut m, "2 d 3 w", right()), eds("d w d w"));
}

// AC20

#[test]
fn ac20_unbound_sidebar_key_is_ignored() {
    let mut m = vim();
    assert_eq!(m.key(k("z"), sidebar()), vec![]);
    assert_eq!(m.state(), empty_state());
    let mut m = meld();
    assert_eq!(m.key(k("a"), sidebar()), vec![]);
    assert_eq!(m.key(k("ctrl+c"), sidebar()), vec![]);
    assert_eq!(m.state(), empty_state());
}

#[test]
fn ac20_pane_only_bindings_do_not_work_in_the_sidebar() {
    let mut m = vim();
    assert_eq!(feed(&mut m, "d o", sidebar()), vec![]);
    assert_eq!(m.state(), empty_state());
}

#[test]
fn ac20_sidebar_keys_and_global_actions_match() {
    let mut m = vim();
    assert_eq!(m.key(k("j"), sidebar()), vec![act(Action::SidebarDown)]);
    assert_eq!(m.key(k("enter"), sidebar()), vec![act(Action::OpenFile)]);
    assert_eq!(m.key(k("G"), sidebar()), vec![act(Action::SidebarLast)]);
    assert_eq!(m.key(k("-"), sidebar()), vec![act(Action::ToggleSidebar)]);
    assert_eq!(
        feed(&mut m, "ctrl+w l", sidebar()),
        vec![act(Action::FocusRight)]
    );
    let mut m = meld();
    assert_eq!(m.key(k("down"), sidebar()), vec![act(Action::SidebarDown)]);
}

// AC21

#[test]
fn ac21_vim_count_moves_the_sidebar_selection() {
    let mut m = vim();
    assert_eq!(m.key(k("3"), sidebar()), vec![]);
    assert_eq!(m.state().count, Some(3));
    assert_eq!(m.key(k("j"), sidebar()), vec![act(Action::SidebarDown); 3]);
    assert_eq!(m.state(), empty_state());
}

// AC22

#[test]
fn ac22_without_kitty_ctrl_l_is_go_to_line_and_ctrl_o_is_focus_next() {
    for situation in [right(), left()] {
        let mut m = meld();
        assert_eq!(
            m.key(k("ctrl+l"), situation),
            vec![act(Action::GoToLine)],
            "{situation:?}"
        );
        assert_eq!(
            m.key(k("ctrl+o"), situation),
            vec![act(Action::FocusNext)],
            "{situation:?}"
        );
    }
}

#[test]
fn ac22_without_kitty_ctrl_o_is_focus_next_in_the_sidebar() {
    let mut m = meld();
    assert_eq!(m.key(k("ctrl+o"), sidebar()), vec![act(Action::FocusNext)]);
}

// AC23

#[test]
fn ac23_a_count_before_a_command_leaving_normal_mode_sends_it_once() {
    let cases = [
        ("3 o", eds("o")),
        ("3 i", eds("i")),
        ("3 v", eds("v")),
        ("2 c w", eds("c w")),
        ("4 a", eds("a")),
        ("4 A", eds("A")),
        ("4 I", eds("I")),
        ("4 O", eds("O")),
        ("4 V", eds("V")),
        ("2 c i w", eds("c i w")),
        ("2 c f x", eds("c f x")),
    ];
    for (keys, want) in cases {
        let mut m = vim();
        assert_eq!(feed(&mut m, keys, right()), want, "keys {keys}");
        assert_eq!(m.state(), empty_state(), "keys {keys}");
    }
}

#[test]
fn ac23_a_count_before_a_command_staying_in_normal_mode_still_repeats() {
    let mut m = vim();
    assert_eq!(feed(&mut m, "3 j", right()), vec![ed("j"); 3]);
    assert_eq!(feed(&mut m, "2 d d", right()), repeat(&eds("d d"), 2));
}
