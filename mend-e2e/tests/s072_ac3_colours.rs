//! S072 AC3: how colours and attributes are written (D072).

mod common;

use common::build::{self, painted};
use mend_e2e::{Attrs, Color};

/// The legend lines of a one-cell screen.
fn legend_of(fg: Color, bg: Color, attrs: Attrs) -> String {
    let screen = build::screen(1, vec![painted('x', fg, bg, attrs)]);
    let styled = screen.styled();
    let at = styled.lines().position(|l| l == "── legend ──").unwrap();
    styled.lines().nth(at + 1).unwrap().to_string()
}

#[test]
#[ignore = "full e2e suite"]
fn ac3_the_default_colour_is_written_default() {
    assert_eq!(
        legend_of(Color::Default, Color::Default, Attrs::default()),
        "a  fg default  bg default"
    );
}

#[test]
#[ignore = "full e2e suite"]
fn ac3_palette_entries_are_written_p0_to_p255() {
    assert_eq!(
        legend_of(Color::Indexed(0), Color::Indexed(255), Attrs::default()),
        "a  fg p0  bg p255"
    );
    assert_eq!(
        legend_of(Color::Indexed(16), Color::Indexed(7), Attrs::default()),
        "a  fg p16  bg p7"
    );
}

#[test]
#[ignore = "full e2e suite"]
fn ac3_truecolor_is_written_as_lowercase_hex() {
    assert_eq!(
        legend_of(
            Color::Rgb(0xff, 0xaa, 0x0b),
            Color::Rgb(0, 0, 0),
            Attrs::default()
        ),
        "a  fg #ffaa0b  bg #000000"
    );
}

#[test]
#[ignore = "full e2e suite"]
fn ac3_attributes_are_words_in_the_stories_order() {
    let all = Attrs {
        bold: true,
        dim: true,
        italic: true,
        underline: true,
        reverse: true,
        strikethrough: true,
    };
    assert_eq!(
        legend_of(Color::Default, Color::Default, all),
        "a  fg default  bg default  bold dim italic underline reverse strike"
    );
    let some = Attrs {
        strikethrough: true,
        italic: true,
        bold: true,
        ..Attrs::default()
    };
    assert_eq!(
        legend_of(Color::Default, Color::Default, some),
        "a  fg default  bg default  bold italic strike"
    );
    let reverse = Attrs {
        reverse: true,
        underline: true,
        ..Attrs::default()
    };
    assert_eq!(
        legend_of(Color::Default, Color::Default, reverse),
        "a  fg default  bg default  underline reverse"
    );
}

#[test]
#[ignore = "full e2e suite"]
fn ac3_cells_differing_only_in_an_attribute_get_different_letters() {
    let bold = Attrs {
        bold: true,
        ..Attrs::default()
    };
    let screen = build::screen(
        2,
        vec![
            painted('x', Color::Default, Color::Default, Attrs::default()),
            painted('x', Color::Default, Color::Default, bold),
        ],
    );
    assert_eq!(screen.styled().lines().nth(3), Some("ab"));
}
