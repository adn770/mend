//! S077 AC1: the tmux configuration file holds the README's three lines (D074).

use std::path::Path;

#[test]
fn ac1_the_file_holds_exactly_the_three_lines_of_the_readme() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tmux/readme.conf");
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()));
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(
        lines,
        [
            "set -g focus-events on",
            "set -g set-clipboard on",
            "set -as terminal-features \",xterm*:RGB\"",
        ]
    );
}
