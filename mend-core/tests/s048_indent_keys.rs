//! S048: the vim normal-mode commands `>>` and `<<`, which mend carries out itself, are complete
//! commands to the matcher, so a count sends them that many times (AC4; D056, D057).

use mend_core::config::KeymapName;
use mend_core::keymap::{
    Focus, KeyEvent, Keymap, Matcher, MatcherState, Output, Situation, VimMode,
};

fn k(text: &str) -> KeyEvent {
    KeyEvent::parse(text).unwrap_or_else(|e| panic!("{text:?} should parse: {e}"))
}

fn right() -> Situation {
    Situation {
        focus: Focus::RightPane,
        mode: VimMode::Normal,
    }
}

#[test]
fn ac4_a_count_before_double_greater_or_less_than_sends_the_command_that_many_times() {
    for (keys, times) in [("3 > >", 3), ("2 < <", 2), ("> >", 1), ("< <", 1)] {
        let mut m = Matcher::new(&Keymap::defaults(KeymapName::Vim));
        let got: Vec<Output> = keys
            .split(' ')
            .flat_map(|key| m.key(k(key), right()))
            .collect();
        let command: Vec<Output> = keys
            .split(' ')
            .filter(|key| !key.starts_with(|c: char| c.is_ascii_digit()))
            .map(|key| Output::Editor(k(key)))
            .collect();
        let expected: Vec<Output> = std::iter::repeat_n(command, times).flatten().collect();
        assert_eq!(got, expected, "keys {keys}");
        assert_eq!(
            m.state(),
            MatcherState {
                held: Vec::new(),
                count: None
            },
            "keys {keys}"
        );
    }
}
