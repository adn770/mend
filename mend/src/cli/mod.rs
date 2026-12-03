//! The command line: arguments, the rules between flags, exit codes and the one-line messages
//! printed before the screen opens (S036, D005, D007, D008, D022, D028, D047, D048, D051, D063).
//! Pure: nothing here opens the terminal or runs git.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use clap::error::ErrorKind;
use clap::{Arg, ArgAction, ArgMatches, Command, value_parser};
use mend_core::config::{
    BAND_STYLES, BandStyle, CLIPBOARD_MODES, ClipboardMode, Config, KeymapName, load_config,
};

#[cfg(test)]
mod log_tests;
#[cfg(test)]
mod tests;

/// The left side of the comparison (D005, D047).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LeftSide {
    /// `HEAD`, the default.
    Head,
    /// The revision given with `--base`.
    Rev(String),
    /// The merge-base of the `--base` revision and `HEAD` (`--merge-base`).
    MergeBase(String),
}

/// The right side of the comparison (D005, D007).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RightSide {
    /// The working tree, the default.
    WorkingTree,
    /// The index (`--staged`).
    Index,
}

/// What the run compares.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Mode {
    /// A review of the repository's changes.
    Review {
        /// The left side.
        left: LeftSide,
        /// The right side.
        right: RightSide,
        /// Whether untracked files are included (`--untracked`).
        untracked: bool,
        /// The path arguments, in order.
        paths: Vec<PathBuf>,
    },
    /// The history of a repository, a commit at a time (`--log`, D076).
    History {
        /// The one `git log` argument naming the commits; `None` walks from `HEAD`.
        range: Option<String>,
        /// The path arguments, in order.
        paths: Vec<PathBuf>,
    },
    /// Two files or directories compared outside git (`--no-index`).
    NoIndex {
        /// The old side.
        old: PathBuf,
        /// The new side.
        new: PathBuf,
    },
}

/// The parsed command line of a run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Options {
    /// What is compared.
    pub mode: Mode,
    /// `--keymap`, overriding the configured keymap.
    pub keymap: Option<KeymapName>,
    /// `--band-style`, overriding the configured band style (D069).
    pub band_style: Option<BandStyle>,
    /// `--clipboard`, overriding the configured clipboard mode (D073).
    pub clipboard: Option<ClipboardMode>,
    /// `--config`, the configuration file to read instead of the default one.
    pub config: Option<PathBuf>,
}

/// What a command line asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Parsed {
    /// Run mend.
    Run(Options),
    /// Print this help on standard output and exit with `0`.
    Help(String),
    /// Print this version on standard output and exit with `0`.
    Version(String),
}

impl Parsed {
    /// The exit code that ends the run right after parsing: `0` for help and version, `None`
    /// for a run.
    #[allow(dead_code)] // `main` matches the variants; S036's tests read it.
    pub fn exit_code(&self) -> Option<i32> {
        match self {
            Parsed::Run(_) => None,
            Parsed::Help(_) | Parsed::Version(_) => Some(0),
        }
    }
}

/// A reason to end the run: the exit code and the one line for standard error or output.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Exit {
    code: i32,
    line: String,
    /// Where the message starts in `line`, after its `mend: `.
    message_at: usize,
}

impl Exit {
    /// A usage error: exit code `2`, the line `mend: <message>`.
    pub fn usage(message: &str) -> Exit {
        Exit::with_code(2, message)
    }

    /// A runtime error: exit code `1`, the line `mend: <message>`.
    pub fn runtime(message: &str) -> Exit {
        Exit::with_code(1, message)
    }

    /// Nothing to review: exit code `0`, the line `mend: no changes`, with the untracked hint
    /// when `untracked` is not zero.
    pub fn no_changes(untracked: usize) -> Exit {
        let message = match untracked {
            0 => "no changes".to_string(),
            1 => "no changes (1 untracked file; use --untracked)".to_string(),
            n => format!("no changes ({n} untracked files; use --untracked)"),
        };
        Exit::with_code(0, &message)
    }

    /// A walk of history mode without any commit: exit code `0`, the line `mend: no commits`
    /// (D076).
    pub fn no_commits() -> Exit {
        Exit::with_code(0, "no commits")
    }

    /// No terminal on standard input or output: exit code `1`.
    pub fn needs_terminal() -> Exit {
        Exit::with_code(1, "needs a terminal")
    }

    /// The process exit code.
    pub fn code(&self) -> i32 {
        self.code
    }

    /// The single line, starting with `mend: ` and without a line end.
    pub fn line(&self) -> &str {
        &self.line
    }

    /// The message alone, without the `mend: ` its line starts with: what the status line shows
    /// when the error comes after the start (D076).
    pub fn message(&self) -> &str {
        self.line.get(self.message_at..).unwrap_or_default()
    }

    /// Control characters, line ends included, become spaces: whatever the message quotes (a
    /// path, an argument, a library's text), the result stays one line (D051).
    fn with_code(code: i32, message: &str) -> Exit {
        let message: String = message
            .chars()
            .map(|c| if c.is_control() { ' ' } else { c })
            .collect();
        const PREFIX: &str = "mend: ";
        Exit {
            code,
            line: format!("{PREFIX}{message}"),
            message_at: PREFIX.len(),
        }
    }
}

/// The synopsis lines of D051 and D076; clap prints them after `Usage: `.
const SYNOPSIS: &str = "mend [options] [--] [<path>...]\n       \
     mend --log [options] [<rev-range>] [--] [<path>...]\n       \
     mend --no-index [options] <old> <new>";

/// The `--keymap` values and what each selects; the accepted values and the mapping both come
/// from here.
const KEYMAPS: [(&str, KeymapName); 2] = [("vim", KeymapName::Vim), ("meld", KeymapName::Meld)];

/// The clap description of the command line (D051): long options only, except `-h` and `-V`.
fn command() -> Command {
    let flag = |name: &'static str, help: &'static str| {
        Arg::new(name)
            .long(name)
            .action(ArgAction::SetTrue)
            .help(help)
    };
    Command::new("mend")
        .no_binary_name(true)
        .version(env!("CARGO_PKG_VERSION"))
        .about("Side-by-side diff viewer and editor for the terminal")
        .override_usage(SYNOPSIS)
        .arg(
            flag(
                "staged",
                "Compare with the index instead of the working tree",
            )
            .visible_alias("cached"),
        )
        .arg(
            Arg::new("base")
                .long("base")
                .value_name("rev")
                .value_parser(value_parser!(String))
                .help("Compare <rev> instead of HEAD"),
        )
        .arg(flag(
            "merge-base",
            "Use the merge-base of --base and HEAD as the left side",
        ))
        .arg(flag("untracked", "Include untracked files"))
        .arg(flag(
            "no-index",
            "Compare two files or directories outside git",
        ))
        .arg(flag(
            "log",
            "Walk the history: the commits of <rev-range>, or of HEAD, touching the paths",
        ))
        .arg(
            Arg::new("keymap")
                .long("keymap")
                .value_name("keymap")
                .value_parser(KEYMAPS.map(|(name, _)| name))
                .help("Override the configured keymap"),
        )
        .arg(
            Arg::new("band-style")
                .long("band-style")
                .value_name("style")
                .value_parser(BAND_STYLES.map(|(name, _)| name))
                .help("Override the configured band style"),
        )
        .arg(
            Arg::new("clipboard")
                .long("clipboard")
                .value_name("mode")
                .value_parser(CLIPBOARD_MODES.map(|(name, _)| name))
                .help("Override the configured clipboard mode"),
        )
        .arg(
            Arg::new("config")
                .long("config")
                .value_name("path")
                .value_parser(value_parser!(PathBuf))
                .help("Read this configuration file instead of the default one"),
        )
        .arg(
            Arg::new("paths")
                .value_name("path")
                .num_args(0..)
                .action(ArgAction::Append)
                .value_parser(value_parser!(PathBuf))
                .help("Review only these files and folders; with --no-index, <old> and <new>"),
        )
        // The arguments after `--`, which are always paths: `--log` takes its range only from
        // before it (D076).
        .arg(
            Arg::new("after-separator")
                .num_args(0..)
                .action(ArgAction::Append)
                .value_parser(value_parser!(PathBuf))
                .last(true)
                .hide(true),
        )
}

/// The one-line message of a clap usage error: the first line of its report, without the
/// `error: ` prefix, since D051 allows a single line.
fn clap_message(error: &clap::Error) -> String {
    let rendered = error.render().to_string();
    let first = rendered.lines().next().unwrap_or_default();
    first.strip_prefix("error: ").unwrap_or(first).to_string()
}

/// The typed options from clap's matches, rejecting the combinations D008, D047 and D048 forbid.
fn options_from(matches: &ArgMatches) -> Result<Options, Exit> {
    let staged = matches.get_flag("staged");
    let merge_base = matches.get_flag("merge-base");
    let untracked = matches.get_flag("untracked");
    let base = matches.get_one::<String>("base").cloned();
    let values = |id: &str| -> Vec<PathBuf> {
        matches
            .get_many::<PathBuf>(id)
            .map(|values| values.cloned().collect())
            .unwrap_or_default()
    };
    let before = values("paths");
    let after = values("after-separator");
    // clap accepts only the names in `KEYMAPS`, so the lookup always finds one.
    let keymap = matches.get_one::<String>("keymap").and_then(|name| {
        KEYMAPS
            .iter()
            .find(|(known, _)| known == name)
            .map(|(_, keymap)| *keymap)
    });
    // clap accepts only the names in `BAND_STYLES`, so the lookup always finds one.
    let band_style = matches.get_one::<String>("band-style").and_then(|name| {
        BAND_STYLES
            .iter()
            .find(|(known, _)| known == name)
            .map(|(_, style)| *style)
    });
    // clap accepts only the names in `CLIPBOARD_MODES`, so the lookup always finds one.
    let clipboard = matches.get_one::<String>("clipboard").and_then(|name| {
        CLIPBOARD_MODES
            .iter()
            .find(|(known, _)| known == name)
            .map(|(_, mode)| *mode)
    });
    let config = matches.get_one::<PathBuf>("config").cloned();

    let no_index = matches.get_flag("no-index");
    // The review options `--log` and `--no-index` cannot be combined with, `--no-index` itself
    // only for `--log` (D051, D076).
    let review_options = [
        (staged, "--staged"),
        (base.is_some(), "--base"),
        (merge_base, "--merge-base"),
        (untracked, "--untracked"),
        (no_index, "--no-index"),
    ];
    let mode = if matches.get_flag("log") {
        refuse_with("--log", &review_options)?;
        history_mode(before, after)
    } else if no_index {
        refuse_with("--no-index", &review_options)?;
        let paths: Vec<PathBuf> = before.into_iter().chain(after).collect();
        let Ok([old, new]) = <[PathBuf; 2]>::try_from(paths) else {
            return Err(Exit::usage(
                "`--no-index` takes exactly two paths, <old> and <new>",
            ));
        };
        Mode::NoIndex { old, new }
    } else {
        if untracked && staged {
            return Err(Exit::usage("`--untracked` cannot be used with `--staged`"));
        }
        let left = match (base, merge_base) {
            (None, true) => return Err(Exit::usage("`--merge-base` needs `--base <rev>`")),
            (None, false) => LeftSide::Head,
            (Some(rev), false) => LeftSide::Rev(rev),
            (Some(rev), true) => LeftSide::MergeBase(rev),
        };
        let paths: Vec<PathBuf> = before.into_iter().chain(after).collect();
        let right = if staged {
            RightSide::Index
        } else {
            RightSide::WorkingTree
        };
        Mode::Review {
            left,
            right,
            untracked,
            paths,
        }
    };
    Ok(Options {
        mode,
        keymap,
        band_style,
        clipboard,
        config,
    })
}

/// A usage error naming `mode` and the first of `options` that is given; the `mode` flag itself
/// among them is ignored.
fn refuse_with(mode: &str, options: &[(bool, &str)]) -> Result<(), Exit> {
    match options.iter().find(|(given, flag)| *given && *flag != mode) {
        Some((_, flag)) => Err(Exit::usage(&format!(
            "`{mode}` cannot be used with `{flag}`"
        ))),
        None => Ok(()),
    }
}

/// The history mode of `--log`: the first argument before `--` is the range, the others are
/// paths (D076).
fn history_mode(before: Vec<PathBuf>, after: Vec<PathBuf>) -> Mode {
    let mut before = before.into_iter();
    let range = before
        .next()
        .map(|range| range.to_string_lossy().into_owned());
    Mode::History {
        range,
        paths: before.chain(after).collect(),
    }
}

/// Parses the arguments after the program name.
pub fn parse<I, S>(args: I) -> Result<Parsed, Exit>
where
    I: IntoIterator<Item = S>,
    S: Into<OsString> + Clone,
{
    match command().try_get_matches_from(args) {
        Ok(matches) => options_from(&matches).map(Parsed::Run),
        Err(error) => match error.kind() {
            ErrorKind::DisplayHelp => Ok(Parsed::Help(error.render().to_string())),
            ErrorKind::DisplayVersion => Ok(Parsed::Version(error.render().to_string())),
            _ => Err(Exit::usage(&clap_message(&error))),
        },
    }
}

/// Reads the configuration of the run: the file named with `--config` (which must be readable),
/// else the default file at `default_path` (which may be absent), with `--keymap` and
/// `--band-style` applied over it. Any problem is a usage error naming the file, line and
/// problem.
pub fn load_configuration(options: &Options, default_path: &Path) -> Result<Config, Exit> {
    let (path, explicit) = match &options.config {
        Some(path) => (path.as_path(), true),
        None => (default_path, false),
    };
    let mut config =
        load_config(path, explicit).map_err(|error| Exit::usage(&error.to_string()))?;
    config.keymap = effective_keymap(options, &config);
    config.band_style = effective_band_style(options, &config);
    config.clipboard = effective_clipboard(options, &config);
    Ok(config)
}

/// The keymap of the run: `--keymap` when given, else the configured one.
pub fn effective_keymap(options: &Options, config: &Config) -> KeymapName {
    options.keymap.unwrap_or(config.keymap)
}

/// The band style of the run: `--band-style` when given, else the configured one (D069).
pub fn effective_band_style(options: &Options, config: &Config) -> BandStyle {
    options.band_style.unwrap_or(config.band_style)
}

/// The clipboard mode of the run: `--clipboard` when given, else the configured one (D073).
pub fn effective_clipboard(options: &Options, config: &Config) -> ClipboardMode {
    options.clipboard.unwrap_or(config.clipboard)
}

/// What the review turned out to hold, once the repository and revisions were resolved.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReviewState {
    /// At least one file.
    Files,
    /// No files.
    Empty {
        /// How many untracked files exist (not listed without `--untracked`).
        untracked: usize,
        /// Whether recovery copies exist (D044).
        recovery_copies: bool,
    },
}

/// The outcome of each start-up stage, for choosing which problem is reported first. The caller
/// fills it in stage by stage and should not run a later stage once an earlier one failed (for
/// example, no git work after an options or configuration error): give the later stages any
/// value then, since `check_startup` reports the earlier problem and ignores them.
#[derive(Clone, Debug)]
pub struct StartUp {
    /// The options and their combinations.
    pub options: Result<(), Exit>,
    /// The configuration file.
    pub config: Result<(), Exit>,
    /// The repository, revisions and merge-base, then the review's contents.
    pub review: Result<ReviewState, Exit>,
    /// Whether standard input is a terminal.
    pub stdin_is_terminal: bool,
    /// Whether standard output is a terminal.
    pub stdout_is_terminal: bool,
}

/// The first problem of the start-up, in the order options, configuration, repository and
/// revisions, empty review, terminal; `None` when the screen can open.
pub fn check_startup(startup: StartUp) -> Option<Exit> {
    let StartUp {
        options,
        config,
        review,
        stdin_is_terminal,
        stdout_is_terminal,
    } = startup;
    if let Err(exit) = options.and(config) {
        return Some(exit);
    }
    match review {
        Err(exit) => return Some(exit),
        Ok(ReviewState::Empty {
            untracked,
            recovery_copies: false,
        }) => return Some(Exit::no_changes(untracked)),
        Ok(_) => {}
    }
    (!(stdin_is_terminal && stdout_is_terminal)).then(Exit::needs_terminal)
}
