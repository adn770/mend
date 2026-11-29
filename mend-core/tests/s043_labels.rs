//! S043: the fixed labels kept next to the keys that have no action, in mend-core's key table
//! (AC10; D017, D018, D050, D055, D063).

use mend_core::config::{KeySection, KeymapName};
use mend_core::keymap::{Context, Keymap};

fn labels(name: KeymapName, section: KeySection, context: Context) -> Vec<(String, &'static str)> {
    Keymap::defaults(name)
        .table(section)
        .unwrap()
        .listing()
        .into_iter()
        .filter(|l| l.context == context)
        .flat_map(|l| l.bindings)
        .map(|b| (b.keys.to_string(), b.label()))
        .collect()
}

fn owned(pairs: &[(&str, &'static str)]) -> Vec<(String, &'static str)> {
    pairs.iter().map(|(k, l)| (k.to_string(), *l)).collect()
}

const PROMPTS: [(&str, &str); 6] = [
    ("s", "save all"),
    ("d", "discard"),
    ("o", "overwrite"),
    ("r", "reload"),
    ("c", "cancel"),
    ("esc", "cancel"),
];

const FIND: [(&str, &str); 4] = [
    ("enter", "next match"),
    ("up", "previous match"),
    ("down", "next match"),
    ("esc", "close"),
];

#[test]
fn ac10_prompt_answers_have_fixed_labels_in_both_keymaps() {
    assert_eq!(
        labels(KeymapName::Meld, KeySection::Meld, Context::Prompts),
        owned(&PROMPTS)
    );
    assert_eq!(
        labels(KeymapName::Vim, KeySection::VimNormal, Context::Prompts),
        owned(&PROMPTS)
    );
}

#[test]
fn ac10_find_bar_keys_have_fixed_labels_in_both_keymaps() {
    assert_eq!(
        labels(KeymapName::Meld, KeySection::Meld, Context::FindBar),
        owned(&FIND)
    );
    assert_eq!(
        labels(KeymapName::Vim, KeySection::VimNormal, Context::FindBar),
        owned(&FIND)
    );
}

#[test]
fn ac10_a_binding_with_an_action_is_labelled_with_the_action_label() {
    for (name, section) in [
        (KeymapName::Meld, KeySection::Meld),
        (KeymapName::Vim, KeySection::VimNormal),
    ] {
        let keymap = Keymap::defaults(name);
        let listing = keymap.table(section).unwrap().listing();
        for l in &listing {
            let fixed = matches!(l.context, Context::Prompts | Context::FindBar);
            for b in &l.bindings {
                match b.action {
                    Some(action) => {
                        assert!(
                            !fixed,
                            "{name:?}: {} has an action in {:?}",
                            b.keys, l.context
                        );
                        assert_eq!(b.label(), action.label(), "{name:?}: {}", b.keys);
                    }
                    None => assert!(fixed, "{name:?}: {} has no action", b.keys),
                }
            }
        }
        assert!(
            listing
                .iter()
                .any(|l| l.context == Context::Comparison && !l.bindings.is_empty()),
            "{name:?}: no comparison bindings checked"
        );
    }
}
