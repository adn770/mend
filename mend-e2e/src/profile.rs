//! The named terminal profiles of D072, and what a test gives [`crate::Mend::start_with`].

use std::collections::BTreeMap;
use std::path::Path;

/// The folders the `terminfo` crate searches when `TERMINFO`, `TERMINFO_DIRS` and `~/.terminfo`
/// are not there, which is how mend runs under the harness. Copied from `terminfo` 0.9.0
/// (`src/database.rs`), the version mend's `Cargo.lock` holds; a new version of that crate means
/// checking this list again.
const TERMINFO_DIRS: [&str; 6] = [
    "/etc/terminfo",
    "/lib/terminfo",
    "/usr/share/terminfo",
    "/usr/local/share/terminfo",
    "/usr/local/share/site-terminfo",
    "/boot/system/data/terminfo",
];

/// The colour every dark profile answers (D072, Q272).
const DARK: (u8, u8, u8) = (0x1e, 0x1e, 0x1e);

/// Who decides how keys are written on screen in a profile's runs (D075).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum KeyNotation {
    /// Left to mend's automatic choice, which reads the terminal's environment.
    LeftToMend,
    /// Pinned to plain key names with `key_symbols = "plain"` in the run's configuration.
    PinnedPlain,
}

/// A named terminal profile (D072): its environment, its answers to mend's queries and its
/// size.
#[derive(Clone, Debug)]
pub struct Term {
    name: &'static str,
    vars: BTreeMap<&'static str, String>,
    background: Option<(u8, u8, u8)>,
    kitty: bool,
    columns: u16,
    rows: u16,
    /// mend runs inside a real tmux, the profile being the terminal around it (D074).
    through_tmux: bool,
    /// The command that runs tmux.
    tmux_command: String,
    /// Who decides the key notation in the profile's runs (D075).
    key_notation: KeyNotation,
}

impl Term {
    fn profile(
        name: &'static str,
        vars: &[(&'static str, &str)],
        background: Option<(u8, u8, u8)>,
        kitty: bool,
        key_notation: KeyNotation,
    ) -> Term {
        Term {
            name,
            vars: vars.iter().map(|(k, v)| (*k, (*v).to_string())).collect(),
            background,
            kitty,
            columns: 120,
            rows: 40,
            through_tmux: false,
            tmux_command: "tmux".to_string(),
            key_notation,
        }
    }

    /// iTerm2: dark, truecolor, kitty keys; the default profile.
    pub fn iterm2() -> Term {
        Term::profile(
            "iterm2",
            &[
                ("TERM", "xterm-256color"),
                ("COLORTERM", "truecolor"),
                ("TERM_PROGRAM", "iTerm.app"),
                ("LC_TERMINAL", "iTerm2"),
            ],
            Some(DARK),
            true,
            KeyNotation::LeftToMend,
        )
    }
    /// iTerm2 with a light background.
    pub fn iterm2_light() -> Term {
        Term {
            name: "iterm2_light",
            background: Some((0xff, 0xff, 0xff)),
            ..Term::iterm2()
        }
    }
    /// Apple's Terminal: 256 colours, no kitty keys.
    pub fn apple_terminal() -> Term {
        Term::profile(
            "apple_terminal",
            &[
                ("TERM", "xterm-256color"),
                ("TERM_PROGRAM", "Apple_Terminal"),
            ],
            Some(DARK),
            false,
            KeyNotation::LeftToMend,
        )
    }
    /// A Linux shell over SSH from iTerm2.
    pub fn ssh_linux() -> Term {
        Term::profile(
            "ssh_linux",
            &[
                ("TERM", "xterm-256color"),
                ("COLORTERM", "truecolor"),
                ("LC_TERMINAL", "iTerm2"),
            ],
            Some(DARK),
            true,
            KeyNotation::LeftToMend,
        )
    }
    /// tmux: no background answer, no kitty keys.
    pub fn tmux() -> Term {
        Term::profile(
            "tmux",
            &[("TERM", "tmux-256color"), ("COLORTERM", "truecolor")],
            None,
            false,
            KeyNotation::PinnedPlain,
        )
    }
    /// kitty.
    pub fn kitty() -> Term {
        Term::profile(
            "kitty",
            &[("TERM", "xterm-kitty"), ("COLORTERM", "truecolor")],
            Some(DARK),
            true,
            KeyNotation::PinnedPlain,
        )
    }
    /// A basic 16-colour `xterm`.
    pub fn basic16() -> Term {
        Term::profile(
            "basic16",
            &[("TERM", "xterm")],
            None,
            false,
            KeyNotation::PinnedPlain,
        )
    }
    /// A terminal run with `NO_COLOR=1`.
    pub fn mono() -> Term {
        Term::profile(
            "mono",
            &[("TERM", "xterm-256color"), ("NO_COLOR", "1")],
            None,
            false,
            KeyNotation::PinnedPlain,
        )
    }
    /// The eight profiles, in the order of D072's table.
    pub fn all() -> Vec<Term> {
        vec![
            Term::iterm2(),
            Term::iterm2_light(),
            Term::apple_terminal(),
            Term::ssh_linux(),
            Term::tmux(),
            Term::kitty(),
            Term::basic16(),
            Term::mono(),
        ]
    }
    /// The same profile with mend run inside a real tmux between the harness and mend (D074):
    /// tmux on a private socket with `mend-e2e/tmux/readme.conf`, the harness as its outer
    /// terminal.
    pub fn through_tmux(self) -> Term {
        Term {
            through_tmux: true,
            ..self
        }
    }
    /// Test support: the same profile naming another command for tmux, which makes a machine
    /// without `tmux`.
    pub fn with_tmux_command(self, command: &str) -> Term {
        Term {
            tmux_command: command.to_string(),
            ..self
        }
    }
    /// Whether the profile's runs pin plain key names (`tmux`, `kitty`, `basic16`, `mono` and the
    /// profiles made from them); the others leave the notation to mend's automatic choice
    /// (D075).
    pub(crate) fn pins_plain_keys(&self) -> bool {
        self.key_notation == KeyNotation::PinnedPlain
    }
    /// The command that runs tmux when mend runs through it; `None` in a plain profile.
    pub(crate) fn tmux_run(&self) -> Option<&str> {
        self.through_tmux.then_some(self.tmux_command.as_str())
    }
    /// The profile's name as D072 writes it (`iterm2`, `apple_terminal`, ...).
    pub fn name(&self) -> &str {
        self.name
    }
    /// The same profile at another size, in columns and rows.
    pub fn size(self, columns: u16, rows: u16) -> Term {
        Term {
            columns,
            rows,
            ..self
        }
    }
    /// The size in columns and rows.
    pub fn dimensions(&self) -> (u16, u16) {
        (self.columns, self.rows)
    }
    /// The value of one of the profile's variables: `TERM`, `COLORTERM`, `TERM_PROGRAM`,
    /// `LC_TERMINAL` or `NO_COLOR`; `None` when the profile leaves it unset.
    pub fn var(&self, name: &str) -> Option<String> {
        self.vars.get(name).cloned()
    }
    /// The profile's variables, by name.
    pub(crate) fn vars(&self) -> &BTreeMap<&'static str, String> {
        &self.vars
    }
    /// The colour the profile answers to the background query, as red, green, blue.
    pub fn background_answer(&self) -> Option<(u8, u8, u8)> {
        self.background
    }
    /// Whether the profile answers the kitty keyboard query.
    pub fn kitty_keys(&self) -> bool {
        self.kitty
    }
    /// The terminfo entry the profile's `TERM` names.
    pub fn terminfo_entry(&self) -> String {
        self.var("TERM").unwrap_or_default()
    }
    /// Test support: the same profile naming another terminfo entry, which makes a profile whose
    /// entry the machine lacks.
    pub fn with_terminfo_entry(mut self, entry: &str) -> Term {
        self.vars.insert("TERM", entry.to_string());
        self
    }
    /// Test support: the same profile with the variable `name` set to `value`, as a session that
    /// forwards it (`COLORFGBG`, say) would have it.
    pub fn with_var(mut self, name: &'static str, value: &str) -> Term {
        self.vars.insert(name, value.to_string());
        self
    }
    /// Test support: the same profile without the variable `name`, as a session that does not
    /// forward it (`COLORTERM` over SSH, say) would have it.
    pub fn without_var(mut self, name: &str) -> Term {
        self.vars.remove(name);
        self
    }
    /// Why a test using this profile is skipped on this machine: the message names the profile
    /// and the missing terminfo entry, or the missing `tmux` command of a profile run through
    /// tmux; `None` when the machine has both.
    pub fn skip_reason(&self) -> Option<String> {
        let entry = self.terminfo_entry();
        if !has_terminfo_entry(&entry) {
            return Some(format!(
                "skipped: the profile {} needs the terminfo entry {entry}, which this machine \
                 lacks",
                self.name
            ));
        }
        let command = self.tmux_run()?;
        let runs = std::process::Command::new(command)
            .arg("-V")
            .output()
            .is_ok();
        (!runs).then(|| {
            format!(
                "skipped: the profile {} through tmux needs the tmux command {command}, which \
                 this machine lacks",
                self.name
            )
        })
    }
}

/// Whether a terminfo folder holds `entry`, under its first letter or that letter's hex code.
fn has_terminfo_entry(entry: &str) -> bool {
    let Some(first) = entry.chars().next() else {
        return false;
    };
    TERMINFO_DIRS.iter().any(|dir| {
        let dir = Path::new(dir);
        dir.join(first.to_string()).join(entry).is_file()
            || dir
                .join(format!("{:x}", first as u32))
                .join(entry)
                .is_file()
    })
}

/// Test support: what a test gives [`crate::Mend::start_with`] besides the fixture and the
/// profile (AC2's arguments and configuration file).
#[derive(Clone, Debug, Default)]
pub struct Options {
    pub(crate) args: Vec<String>,
    pub(crate) config: Option<String>,
}

impl Options {
    /// No arguments and no configuration file.
    pub fn new() -> Options {
        Options::default()
    }
    /// Adds an argument for mend, after the harness's own `--clipboard terminal`.
    pub fn arg(mut self, argument: &str) -> Options {
        self.args.push(argument.to_string());
        self
    }
    /// The text of the configuration file mend finds in its configuration folder.
    pub fn config(mut self, text: &str) -> Options {
        self.config = Some(text.to_string());
        self
    }
}
