//! The pseudo-terminal a program runs in, the emulator that parses its output, and the threads
//! that keep both going (D072).

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::path::Path;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::Instant;

use alacritty_terminal::Term as Emulator;
use alacritty_terminal::event::{Event, EventListener};
use alacritty_terminal::term::Config as EmulatorConfig;
use alacritty_terminal::term::test::TermSize;
use alacritty_terminal::vte::ansi::{NamedColor, Processor, Rgb};
use portable_pty::{ChildKiller, CommandBuilder, MasterPty, PtySize, native_pty_system};

use crate::folders::Folders;
use crate::profile::Term;

/// Locks `mutex`, also after a panic elsewhere: the harness's state stays readable.
pub(crate) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// The events the emulator raises while it parses the program's output; handled after each
/// read.
#[derive(Clone, Default)]
pub(crate) struct Events(Arc<Mutex<Vec<Event>>>);

impl EventListener for Events {
    fn send_event(&self, event: Event) {
        lock(&self.0).push(event);
    }
}

/// What the reader thread and the test share: the emulator, the pseudo-terminal's input and
/// what went through both.
pub(crate) struct State {
    pub(crate) emulator: Emulator<Events>,
    parser: Processor,
    events: Events,
    /// Where bytes for the program wait for the writer thread, in order; `None` once the run
    /// ends, which ends that thread.
    outbox: Option<Sender<Outgoing>>,
    /// How many messages went into the outbox, and how many the writer thread has finished.
    queued: u64,
    pub(crate) written: u64,
    /// The test's input the writer thread could not write: its ticket and the error.
    pub(crate) failed_input: Option<(u64, String)>,
    /// The profile's answer to the background query.
    background: Option<Rgb>,
    pub(crate) sent: Vec<u8>,
    pub(crate) clipboard: Vec<String>,
    pub(crate) last_output: Instant,
    /// When the harness last finished writing to the program: the quiet counts from its answer,
    /// not from before.
    pub(crate) last_input: Instant,
    /// The program's side of the pseudo-terminal is closed and all its output read.
    pub(crate) eof: bool,
    pub(crate) exit_code: Option<i32>,
}

impl State {
    /// Queues `bytes` for the writer thread and gives their ticket: the writer has written them
    /// once `written` reaches it. Nothing is written under the state's lock, so the reader
    /// thread keeps draining the program's output while a large input goes in.
    pub(crate) fn enqueue(&mut self, bytes: Vec<u8>, input: bool) -> u64 {
        self.queued += 1;
        let ticket = self.queued;
        let message = Outgoing {
            ticket,
            bytes,
            input,
        };
        if self
            .outbox
            .as_ref()
            .is_none_or(|outbox| outbox.send(message).is_err())
        {
            self.written = ticket;
            if input {
                self.failed_input = Some((ticket, "the writer has stopped".to_string()));
            }
        }
        ticket
    }

    /// Whether bytes wait in the outbox.
    pub(crate) fn pending(&self) -> bool {
        self.written < self.queued
    }

    /// Ends the writer thread once it has written what waits.
    pub(crate) fn close_outbox(&mut self) {
        self.outbox = None;
    }

    /// Parses output of the program and answers the queries in it as the profile says (AC5).
    fn feed(&mut self, bytes: &[u8]) {
        self.parser.advance(&mut self.emulator, bytes);
        self.last_output = Instant::now();
        let events = std::mem::take(&mut *lock(&self.events.0));
        for event in events {
            match event {
                Event::PtyWrite(text) => {
                    self.enqueue(text.into_bytes(), false);
                }
                Event::ColorRequest(index, format) if index == NamedColor::Background as usize => {
                    if let Some(rgb) = self.background {
                        self.enqueue(format(rgb).into_bytes(), false);
                    }
                }
                Event::ClipboardStore(_, text) => self.clipboard.push(text),
                _ => {}
            }
        }
    }
}

/// Bytes for the program: a reply of the terminal, or the test's input.
pub(crate) struct Outgoing {
    ticket: u64,
    bytes: Vec<u8>,
    input: bool,
}

/// What [`Shared::watch`]'s step decides.
pub(crate) enum Watch<T> {
    /// Stop watching, with this result.
    Done(T),
    /// Look again on the next change, or at this time at the latest.
    Until(Instant),
}

pub(crate) struct Shared {
    pub(crate) state: Mutex<State>,
    /// Signalled on every output of the program, on its exit and at the end of its output.
    changed: Condvar,
}

impl Shared {
    pub(crate) fn update(&self, change: impl FnOnce(&mut State)) {
        change(&mut lock(&self.state));
        self.changed.notify_all();
    }

    /// Calls `step` with the state and the time until it is done, waiting in between for a
    /// change or the time it names: never sleeping for a fixed time.
    pub(crate) fn watch<T>(&self, mut step: impl FnMut(&State, Instant) -> Watch<T>) -> T {
        let mut state = lock(&self.state);
        loop {
            let now = Instant::now();
            match step(&state, now) {
                Watch::Done(result) => return result,
                Watch::Until(until) => {
                    state = self
                        .changed
                        .wait_timeout(state, until.saturating_duration_since(now))
                        .unwrap_or_else(std::sync::PoisonError::into_inner)
                        .0;
                }
            }
        }
    }
}

/// A program running in a pseudo-terminal, and the handles that reach it.
pub(crate) struct Session {
    pub(crate) shared: Arc<Shared>,
    pub(crate) master: Box<dyn MasterPty + Send>,
    pub(crate) killer: Box<dyn ChildKiller + Send + Sync>,
    pub(crate) pid: Option<u32>,
}

/// Starts `program` in a new pseudo-terminal of the profile's size, in `folders.repo`.
///
/// A pseudo-terminal joins standard output and standard error, so the program starts through
/// `sh`, which sends standard error to a file, and `env -i`, which gives it exactly `env`
/// (portable-pty adds `SHELL`); both `exec`, so the process is the program's own.
pub(crate) fn spawn(
    program: &Path,
    folders: &Folders,
    term: &Term,
    args: &[String],
    env: &BTreeMap<String, String>,
) -> Session {
    let (columns, rows) = term.dimensions();
    let size = PtySize {
        rows,
        cols: columns,
        pixel_width: 0,
        pixel_height: 0,
    };
    let fail = |what: &str, e: &dyn std::fmt::Display| -> ! { panic!("cannot {what}: {e}") };
    let pair = native_pty_system()
        .openpty(size)
        .unwrap_or_else(|e| fail("open a pseudo-terminal", &e));
    let mut command = CommandBuilder::new("/bin/sh");
    command.env_clear();
    command.cwd(&folders.repo);
    command.args(["-c", "exec \"$@\" 2>\"$0\""]);
    command.arg(&folders.stderr);
    command.args(["/usr/bin/env", "-i"]);
    command.args(env.iter().map(|(name, value)| format!("{name}={value}")));
    command.arg(program);
    command.args(args);
    let mut child = pair
        .slave
        .spawn_command(command)
        .unwrap_or_else(|e| fail("start mend", &e));
    // Only the program holds its side, so the end of its output follows its exit.
    drop(pair.slave);
    let reader = pair
        .master
        .try_clone_reader()
        .unwrap_or_else(|e| fail("read the pseudo-terminal", &e));
    let writer = pair
        .master
        .take_writer()
        .unwrap_or_else(|e| fail("write the pseudo-terminal", &e));

    let (outbox, mail) = channel();
    let events = Events::default();
    let config = EmulatorConfig {
        kitty_keyboard: term.kitty_keys(),
        ..EmulatorConfig::default()
    };
    let emulator = Emulator::new(
        config,
        &TermSize::new(usize::from(columns), usize::from(rows)),
        events.clone(),
    );
    let shared = Arc::new(Shared {
        state: Mutex::new(State {
            emulator,
            parser: Processor::new(),
            events,
            outbox: Some(outbox),
            queued: 0,
            written: 0,
            failed_input: None,
            background: term.background_answer().map(|(r, g, b)| Rgb { r, g, b }),
            sent: Vec::new(),
            clipboard: Vec::new(),
            last_output: Instant::now(),
            last_input: Instant::now(),
            eof: false,
            exit_code: None,
        }),
        changed: Condvar::new(),
    });

    let pid = child.process_id();
    let killer = child.clone_killer();
    let input = Arc::clone(&shared);
    std::thread::spawn(move || write_input(writer, mail, &input));
    let output = Arc::clone(&shared);
    std::thread::spawn(move || read_output(reader, &output));
    let exit = Arc::clone(&shared);
    std::thread::spawn(move || {
        // An error waiting counts as an exit, so that no wait hangs on it.
        let code = child
            .wait()
            .map_or(-1, |status| i32::try_from(status.exit_code()).unwrap_or(-1));
        exit.update(|state| state.exit_code = Some(code));
    });

    Session {
        shared,
        master: pair.master,
        killer,
        pid,
    }
}

/// Writes what the outbox holds, in order, until the outbox closes.
fn write_input(mut writer: Box<dyn Write + Send>, mail: Receiver<Outgoing>, shared: &Shared) {
    for message in mail {
        let written = writer
            .write_all(&message.bytes)
            .and_then(|()| writer.flush());
        shared.update(|state| {
            state.written = message.ticket;
            match written {
                Ok(()) => {
                    state.sent.extend_from_slice(&message.bytes);
                    state.last_input = Instant::now();
                }
                // A reply the program can no longer read is lost, as in a real terminal.
                Err(e) if message.input => {
                    state.failed_input = Some((message.ticket, e.to_string()))
                }
                Err(_) => {}
            }
        });
    }
}

/// Feeds the program's output to the emulator until its side of the pseudo-terminal closes.
fn read_output(mut reader: Box<dyn Read + Send>, shared: &Shared) {
    let mut buffer = vec![0; 1 << 16];
    loop {
        match reader.read(&mut buffer) {
            Ok(0) => break,
            Ok(n) => shared.update(|state| state.feed(&buffer[..n])),
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            // Linux reports the closed side as an error rather than an end of file.
            Err(_) => break,
        }
    }
    shared.update(|state| state.eof = true);
}
