//! The folders and files of one run: the fixture, the run's own home and configuration, and
//! the environment mend gets (AC2, AC3).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::profile::Term;

/// The folders of one run, all inside a fresh temporary folder removed when the run ends.
pub(crate) struct Folders {
    pub(crate) root: PathBuf,
    pub(crate) repo: PathBuf,
    pub(crate) home: PathBuf,
    pub(crate) config_home: PathBuf,
    pub(crate) state_home: PathBuf,
    pub(crate) tmpdir: PathBuf,
    pub(crate) stderr: PathBuf,
    /// Whether dropping these folders removes them: false once they were handed to a later run.
    owned: bool,
}

impl Folders {
    pub(crate) fn create() -> Folders {
        static RUNS: AtomicUsize = AtomicUsize::new(0);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let name = format!(
            "mend-e2e-{}-{}-{nanos}",
            std::process::id(),
            RUNS.fetch_add(1, Ordering::Relaxed)
        );
        let root = std::env::temp_dir().join(name);
        let made = std::fs::create_dir_all(&root).and_then(|()| root.canonicalize());
        let root = made.unwrap_or_else(|e| panic!("cannot make {}: {e}", root.display()));
        let folders = Folders {
            repo: root.join("repo"),
            home: root.join("home"),
            config_home: root.join("config"),
            state_home: root.join("state"),
            tmpdir: root.join("tmp"),
            stderr: root.join("stderr"),
            root,
            owned: true,
        };
        for dir in [
            &folders.home,
            &folders.config_home,
            &folders.state_home,
            &folders.tmpdir,
        ] {
            if let Err(e) = std::fs::create_dir(dir) {
                panic!("cannot make {}: {e}", dir.display());
            }
        }
        folders
    }

    /// The same folders for a later run, which removes them when it ends; these keep their paths
    /// but no longer remove anything when dropped.
    pub(crate) fn hand_over(&mut self) -> Folders {
        self.owned = false;
        Folders {
            root: self.root.clone(),
            repo: self.repo.clone(),
            home: self.home.clone(),
            config_home: self.config_home.clone(),
            state_home: self.state_home.clone(),
            tmpdir: self.tmpdir.clone(),
            stderr: self.stderr.clone(),
            owned: true,
        }
    }

    /// What mend wrote to standard error so far.
    pub(crate) fn stderr(&self) -> String {
        std::fs::read_to_string(&self.stderr).unwrap_or_default()
    }
}

impl Drop for Folders {
    /// Removes the run's folder, also when the run never started (a fixture that failed), unless
    /// the folders were handed over to a later run.
    fn drop(&mut self) {
        if !self.owned {
            return;
        }
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

/// The `mend` binary built from the workspace, in the first folder above the test executable
/// that holds one; refused when a source of mend changed after it was built, as happens when
/// `cargo test -p mend-e2e` runs without `cargo build -p mend`.
pub(crate) fn mend_binary() -> PathBuf {
    let exe = std::env::current_exe().unwrap_or_else(|e| panic!("no test executable: {e}"));
    let binary = locate_binary(&exe);
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    if let Some(message) = stale_failure(&binary, &workspace) {
        panic!("{message}");
    }
    binary
}

/// Why `binary` cannot be used, built from `workspace`: the stale message naming the first
/// source changed after it, or `None` when the binary is up to date (S094, AC1).
pub(crate) fn stale_failure(binary: &Path, workspace: &Path) -> Option<String> {
    stale_binary(binary, workspace).map(|source| stale_message(binary, &source))
}

/// The panic text for a stale `binary` that is older than `source`: names both and the command
/// that relinks it even when Cargo sees no change, as after a `Cargo.toml` edit that does not
/// alter the build (S094, AC1).
pub(crate) fn stale_message(binary: &Path, source: &Path) -> String {
    format!(
        "{} is older than {}: build it with `touch mend/src/main.rs && cargo build -p mend`",
        binary.display(),
        source.display()
    )
}

/// The files a dep-info file (`mend.d`, as Cargo writes it: `target: file file ...` on one line,
/// a space inside a path written `\ `) lists, or `None` when the text is not a dep-info file
/// (S092, AC1 and AC2).
pub(crate) fn parse_dep_info(text: &str) -> Option<Vec<PathBuf>> {
    let mut words = Vec::new();
    let mut word = String::new();
    let mut chars = text.lines().next()?.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => match chars.next() {
                Some(' ') => word.push(' '),
                Some(other) => {
                    word.push('\\');
                    word.push(other);
                }
                None => word.push('\\'),
            },
            ' ' => words.push(std::mem::take(&mut word)),
            _ => word.push(c),
        }
    }
    words.push(word);
    let mut words = words.into_iter().filter(|word| !word.is_empty());
    words.next()?.strip_suffix(':')?;
    let files: Vec<PathBuf> = words.map(PathBuf::from).collect();
    (!files.is_empty()).then_some(files)
}

/// The first file `binary` is older than, among the files its dep-info file lists (a relative
/// path read from `workspace`) and the workspace's `Cargo.lock` and `Cargo.toml` files (mend,
/// mend-core, the edtui fork beside the workspace); the walk of the source folders when the
/// dep-info file is missing, unreadable or malformed (S092, AC1 and AC2).
pub(crate) fn stale_binary(binary: &Path, workspace: &Path) -> Option<PathBuf> {
    let listed = std::fs::read_to_string(binary.with_extension("d"))
        .ok()
        .and_then(|text| parse_dep_info(&text));
    let manifests = [
        "Cargo.lock",
        "mend/Cargo.toml",
        "mend-core/Cargo.toml",
        "../edtui/Cargo.toml",
    ]
    .iter()
    .map(|manifest| workspace.join(manifest));
    let sources: Vec<PathBuf> = match listed {
        Some(files) => manifests
            .chain(files.iter().map(|file| workspace.join(file)))
            .collect(),
        // Without a dep-info file, every file of the source folders counts, unit tests included.
        None => manifests
            .chain(
                ["mend/src", "mend-core/src", "../edtui/src"]
                    .iter()
                    .map(|folder| workspace.join(folder)),
            )
            .collect(),
    };
    stale_source(binary, &sources)
}

/// The `mend` binary for the test executable `exe` (D075): the one in the first folder above it
/// that holds one, whatever folder layout Cargo uses (`target/debug/deps/` or
/// `target/debug/build/<package>/<hash>/out/`). The search stops at Cargo's build folder, the
/// nearest folder above holding `CACHEDIR.TAG`, whatever `CARGO_TARGET_DIR` names it (Q286); it
/// panics, as `mend_binary` does when the binary is missing, when no folder up to there holds
/// one, or when no build folder is above `exe`.
pub(crate) fn locate_binary(exe: &Path) -> PathBuf {
    let name = format!("mend{}", std::env::consts::EXE_SUFFIX);
    let folders: Vec<&Path> = exe.ancestors().skip(1).collect();
    let build_folder = folders
        .iter()
        .position(|dir| dir.join("CACHEDIR.TAG").is_file());
    let found = build_folder.and_then(|last| {
        folders[..=last]
            .iter()
            .map(|dir| dir.join(&name))
            .find(|binary| binary.is_file())
    });
    found.unwrap_or_else(|| {
        // Named where the binary of the usual layout would be, beside the `deps` folder.
        let mut dir = exe.parent().map(Path::to_path_buf).unwrap_or_default();
        if dir.ends_with("deps") {
            dir.pop();
        }
        panic!(
            "{} is missing: build it with `cargo build -p mend`",
            dir.join(&name).display()
        )
    })
}

/// The text of the configuration file a run of `term` gets (D075): the test's own `config`, with
/// `key_symbols = "plain"` in front for the profiles that pin plain key names, unless the test
/// sets `key_symbols` itself or its text is invalid; `None` when the run needs no file.
pub(crate) fn run_config(term: &Term, config: Option<&str>) -> Option<String> {
    if !term.pins_plain_keys() {
        return config.map(str::to_string);
    }
    let text = config.unwrap_or_default();
    let parses =
        |text: &str| mend_core::config::parse_config(Path::new("config.toml"), Some(text)).is_ok();
    // An invalid text is kept as written, so the error mend reports names the test's own line.
    if !parses(text) {
        return Some(text.to_string());
    }
    // In front of the test's text, so the setting stays outside its tables. A valid text that no
    // longer parses with it sets `key_symbols` itself, whose value wins.
    let pinned = format!("key_symbols = \"plain\"\n{text}");
    Some(if parses(&pinned) {
        pinned
    } else {
        text.to_string()
    })
}

/// The first file under `sources` (files or folders, walked through) changed after `binary`
/// was built: the binary is stale, as it is when `cargo test -p mend-e2e` runs without building
/// mend.
pub(crate) fn stale_source(binary: &Path, sources: &[PathBuf]) -> Option<PathBuf> {
    let built = std::fs::metadata(binary).and_then(|m| m.modified()).ok()?;
    sources.iter().find_map(|source| newer_file(source, built))
}

/// The first file at or under `path` changed after `time`; a path that cannot be read counts as
/// unchanged.
fn newer_file(path: &Path, time: SystemTime) -> Option<PathBuf> {
    let meta = std::fs::metadata(path).ok()?;
    if meta.is_dir() {
        let mut entries: Vec<PathBuf> = std::fs::read_dir(path)
            .ok()?
            .filter_map(|entry| entry.ok().map(|entry| entry.path()))
            .collect();
        entries.sort();
        entries.iter().find_map(|entry| newer_file(entry, time))
    } else {
        let modified = meta.modified().ok()?;
        (modified > time).then(|| path.to_path_buf())
    }
}

/// Makes `fixture` in `repo` with `scripts/fixtures/make.py`; panics when the script fails.
pub fn make_fixture(fixture: &str, repo: &Path) {
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../scripts/fixtures/make.py");
    let output = std::process::Command::new("python3")
        .arg(&script)
        .arg(fixture)
        .arg(repo)
        .output()
        .unwrap_or_else(|e| panic!("cannot run {}: {e}", script.display()));
    if !output.status.success() {
        panic!(
            "make.py {fixture} failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
}

/// Writes the test's configuration file where mend looks for it (D028).
pub(crate) fn write_config(folders: &Folders, text: &str) {
    let path = mend_core::config::config_path(Some(folders.config_home.as_os_str()), &folders.home);
    let written = path
        .parent()
        .map_or(Ok(()), std::fs::create_dir_all)
        .and_then(|()| std::fs::write(&path, text));
    if let Err(e) = written {
        panic!("cannot write {}: {e}", path.display());
    }
}

/// mend's whole environment (AC3): the run's own folders, `TZ`, `PATH` and the profile's
/// variables.
pub(crate) fn environment(folders: &Folders, term: &Term) -> BTreeMap<String, String> {
    let path_of = |p: &Path| p.to_string_lossy().into_owned();
    let mut env = BTreeMap::from([
        ("HOME".to_string(), path_of(&folders.home)),
        ("XDG_CONFIG_HOME".to_string(), path_of(&folders.config_home)),
        ("XDG_STATE_HOME".to_string(), path_of(&folders.state_home)),
        ("TMPDIR".to_string(), path_of(&folders.tmpdir)),
        ("TZ".to_string(), "UTC".to_string()),
    ]);
    if let Ok(path) = std::env::var("PATH") {
        env.insert("PATH".to_string(), path);
    }
    for (name, value) in term.vars() {
        env.insert((*name).to_string(), value.clone());
    }
    env
}
