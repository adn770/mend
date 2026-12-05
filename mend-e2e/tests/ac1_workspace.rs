//! S071 AC1: the workspace member `mend-e2e` (D072).

use std::process::Command;

fn metadata() -> String {
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_string());
    let out = Command::new(cargo)
        .args([
            "metadata",
            "--no-deps",
            "--format-version",
            "1",
            "--offline",
        ])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .expect("cargo metadata runs");
    assert!(out.status.success(), "cargo metadata failed");
    String::from_utf8(out.stdout).expect("metadata is UTF-8")
}

/// The part of the metadata that follows the start of the `mend-e2e` package.
fn package(metadata: &str) -> String {
    let marker = "\"name\":\"mend-e2e\",\"version\"";
    let at = metadata
        .find(marker)
        .expect("mend-e2e is a package of the workspace");
    metadata[at..].to_string()
}

#[test]
#[ignore = "full e2e suite"]
fn ac1_mend_e2e_is_a_workspace_member() {
    let metadata = metadata();
    let members = metadata
        .split("\"workspace_members\":")
        .nth(1)
        .expect("workspace members listed");
    assert!(members.contains("mend-e2e"), "members: {members}");
}

#[test]
#[ignore = "full e2e suite"]
fn ac1_mend_e2e_is_not_published() {
    assert!(package(&metadata()).contains("\"publish\":[]"));
}

#[test]
#[ignore = "full e2e suite"]
fn ac1_portable_pty_is_a_0_9_dependency() {
    let package = package(&metadata());
    let at = package
        .find("\"name\":\"portable-pty\"")
        .expect("portable-pty dependency");
    assert!(package[at..].starts_with("\"name\":\"portable-pty\",\"source\""));
    assert!(
        package[at..at + 200].contains("\"req\":\"^0.9"),
        "{}",
        &package[at..at + 200]
    );
}

#[test]
#[ignore = "full e2e suite"]
fn ac1_alacritty_terminal_is_pinned_with_equals() {
    let package = package(&metadata());
    let at = package
        .find("\"name\":\"alacritty_terminal\"")
        .expect("alacritty_terminal dependency");
    assert!(
        package[at..at + 200].contains("\"req\":\"=0.26"),
        "{}",
        &package[at..at + 200]
    );
}
