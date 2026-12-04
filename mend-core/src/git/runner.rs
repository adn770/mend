//! Running one git command: global options, environment, standard input closed or given,
//! captured output and the cancellation timeout (D034). The process handling, with its one
//! `unsafe` call, is kept in this module.

use std::ffi::OsStr;
use std::io::{self, Read, Write};
use std::path::PathBuf;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, SyncSender};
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

    /// Like [`GitRunner::run`], with `input` given to git on its standard input, which is
    /// closed once written; for the commands that read their arguments from it (D064).
    pub(super) fn run_with_input<I, S>(&self, args: I, input: Vec<u8>) -> Result<Vec<u8>, GitError>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        let mut child = self.spawn(args, &[], Stdio::piped())?;
        if let Some(mut stdin) = child.stdin.take() {
            // Written on its own thread so git never blocks on a full output pipe meanwhile. A
            // write error means git stopped reading, which its exit status reports.
            thread::spawn(move || {
                let _ = stdin.write_all(&input);
            });
        }
        self.output(child)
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
        let child = self.spawn(args, vars, Stdio::null())?;
        self.output(child)
    }

    /// Waits for `child` within the timeout and gives its standard output, or its failure.
    fn output(&self, child: Child) -> Result<Vec<u8>, GitError> {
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

    /// Starts `git --no-optional-locks --no-pager <args>` as [`GitRunner::run`] does, with its
    /// standard output read as it comes instead of all at once (D076).
    pub(super) fn stream<I, S>(&self, args: I, stop: Arc<AtomicBool>) -> Result<GitStream, GitError>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        // Held by `Running` from the start, so git is killed on any early exit from here on.
        let mut running = Running::new(self.spawn(args, &[], Stdio::null())?);
        let stdout = running.child.stdout.take();
        let stderr = Pipe::drain(running.child.stderr.take());
        // The reader stays at most one chunk ahead, so between reads git waits on its full
        // pipe instead of the walk holding all its output (D076).
        let (sender, chunks) = mpsc::sync_channel(1);
        if let Some(stdout) = stdout {
            thread::spawn(move || forward(stdout, &sender));
        }
        Ok(GitStream {
            running,
            chunks,
            stderr,
            timeout: self.timeout,
            stop,
        })
    }

    /// Starts git with D034's options and environment, its output pipes captured and its
    /// standard input from `stdin`.
    fn spawn<I, S>(&self, args: I, vars: &[(&str, &str)], stdin: Stdio) -> Result<Child, GitError>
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
            .stdin(stdin)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        // Its own process group, so cancelling kills the helpers git starts as well.
        #[cfg(unix)]
        std::os::unix::process::CommandExt::process_group(&mut command, 0);
        match command.spawn() {
            Ok(child) => Ok(child),
            // A missing working directory also reports `NotFound`; only blame git when the
            // directory is there.
            Err(err) if err.kind() == io::ErrorKind::NotFound && self.dir.is_dir() => {
                Err(GitError::GitNotFound)
            }
            Err(err) => Err(GitError::Io(err)),
        }
    }
}

/// How many bytes of git's output one chunk of a stream holds at most.
const CHUNK_SIZE: usize = 64 * 1024;

/// Sends what `reader` gives, chunk by chunk, until its end, a read error or the stream being
/// dropped; the channel closing tells the end.
fn forward(mut reader: impl Read, sender: &SyncSender<io::Result<Vec<u8>>>) {
    let mut buf = vec![0; CHUNK_SIZE];
    loop {
        let chunk = match reader.read(&mut buf) {
            Ok(0) => return,
            Ok(n) => Ok(buf.get(..n).unwrap_or_default().to_vec()),
            Err(err) if err.kind() == io::ErrorKind::Interrupted => continue,
            Err(err) => Err(err),
        };
        let failed = chunk.is_err();
        if sender.send(chunk).is_err() || failed {
            return;
        }
    }
}

/// A running git command whose standard output is read chunk by chunk. Its standard error is
/// drained all along, so git never blocks on it. Dropping it before [`GitStream::finish`] kills
/// git's process group and reaps it.
#[derive(Debug)]
pub(super) struct GitStream {
    running: Running,
    chunks: Receiver<io::Result<Vec<u8>>>,
    stderr: Pipe,
    timeout: Duration,
    /// Set from another thread to end the read under way (D076).
    stop: Arc<AtomicBool>,
}

/// How often a read waiting for git's output checks whether it was stopped.
const STOP_POLL: Duration = Duration::from_millis(20);

impl GitStream {
    /// The next chunk of git's standard output, or `None` at its end. Fails as a timed-out
    /// command (D034) when git sends nothing for the runner's timeout; only the time spent in
    /// this call counts. Fails as stopped once the stream's stop is set.
    pub(super) fn read(&mut self) -> Result<Option<Vec<u8>>, GitError> {
        let deadline = Instant::now() + self.timeout;
        loop {
            if self.stop.load(Ordering::SeqCst) {
                return Err(GitError::Stopped);
            }
            let wait = STOP_POLL.min(deadline.saturating_duration_since(Instant::now()));
            match self.chunks.recv_timeout(wait) {
                Ok(Ok(chunk)) => return Ok(Some(chunk)),
                Ok(Err(err)) => return Err(GitError::Io(err)),
                Err(RecvTimeoutError::Disconnected) => return Ok(None),
                Err(RecvTimeoutError::Timeout) if Instant::now() >= deadline => {
                    return Err(GitError::TimedOut);
                }
                Err(RecvTimeoutError::Timeout) => {}
            }
        }
    }

    /// Waits, within the timeout, for git to exit once its output has ended, and gives git's
    /// failure as [`GitRunner::run`] does.
    pub(super) fn finish(self) -> Result<(), GitError> {
        let GitStream {
            running,
            stderr,
            timeout,
            ..
        } = self;
        let (status, output) = running.wait(Pipe::none(), stderr, timeout)?;
        if status.success() {
            Ok(())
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
#[derive(Debug)]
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
        // Each pipe is drained on its own thread so a full pipe never blocks git.
        let stdout = Pipe::drain(self.child.stdout.take());
        let stderr = Pipe::drain(self.child.stderr.take());
        self.wait(stdout, stderr, timeout)
    }

    /// Waits until git has exited and the pipes being drained have reached their end, or
    /// `timeout` passes; returns the exit status and what the pipes held.
    fn wait(
        mut self,
        stdout: Pipe,
        stderr: Pipe,
        timeout: Duration,
    ) -> Result<(ExitStatus, Output), GitError> {
        let deadline = Instant::now() + timeout;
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
#[derive(Debug)]
struct Pipe(Option<JoinHandle<io::Result<Vec<u8>>>>);

impl Pipe {
    /// A pipe that was not captured; it reads as empty.
    fn none() -> Self {
        Pipe(None)
    }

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
