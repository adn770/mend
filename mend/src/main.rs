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
use std::path::PathBuf;
use std::time::Duration;

use crossterm::event;
use mend_core::config::{Config, config_path};
use mend_core::git::{GitRunner, discover_repository, list_changes, resolve_base};
use mend_core::review::{ReviewModel, ReviewSides};
use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;

use app::Ending;
use app::loader::GitLoader;
use app::shutdown::{SharedSession, end_shared, set_cursor_shape};
use app::startup::{env_from, look, review_entries, side_request};
use app::state::{App, Look, Setup, SideNames};
use app::terminal::CrosstermTerminal;
use cli::{Exit, Mode, Parsed, StartUp, check_startup};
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
    model: ReviewModel,
    loader: GitLoader,
    sides: SideNames,
    right: RightSide,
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
    let mut config = cli::load_configuration(options, &default_path)?;
    config.keymap = cli::effective_keymap(options, &config);
    let config_path = options.config.clone().unwrap_or(default_path);
    // Unknown theme names are configuration errors, found before the terminal is asked anything.
    check_themes(&config, &config_path).map_err(|error| Exit::usage(&error.to_string()))?;

    let Mode::Review {
        left,
        right,
        untracked,
        paths,
    } = &options.mode
    else {
        // The `--no-index` review is S059's.
        return Err(Exit::runtime("--no-index is not supported yet"));
    };
    let runtime = |error: &dyn std::fmt::Display| Exit::runtime(&error.to_string());
    let cwd = std::env::current_dir().map_err(|e| runtime(&e))?;
    let root = discover_repository(&cwd).map_err(|e| runtime(&e))?;
    // Paths on the command line are relative to the current directory, as for `git diff`.
    let runner = GitRunner::new(&cwd);
    let request = side_request(left, *right);
    let base = resolve_base(&runner, request.base, request.merge_base).map_err(|e| runtime(&e))?;
    let staged = request.staged;
    let list = list_changes(&runner, &base.id, staged, paths).map_err(|e| runtime(&e))?;
    let (entries, state) = review_entries(list, *untracked, false);
    if let Some(exit) = check_startup(StartUp {
        options: Ok(()),
        config: Ok(()),
        review: Ok(state),
        stdin_is_terminal: io::stdin().is_terminal(),
        stdout_is_terminal: io::stdout().is_terminal(),
    }) {
        return Err(exit);
    }

    let mut model = ReviewModel::new();
    model.refresh(&entries, &[], &[], &[]);
    let sides = SideNames::new(&base.title, staged);
    let loader = GitLoader::for_review(
        entries,
        GitRunner::new(&root),
        ReviewSides {
            root: root.clone(),
            base: base.id,
            staged,
        },
    )
    .map_err(|e| runtime(&e))?;
    Ok(Prepared {
        config,
        config_path,
        env,
        model,
        loader,
        sides,
        right: RightSide { staged, root },
    })
}

/// Opens the terminal, runs the event loop and puts the terminal back; gives the exit code.
fn show(prepared: Prepared) -> i32 {
    let Prepared {
        config,
        config_path,
        env,
        model,
        loader,
        sides,
        right,
    } = prepared;
    // The recovery copies come with S052; until then there is nothing to write.
    let (capabilities, session) = match app::start_terminal(&config, &env, Box::new(|| {})) {
        Ok(started) => started,
        Err(error) => return report(&Exit::runtime(&error.to_string())),
    };
    let outcome = look(&config, &config_path, &env, &capabilities, sides)
        .map_err(|error| Exit::usage(&error.to_string()))
        .and_then(|look| {
            run_loop(&config, model, loader, look, right, &session)
                .map_err(|e| Exit::runtime(&e.to_string()))
        });
    // The session is locked only here, after the loop has ended (S045).
    end_shared(&session, Ending::Normal);
    match outcome {
        Ok(code) => code,
        Err(exit) => report(&exit),
    }
}

/// The event loop: takes arrived contents, draws, and hands every terminal event to the
/// application until it has an exit code. The `right` side says whether both panes are read-only
/// (D006) and where files are checked and saved (S051). After each drawing the cursor gets its
/// shape through the `session`'s terminal commands (S047 AC17).
fn run_loop(
    config: &Config,
    model: ReviewModel,
    loader: GitLoader,
    look: Look,
    right: RightSide,
    session: &SharedSession<CrosstermTerminal<io::Stdout>>,
) -> io::Result<i32> {
    let mut terminal = Terminal::new(CrosstermBackend::new(io::stdout()))?;
    let size = terminal.size()?;
    let mut app = App::new(Setup {
        config: config.clone(),
        model,
        loader: Box::new(loader),
        size: (size.width, size.height),
        look,
    });
    app.set_staged(right.staged);
    app.set_root(right.root);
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
