//! The commit walk of history mode and a commit's files (D076, D034, D064).

use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use super::base::empty_tree;
use super::discover::{hex_id, verify};
use super::list::{malformed, nul_fields, os_args, parse_raw_numstat, rename_option};
use super::runner::GitStream;
use super::{ChangedFile, GitError, GitRunner};

/// How many commits one page of the walk holds (D076).
pub const COMMIT_PAGE_SIZE: usize = 500;

/// One commit of the walk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Commit {
    /// The full object id.
    pub id: String,
    /// The short id git chooses.
    pub short_id: String,
    /// The full ids of the parents, in order; none for a root commit.
    pub parents: Vec<String>,
    /// The author's name.
    pub author_name: String,
    /// The author's email.
    pub author_email: String,
    /// When the author made the commit.
    pub author_date: SystemTime,
    /// The committer's name.
    pub committer_name: String,
    /// The committer's email.
    pub committer_email: String,
    /// When the committer made the commit.
    pub committer_date: SystemTime,
    /// The first line of the message.
    pub subject: String,
    /// The whole message, with replacement characters for bytes that are not UTF-8.
    pub message: String,
    /// The branches, then the tags, pointing at the commit, without their `refs/` prefixes; `HEAD`
    /// is not one of them.
    pub names: Vec<String>,
}

/// One page of the walk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommitPage {
    /// Up to [`COMMIT_PAGE_SIZE`] commits, in git's default order.
    pub commits: Vec<Commit>,
    /// Whether commits remain after this page.
    pub more: bool,
}

impl CommitPage {
    /// A page with no commit and nothing more.
    fn empty() -> CommitPage {
        CommitPage {
            commits: Vec::new(),
            more: false,
        }
    }
}

/// Where the walk starts without a range.
const HEAD: &str = "HEAD";

/// A walk over the commits of a repository, read page by page from one running `git log`
/// (D076). Dropping the walk before its end kills git.
#[derive(Debug)]
pub struct CommitWalk {
    /// The one `git log` argument naming the commits; `None` walks from `HEAD`.
    range: Option<String>,
    /// The paths that limit the walk.
    paths: Vec<PathBuf>,
    /// Where the reading stands.
    state: WalkState,
    /// Set by a [`WalkStopper`] to end the walk from another thread.
    stop: Arc<AtomicBool>,
}

/// Ends a walk from another thread, such as the one reading it: a page being read fails at once
/// with [`GitError::Stopped`], ending git, and so does every page after (D076).
#[derive(Debug, Clone)]
pub struct WalkStopper(Arc<AtomicBool>);

impl WalkStopper {
    /// Stops the walk.
    pub fn stop(&self) {
        self.0.store(true, Ordering::SeqCst);
    }
}

/// Where the reading of a walk stands.
#[derive(Debug)]
enum WalkState {
    /// No page has been read; git has not been started.
    Unstarted,
    /// git runs, its output read as far as the pages read so far needed.
    Reading(Box<LogReader>),
    /// git has ended: the walk was read to its end, or a page failed.
    Ended,
}

/// The `git log` format of one commit: fixed fields, then the whole message last, so a message
/// holding any byte but NUL cannot shift the fields. `-z` ends each commit with a NUL.
const LOG_FORMAT: &str =
    "--format=%H%x00%h%x00%P%x00%an%x00%ae%x00%at%x00%cn%x00%ce%x00%ct%x00%D%x00%B";

/// How many NUL-separated fields [`LOG_FORMAT`] gives per commit.
const LOG_FIELDS: usize = 11;

impl CommitWalk {
    /// A walk over `range` (one `git log` argument; `HEAD` when `None`) limited to `paths`.
    pub fn new(range: Option<&str>, paths: &[PathBuf]) -> CommitWalk {
        CommitWalk {
            range: range.map(str::to_string),
            paths: paths.to_vec(),
            state: WalkState::Unstarted,
            stop: Arc::default(),
        }
    }

    /// The stopper of this walk, to end it from another thread.
    pub fn stopper(&self) -> WalkStopper {
        WalkStopper(Arc::clone(&self.stop))
    }

    /// Reads the next page; the first call starts git and reads the first one. A page fails as
    /// a timed-out git command when git sends nothing for the runner's timeout while the page is
    /// read (D034, D076). After the last page, or a page that failed, git has ended and every
    /// further page is empty; once the walk is stopped, every page fails as stopped.
    pub fn next_page(&mut self, runner: &GitRunner) -> Result<CommitPage, GitError> {
        let state = std::mem::replace(&mut self.state, WalkState::Ended);
        if self.stop.load(Ordering::SeqCst) {
            // Dropping the state ends git.
            return Err(GitError::Stopped);
        }
        let mut reader = match state {
            WalkState::Unstarted => Box::new(LogReader::new(
                runner.stream(self.log_args(), Arc::clone(&self.stop))?,
            )),
            WalkState::Reading(reader) => reader,
            WalkState::Ended => return Ok(CommitPage::empty()),
        };
        // On an error `reader` is dropped here, which ends git.
        let commits = reader.page()?;
        if commits.more {
            self.state = WalkState::Reading(reader);
            return Ok(commits);
        }
        match reader.finish() {
            Ok(()) => Ok(commits),
            // A repository without commits has an unborn `HEAD`: the default walk is empty,
            // while a range the user gave stays an error (AC5).
            Err(err @ GitError::Failed { .. }) if self.range.is_none() => {
                if verify(runner, HEAD)?.is_some() {
                    return Err(err);
                }
                Ok(CommitPage::empty())
            }
            Err(err) => Err(err),
        }
    }

    /// The arguments of the walk's one `git log`, after git's global options.
    fn log_args(&self) -> Vec<OsString> {
        let options = [
            "log",
            "--no-color",
            "--no-show-signature",
            // The message as stored, never re-encoded: byte for byte (D076).
            "--encoding=none",
            "--decorate=full",
            // Explicit patterns override `log.excludeDecoration`, so the user's configuration
            // cannot hide a branch or a tag (D076).
            "--decorate-refs=refs/heads/",
            "--decorate-refs=refs/tags/",
            "--decorate-refs=refs/remotes/",
            "-z",
            LOG_FORMAT,
            // A range beginning with `-` is still a range, never an option.
            "--end-of-options",
        ];
        let mut args = os_args(&options, &[]);
        args.push(self.range.as_deref().unwrap_or(HEAD).into());
        args.push("--".into());
        args.extend(self.paths.iter().map(|p| p.as_os_str().to_owned()));
        args
    }
}

/// The commits of a running `git log -z` in [`LOG_FORMAT`], parsed as its output comes.
#[derive(Debug)]
struct LogReader {
    stream: GitStream,
    /// Output read but not yet parsed into a commit; it starts at a commit's first field.
    pending: Vec<u8>,
    /// How far `pending` has been searched for field ends.
    scanned: usize,
    /// How many NUL-separated fields of the current commit `pending` holds before `scanned`.
    fields: usize,
    /// The commit read past the last page to tell whether more remain; the next page's first.
    peeked: Option<Commit>,
}

impl LogReader {
    fn new(stream: GitStream) -> LogReader {
        LogReader {
            stream,
            pending: Vec::new(),
            scanned: 0,
            fields: 0,
            peeked: None,
        }
    }

    /// The next page's commits, and whether one more follows them.
    fn page(&mut self) -> Result<CommitPage, GitError> {
        let mut commits = Vec::new();
        commits.extend(self.peeked.take());
        while commits.len() < COMMIT_PAGE_SIZE {
            match self.next_commit()? {
                Some(commit) => commits.push(commit),
                None => {
                    return Ok(CommitPage {
                        commits,
                        more: false,
                    });
                }
            }
        }
        self.peeked = self.next_commit()?;
        let more = self.peeked.is_some();
        Ok(CommitPage { commits, more })
    }

    /// The next commit of git's output, reading more of it as needed; `None` at its end.
    fn next_commit(&mut self) -> Result<Option<Commit>, GitError> {
        loop {
            while let Some(at) = self
                .pending
                .get(self.scanned..)
                .and_then(|rest| rest.iter().position(|&b| b == 0))
            {
                self.scanned += at + 1;
                self.fields += 1;
                if self.fields == LOG_FIELDS {
                    let record: Vec<u8> = self.pending.drain(..self.scanned).collect();
                    self.scanned = 0;
                    self.fields = 0;
                    let fields: Vec<&[u8]> = nul_fields(&record).collect();
                    return parse_commit(&fields).map(Some);
                }
            }
            match self.stream.read()? {
                Some(chunk) => self.pending.extend_from_slice(&chunk),
                None if self.pending.is_empty() => return Ok(None),
                None => return Err(malformed("log record")),
            }
        }
    }

    /// Waits for git to exit once its output has ended, giving its failure if it failed.
    fn finish(self) -> Result<(), GitError> {
        self.stream.finish()
    }
}

/// Reads the fields of one commit, in [`LOG_FORMAT`]'s order.
fn parse_commit(fields: &[&[u8]]) -> Result<Commit, GitError> {
    let [id, short, parents, an, ae, at, cn, ce, ct, refs, message] = fields else {
        return Err(malformed("log record"));
    };
    let parents = parents
        .split(|&b| b == b' ')
        .filter(|p| !p.is_empty())
        .map(hex_id)
        .collect::<Result<_, _>>()?;
    let message = lossy(message);
    let subject = message.split('\n').next().unwrap_or_default().to_string();
    Ok(Commit {
        id: hex_id(id)?,
        short_id: hex_id(short)?,
        parents,
        author_name: lossy(an),
        author_email: lossy(ae),
        author_date: instant(at)?,
        committer_name: lossy(cn),
        committer_email: lossy(ce),
        committer_date: instant(ct)?,
        subject,
        message,
        names: ref_names(refs),
    })
}

/// `bytes` as text, with replacement characters for bytes that are not UTF-8.
fn lossy(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// The instant of a date git printed as seconds since the epoch, which may be negative.
fn instant(seconds: &[u8]) -> Result<SystemTime, GitError> {
    let seconds: i64 = std::str::from_utf8(seconds)
        .ok()
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| malformed("date"))?;
    let offset = Duration::from_secs(seconds.unsigned_abs());
    let time = if seconds < 0 {
        UNIX_EPOCH.checked_sub(offset)
    } else {
        UNIX_EPOCH.checked_add(offset)
    };
    time.ok_or_else(|| malformed("date"))
}

/// The branch and tag names of a `%D` decoration printed with `--decorate=full`
/// (`HEAD -> refs/heads/main, tag: refs/tags/v1.0, refs/remotes/origin/main`): branches first,
/// local and remote-tracking ones named as `git log --decorate` names them, then tags, each group
/// in git's order. `HEAD` and other refs (such as `refs/stash`) are not names.
fn ref_names(refs: &[u8]) -> Vec<String> {
    let refs = lossy(refs);
    let mut branches = Vec::new();
    let mut tags = Vec::new();
    // Ref names hold no spaces, so `, ` only ever separates decorations.
    for item in refs.split(", ").filter(|item| !item.is_empty()) {
        let item = item.strip_prefix("HEAD -> ").unwrap_or(item);
        if let Some(tag) = item.strip_prefix("tag: ") {
            tags.extend(tag.strip_prefix("refs/tags/").map(str::to_string));
        } else if let Some(branch) = item
            .strip_prefix("refs/heads/")
            .or_else(|| item.strip_prefix("refs/remotes/"))
        {
            branches.push(branch.to_string());
        }
    }
    branches.extend(tags);
    branches
}

/// One file a commit changes against its first parent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommitFile {
    /// The file as a review lists it; `old_id` is its blob in the first parent.
    pub file: ChangedFile,
    /// The full id of its blob in the commit; `None` for a deleted file.
    pub new_id: Option<String>,
}

/// The files of one commit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommitFiles {
    /// The files that match the paths, in git's order.
    pub files: Vec<CommitFile>,
    /// How many files the commit changes in all, whatever the paths.
    pub total: usize,
}

/// Lists the files `commit` changes against its first parent (the empty tree for a root commit),
/// limited to `paths`. Each file's `old_id` and `new_id` are the blobs of the revisions
/// `<parent>:<path>` and `<commit>:<path>`, read as a review reads a side.
pub fn list_commit_files(
    runner: &GitRunner,
    commit: &Commit,
    paths: &[PathBuf],
) -> Result<CommitFiles, GitError> {
    let parent = match commit.parents.first() {
        Some(parent) => parent.clone(),
        None => empty_tree(runner)?,
    };
    let rename = rename_option(runner)?;
    let files = diff_tree(runner, rename, &parent, &commit.id, paths)?;
    let total = if paths.is_empty() {
        files.len()
    } else {
        diff_tree(runner, rename, &parent, &commit.id, &[])?.len()
    };
    Ok(CommitFiles { files, total })
}

/// The files that differ between the trees of `parent` and `commit` under `paths`, with the
/// rename detection a review uses (D020, D034).
fn diff_tree(
    runner: &GitRunner,
    rename: Option<&str>,
    parent: &str,
    commit: &str,
    paths: &[PathBuf],
) -> Result<Vec<CommitFile>, GitError> {
    let mut options = vec![
        "diff-tree",
        "--no-color",
        "--no-ext-diff",
        "--no-relative",
        "-r",
        "-z",
        "--raw",
        "--numstat",
    ];
    options.extend(rename);
    options.extend(["--end-of-options", parent, commit, "--"]);
    let out = runner.run(os_args(&options, paths))?;
    Ok(parse_raw_numstat(&out)?
        .into_iter()
        .map(|entry| CommitFile {
            file: entry.file,
            new_id: entry.new_id,
        })
        .collect())
}
