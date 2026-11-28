//! Running one git command: global options, environment, closed standard input, captured output
//! and the cancellation timeout (D034). The process handling, with its one `unsafe` call, is
//! kept in this module.

use std::ffi::OsStr;
use std::io::{self, Read};
use std::path::PathBuf;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use super::GitError;

/// How long a git command may run before it is cancelled (D034).
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(10);

/// How often a running command is checked for having exited.
const POLL_INTERVAL: Duration = Duration::from_millis(5);

/// Runs git commands in one directory, with a cancellation timeout.
#[derive(Debug, Clone)]
pub struct GitRunner {
    dir: PathBuf,
    timeout: Duration,
}

impl GitRunner {
    /// A runner that runs commands in `dir`, with the default timeout.
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self {
            dir: dir.into(),
            timeout: DEFAULT_TIMEOUT,
        }
    }

    /// The same runner with another timeout (tests shorten it).
    pub fn with_timeout(self, timeout: Duration) -> Self {
        Self { timeout, ..self }
    }

    /// The same runner, with its timeout, running commands in `dir` instead.
    pub(super) fn in_dir(&self, dir: impl Into<PathBuf>) -> Self {
        Self {
            dir: dir.into(),
            timeout: self.timeout,
        }
    }

    /// Runs `git --no-optional-locks --no-pager <args>` and returns its raw standard output.
    pub fn run<I, S>(&self, args: I) -> Result<Vec<u8>, GitError>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        self.run_with_env(args, &[])
    }

    /// Like [`GitRunner::run`], with `vars` set in git's environment on top of the caller's.
    pub(super) fn run_with_env<I, S>(
        &self,
        args: I,
        vars: &[(&str, &str)],
    ) -> Result<Vec<u8>, GitError>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        // The caller's environment, locale included, is inherited untouched; only prompting
        // is switched off so git never waits for credentials behind mend's screen (D034).
        let mut command = Command::new("git");
        command
            .arg("--no-optional-locks")
            .arg("--no-pager")
            .args(args)
            .current_dir(&self.dir)
            .env("GIT_TERMINAL_PROMPT", "0")
            .envs(vars.iter().copied())
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        // Its own process group, so cancelling kills the helpers git starts as well.
        #[cfg(unix)]
        std::os::unix::process::CommandExt::process_group(&mut command, 0);
        let child = match command.spawn() {
            Ok(child) => child,
            // A missing working directory also reports `NotFound`; only blame git when the
            // directory is there.
            Err(err) if err.kind() == io::ErrorKind::NotFound && self.dir.is_dir() => {
                return Err(GitError::GitNotFound);
            }
            Err(err) => return Err(GitError::Io(err)),
        };
        let (status, output) = Running::new(child).finish(self.timeout)?;
        if status.success() {
            Ok(output.stdout)
        } else {
            Err(GitError::Failed {
                status,
                stderr: output.stderr,
            })
        }
    }
}

/// A started git process. Dropping it before it has been reaped kills its process group and
/// reaps it, so no return path leaves a process running or as a zombie.
struct Running {
    child: Child,
    status: Option<ExitStatus>,
}

impl Running {
    fn new(child: Child) -> Self {
        Self {
            child,
            status: None,
        }
    }

    /// Waits until git has exited and both pipes are drained, or `timeout` passes; returns
    /// the exit status, standard output and standard error.
    fn finish(mut self, timeout: Duration) -> Result<(ExitStatus, Output), GitError> {
        let deadline = Instant::now() + timeout;
        // Each pipe is drained on its own thread so a full pipe never blocks git.
        let stdout = Pipe::drain(self.child.stdout.take());
        let stderr = Pipe::drain(self.child.stderr.take());
        // Polls since git exited with a pipe still open.
        let mut open_after_exit = 0u32;
        loop {
            if self.status.is_none() {
                self.status = self.child.try_wait().map_err(GitError::Io)?;
            }
            if let Some(status) = self.status {
                if stdout.is_done() && stderr.is_done() {
                    let output = Output {
                        stdout: stdout.into_bytes()?,
                        stderr: stderr.into_bytes()?,
                    };
                    return Ok((status, output));
                }
                // Git is gone but something it started still holds a pipe open; that
                // process is not git's answer, so it is killed to let the pipes close. The
                // readers get one more poll first: a pipe seen open right after git exits may
                // only be a reader not yet scheduled, and then no member of git's group is
                // alive to keep its id from being reused.
                open_after_exit = open_after_exit.saturating_add(1);
                if open_after_exit == 2 {
                    kill_group(&mut self.child);
                }
            }
            if Instant::now() >= deadline {
                return Err(GitError::TimedOut);
            }
            thread::sleep(POLL_INTERVAL.min(deadline.saturating_duration_since(Instant::now())));
        }
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        if self.status.is_none() {
            kill_group(&mut self.child);
            let _ = self.child.wait();
        }
    }
}

/// What a finished git process wrote.
struct Output {
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

/// One of git's output pipes, read to its end on its own thread; `None` when the pipe was not
/// captured, which reads as empty.
struct Pipe(Option<JoinHandle<io::Result<Vec<u8>>>>);

impl Pipe {
    /// Starts reading `reader`, if there is one, to its end on a new thread.
    fn drain(reader: Option<impl Read + Send + 'static>) -> Self {
        Pipe(reader.map(|mut reader| {
            thread::spawn(move || {
                let mut buf = Vec::new();
                reader.read_to_end(&mut buf)?;
                Ok(buf)
            })
        }))
    }

    /// Whether the pipe has reached its end (every writer closed it) or was never captured.
    fn is_done(&self) -> bool {
        self.0.as_ref().is_none_or(JoinHandle::is_finished)
    }

    /// Everything read from the pipe, waiting for the reader if it is still running.
    fn into_bytes(self) -> Result<Vec<u8>, GitError> {
        let Some(handle) = self.0 else {
            return Ok(Vec::new());
        };
        handle
            .join()
            .unwrap_or_else(|_| Err(io::Error::other("pipe reader panicked")))
            .map_err(GitError::Io)
    }
}

/// Kills the process group `child` leads (git and every helper it started), falling back to
/// the child alone.
#[cfg(unix)]
fn kill_group(child: &mut Child) {
    unsafe extern "C" {
        fn kill(pid: i32, sig: i32) -> i32;
    }
    const SIGKILL: i32 = 9;
    if let Ok(pgid) = i32::try_from(child.id()) {
        // SAFETY: `kill` only sends a signal. The group id is git's pid, which cannot be reused
        // while git is unreaped or any member of its group is alive; after git has been reaped
        // this is only called while one of its pipes is still held open, by such a member.
        unsafe { kill(-pgid, SIGKILL) };
    }
    let _ = child.kill();
}

#[cfg(not(unix))]
fn kill_group(child: &mut Child) {
    let _ = child.kill();
}
