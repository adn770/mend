//! S072 AC7: the format is parsed back into a grid and written again unchanged (D072).

mod common;

use common::build::{self, continuation, painted, plain};
use common::start;
use mend_e2e::{Attrs, Color, Cursor, CursorShape, Modes, Screen, Snapshot, Term};

/// A screen with wide characters, every kind of colour and every attribute.
fn varied() -> Screen {
    let all = Attrs {
        bold: true,
        dim: true,
        italic: true,
        underline: true,
        reverse: true,
        strikethrough: true,
    };
    let cells = vec![
        plain('a'),
        painted('中', Color::Indexed(200), Color::Rgb(0x1e, 0x1e, 0x1e), all),
        continuation(),
        painted('🭢', Color::Indexed(2), Color::Indexed(1), Attrs::default()),
        plain(' '),
        painted(
            ' ',
            Color::Default,
            Color::Rgb(255, 0, 128),
            Attrs::default(),
        ),
        plain('z'),
        plain('t'),
    ];
    let cursor = Cursor {
        col: 3,
        row: 1,
        shape: CursorShape::Underline,
        visible: false,
    };
    let modes = Modes {
        alt_screen: true,
        kitty_flags: 3,
        mouse_reporting: false,
        bracketed_paste: true,
    };
    build::with(4, cells, cursor, modes)
}

#[test]
#[ignore = "full e2e suite"]
fn ac7_parsing_and_writing_again_gives_the_same_text() {
    let styled = varied().styled();
    let snapshot = Snapshot::parse(&styled).unwrap();
    assert_eq!(snapshot.to_string(), styled);
}

#[test]
#[ignore = "full e2e suite"]
fn ac7_the_parsed_grid_has_the_screens_cells() {
    let screen = varied();
    let snapshot = Snapshot::parse(&screen.styled()).unwrap();
    assert_eq!(snapshot.size(), screen.size());
    for row in 0..2 {
        for col in 0..4 {
            assert_eq!(
                snapshot.cell(col, row),
                screen.cell(col, row),
                "{col},{row}"
            );
        }
    }
    assert!(snapshot.cell(4, 0).is_none());
    assert!(snapshot.cell(0, 2).is_none());
}

#[test]
#[ignore = "full e2e suite"]
fn ac7_the_real_screen_survives_the_round_trip() {
    let mend = start!(Term::iterm2());
    let screen = mend.screen();
    let styled = screen.styled();
    let snapshot = Snapshot::parse(&styled).unwrap();
    assert_eq!(snapshot.to_string(), styled);
    for (at, cell) in screen.cells().iter().enumerate() {
        let (col, row) = ((at % 120) as u16, (at / 120) as u16);
        assert_eq!(snapshot.cell(col, row), Some(*cell), "{col},{row}");
    }
}

#[test]
#[ignore = "full e2e suite"]
fn ac7_a_region_survives_the_round_trip_too() {
    let region = varied().region(1, 0, 3, 2);
    let snapshot = Snapshot::parse(&region).unwrap();
    assert_eq!(snapshot.to_string(), region);
}

#[test]
#[ignore = "full e2e suite"]
fn ac7_text_that_is_not_a_snapshot_is_an_error() {
    assert!(Snapshot::parse("").is_err());
    assert!(Snapshot::parse("hello\nworld\n").is_err());
    let styled = varied().styled();
    let without_legend = styled.split("── legend ──").next().unwrap();
    assert!(Snapshot::parse(without_legend).is_err());
    // A letter in the styles grid that the legend does not define.
    let broken = styled.replacen("── styles ──\n", "── styles ──\nZ", 1);
    assert!(Snapshot::parse(&broken).is_err());
}

#[test]
#[ignore = "full e2e suite"]
fn ac7_the_earlier_spelling_is_rejected() {
    let old = "3x2 cursor 0,0 block visible modes none\nabc\ndef\nstyles\naaa\naaa\nlegend\na: fg=default bg=default\n";
    assert!(Snapshot::parse(old).is_err());
    let styled = varied().styled();
    // The new rule lines with the old legend spelling.
    let legend_at = styled.find("── legend ──").unwrap();
    let (head, legend) = styled.split_at(legend_at);
    let old_legend = legend
        .replacen("a  fg ", "a: fg=", 1)
        .replacen("  bg ", " bg=", 1);
    assert!(Snapshot::parse(&format!("{head}{old_legend}")).is_err());
}

/// Cells of plain `text`, padded with plain spaces to `width`.
fn padded(text: &str, width: usize) -> Vec<mend_e2e::Cell> {
    let mut cells: Vec<_> = text.chars().map(plain).collect();
    cells.resize(width, plain(' '));
    cells
}

#[test]
#[ignore = "full e2e suite"]
fn ac7_trailing_spaces_and_blank_rows_survive_the_round_trip() {
    // Row 0 ends in plain spaces, row 1 in a coloured space, row 2 is blank.
    let red_space = painted(' ', Color::Default, Color::Indexed(1), Attrs::default());
    let mut cells = padded("ab", 4);
    cells.extend([plain('c'), plain(' '), plain('d'), red_space]);
    cells.extend(padded("", 4));
    let screen = build::screen(4, cells);
    let styled = screen.styled();
    let expected = "\
── 4x3 · cursor 0,0 block visible · modes none ──
ab
c d
── styles ──
aaaa
aaab
aaaa
── legend ──
a  fg default  bg default
b  fg default  bg p1
";
    // The blank row is an empty line between `c d` and the styles line.
    let expected = expected.replacen("c d\n", "c d\n\n", 1);
    assert_eq!(styled, expected);
    let snapshot = Snapshot::parse(&styled).unwrap();
    for row in 0..3 {
        for col in 0..4 {
            assert_eq!(
                snapshot.cell(col, row),
                screen.cell(col, row),
                "{col},{row}"
            );
        }
    }
    assert_eq!(snapshot.to_string(), styled);
}

#[test]
#[ignore = "full e2e suite"]
fn ac7_text_rows_that_look_like_section_or_legend_lines_survive_the_round_trip() {
    let rows = [
        "styles",
        "legend",
        "── styles ──",
        "── legend ──",
        "a  fg default  bg default",
    ];
    let width = rows.iter().map(|r| r.chars().count()).max().unwrap();
    let cells = rows.iter().flat_map(|row| padded(row, width)).collect();
    let screen = build::screen(width as u16, cells);
    let styled = screen.styled();
    let snapshot = Snapshot::parse(&styled).unwrap();
    assert_eq!(snapshot.to_string(), styled);
    for (row, text) in rows.iter().enumerate() {
        let read: String = (0..width as u16)
            .map(|col| snapshot.cell(col, row as u16).unwrap().ch)
            .collect();
        assert_eq!(read.trim_end(), *text);
    }
}

#[test]
#[ignore = "full e2e suite"]
fn ac7_a_text_that_would_not_be_written_back_the_same_is_an_error() {
    let screen = build::screen(
        2,
        vec![
            plain('x'),
            painted('y', Color::Indexed(2), Color::Default, Attrs::default()),
        ],
    );
    let styled = screen.styled();
    assert!(Snapshot::parse(&styled).is_ok());
    let variants = [
        // A letter given twice in the legend.
        styled.replace("b  fg p2  bg default\n", "a  fg p2  bg default\n"),
        // Letters not in order of first appearance.
        styled
            .replace("\nab\n", "\nba\n")
            .replace("a  fg default", "c  fg default")
            .replace("b  fg p2", "a  fg p2")
            .replace("c  fg default", "b  fg default"),
        // A letter the styles grid does not use.
        format!("{styled}c  fg p3  bg default\n"),
        // Two letters for the same style.
        styled
            .replace("\nab\n", "\naa\n")
            .replace("b  fg p2", "b  fg default"),
        // A text row with trailing spaces.
        styled
            .replacen("\nxy\n", "\nx \n", 1)
            .replace("\nab\n", "\naa\n")
            .replace("b  fg p2  bg default\n", ""),
    ];
    for variant in &variants {
        assert_ne!(variant, &styled);
        assert!(Snapshot::parse(variant).is_err(), "{variant}");
    }
}
