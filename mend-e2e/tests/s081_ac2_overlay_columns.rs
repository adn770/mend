//! S081 AC2: in `iterm2` at 120 and at 200 columns, the keys overlay shows its topics in columns
//! (S067 AC13 items 1 and 2; D070, D074). A test name gives the items it covers, `13_1_2` both.
//!
//! The `modified` fixture, meld keymap, 40 rows. At 120 columns the overlay has several columns
//! and scrolls; at 200 it has four and the whole list shows: Changes, Conflicts, Files, Find,
//! Undo; View, History, Cursor; Selection, Editing, Sidebar list; Prompts, Find bar, Quit
//! (Command line has no binding in the meld keymap and is left out).

mod common;

use common::{
    Heading, OverlayBox, headings, keys_of, lines, open_overlay, overlay_box, row_chars,
    topic_columns,
};
use mend_e2e::{Mend, Screen, Term};

/// Opens the overlay as `iterm2` with `columns` x 40 and gives mend and the screen.
fn overlay(columns: u16) -> Option<(Mend, Screen, OverlayBox)> {
    let mut mend = Mend::start("modified", Term::iterm2().size(columns, 40))?;
    open_overlay(&mut mend);
    let screen = mend.screen();
    let frame = overlay_box(&screen);
    Some((mend, screen, frame))
}

/// The topics the meld keymap has, as the overlay at 200 columns lists them.
const MELD_TOPICS: [&str; 14] = [
    "Changes",
    "Conflicts",
    "Files",
    "Find",
    "Undo",
    "View",
    "History",
    "Cursor",
    "Selection",
    "Editing",
    "Sidebar list",
    "Prompts",
    "Find bar",
    "Quit",
];

#[test]
#[ignore = "full e2e suite"]
fn ac2_s067_13_1_120_columns_the_overlay_has_several_columns() {
    let Some((_mend, screen, frame)) = overlay(120) else {
        return;
    };
    let found = headings(&screen, &frame);
    let columns = topic_columns(&found);
    assert!(
        columns.len() >= 2,
        "columns at {columns:?}\n{}",
        screen.text()
    );
    // Every column starts with a topic on the first row of the box, the list's first topic in
    // the first column.
    let first_row: Vec<&Heading> = found.iter().filter(|h| h.row == frame.top + 1).collect();
    assert_eq!(first_row.len(), columns.len(), "{}", screen.text());
    assert_eq!(first_row[0].topic, "Changes", "{}", screen.text());
}

#[test]
#[ignore = "full e2e suite"]
fn ac2_s067_13_2_200_columns_the_overlay_has_more_columns_than_at_120() {
    let Some((_mend, screen120, frame120)) = overlay(120) else {
        return;
    };
    let Some((_mend, screen200, frame200)) = overlay(200) else {
        return;
    };
    let at_120 = topic_columns(&headings(&screen120, &frame120)).len();
    let at_200 = topic_columns(&headings(&screen200, &frame200)).len();
    assert!(
        at_200 > at_120,
        "{at_200} columns at 200, {at_120} at 120\n{}",
        screen200.text()
    );
}

#[test]
#[ignore = "full e2e suite"]
fn ac2_s067_13_1_2_each_topic_is_whole_in_one_column() {
    for columns in [120, 200] {
        let Some((_mend, screen, frame)) = overlay(columns) else {
            return;
        };
        let found = headings(&screen, &frame);
        let starts = topic_columns(&found);
        for start in &starts {
            // A column starts with a heading, and every run of lines between blank lines has
            // exactly one, at its top: no topic continues at the top of another column, and none
            // is cut in two.
            let mut run_start = true;
            for row in frame.rows() {
                let filled = row_chars(&screen, row)[usize::from(*start)] != ' ';
                let heading = found.iter().any(|h| h.col == *start && h.row == row);
                match (filled, run_start) {
                    (true, true) => {
                        assert!(
                            heading,
                            "{columns} columns: a run starts without a heading at column {start}, row {row}\n{}",
                            screen.text()
                        );
                        run_start = false;
                    }
                    (true, false) => {
                        assert!(
                            !heading,
                            "{columns} columns: a heading inside a run, column {start}, row {row}"
                        );
                    }
                    (false, _) => run_start = true,
                }
            }
            assert!(
                row_chars(&screen, frame.top + 1)[usize::from(*start)] != ' ',
                "{columns} columns: the column at {start} starts on the box's first row"
            );
        }
        // No topic stands twice.
        for topic in MELD_TOPICS {
            let count = found.iter().filter(|h| h.topic == topic).count();
            assert!(
                count <= 1,
                "{topic} stands {count} times at {columns} columns"
            );
        }
    }
}

#[test]
#[ignore = "full e2e suite"]
fn ac2_s067_13_2_200_columns_every_topic_of_the_meld_keymap_shows_once() {
    let Some((_mend, screen, frame)) = overlay(200) else {
        return;
    };
    let mut shown: Vec<&str> = headings(&screen, &frame).iter().map(|h| h.topic).collect();
    shown.sort_unstable();
    let mut expected = MELD_TOPICS.to_vec();
    expected.sort_unstable();
    assert_eq!(shown, expected, "{}", screen.text());
}

#[test]
#[ignore = "full e2e suite"]
fn ac2_s067_13_1_2_a_blank_column_separates_the_columns() {
    for columns in [120, 200] {
        let Some((_mend, screen, frame)) = overlay(columns) else {
            return;
        };
        let starts = topic_columns(&headings(&screen, &frame));
        assert!(starts.len() >= 2, "{}", screen.text());
        for start in &starts[1..] {
            // One blank column before a column's start, and text just before it (the widest
            // line of the column on its left).
            let blank = frame
                .rows()
                .all(|row| row_chars(&screen, row)[usize::from(start - 1)] == ' ');
            assert!(
                blank,
                "{columns} columns: column {} is not blank\n{}",
                start - 1,
                screen.text()
            );
            // The widest line of a column is not always in view at 120 columns, where the list
            // scrolls: the gap is measured where all of it shows.
            let touching = columns < 200
                || frame
                    .rows()
                    .any(|row| row_chars(&screen, row)[usize::from(start - 2)] != ' ');
            assert!(
                touching,
                "{columns} columns: the gap before column {start} is wider than one column\n{}",
                screen.text()
            );
        }
    }
}

#[test]
#[ignore = "full e2e suite"]
fn ac2_s067_13_1_one_line_per_action_with_all_its_keys() {
    let Some((_mend, screen, frame)) = overlay(200) else {
        return;
    };
    let starts = topic_columns(&headings(&screen, &frame));
    let all = lines(&screen, &frame, &starts);
    let expected = [
        ("next change", "⌥↓, ⌃D"),
        ("previous change", "⌥↑, ⌃E"),
        ("refresh", "⌃R, F5"),
        ("redo", "⌃⇧Z, ⌃Y"),
        ("go to line", "⌃I, ⌃L"),
        ("word left", "⌥←, ⌃←"),
        ("show keys", "⌃P, ? (sidebar)"),
        ("select first file", "fn←, g"),
    ];
    // `previous match` is also an action of the find bar, with its own keys: the find's has one
    // line with both its keys.
    assert!(keys_of(&all, "previous match").contains(&"⌃⇧G, ⇧F3".to_string()));
    assert_eq!(all.iter().filter(|l| l.keys == "⌃⇧G, ⇧F3").count(), 1);
    for (label, keys) in expected {
        assert_eq!(
            keys_of(&all, label),
            [keys],
            "{label}: one line with all its keys\n{}",
            screen.text()
        );
    }
}

#[test]
#[ignore = "full e2e suite"]
fn ac2_s067_13_1_2_the_labels_of_a_column_are_aligned() {
    for columns in [120, 200] {
        let Some((_mend, screen, frame)) = overlay(columns) else {
            return;
        };
        let starts = topic_columns(&headings(&screen, &frame));
        let all = lines(&screen, &frame, &starts);
        for start in &starts {
            let mut offsets: Vec<usize> = all
                .iter()
                .filter(|line| line.col == *start)
                .filter_map(|line| line.label_at)
                .collect();
            assert!(
                offsets.len() >= 5,
                "{columns} columns: few action lines in the column at {start}\n{}",
                screen.text()
            );
            offsets.sort_unstable();
            offsets.dedup();
            assert_eq!(
                offsets.len(),
                1,
                "{columns} columns: the labels of the column at {start} start at {offsets:?}\n{}",
                screen.text()
            );
        }
    }
}
