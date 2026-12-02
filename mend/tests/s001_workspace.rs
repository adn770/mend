//! S001 acceptance tests about the shape of the workspace and its tooling.

mod common;

use common::{
    Value, cargo, cargo_stdout, dependency, field, git_in, metadata, package, read_repo_file,
    repo_root, targets,
};

/// Names of the packages in `cargo tree -p <package>` for normal, build and dev dependencies.
fn tree_packages(package: &str) -> Vec<String> {
    cargo_stdout(&[
        "tree",
        "-p",
        package,
        "-e",
        "normal,build,dev",
        "--prefix",
        "none",
        "--format",
        "{p}",
    ])
    .lines()
    .filter_map(|line| line.split_whitespace().next())
    .map(str::to_string)
    .collect()
}

#[test]
fn ac1_workspace_has_exactly_its_three_members_and_builds() {
    let meta = metadata();
    let member_ids: Vec<&str> = meta
        .get("workspace_members")
        .map(Value::items)
        .unwrap_or_default()
        .iter()
        .filter_map(Value::as_str)
        .collect();
    let mut members: Vec<&str> = meta
        .get("packages")
        .map(Value::items)
        .unwrap_or_default()
        .iter()
        .filter(|p| member_ids.contains(&field(p, "id")))
        .map(|p| field(p, "name"))
        .collect();
    members.sort_unstable();
    assert_eq!(member_ids.len(), 3, "members: {member_ids:?}");
    // S071 (D072) adds the end-to-end harness as the third member.
    assert_eq!(members, ["mend", "mend-core", "mend-e2e"]);

    let has_kind = |name: &str, kind: &str| {
        targets(package(&meta, name))
            .iter()
            .any(|(_, kinds)| kinds.iter().any(|k| k == kind))
    };
    assert!(has_kind("mend-core", "lib"), "mend-core is a library");
    assert!(has_kind("mend", "bin"), "mend is a binary");

    let out = cargo(&["build", "--workspace"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn ac2_both_crates_use_edition_2024_and_mend_depends_on_core_by_path() {
    let meta = metadata();
    for name in ["mend-core", "mend"] {
        assert_eq!(
            package(&meta, name).get("edition").and_then(Value::as_str),
            Some("2024"),
            "{name} is not edition 2024"
        );
    }
    let dep = dependency(package(&meta, "mend"), "mend-core").expect("mend depends on mend-core");
    assert!(
        dep.get("path").and_then(Value::as_str).is_some(),
        "mend-core is not a path dependency: {dep:?}"
    );
}

#[test]
fn ac3_mend_core_tree_has_no_terminal_or_editor_dependencies() {
    let packages = tree_packages("mend-core");
    for forbidden in ["ratatui", "crossterm", "edtui", "syntect"] {
        assert!(
            !packages.iter().any(|p| p == forbidden),
            "mend-core depends on {forbidden}: {packages:?}"
        );
    }
}

#[test]
fn ac4_edtui_is_declared_once_in_the_workspace_as_a_path_dependency() {
    let root = read_repo_file("Cargo.toml");
    let declarations: Vec<&str> = root
        .lines()
        .map(str::trim)
        .filter(|l| l.starts_with("edtui") && l.contains('='))
        .collect();
    assert_eq!(
        declarations.len(),
        1,
        "edtui declarations in the root manifest: {declarations:?}"
    );
    assert!(
        declarations[0].contains("path = \"../edtui\""),
        "{}",
        declarations[0]
    );
    let after_header = root
        .split("[workspace.dependencies]")
        .nth(1)
        .expect("root manifest has [workspace.dependencies]");
    assert!(
        after_header.contains(declarations[0]),
        "edtui is not a workspace dependency"
    );

    let app = read_repo_file("mend/Cargo.toml");
    assert!(
        app.lines().any(|l| l.trim().starts_with("edtui")
            && (l.contains("workspace = true") || l.contains("workspace=true"))),
        "mend does not use the workspace edtui"
    );
    assert!(!read_repo_file("mend-core/Cargo.toml").contains("edtui"));

    let meta = metadata();
    let edtui = package(&meta, "edtui");
    assert_eq!(
        edtui.get("source"),
        Some(&Value::Null),
        "edtui has a registry or git source"
    );
    let fork_manifest = repo_root()
        .join("../edtui/Cargo.toml")
        .canonicalize()
        .expect("the fork's manifest exists");
    let manifest = std::path::Path::new(field(edtui, "manifest_path"))
        .canonicalize()
        .expect("edtui's manifest exists");
    assert_eq!(
        manifest, fork_manifest,
        "edtui does not come from the fork path"
    );
}

#[test]
fn ac5_fork_has_branch_mend_from_main_and_it_is_checked_out() {
    let fork = repo_root().join("../edtui");
    let git = |args: &[&str]| git_in(&fork).args(args).output().expect("git starts");
    let head = git(&["rev-parse", "--abbrev-ref", "HEAD"]);
    assert_eq!(
        String::from_utf8_lossy(&head.stdout).trim(),
        "mend",
        "checked-out branch"
    );
    // AC5 says `mend` equals `main` when it is created. That cannot be checked for good: fork
    // stories merge into `mend` (AGENTS.md section 7) and upstream `main` moves on, so equality
    // breaks after the first one. `main` being an ancestor of `mend`, which holds at creation
    // and after every merge, is the strongest check that stays true.
    let ancestor = git(&["merge-base", "--is-ancestor", "main", "mend"]);
    assert!(ancestor.status.success(), "main is not an ancestor of mend");
}

#[test]
fn ac8_licence_is_mit_and_both_crates_declare_it() {
    let licence = read_repo_file("LICENSE");
    assert!(
        licence.contains("MIT License"),
        "LICENSE does not name the MIT License"
    );
    assert!(licence.contains("Permission is hereby granted, free of charge"));
    let meta = metadata();
    for name in ["mend-core", "mend"] {
        assert_eq!(
            package(&meta, name).get("license").and_then(Value::as_str),
            Some("MIT"),
            "{name} does not declare license = \"MIT\""
        );
    }
}

#[test]
fn ac9_clippy_and_fmt_pass_on_the_workspace() {
    // This checks the whole workspace, as AC9 asks, so a lint or format error that a later
    // story introduces anywhere also fails here, not only in that story's own tests.
    let clippy = cargo(&[
        "clippy",
        "--workspace",
        "--all-targets",
        "--",
        "-D",
        "warnings",
    ]);
    assert!(
        clippy.status.success(),
        "clippy: {}",
        String::from_utf8_lossy(&clippy.stderr)
    );
    let fmt = cargo(&["fmt", "--all", "--", "--check"]);
    assert!(
        fmt.status.success(),
        "fmt: {}",
        String::from_utf8_lossy(&fmt.stdout)
    );
}

#[test]
fn ac10_debug_directory_is_ignored_except_gitkeep() {
    let check = |path: &str| {
        git_in(&repo_root())
            .args(["check-ignore", "-q", path])
            .status()
            .expect("git starts")
    };
    assert!(
        check("debug/pipeline/S001/red.txt").success(),
        "red.txt is not ignored"
    );
    assert_eq!(
        check("debug/.gitkeep").code(),
        Some(1),
        ".gitkeep must not be ignored"
    );
}

#[test]
fn ac14_binary_is_named_mend_and_only_mend_uses_the_terminal_crates() {
    let meta = metadata();
    let app = package(&meta, "mend");
    let binaries: Vec<String> = targets(app)
        .into_iter()
        .filter(|(_, kinds)| kinds.iter().any(|k| k == "bin"))
        .map(|(name, _)| name)
        .collect();
    assert_eq!(binaries, ["mend"], "binaries of the mend crate");
    let core = package(&meta, "mend-core");
    for dep in ["ratatui", "crossterm"] {
        assert!(
            dependency(app, dep).is_some(),
            "mend does not depend on {dep}"
        );
        assert!(
            dependency(core, dep).is_none(),
            "mend-core depends on {dep}"
        );
    }
}
