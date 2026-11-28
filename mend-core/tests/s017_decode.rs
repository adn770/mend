//! S017: decoding files: line endings, final newline, BOM, UTF-8, read-only reasons (D034, D043,
//! D057, D063). Expectations about text go through `lines()`, as the story's notes allow; the
//! behaviour of `from_utf8_lossy` on the invalid inputs below was checked with the real function.

#[allow(dead_code)]
mod common;

use std::path::Path;

use common::{TempDir, TestEnv, TestRepo};
use mend_core::git::read_blob;
use mend_core::review::{
    FileForm, LineEndingStyle, ReadOnlyReason, decode, encode, read_working_tree_file,
};

fn lines(text: &str) -> Vec<&str> {
    text.lines().collect()
}

/// Decodes `bytes` and encodes the text back with the recorded form.
fn round_trip(bytes: &[u8]) -> Vec<u8> {
    let d = decode(bytes);
    encode(&d.text, &d.form)
}

#[test]
fn ac1_only_lf_is_lf() {
    assert_eq!(
        decode(b"a\nb\n").form.line_ending,
        Some(LineEndingStyle::Lf)
    );
}

#[test]
fn ac1_only_crlf_is_crlf() {
    assert_eq!(
        decode(b"a\r\nb\r\n").form.line_ending,
        Some(LineEndingStyle::Crlf)
    );
}

#[test]
fn ac1_both_is_mixed() {
    assert_eq!(
        decode(b"a\r\nb\n").form.line_ending,
        Some(LineEndingStyle::Mixed)
    );
    assert_eq!(
        decode(b"a\nb\r\n").form.line_ending,
        Some(LineEndingStyle::Mixed)
    );
}

#[test]
fn ac1_no_line_break_is_lf() {
    assert_eq!(
        decode(b"single").form.line_ending,
        Some(LineEndingStyle::Lf)
    );
}

#[test]
fn ac2_crlf_text_has_no_carriage_returns() {
    let d = decode(b"one\r\ntwo\r\n");
    assert_eq!(lines(&d.text), ["one", "two"]);
    assert!(!d.text.contains('\r'));
}

#[test]
fn ac3_final_newline_recorded() {
    assert!(!decode(b"one\ntwo").form.final_newline);
    assert!(decode(b"one\ntwo\n").form.final_newline);
    assert!(!decode(b"one\r\ntwo").form.final_newline);
    assert!(decode(b"one\r\ntwo\r\n").form.final_newline);
}

#[test]
fn ac4_bom_recorded_and_removed() {
    let with = decode(b"\xef\xbb\xbfone\n");
    assert!(with.form.bom);
    assert_eq!(lines(&with.text), ["one"]);
    assert!(!with.text.contains('\u{feff}'));
    let without = decode(b"one\n");
    assert!(!without.form.bom);
    assert_eq!(lines(&without.text), ["one"]);
}

#[test]
fn ac5_round_trips_exactly() {
    let cases: [(&str, &[u8]); 6] = [
        ("lf", b"one\ntwo\n"),
        ("crlf", b"one\r\ntwo\r\n"),
        ("no final newline", b"one\ntwo"),
        ("bom", b"\xef\xbb\xbfone\ntwo\n"),
        ("crlf bom no final newline", b"\xef\xbb\xbfone\r\ntwo"),
        ("empty", b""),
    ];
    for (name, bytes) in cases {
        assert_eq!(round_trip(bytes), bytes, "{name}");
    }
}

#[test]
fn ac5_blank_lines_round_trip() {
    assert_eq!(round_trip(b"a\n\n\nb\n"), b"a\n\n\nb\n");
    assert_eq!(round_trip(b"a\r\n\r\nb\r\n"), b"a\r\n\r\nb\r\n");
    assert_eq!(round_trip(b"\n"), b"\n");
    assert_eq!(round_trip(b"\r\n"), b"\r\n");
}

#[test]
fn ac5_trailing_blank_lines_round_trip() {
    for bytes in [
        &b"a\n\n"[..],
        b"a\n\n\n",
        b"a\r\n\r\n",
        b"a\n\n\nb",
        b"\n\n",
        b"\xef\xbb\xbfa\r\n\r\n",
    ] {
        assert_eq!(round_trip(bytes), bytes, "{bytes:?}");
    }
}

#[test]
fn ac5_bom_only_file_round_trips_and_is_editable() {
    let d = decode(b"\xef\xbb\xbf");
    assert_eq!(d.text, "");
    assert!(d.form.bom);
    assert_eq!(d.form.line_ending, None);
    assert!(!d.form.final_newline);
    assert_eq!(d.read_only, None);
    assert_eq!(encode(&d.text, &d.form), b"\xef\xbb\xbf");
}

#[test]
fn ac5_decoding_twice_is_the_same() {
    let bytes = b"\xef\xbb\xbfone\r\ntwo\r\n";
    assert_eq!(decode(bytes), decode(bytes));
}

#[test]
fn ac6_edited_line_of_crlf_file_is_written_with_crlf() {
    let d = decode(b"one\r\ntwo\r\nthree\r\n");
    for edited in ["one\nTWO\nthree\n", "one\nTWO\nthree"] {
        assert_eq!(
            encode(edited, &d.form),
            b"one\r\nTWO\r\nthree\r\n",
            "{edited:?}"
        );
    }
}

#[test]
fn ac6_retyped_second_line_keeps_the_first_line_bytes() {
    // The scenario of the story: line 1 stays `one\r\n`, line 2 ends with `\r\n`.
    let d = decode(b"one\r\ntwo\r\n");
    assert_eq!(encode("one\nretyped\n", &d.form), b"one\r\nretyped\r\n");
}

#[test]
fn ac6_edit_keeps_the_bom_and_missing_final_newline() {
    let d = decode(b"\xef\xbb\xbfone\r\ntwo");
    assert_eq!(encode("one\nTWO\n", &d.form), b"\xef\xbb\xbfone\r\nTWO");
}

#[test]
fn ac6_edit_keeps_trailing_blank_lines() {
    // The text keeps the blank line as `\n\n`: one `\n` separates it, one ends it.
    let d = decode(b"one\r\ntwo\r\n\r\n");
    assert_eq!(encode("one\nTWO\n\n", &d.form), b"one\r\nTWO\r\n\r\n");
}

#[test]
fn ac6_added_and_removed_lines_use_the_recorded_style() {
    let d = decode(b"one\r\ntwo\r\n");
    assert_eq!(encode("one\nmid\ntwo\n", &d.form), b"one\r\nmid\r\ntwo\r\n");
    assert_eq!(encode("one\n", &d.form), b"one\r\n");
}

#[test]
fn ac7_latin1_is_lossy_and_not_utf8() {
    let d = decode(b"caf\xe9\n");
    assert_eq!(lines(&d.text), ["caf\u{fffd}"]);
    assert_eq!(d.read_only, Some(ReadOnlyReason::NotUtf8));
    assert_eq!(ReadOnlyReason::NotUtf8.note(), "not UTF-8");
}

#[test]
fn ac7_utf16_with_bom_is_lossy_and_not_utf8() {
    // "hi" in UTF-16LE with its BOM: FF and FE are each an invalid byte; the NULs are valid.
    let d = decode(b"\xff\xfeh\0i\0");
    assert_eq!(d.text, "\u{fffd}\u{fffd}h\0i\0");
    assert_eq!(d.read_only, Some(ReadOnlyReason::NotUtf8));
}

#[test]
fn ac8_mixed_line_endings_are_read_only_with_the_lines_kept() {
    let d = decode(b"a\r\nb\n");
    assert_eq!(d.form.line_ending, Some(LineEndingStyle::Mixed));
    assert_eq!(d.read_only, Some(ReadOnlyReason::MixedLineEndings));
    assert_eq!(lines(&d.text), ["a", "b"]);
    assert_eq!(
        ReadOnlyReason::MixedLineEndings.note(),
        "mixed line endings"
    );
}

#[test]
fn ac9_valid_utf8_with_consistent_endings_is_editable() {
    for bytes in [
        &b"a\nb\n"[..],
        b"a\r\nb\r\n",
        b"no break",
        b"",
        "caf\u{e9}\n".as_bytes(),
    ] {
        assert_eq!(decode(bytes).read_only, None, "{bytes:?}");
    }
    assert_eq!(decode(b"\xef\xbb\xbfa\n").read_only, None);
}

#[test]
fn ac9_working_tree_file_read_from_disk_is_editable() {
    let dir = TempDir::new("s017-ac9");
    std::fs::write(dir.path().join("f.txt"), b"a\r\nb\r\n").expect("write");
    let d = read_working_tree_file(dir.path(), Path::new("f.txt")).expect("read");
    assert_eq!(d.read_only, None);
    assert_eq!(lines(&d.text), ["a", "b"]);
    assert_eq!(d.form.line_ending, Some(LineEndingStyle::Crlf));
}

#[test]
fn ac9_missing_working_tree_file_is_an_error() {
    let dir = TempDir::new("s017-ac9-missing");
    let err = read_working_tree_file(dir.path(), Path::new("nope.txt")).expect_err("missing");
    assert_eq!(err.kind(), std::io::ErrorKind::NotFound);
}

#[test]
fn ac10_disk_and_git_bytes_decode_the_same() {
    let samples: [&[u8]; 4] = [
        b"\xef\xbb\xbfone\r\ntwo",
        b"a\r\nb\n",
        b"caf\xe9\n",
        b"plain\nlines\n",
    ];
    let _env = TestEnv::new();
    let repo = TestRepo::new("s017-ac10");
    for (i, bytes) in samples.iter().enumerate() {
        let name = format!("f{i}.bin");
        repo.write(&name, bytes);
        let blob = String::from_utf8(repo.git(&["hash-object", "-w", &name]))
            .expect("id")
            .trim()
            .to_string();
        let from_git = read_blob(&repo.runner(), Path::new(&name), &blob).expect("blob");
        let from_disk = read_working_tree_file(&repo.root, Path::new(&name)).expect("disk");
        assert_eq!(
            from_git, *bytes,
            "git returns the bytes unchanged for {name}"
        );
        assert_eq!(decode(&from_git), from_disk, "{name}");
        assert_eq!(decode(bytes), from_disk, "{name}");
    }
}

#[test]
fn ac11_invalid_utf8_with_mixed_endings_has_only_the_not_utf8_note() {
    let d = decode(b"a\r\nb\xe9\n");
    assert_eq!(d.read_only, Some(ReadOnlyReason::NotUtf8));
    let d = decode(b"a\r\nb\n\xff");
    assert_eq!(d.read_only, Some(ReadOnlyReason::NotUtf8));
    assert_eq!(d.read_only.map(ReadOnlyReason::note), Some("not UTF-8"));
}

#[test]
fn ac11_invalid_utf8_with_consistent_endings_is_not_utf8() {
    assert_eq!(
        decode(b"a\xe9\r\nb\r\n").read_only,
        Some(ReadOnlyReason::NotUtf8)
    );
    assert_eq!(
        decode(b"a\xe9\nb\n").read_only,
        Some(ReadOnlyReason::NotUtf8)
    );
}

#[test]
fn ac12_lone_carriage_return_is_a_character() {
    let d = decode(b"a\rb\n");
    assert_eq!(d.text.trim_end_matches('\n'), "a\rb");
    assert_eq!(d.form.line_ending, Some(LineEndingStyle::Lf));
    assert_eq!(d.read_only, None);
}

#[test]
fn ac12_lone_carriage_return_does_not_make_crlf_file_mixed() {
    let d = decode(b"a\rb\r\nc\r\n");
    assert_eq!(d.form.line_ending, Some(LineEndingStyle::Crlf));
    assert_eq!(d.read_only, None);
    assert_eq!(lines(&d.text), ["a\rb", "c"]);
}

#[test]
fn ac12_lone_carriage_return_is_written_back_unchanged() {
    for bytes in [
        &b"a\rb\n"[..],
        b"a\rb\r\nc\r\n",
        b"a\r",
        b"\r\n\r\r\n",
        b"a\r\rb\n",
    ] {
        assert_eq!(round_trip(bytes), bytes, "{bytes:?}");
    }
}

#[test]
fn ac12_carriage_return_before_a_line_break_in_the_text_is_a_character() {
    // `\r\n` in the editor's text is the character `\r` followed by a line break.
    let crlf = decode(b"one\r\ntwo\r\n");
    assert_eq!(encode("one\r\ntwo\n", &crlf.form), b"one\r\r\ntwo\r\n");
    let lf = decode(b"one\ntwo\n");
    assert_eq!(encode("one\r\ntwo\n", &lf.form), b"one\r\ntwo\n");
}

#[test]
fn ac13_empty_file_has_no_style_and_no_final_newline() {
    let d = decode(b"");
    assert_eq!(d.form.line_ending, None);
    assert!(!d.form.final_newline);
    assert!(!d.form.bom);
    assert_eq!(d.read_only, None);
    assert_eq!(d.text, "");
}

#[test]
fn ac13_lines_added_to_an_empty_file_are_written_with_lf() {
    let d = decode(b"");
    assert_eq!(encode("a\nb\n", &d.form), b"a\nb");
    assert_eq!(encode("a\nb", &d.form), b"a\nb");
    assert_eq!(encode("a", &d.form), b"a");
}

#[test]
fn ac13_form_of_an_empty_file_can_be_built_by_hand() {
    let form = FileForm {
        line_ending: None,
        final_newline: false,
        bom: false,
    };
    assert_eq!(encode("", &form), b"");
}
