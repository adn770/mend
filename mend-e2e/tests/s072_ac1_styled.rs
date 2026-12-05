//! S072 AC1: `screen().styled()` (D072). The story fixes the order of the parts, not their
//! spelling; the spelling pinned here is the one the test writer chose (see the red report).

mod common;

use common::build::{self, painted, plain};
use common::start;
use mend_e2e::{Attrs, Color, Cursor, CursorShape, Modes, Term};

#[test]
#[ignore = "full e2e suite"]
fn ac1_a_small_screen_is_written_as_header_text_styles_and_legend() {
    let cells = vec![
        plain('a'),
        painted('b', Color::Indexed(2), Color::Default, Attrs::default()),
        plain('c'),
        plain('d'),
        plain('e'),
        painted(
            'f',
            Color::Default,
            Color::Rgb(0x1e, 0x1e, 0x1e),
            Attrs {
                bold: true,
                ..Attrs::default()
            },
        ),
    ];
    let screen = build::screen(3, cells);
    let expected = "\
── 3x2 · cursor 0,0 block visible · modes none ──
abc
def
── styles ──
aba
aac
── legend ──
a  fg default  bg default
b  fg p2  bg default
c  fg default  bg #1e1e1e  bold
";
    assert_eq!(screen.styled(), expected);
}

#[test]
#[ignore = "full e2e suite"]
fn ac1_the_header_gives_the_cursor_column_row_shape_and_visibility() {
    let cursor = Cursor {
        col: 2,
        row: 1,
        shape: CursorShape::Bar,
        visible: false,
    };
    let screen = build::with(3, vec![plain('x'); 6], cursor, build::no_modes());
    let first = screen.styled().lines().next().unwrap().to_string();
    assert_eq!(first, "── 3x2 · cursor 2,1 bar hidden · modes none ──");

    let cursor = Cursor {
        shape: CursorShape::Underline,
        visible: true,
        ..cursor
    };
    let screen = build::with(3, vec![plain('x'); 6], cursor, build::no_modes());
    let first = screen.styled().lines().next().unwrap().to_string();
    assert_eq!(
        first,
        "── 3x2 · cursor 2,1 underline visible · modes none ──"
    );
}

#[test]
#[ignore = "full e2e suite"]
fn ac1_the_header_gives_the_active_modes() {
    let modes = Modes {
        alt_screen: true,
        kitty_flags: 5,
        mouse_reporting: true,
        bracketed_paste: true,
    };
    let screen = build::with(3, vec![plain('x'); 6], build::origin(), modes);
    let first = screen.styled().lines().next().unwrap().to_string();
    assert_eq!(
        first,
        "── 3x2 · cursor 0,0 block visible · modes alt-screen kitty=5 mouse paste ──"
    );
}

#[test]
#[ignore = "full e2e suite"]
fn ac1_a_band_cell_in_green_over_red_has_its_letter_and_legend_line() {
    // Scenario of the story: a band cell drawn with `🭢` in green over red.
    let band = painted('🭢', Color::Indexed(2), Color::Indexed(1), Attrs::default());
    let screen = build::screen(3, vec![plain('x'), band, plain('y')]);
    let lines: Vec<String> = screen.styled().lines().map(str::to_string).collect();
    assert_eq!(lines[1], "x🭢y");
    assert_eq!(lines[3], "aba");
    assert_eq!(lines[5], "a  fg default  bg default");
    assert_eq!(lines[6], "b  fg p2  bg p1");
}

#[test]
#[ignore = "full e2e suite"]
fn ac1_the_real_screen_has_the_four_parts_in_order() {
    let mend = start!(Term::iterm2());
    let screen = mend.screen();
    let styled = screen.styled();
    let lines: Vec<&str> = styled.lines().collect();
    assert!(lines[0].starts_with("── 120x40 · cursor "), "{}", lines[0]);
    assert!(lines[0].contains("alt-screen"), "{}", lines[0]);
    assert_eq!(&lines[1..41], screen.text().lines().collect::<Vec<_>>());
    assert_eq!(lines[41], "── styles ──");
    assert!(lines[42..82].iter().all(|row| row.chars().count() == 120));
    assert_eq!(lines[82], "── legend ──");
    assert!(lines[83].starts_with("a  fg "), "{}", lines[83]);
}

#[test]
#[ignore = "full e2e suite"]
fn ac1_a_screen_whose_cells_do_not_fill_its_size_is_refused() {
    let cells = vec![plain('x'); 5];
    let message = common::panic_message(|| {
        let _ = mend_e2e::Screen::new(3, 2, cells, build::origin(), build::no_modes());
    });
    assert_eq!(message, "a 3x2 screen needs 6 cells, not 5");
}
