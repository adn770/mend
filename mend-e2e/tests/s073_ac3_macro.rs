//! S073 AC3: `snapshot!(mend, "step")` asserts the styled snapshot with `insta` under the name
//! `<test>__<step>`, the test being the calling test function. The stored snapshots are in
//! `tests/snapshots/`, written by hand from `Screen::styled` of the screens below.
//!
//! The macro takes anything with `screen()` and `profile()`, as `Mend` has, so that these tests
//! need no terminal.

mod gallery_support;

use gallery_support::*;
use mend_e2e::{Screen, snapshot};

/// What the macro needs of a `Mend`.
struct Stand {
    screen: Screen,
}

impl Stand {
    fn screen(&self) -> Screen {
        self.screen.clone()
    }
    fn profile(&self) -> &str {
        "iterm2"
    }
}

#[test]
#[ignore = "full e2e suite"]
fn ac3_the_macro_asserts_each_step_under_the_test_and_step_name() {
    let first = Stand { screen: row("one") };
    snapshot!(first, "first");
    let second = Stand { screen: row("two") };
    snapshot!(second, "second");
}
