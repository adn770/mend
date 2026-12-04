//! The environment the gallery runs in: its variables, the font script and the person running
//! the suites.

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

use super::{BOLD_FONT, Fonts, REGULAR_FONT};

/// The variable that switches the gallery on, with the value `1`.
const GALLERY_VAR: &str = "MEND_E2E_GALLERY";
/// The variable naming a folder that holds the fonts.
const FONTS_VAR: &str = "MEND_E2E_FONTS";

/// A function giving the value of an environment variable by name, `None` when it is unset.
#[doc(hidden)]
pub type VarFn = Box<dyn Fn(&str) -> Option<String>>;

/// The environment the gallery runs in, so that tests can give it their own: reading a variable,
/// running `python3 scripts/gallery_fonts.py ensure` (its folder, or why it failed), and saying a
/// line to the person running the suites.
#[doc(hidden)]
pub struct Host {
    /// Reads `MEND_E2E_GALLERY` and `MEND_E2E_FONTS`.
    pub var: VarFn,
    /// Runs the font script's `ensure`.
    pub ensure: Box<dyn Fn() -> Result<PathBuf, String>>,
    /// Prints one line.
    pub say: Box<dyn Fn(&str)>,
}

/// The folder holding the fonts: the one `MEND_E2E_FONTS` names when it holds both files,
/// otherwise what `ensure` gives.
#[doc(hidden)]
pub fn find_fonts(
    var: &dyn Fn(&str) -> Option<String>,
    ensure: &dyn Fn() -> Result<PathBuf, String>,
) -> Result<PathBuf, String> {
    let named = var(FONTS_VAR)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .filter(|dir| dir.join(REGULAR_FONT).is_file() && dir.join(BOLD_FONT).is_file());
    match named {
        Some(dir) => Ok(dir),
        None => ensure().map_err(|why| format!("no IosevkaTerm fonts: {why}")),
    }
}

/// Whether the gallery is switched on.
pub(super) fn gallery_on(var: &dyn Fn(&str) -> Option<String>) -> bool {
    var(GALLERY_VAR).as_deref() == Some("1")
}

/// Finds and loads the fonts, or says in one line why the gallery is skipped.
pub(super) fn fonts_for(host: &Host) -> Option<Fonts> {
    let fonts = find_fonts(&*host.var, &*host.ensure).and_then(|dir| Fonts::load(&dir));
    match fonts {
        Ok(fonts) => Some(fonts),
        Err(why) => {
            let why = why.split_whitespace().collect::<Vec<_>>().join(" ");
            (host.say)(&format!("mend-e2e: the gallery was skipped: {why}"));
            None
        }
    }
}

/// The host of the test process: its environment, the font script run at most once, and lines
/// written past the test harness's capture.
#[doc(hidden)]
pub fn process_host() -> Host {
    Host {
        var: Box::new(|name| std::env::var(name).ok()),
        ensure: Box::new(|| {
            static ENSURED: OnceLock<Result<PathBuf, String>> = OnceLock::new();
            ENSURED.get_or_init(run_ensure).clone()
        }),
        say: Box::new(|line| {
            let _ = writeln!(std::io::stderr(), "{line}");
        }),
    }
}

/// Runs `python3 scripts/gallery_fonts.py ensure`.
fn run_ensure() -> Result<PathBuf, String> {
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../scripts/gallery_fonts.py");
    let output = Command::new("python3")
        .arg(&script)
        .arg("ensure")
        .output()
        .map_err(|e| format!("cannot run python3 {}: {e}", script.display()))?;
    if output.status.success() {
        let folder = String::from_utf8_lossy(&output.stdout).trim().to_string();
        return Ok(PathBuf::from(folder));
    }
    let stderr = String::from_utf8_lossy(&output.stderr);
    Err(stderr
        .lines()
        .next_back()
        .map(str::to_string)
        .unwrap_or_else(|| format!("{} ensure: {}", script.display(), output.status)))
}
