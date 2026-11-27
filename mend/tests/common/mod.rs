//! Helpers shared by the S001 integration tests.
#![allow(dead_code)] // each test crate uses a different subset of these helpers

pub mod json;

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

pub use json::Value;

/// The repository root (the workspace root), one level above the `mend` crate.
pub fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("the mend crate has a parent directory")
        .to_path_buf()
}

/// Reads a file of the repository, panicking with its path when it is missing.
pub fn read_repo_file(relative: &str) -> String {
    let path = repo_root().join(relative);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()))
}

/// Runs `cargo` in the repository root and returns its output.
pub fn cargo(args: &[&str]) -> Output {
    Command::new(env!("CARGO"))
        .args(args)
        .current_dir(repo_root())
        .output()
        .expect("cargo starts")
}

/// Runs `cargo` and returns its stdout, failing the test if it did not succeed.
pub fn cargo_stdout(args: &[&str]) -> String {
    let out = cargo(args);
    assert!(
        out.status.success(),
        "cargo {args:?} failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).expect("cargo prints UTF-8")
}

/// The parsed `cargo metadata` of the workspace, with dependencies resolved.
pub fn metadata() -> Value {
    json::parse(&cargo_stdout(&["metadata", "--format-version", "1"]))
}

/// The entry of `cargo metadata` that describes the package `name`.
pub fn package<'a>(meta: &'a Value, name: &str) -> &'a Value {
    meta.get("packages")
        .map(Value::items)
        .unwrap_or_default()
        .iter()
        .find(|p| p.get("name").and_then(Value::as_str) == Some(name))
        .unwrap_or_else(|| panic!("package {name} is not in cargo metadata"))
}

/// A string field of a package (or any object), panicking when it is missing.
pub fn field<'a>(object: &'a Value, key: &str) -> &'a str {
    object
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or_else(|| panic!("no string field {key} in {object:?}"))
}

/// The dependency entry `name` of a package's metadata, if the package declares it.
pub fn dependency<'a>(package: &'a Value, name: &str) -> Option<&'a Value> {
    package
        .get("dependencies")
        .map(Value::items)
        .unwrap_or_default()
        .iter()
        .find(|d| d.get("name").and_then(Value::as_str) == Some(name))
}

/// The build targets of a package as `(name, kinds)` pairs.
pub fn targets(package: &Value) -> Vec<(String, Vec<String>)> {
    package
        .get("targets")
        .map(Value::items)
        .unwrap_or_default()
        .iter()
        .map(|t| {
            let kinds = t
                .get("kind")
                .map(Value::items)
                .unwrap_or_default()
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect();
            (field(t, "name").to_string(), kinds)
        })
        .collect()
}

/// Variables that point git at a particular repository, set for instance inside a git hook.
/// Every `git` the tests start clears them, so it works on the repository the test chose.
const GIT_REPOSITORY_VARIABLES: [&str; 6] = [
    "GIT_DIR",
    "GIT_WORK_TREE",
    "GIT_INDEX_FILE",
    "GIT_OBJECT_DIRECTORY",
    "GIT_ALTERNATE_OBJECT_DIRECTORIES",
    "GIT_COMMON_DIR",
];

/// Removes the repository-selecting git variables from a command's environment.
pub fn clear_git_repository_env(cmd: &mut Command) -> &mut Command {
    for var in GIT_REPOSITORY_VARIABLES {
        cmd.env_remove(var);
    }
    cmd
}

/// A `git` command running in `dir`, unaffected by the caller's repository variables.
pub fn git_in(dir: &Path) -> Command {
    let mut cmd = Command::new("git");
    // `-C` rather than a working directory, so a missing `dir` is a git error the test reports,
    // not a failure to start git.
    cmd.arg("-C").arg(dir);
    clear_git_repository_env(&mut cmd);
    cmd
}
