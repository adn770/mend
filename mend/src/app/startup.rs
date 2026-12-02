//! The pure steps of start-up between the command line (S036) and the screen (S045): which listed
//! files are reviewed, the environment colour detection reads, and the look the application draws
//! with (S046; D008, D030, D051, D053, D060). `main` runs git and opens the terminal around them.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use mend_core::config::Config;
use mend_core::git::{
    ChangeStatus, ChangedFile, GitError, GitRunner, ReviewList, list_changes, list_unmerged,
    resolve_base,
};
use mend_core::review::{EntryStatus, NoIndexEntry, NoIndexReview, RecoveryStore};

use super::Capabilities;
use super::loader::{RelistFn, Relisted};
use super::state::{KeyboardHost, Look, SideNames};
use crate::cli::{LeftSide, ReviewState, RightSide};
use crate::ui::colors::{Background, Env, Inputs, Rgb, ThemeError, resolve};

/// What git is asked for the two sides of a review given on the command line (D005, D007, D047).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SideRequest<'a> {
    /// The revision of `--base`, or `None` for `HEAD`.
    pub base: Option<&'a str>,
    /// The left side is the merge-base of `base` and `HEAD` (`--merge-base`).
    pub merge_base: bool,
    /// The right side is the index (`--staged`) rather than the working tree.
    pub staged: bool,
}

/// The request for the sides `left` and `right` of the command line.
pub fn side_request(left: &LeftSide, right: RightSide) -> SideRequest<'_> {
    let (base, merge_base) = match left {
        LeftSide::Head => (None, false),
        LeftSide::Rev(rev) => (Some(rev.as_str()), false),
        LeftSide::MergeBase(rev) => (Some(rev.as_str()), true),
    };
    SideRequest {
        base,
        merge_base,
        staged: right == RightSide::Index,
    }
}

/// The files of a review from git's listing: every entry, or without `--untracked` only the
/// tracked ones, and what the review holds, counting the untracked files left out for the
/// `no changes` hint (D008, D051). An empty review with `recovery_copies` in the store still
/// opens, to offer them (D044).
pub fn review_entries(
    list: ReviewList,
    untracked: bool,
    recovery_copies: bool,
) -> (Vec<ChangedFile>, ReviewState) {
    let untracked_count = list.untracked_count();
    let entries: Vec<ChangedFile> = list
        .entries
        .into_iter()
        .filter(|e| untracked || e.status != ChangeStatus::Untracked)
        .collect();
    let state = if entries.is_empty() {
        ReviewState::Empty {
            untracked: untracked_count,
            recovery_copies,
        }
    } else {
        ReviewState::Files
    };
    (entries, state)
}

/// The sidebar row of the `--no-index` `entry`, as the review model takes it (S059; D048).
pub fn changed_file(entry: &NoIndexEntry) -> ChangedFile {
    let status = match entry.status {
        EntryStatus::Added => ChangeStatus::Added,
        EntryStatus::Deleted => ChangeStatus::Deleted,
        _ => ChangeStatus::Modified,
    };
    ChangedFile {
        status,
        path: entry.path.clone(),
        old_path: None,
        old_mode: None,
        new_mode: None,
        old_id: None,
        binary: entry.binary,
    }
}

/// Reads the review again for a refresh: resolves the left side `request` names, lists the
/// changed files under `paths` (untracked ones only when `untracked`) and the unmerged files
/// (S053; D018, D047, D058).
pub fn reread_review(
    runner: &GitRunner,
    request: &SideRequest<'_>,
    untracked: bool,
    paths: &[PathBuf],
) -> Result<Relisted, GitError> {
    let base = resolve_base(runner, request.base, request.merge_base)?;
    let list = list_changes(runner, &base.id, request.staged, paths)?;
    let unmerged = list_unmerged(runner, paths)?;
    let (entries, _) = review_entries(list, untracked, false);
    Ok(Relisted {
        base,
        entries,
        unmerged,
    })
}

/// How a refresh lists the review again: [`reread_review`] of `request`, the left side resolved
/// afresh, and of the files under `paths`, untracked ones only with `untracked`, running git
/// with `runner` as at start (S053; D018, D047).
pub fn relist_fn(
    runner: GitRunner,
    request: &SideRequest<'_>,
    untracked: bool,
    paths: Vec<PathBuf>,
) -> RelistFn {
    let base = request.base.map(str::to_string);
    let (merge_base, staged) = (request.merge_base, request.staged);
    Box::new(move || {
        let request = SideRequest {
            base: base.as_deref(),
            merge_base,
            staged,
        };
        reread_review(&runner, &request, untracked, &paths)
    })
}

/// The recovery store of a `--no-index` run under the recovery root `state_root`, named from the
/// absolute path of the right side `new`, which is taken relative to `cwd` when relative (S059
/// AC16; D044, D048).
pub fn no_index_store(state_root: &Path, cwd: &Path, new: &Path) -> RecoveryStore {
    // `.` components and a final `/` do not make another path of the same side.
    let absolute: PathBuf = cwd.join(new).components().collect();
    RecoveryStore::for_no_index(state_root, &absolute)
}

/// What a `--no-index` review turned out to hold: no files when two directories have no differing
/// file, or when the two files given have equal contents, which end the run with `no changes`
/// unless the right side's recovery store has copies (`recovery_copies`), which keep it open
/// (S059 AC18; D044, D048, D051, D063). There is no untracked hint.
pub fn no_index_review_state(review: &NoIndexReview, recovery_copies: bool) -> ReviewState {
    // Two files always make one entry; it is empty when both hold the same bytes (D063).
    let identical = |entry: &NoIndexEntry| {
        !review.sidebar && entry.status == EntryStatus::Modified && entry.left == entry.right
    };
    if review.entries.iter().all(identical) {
        ReviewState::Empty {
            untracked: 0,
            recovery_copies,
        }
    } else {
        ReviewState::Files
    }
}

/// The system temporary folder, where a `--no-index` right file is a temporary copy: `$TMPDIR`
/// given as `tmpdir`, or `/tmp` when it is unset or empty (D048).
pub fn temp_folder(tmpdir: Option<OsString>) -> PathBuf {
    tmpdir
        .filter(|dir| !dir.is_empty())
        .map_or_else(|| PathBuf::from("/tmp"), PathBuf::from)
}

/// The variables of [`Env`] read through `var`, which gives a variable's value or `None` when it
/// is unset (or not Unicode).
pub fn env_from(var: impl Fn(&str) -> Option<String>) -> Env {
    Env {
        colorterm: var("COLORTERM"),
        term: var("TERM"),
        term_program: var("TERM_PROGRAM"),
        no_color: var("NO_COLOR"),
        colorfgbg: var("COLORFGBG"),
        tmux: var("TMUX"),
        vte_version: var("VTE_VERSION"),
        lc_terminal: var("LC_TERMINAL"),
    }
}

/// The look of the run: the side names, and the colours S037 resolves from the configuration
/// read at `config_path`, the environment and the terminal's capabilities (S045).
pub fn look(
    config: &Config,
    config_path: &Path,
    env: &Env,
    capabilities: &Capabilities,
    sides: SideNames,
) -> Result<Look, ThemeError> {
    // The capabilities keep only which set the answer belongs to; a colour of that set stands
    // in for it, which `resolve` judges the same way.
    let background = capabilities.background.map(|set| match set {
        Background::Dark => Rgb(0, 0, 0),
        Background::Light => Rgb(255, 255, 255),
    });
    let resolved = resolve(&Inputs {
        env,
        config,
        config_path,
        terminfo: capabilities.terminfo,
        background,
    })?;
    Ok(Look {
        sides,
        styles: resolved.styles,
        depth: resolved.depth,
        syntax_theme: resolved.syntax_theme,
        keyboard: KeyboardHost {
            macos: cfg!(target_os = "macos"),
            term_program: env.term_program.clone(),
            lc_terminal: env.lc_terminal.clone(),
        },
    })
}

#[cfg(test)]
mod no_index_tests;
#[cfg(test)]
mod reread_tests;
#[cfg(test)]
mod tests;
