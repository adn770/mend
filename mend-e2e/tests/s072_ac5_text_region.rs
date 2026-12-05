//! S072 AC5: `text()` and `region()` (D072).

mod common;

use common::build::{self, painted, plain};
use common::start;
use mend_e2e::{Attrs, Color, Snapshot, Term};

#[test]
#[ignore = "full e2e suite"]
fn ac5_text_gives_the_text_only() {
    let screen = build::text_screen(&["ab ", "cde", "   "]);
    assert_eq!(screen.text(), "ab\ncde\n");
    let styled_cells = build::screen(
        2,
        vec![
            painted('x', Color::Indexed(1), Color::Indexed(2), Attrs::default()),
            plain('y'),
        ],
    );
    assert_eq!(styled_cells.text(), "xy");
}

#[test]
#[ignore = "full e2e suite"]
fn ac5_a_region_has_the_rectangles_size_text_and_styles() {
    let red = painted('#', Color::Indexed(1), Color::Default, Attrs::default());
    let mut cells: Vec<_> = "abcdef".chars().map(plain).collect();
    cells.extend("ghijkl".chars().map(plain));
    cells[7] = red; // column 1, row 1: the `h`
    cells[7].ch = 'H';
    let screen = build::screen(6, cells);
    let region = screen.region(1, 1, 3, 1);
    let lines: Vec<&str> = region.lines().collect();
    assert!(lines[0].starts_with("── 3x1 · "), "{region}");
    assert_eq!(lines[1], "Hij");
    assert_eq!(lines[2], "── styles ──");
    assert_eq!(lines[3], "abb");
    assert_eq!(lines[4], "── legend ──");
    assert_eq!(lines[5], "a  fg p1  bg default");
    assert_eq!(lines[6], "b  fg default  bg default");
}

#[test]
#[ignore = "full e2e suite"]
fn ac5_a_region_reads_back_as_a_grid_of_its_size() {
    let screen = build::text_screen(&["abcd", "efgh", "ijkl"]);
    let region = screen.region(1, 0, 2, 3);
    let snapshot = Snapshot::parse(&region).unwrap();
    assert_eq!(snapshot.size(), (2, 3));
    let chars: String = (0..3)
        .flat_map(|row| (0..2).map(move |col| (col, row)))
        .map(|(col, row)| snapshot.cell(col, row).unwrap().ch)
        .collect();
    assert_eq!(chars, "bcfgjk");
}

#[test]
#[ignore = "full e2e suite"]
fn ac5_a_region_of_the_real_screen_matches_the_screens_cells() {
    let mend = start!(Term::iterm2());
    let screen = mend.screen();
    let region = screen.region(0, 0, 20, 3);
    let snapshot = Snapshot::parse(&region).unwrap();
    assert_eq!(snapshot.size(), (20, 3));
    for row in 0..3 {
        for col in 0..20 {
            assert_eq!(
                snapshot.cell(col, row),
                screen.cell(col, row),
                "{col},{row}"
            );
        }
    }
}

#[test]
#[ignore = "full e2e suite"]
fn ac5_a_region_leaving_the_screen_fails_with_a_message() {
    let screen = build::text_screen(&["abcd", "efgh"]);
    let message = common::panic_message(|| {
        let _ = screen.region(3, 0, 2, 1);
    });
    assert_eq!(
        message,
        "the region 2x1 at 3,0 is empty or leaves the 4x2 screen"
    );
    let message = common::panic_message(|| {
        let _ = screen.region(0, 1, 1, 2);
    });
    assert_eq!(
        message,
        "the region 1x2 at 0,1 is empty or leaves the 4x2 screen"
    );
}

#[test]
#[ignore = "full e2e suite"]
fn ac5_an_empty_region_fails_with_the_same_message() {
    let screen = build::text_screen(&["abcd", "efgh"]);
    let message = common::panic_message(|| {
        let _ = screen.region(1, 0, 0, 2);
    });
    assert_eq!(
        message,
        "the region 0x2 at 1,0 is empty or leaves the 4x2 screen"
    );
    let message = common::panic_message(|| {
        let _ = screen.region(1, 0, 2, 0);
    });
    assert_eq!(
        message,
        "the region 2x0 at 1,0 is empty or leaves the 4x2 screen"
    );
}

#[test]
#[ignore = "full e2e suite"]
fn ac5_a_region_starting_on_a_wide_characters_second_cell_keeps_its_tilde() {
    // The region's first cell is the right half of `中`: `~` in the styles, nothing in the text.
    let screen = build::screen(
        4,
        vec![plain('x'), plain('中'), build::continuation(), plain('y')],
    );
    let region = screen.region(2, 0, 2, 1);
    let lines: Vec<&str> = region.lines().collect();
    assert_eq!(lines[1], "y");
    assert_eq!(lines[3], "~a");
    let snapshot = Snapshot::parse(&region).unwrap();
    assert!(snapshot.cell(0, 0).unwrap().wide_continuation);
    assert_eq!(snapshot.cell(1, 0).unwrap().ch, 'y');
    assert_eq!(snapshot.to_string(), region);
}

#[test]
#[ignore = "full e2e suite"]
fn ac5_a_region_ending_on_a_wide_characters_first_cell_keeps_the_character() {
    // The region's last cell is the left half of `中`: the character is in the text once.
    let screen = build::screen(
        4,
        vec![plain('x'), plain('中'), build::continuation(), plain('y')],
    );
    let region = screen.region(0, 0, 2, 1);
    let lines: Vec<&str> = region.lines().collect();
    assert_eq!(lines[1], "x中");
    assert_eq!(lines[3], "aa");
    let snapshot = Snapshot::parse(&region).unwrap();
    assert_eq!(snapshot.cell(1, 0).unwrap().ch, '中');
    assert!(!snapshot.cell(1, 0).unwrap().wide_continuation);
    assert_eq!(snapshot.to_string(), region);
}
