//! S102 AC1 and AC2: the smoke set and the ignored rest of `mend-e2e/tests/` (D079).
//!
//! The tests here read what the other test binaries report through libtest itself: `--list`
//! names every test, `--list --ignored` the ignored ones, and running ignored tests by exact
//! name prints `ignored, <reason>` without running them. Cargo names the binaries: the tests
//! run `cargo test -p mend-e2e --no-run`, which builds any binary older than its sources and
//! prints the path of each, so no leftover build is ever read. They are ignored themselves, like
//! the rest of the full suite, so the smoke set stays small.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::thread;

/// How many tests `mend-e2e/tests/` held when S102 was written (counted with `--list`, see the
/// story's evidence). S102 removes none, and later stories only add tests, so the count never
/// falls below it.
const TESTS_AT_S102: usize = 522;

/// The smoke set (D079): `binary::test`, one or two for each area, all under the `iterm2`
/// profile.
const SMOKE: [&str; 7] = [
    // start and quit
    "smoke::ac10_quitting_exits_zero_and_restores_the_terminal",
    // a review walk: next change, next file
    "smoke::ac3_alt_down_moves_to_the_next_change",
    "s078_ac1_review_keys::ac1_s061_9_3_alt_shift_down_opens_the_next_file",
    // edit and save
    "smoke::ac5_an_edit_typed_and_saved_changes_the_file_and_it_stays_modified",
    // restore a deleted file
    "demos::ac3_the_edit_scene_rewords_saves_and_restores_the_deleted_file",
    // history mode with the commit details
    "s085_ac3_ac4_navigator::ac3_the_message_panel_holds_the_message_and_the_details_at_its_bottom",
    // the bands scene, played without filming
    "demos::ac5_the_bands_scene_runs_from_the_scenes_table",
];

/// What one integration test binary reports.
struct Binary {
    /// The test file's name without `.rs`.
    stem: String,
    /// Every test `--list` names.
    tests: Vec<String>,
    /// The tests `--list --ignored` names.
    ignored: BTreeSet<String>,
    /// The output of running the ignored tests by exact name, without `--include-ignored`.
    ignored_run: String,
}

/// The built executable of every integration test file of `mend-e2e`, except this one, as
/// cargo reports them: `(file stem, path)`.
fn test_binaries() -> Vec<(String, PathBuf)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let out = Command::new(env!("CARGO"))
        .args(["test", "-p", "mend-e2e", "--no-run"])
        .current_dir(&root)
        .stdin(Stdio::null())
        .output()
        .expect("run cargo");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        out.status.success(),
        "cargo test --no-run failed:\n{stderr}"
    );
    // Cargo prints `Executable tests/<stem>.rs (<path>)` for each integration test.
    let binaries: Vec<(String, PathBuf)> = stderr
        .lines()
        .filter_map(|line| {
            let rest = line.trim().strip_prefix("Executable tests/")?;
            let (stem, path) = rest.split_once(".rs (")?;
            let path = path.strip_suffix(')')?;
            (stem != env!("CARGO_CRATE_NAME")).then(|| (stem.to_owned(), root.join(path)))
        })
        .collect();
    assert!(
        !binaries.is_empty(),
        "cargo named no test binary:\n{stderr}"
    );
    binaries
}

/// Runs a test binary with `args` and returns its standard output.
fn run(binary: &Path, args: &[&str]) -> String {
    let out = Command::new(binary)
        .args(args)
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .stdin(Stdio::null())
        .output()
        .expect("run the test binary");
    assert!(out.status.success(), "{binary:?} {args:?} failed");
    String::from_utf8_lossy(&out.stdout).into_owned()
}

/// The names `--list` prints for `binary`, with `--ignored` or not.
fn listed(binary: &Path, ignored: bool) -> Vec<String> {
    let mut args = vec!["--list", "--format", "terse"];
    if ignored {
        args.push("--ignored");
    }
    run(binary, &args)
        .lines()
        .filter_map(|line| line.strip_suffix(": test").map(str::to_owned))
        .collect()
}

/// Asks one binary for its tests, its ignored tests and their ignore reasons.
fn read_binary(stem: String, binary: &Path) -> Binary {
    let tests = listed(binary, false);
    let ignored: Vec<String> = listed(binary, true);
    let ignored_run = if ignored.is_empty() {
        String::new()
    } else {
        // Running ignored tests by exact name, without `--include-ignored`, runs none of them:
        // libtest prints each as `ignored, <reason>`.
        let mut args = vec!["--test-threads=1", "--exact"];
        args.extend(ignored.iter().map(String::as_str));
        run(binary, &args)
    };
    Binary {
        stem,
        tests,
        ignored: ignored.into_iter().collect(),
        ignored_run,
    }
}

/// Every other binary's report, read once, all binaries at the same time; the tests share it.
fn binaries() -> &'static [Binary] {
    static BINARIES: OnceLock<Vec<Binary>> = OnceLock::new();
    BINARIES.get_or_init(|| {
        let paths = test_binaries();
        thread::scope(|scope| {
            let readers: Vec<_> = paths
                .into_iter()
                .map(|(stem, path)| scope.spawn(move || read_binary(stem, &path)))
                .collect();
            readers
                .into_iter()
                .map(|reader| reader.join().expect("read a test binary"))
                .collect()
        })
    })
}

/// Every test as `(binary::name, ignored)`.
fn all_tests() -> Vec<(String, bool)> {
    binaries()
        .iter()
        .flat_map(|binary| {
            binary.tests.iter().map(|name| {
                (
                    format!("{}::{name}", binary.stem),
                    binary.ignored.contains(name),
                )
            })
        })
        .collect()
}

#[test]
#[ignore = "full e2e suite"]
fn ac1_the_smoke_set_is_the_six_to_ten_chosen_tests() {
    let smoke: BTreeSet<String> = all_tests()
        .into_iter()
        .filter(|(_, ignored)| !ignored)
        .map(|(name, _)| name)
        .collect();
    let chosen: BTreeSet<String> = SMOKE.iter().map(|name| name.to_string()).collect();
    assert!(
        (6..=10).contains(&smoke.len()),
        "the smoke set holds {} tests: {smoke:#?}",
        smoke.len()
    );
    assert_eq!(smoke, chosen, "the tests that are not ignored");
}

#[test]
#[ignore = "full e2e suite"]
fn ac1_every_smoke_test_exists() {
    let found: BTreeSet<String> = all_tests().into_iter().map(|(name, _)| name).collect();
    for name in SMOKE {
        assert!(found.contains(name), "no such test: {name}");
    }
}

#[test]
#[ignore = "full e2e suite"]
fn ac2_every_other_test_carries_the_ignore_reason_full_e2e_suite() {
    let mut ignored_count = 0;
    for binary in binaries() {
        ignored_count += binary.ignored.len();
        for name in &binary.ignored {
            let line = format!("test {name} ... ignored, full e2e suite");
            assert!(
                binary.ignored_run.lines().any(|l| l == line),
                "{}::{name} does not say `ignored, full e2e suite`:\n{}",
                binary.stem,
                binary.ignored_run
            );
        }
    }
    assert!(ignored_count > 0, "no test is ignored");
}

#[test]
#[ignore = "full e2e suite"]
fn ac2_no_test_is_removed_and_the_smoke_and_ignored_counts_add_up() {
    let tests = all_tests();
    let ignored = tests.iter().filter(|(_, ignored)| *ignored).count();
    let smoke = tests.len() - ignored;
    assert!(
        tests.len() >= TESTS_AT_S102,
        "{} tests, {TESTS_AT_S102} when S102 was written ({smoke} smoke, {ignored} ignored)",
        tests.len()
    );
    assert_eq!(
        (smoke, ignored),
        (SMOKE.len(), tests.len() - SMOKE.len()),
        "the smoke and ignored counts of {} tests",
        tests.len()
    );
}
