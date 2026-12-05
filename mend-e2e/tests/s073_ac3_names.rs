//! S073 AC3: how `snapshot!` names things (D072): the test function out of the type name of a
//! function declared in it, the stored name `<test>__<step>`, and the text of a stored `.snap`.

use mend_e2e::Snapshot;
use mend_e2e::gallery::{snapshot_name, stored_body, test_name};

#[test]
#[ignore = "full e2e suite"]
fn ac3_the_test_is_the_function_that_declares_the_marker() {
    assert_eq!(
        test_name("s073_suite::ac3_opens_the_file::__here"),
        "ac3_opens_the_file"
    );
    assert_eq!(test_name("a::b::c::ac9_deep::__here"), "ac9_deep");
    assert_eq!(test_name("ac1_flat::__here"), "ac1_flat");
}

#[test]
#[ignore = "full e2e suite"]
fn ac3_a_snapshot_is_stored_as_test_double_underscore_step() {
    assert_eq!(
        snapshot_name("ac3_opens_the_file", "first"),
        "ac3_opens_the_file__first"
    );
    assert_eq!(snapshot_name("t", "after-resize"), "t__after-resize");
}

#[test]
#[ignore = "full e2e suite"]
fn ac3_the_stored_body_is_the_text_after_the_insta_front_matter() {
    let styled = "\
── 2x1 · cursor 0,0 block visible · modes none ──
ab
── styles ──
aa
── legend ──
a  fg default  bg default";
    let file = format!(
        "---\nsource: mend-e2e/tests/suite.rs\nexpression: \"mend.screen().styled()\"\n---\n{styled}\n"
    );
    let body = stored_body(&file).expect("a body");
    assert_eq!(
        Snapshot::parse(&body).expect("the body is a snapshot"),
        Snapshot::parse(styled).unwrap()
    );
}

#[test]
#[ignore = "full e2e suite"]
fn ac3_a_file_without_front_matter_has_no_stored_body() {
    assert_eq!(stored_body("not an insta file"), None);
    assert_eq!(stored_body(""), None);
}
