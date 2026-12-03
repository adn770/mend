//! The `mend` binary: the terminal side-by-side diff viewer and editor, built on ratatui,
//! crossterm and the edtui fork over `mend-core` (D027).
//!
//! `main` is the thin glue between the tested parts: the command line and configuration (S036),
//! the review from git (S013, S014, S046), the terminal session (S045) and the application's
//! event loop (S046). It is checked by hand (`debug/pipeline/S046/checklist.md`).

mod app;

mod cli;

mod ui;

use std::io::{self, IsTerminal};
use std::path::{Path, PathBuf};
use std::time::Duration;

use crossterm::event;
use mend_core::config::{Config, config_path};
use mend_core::git::{
    CommitWalk, GitRunner, discover_repository, list_changes, list_commit_files, list_unmerged,
    resolve_base,
};
use mend_core::review::{
    NoIndexError, NoIndexReview, RecoveredFile, RecoveryStore, ReviewModel, ReviewSides,
    load_no_index, recovery_root,
};
use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;

use app::Ending;
use app::clipboard::{ArboardClipboard, Clipboard, StdoutTerminal};
use app::loader::{GitLoader, NoIndexPaths};
use app::shutdown::{SharedSession, end_shared, set_cursor_shape};
use app::startup::{
    env_from, look, no_index_review_state, no_index_store, relist_fn, review_entries, side_request,
    temp_folder,
};
use app::state::{
    App, HistoryRun, HistoryView, Look, NoIndexRun, OpenedView, RecoveryCopies, ReviewView, Setup,
    SideNames, ViewOpener, commit_review,
};
use app::terminal::CrosstermTerminal;
use cli::{Exit, LeftSide, Mode, Parsed, ReviewState, StartUp, check_startup};
use ui::colors::{Env, check_themes};

/// How long the loop waits for a terminal event before it looks again for arrived contents.
const POLL_INTERVAL: Duration = Duration::from_millis(50);

fn main() {
    std::process::exit(run());
}

/// Runs mend and gives its exit code.
fn run() -> i32 {
    let options = match cli::parse(std::env::args_os().skip(1)) {
        Ok(Parsed::Run(options)) => options,
        Ok(Parsed::Help(text) | Parsed::Version(text)) => {
            print!("{text}");
            return 0;
        }
        Err(exit) => return report(&exit),
    };
    match prepare(&options) {
        Ok(prepared) => show(prepared),
        Err(exit) => report(&exit),
    }
}

/// Prints the one start-up line of `exit` on standard error and gives its code (D051).
fn report(exit: &Exit) -> i32 {
    eprintln!("{}", exit.line());
    exit.code()
}

/// Everything the screen needs, gathered before the terminal is touched.
struct Prepared {
    config: Config,
    config_path: PathBuf,
    env: Env,
    review: Review,
}

/// What the run compares.
enum Review {
    /// The changes of a repository.
    Git(Box<GitReview>),
    /// Two files or two directories, outside git (D048).
    NoIndex(Box<NoIndexSession>),
    /// The history of a repository, a commit at a time (D076).
    History(Box<HistorySession>),
}

/// History mode: the first page of the walk and the first commit's files (D076).
struct HistorySession {
    model: ReviewModel,
    loader: GitLoader,
    run: HistoryRun,
    /// The walk the first page came from, which reads on as the selection goes (D076).
    walk: CommitWalk,
    /// The runner the walk and a commit's files are read with, in the current directory.
    runner: GitRunner,
    /// The runner of the repository's root, which reads the sides of a commit's files.
    root: GitRunner,
    /// The range and the paths of the walk, which `refresh` walks again with.
    range: Option<String>,
    paths: Vec<PathBuf>,
}

/// A `--no-index` review of two files or two directories, read without git (D048).
struct NoIndexSession {
    review: NoIndexReview,
    /// The paths as given, which a refresh reads again (S059 AC15).
    paths: NoIndexPaths,
    /// The store named from the right side's path, unless the state folder is unknown (D044).
    recovery: Option<RecoveryStore>,
    /// The copies found in the store, from which the model's `!` rows are made.
    recovered: Vec<RecoveredFile>,
}

/// A review of a repository's changes, read through git.
struct GitReview {
    model: ReviewModel,
    loader: GitLoader,
    sides: SideNames,
    right: RightSide,
    /// The repository's recovery store, unless the state folder is unknown (D044).
    recovery: Option<RecoveryStore>,
    /// The copies found in the store, from which the model's `!` rows were made.
    recovered: Vec<RecoveredFile>,
    /// The paths the review is limited to, which the history it switches to walks with (D076).
    paths: Vec<PathBuf>,
}

/// Where the right side's files come from.
struct RightSide {
    /// The right side is the index (`--staged`), read-only (D006).
    staged: bool,
    /// The working tree, where files are checked and saved (S051).
    root: PathBuf,
}

/// The start-up checks of S036 in their order (options, configuration, repository and revisions,
/// empty review, terminal), then the review's model and loader.
fn prepare(options: &cli::Options) -> Result<Prepared, Exit> {
    let env = env_from(|name| std::env::var(name).ok());
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_default();
    let default_path = config_path(std::env::var_os("XDG_CONFIG_HOME").as_deref(), &home);
    let config = cli::load_configuration(options, &default_path)?;
    let config_path = options.config.clone().unwrap_or(default_path);
    // Unknown theme names are configuration errors, found before the terminal is asked anything.
    check_themes(&config, &config_path).map_err(|error| Exit::usage(&error.to_string()))?;

    let review = match &options.mode {
        Mode::Review {
            left,
            right,
            untracked,
            paths,
        } => Review::Git(Box::new(prepare_git(left, *right, *untracked, paths)?)),
        Mode::History { range, paths } => {
            Review::History(Box::new(prepare_history(range.as_deref(), paths)?))
        }
        Mode::NoIndex { old, new } => Review::NoIndex(Box::new(prepare_no_index(old, new)?)),
    };
    Ok(Prepared {
        config,
        config_path,
        env,
        review,
    })
}

/// The `--no-index` review of `old` against `new`, which runs no git (D048, D061): a path that
/// cannot be read is a runtime error, a file against a directory a usage error. The recovery
/// store is named from the right side's path (S059 AC16, AC17; D044).
fn prepare_no_index(old: &Path, new: &Path) -> Result<NoIndexSession, Exit> {
    let paths = NoIndexPaths {
        old: old.to_path_buf(),
        new: new.to_path_buf(),
        temp: temp_folder(std::env::var_os("TMPDIR")),
    };
    let review =
        load_no_index(&paths.old, &paths.new, &paths.temp).map_err(|error| match error {
            NoIndexError::Read { .. } => Exit::runtime(&error.to_string()),
            NoIndexError::FileAgainstDirectory { .. } => Exit::usage(&error.to_string()),
        })?;
    // A store that cannot be named or listed offers nothing; the review goes on without it.
    let recovery = recovery_root(
        std::env::var_os("XDG_STATE_HOME").as_deref(),
        std::env::var_os("HOME").as_deref(),
    )
    .zip(std::env::current_dir().ok())
    .map(|(state_root, cwd)| no_index_store(&state_root, &cwd, new));
    let recovered = recovery
        .as_ref()
        .and_then(|store| store.list().ok())
        .map(|listing| listing.copies)
        .unwrap_or_default();
    // Recovered copies keep a review without differences open (S059 AC18).
    check_terminal(no_index_review_state(&review, !recovered.is_empty()))?;
    Ok(NoIndexSession {
        review,
        paths,
        recovery,
        recovered,
    })
}

/// History mode over `range` limited to `paths` (D076): the first page of the walk, a range git
/// rejects ending the run with git's message, a walk without commits with `no commits`, then the
/// terminal; the first commit's files are listed for the sidebar.
fn prepare_history(range: Option<&str>, paths: &[PathBuf]) -> Result<HistorySession, Exit> {
    read_history(range, paths, |commits| {
        if commits {
            check_terminal(cli::ReviewState::Files)
        } else {
            Err(Exit::no_commits())
        }
    })
}

/// Reads the walk of `range` limited to `paths`: its first page, then the first commit's files.
/// Between the two, `check` is told whether the walk has any commit and may end the run; when it
/// lets an empty walk through, the session starts with no commit and no files (D076).
fn read_history(
    range: Option<&str>,
    paths: &[PathBuf],
    check: impl FnOnce(bool) -> Result<(), Exit>,
) -> Result<HistorySession, Exit> {
    let runtime = |error: &dyn std::fmt::Display| Exit::runtime(&error.to_string());
    let cwd = std::env::current_dir().map_err(|e| runtime(&e))?;
    let root = discover_repository(&cwd).map_err(|e| runtime(&e))?;
    // Paths on the command line are relative to the current directory, as for `git log`.
    let runner = GitRunner::new(&cwd);
    let mut walk = CommitWalk::new(range, paths);
    let page = walk.next_page(&runner).map_err(|e| runtime(&e))?;
    check(!page.commits.is_empty())?;
    let files = match page.commits.first() {
        Some(first) => {
            list_commit_files(&runner, first, paths)
                .map_err(|e| runtime(&e))?
                .files
        }
        None => Vec::new(),
    };
    let root = GitRunner::new(&root);
    let (model, loader) = commit_review(files, root.clone()).map_err(|e| runtime(&e))?;
    Ok(HistorySession {
        model,
        loader,
        run: HistoryRun {
            commits: page.commits,
            more: page.more,
        },
        walk,
        runner,
        root,
        range: range.map(str::to_string),
        paths: paths.to_vec(),
    })
}

/// What `toggle-history` opens from a review: the walk from `HEAD` limited to the review's
/// `paths`, read when first opened (S087; D076).
fn history_opener(paths: Vec<PathBuf>) -> ViewOpener {
    Box::new(move || {
        let session =
            read_history(None, &paths, |_| Ok(())).map_err(|e| e.message().to_string())?;
        Ok(OpenedView::History(session.into()))
    })
}

impl From<HistorySession> for HistoryView {
    /// The history a review switches to; it walks from `HEAD`, so it has no range to keep.
    fn from(session: HistorySession) -> HistoryView {
        HistoryView {
            run: session.run,
            model: session.model,
            loader: Box::new(session.loader),
            walk: session.walk,
            runner: session.runner,
            root: session.root,
            paths: session.paths,
        }
    }
}

/// What `toggle-history` opens from the history: the default review, `HEAD` against the working
/// tree, limited to the session's `paths`, read when first opened; its recovery copies go into
/// `copies`, which the session's hook writes (S087; D044, D076). A review without changes opens
/// empty.
fn review_opener(paths: Vec<PathBuf>, copies: RecoveryCopies) -> ViewOpener {
    Box::new(move || {
        let git = read_git(
            &LeftSide::Head,
            cli::RightSide::WorkingTree,
            false,
            &paths,
            |_| Ok(()),
        )
        .map_err(|e| e.message().to_string())?;
        let recovery = git
            .recovery
            .map(|store| (store, git.recovered, copies.clone()));
        Ok(OpenedView::Review(ReviewView {
            model: git.model,
            loader: Box::new(git.loader),
            sides: git.sides,
            root: git.right.root,
            recovery,
        }))
    })
}

/// The last start-up checks once the review is known: an empty review, then the terminal.
fn check_terminal(state: ReviewState) -> Result<(), Exit> {
    match check_startup(StartUp {
        options: Ok(()),
        config: Ok(()),
        review: Ok(state),
        stdin_is_terminal: io::stdin().is_terminal(),
        stdout_is_terminal: io::stdout().is_terminal(),
    }) {
        Some(exit) => Err(exit),
        None => Ok(()),
    }
}

/// The review of the repository's changes, read through git.
fn prepare_git(
    left: &LeftSide,
    right: cli::RightSide,
    untracked: bool,
    paths: &[PathBuf],
) -> Result<GitReview, Exit> {
    read_git(left, right, untracked, paths, check_terminal)
}

/// The review of the repository's changes, read through git, `check` given what it holds before
/// its loader is made.
fn read_git(
    left: &LeftSide,
    right: cli::RightSide,
    untracked: bool,
    paths: &[PathBuf],
    check: impl FnOnce(ReviewState) -> Result<(), Exit>,
) -> Result<GitReview, Exit> {
    let runtime = |error: &dyn std::fmt::Display| Exit::runtime(&error.to_string());
    let cwd = std::env::current_dir().map_err(|e| runtime(&e))?;
    let root = discover_repository(&cwd).map_err(|e| runtime(&e))?;
    // Paths on the command line are relative to the current directory, as for `git diff`.
    let runner = GitRunner::new(&cwd);
    let request = side_request(left, right);
    let base = resolve_base(&runner, request.base, request.merge_base).map_err(|e| runtime(&e))?;
    let staged = request.staged;
    let list = list_changes(&runner, &base.id, staged, paths).map_err(|e| runtime(&e))?;
    // Unmerged files are listed first and resolved in the working tree (D042).
    let unmerged = list_unmerged(&runner, paths).map_err(|e| runtime(&e))?;
    let recovery = recovery_root(
        std::env::var_os("XDG_STATE_HOME").as_deref(),
        std::env::var_os("HOME").as_deref(),
    )
    .map(|state_root| RecoveryStore::new(&state_root, &root));
    // A store that cannot be listed offers nothing; the review goes on without it.
    let recovered = recovery
        .as_ref()
        .and_then(|store| store.list().ok())
        .map(|listing| listing.copies)
        .unwrap_or_default();
    let (entries, state) = review_entries(list, untracked, !recovered.is_empty());
    check(state)?;

    let mut model = ReviewModel::new();
    let recovered_paths: Vec<PathBuf> = recovered.iter().map(|copy| copy.path.clone()).collect();
    model.refresh(&entries, &unmerged, &recovered_paths, &[]);
    let sides = SideNames::new(&base.title, staged);
    let loader = GitLoader::for_review(
        entries,
        unmerged,
        GitRunner::new(&root),
        ReviewSides {
            root: root.clone(),
            base: base.id,
            staged,
        },
        relist_fn(runner, &request, untracked, paths.to_vec()),
    )
    .map_err(|e| runtime(&e))?;
    Ok(GitReview {
        model,
        loader,
        sides,
        right: RightSide { staged, root },
        recovery,
        recovered,
        paths: paths.to_vec(),
    })
}

/// Opens the terminal, runs the event loop and puts the terminal back; gives the exit code.
fn show(prepared: Prepared) -> i32 {
    let Prepared {
        config,
        config_path,
        env,
        review,
    } = prepared;
    // The session starts before the application exists; the application publishes its copies
    // into the same place the session's hook writes them from.
    let copies = RecoveryCopies::default();
    let (capabilities, session) = match app::start_terminal(&config, &env, copies.hook()) {
        Ok(started) => started,
        Err(error) => return report(&Exit::runtime(&error.to_string())),
    };
    let sides = match &review {
        Review::Git(git) => git.sides.clone(),
        // A commit's panes are titled by the parent's and the commit's short ids (D076).
        Review::History(_) => SideNames {
            left: String::new(),
            right: String::new(),
        },
        // A `--no-index` pane is titled by its path, never by a side name (D063).
        Review::NoIndex(_) => SideNames {
            left: String::new(),
            right: String::new(),
        },
    };
    let outcome = look(&config, &config_path, &env, &capabilities, sides)
        .map_err(|error| Exit::usage(&error.to_string()))
        .and_then(|look| {
            let parts = LoopParts {
                review,
                look,
                copies,
                kitty: capabilities.kitty_keyboard,
            };
            run_loop(&config, parts, &session).map_err(|e| Exit::runtime(&e.to_string()))
        });
    // The session is locked only here, after the loop has ended (S045).
    end_shared(&session, Ending::Normal);
    match outcome {
        Ok(code) => code,
        Err(exit) => report(&exit),
    }
}

/// What the event loop builds the application from.
struct LoopParts {
    /// What is compared.
    review: Review,
    look: Look,
    /// Where the application publishes the copies the session's hook writes (S052).
    copies: RecoveryCopies,
    /// Whether the kitty keyboard protocol is active, which binds `ctrl+i` (D055).
    kitty: bool,
}

/// The application over `review` at terminal `size`: a repository's review knows whether both
/// panes are read-only (D006), where files are checked and saved (S051) and its recovery copies
/// (D044); a `--no-index` review knows its own paths (D048).
fn application(
    config: &Config,
    review: Review,
    size: (u16, u16),
    look: Look,
    copies: RecoveryCopies,
) -> App {
    let git = *match review {
        Review::Git(git) => git,
        Review::NoIndex(session) => {
            return no_index_application(config, *session, size, look, copies);
        }
        Review::History(session) => {
            let HistorySession {
                model,
                loader,
                run,
                walk,
                runner,
                root,
                range,
                paths,
            } = *session;
            let mut app = App::new(Setup {
                config: config.clone(),
                model,
                loader: Box::new(loader),
                size,
                look,
            });
            app.set_history(run);
            app.set_walk(walk, runner, root, range, paths.clone());
            app.set_other_view(review_opener(paths, copies));
            return app;
        }
    };
    let mut app = App::new(Setup {
        config: config.clone(),
        model: git.model,
        loader: Box::new(git.loader),
        size,
        look,
    });
    app.set_staged(git.right.staged);
    app.set_root(git.right.root);
    if let Some(store) = git.recovery {
        app.set_recovery(store, git.recovered, copies);
    }
    app.set_other_view(history_opener(git.paths));
    app
}

/// The application over the `--no-index` `session` at terminal `size`, with its recovery copies
/// (S059 AC15, AC16).
fn no_index_application(
    config: &Config,
    session: NoIndexSession,
    size: (u16, u16),
    look: Look,
    copies: RecoveryCopies,
) -> App {
    let NoIndexSession {
        review,
        paths,
        recovery,
        recovered,
    } = session;
    let mut app = App::for_no_index_run(NoIndexRun {
        config: config.clone(),
        review,
        paths,
        recovered: recovered.iter().map(|copy| copy.path.clone()).collect(),
        size,
        look,
    });
    if let Some(store) = recovery {
        app.set_recovery(store, recovered, copies);
    }
    app
}

/// The event loop: takes arrived contents, draws, and hands every terminal event to the
/// application until it has an exit code. After each drawing the cursor gets its shape through
/// the `session`'s terminal commands (S047 AC17).
fn run_loop(
    config: &Config,
    parts: LoopParts,
    session: &SharedSession<CrosstermTerminal<io::Stdout>>,
) -> io::Result<i32> {
    let LoopParts {
        review,
        look,
        copies,
        kitty,
    } = parts;
    let mut terminal = Terminal::new(CrosstermBackend::new(io::stdout()))?;
    let size = terminal.size()?;
    let mut app = application(config, review, (size.width, size.height), look, copies);
    app.set_kitty(kitty);
    app.set_clipboard(Clipboard::for_config(
        config,
        || Box::new(ArboardClipboard::new()),
        Box::new(StdoutTerminal),
    ));
    loop {
        app.poll();
        if let Some(code) = app.exit_code() {
            return Ok(code);
        }
        terminal.draw(|frame| {
            app.render(frame.buffer_mut());
            // Without a position ratatui hides the terminal cursor (D063).
            if let Some(position) = app.cursor_position() {
                frame.set_cursor_position(position);
            }
        })?;
        set_cursor_shape(session, app.cursor_shape())?;
        if event::poll(POLL_INTERVAL)? {
            // Every event already waiting is handled before the next drawing.
            loop {
                app.handle(event::read()?);
                if app.exit_code().is_some() || !event::poll(Duration::ZERO)? {
                    break;
                }
            }
        }
    }
}
