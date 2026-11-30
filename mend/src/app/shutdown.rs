//! Shutting down: ending the shared session from the signal thread and the panic hook (S045;
//! D044, D063, D065). The session lives behind a mutex shared by the main thread, the signal
//! thread and the panic hook; whichever ends it first restores the terminal, the others find it
//! already ended.
//!
//! The contract for the event loop (S046): the main thread locks the session only through
//! [`end_shared`] and, for the cursor shape after drawing, [`set_cursor_shape`], never across
//! event handling, so a panic on it finds the session free or being ended by another thread that
//! finishes in bounded time; a worker thread's panic is propagated to the main thread, which ends
//! the session (see [`end_on_panic`]).

use std::cell::Cell;
use std::io;
use std::panic;
use std::sync::{Arc, Mutex, TryLockError};
use std::thread::{self, JoinHandle, ThreadId};
use std::time::{Duration, Instant};

use signal_hook::iterator::Signals;

use super::{CursorShape, Ending, SIGHUP, SIGINT, SIGTERM, Session, TerminalOps};

/// The session as the main thread, the signal thread and the panic hook share it.
pub type SharedSession<T> = Arc<Mutex<Session<T>>>;

/// The only signals mend handles (D044, D065): SIGTSTP keeps its default, as suspending is not
/// supported.
pub const HANDLED_SIGNALS: [i32; 3] = [SIGHUP, SIGTERM, SIGINT];

/// The longest a panic on the main thread waits for another thread that is ending the session.
pub const PANIC_WAIT: Duration = Duration::from_secs(2);

thread_local! {
    /// Set while this thread is ending the session in [`end_shared`]: a panic then (from the
    /// recovery hook) must not wait for the lock this thread holds.
    static ENDING: Cell<bool> = const { Cell::new(false) };
}

/// Ends the shared session, waiting for the lock; a session poisoned by a panic is still ended.
/// Returns the exit code of the first ending.
pub fn end_shared<T: TerminalOps>(shared: &Mutex<Session<T>>, ending: Ending) -> i32 {
    // A poisoned session still holds the modes to undo; `finish` itself keeps it consistent.
    let mut session = shared
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let _ending = EndingFlag::set();
    session.finish(ending)
}

/// Holds [`ENDING`] set for its lifetime, clearing it even if `finish` unwinds.
struct EndingFlag;

impl EndingFlag {
    fn set() -> Self {
        ENDING.with(|flag| flag.set(true));
        EndingFlag
    }
}

impl Drop for EndingFlag {
    fn drop(&mut self) {
        ENDING.with(|flag| flag.set(false));
    }
}

/// Gives the shared session's terminal cursor `shape`, holding the lock only for that (S047
/// AC17); a poisoned session is still reached, as in [`end_shared`].
pub fn set_cursor_shape<T: TerminalOps>(
    shared: &Mutex<Session<T>>,
    shape: CursorShape,
) -> io::Result<()> {
    let mut session = shared
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    session.set_cursor_shape(shape)
}

/// Handles the signals as they arrive: the first one mend handles ends the session and `exit` is
/// called with its code; signals mend does not handle are ignored.
pub fn run_signal_loop<T: TerminalOps>(
    signals: impl IntoIterator<Item = i32>,
    shared: &Mutex<Session<T>>,
    exit: impl FnOnce(i32),
) {
    if let Some(ending) = signals.into_iter().find_map(super::ending_for_signal) {
        exit(end_shared(shared, ending));
    }
}

/// Starts the thread that receives [`HANDLED_SIGNALS`], ends the session and exits the process
/// with the signal's code (D065).
pub fn install_signal_thread<T: TerminalOps + Send + 'static>(
    shared: SharedSession<T>,
) -> io::Result<JoinHandle<()>> {
    let mut signals = Signals::new(HANDLED_SIGNALS)?;
    thread::Builder::new()
        .name("mend-signals".to_string())
        .spawn(move || {
            run_signal_loop(signals.forever(), &shared, |code| std::process::exit(code));
        })
}

/// The panic hook's body: on the `main` thread it ends the session with [`Ending::Panic`], then
/// runs `previous` (the hook that was in place before), so the panic message prints on a restored
/// terminal and the main thread's unwinding ends the process with 101 (D063).
///
/// A panic on another thread only runs `previous`: the main thread goes on and ends the session
/// when the panic reaches it (S046 propagates worker panics), and a panic that is caught leaves
/// the session running.
///
/// When the session is locked, either this thread is ending it (the recovery hook panicked), and
/// its own `finish` restores the terminal after the hook, or another thread (the signal thread)
/// is ending it, and the panic waits while `keep_waiting` says so, so the process does not exit
/// before the recovery copies and the restore are done.
pub fn end_on_panic<T: TerminalOps>(
    shared: &Mutex<Session<T>>,
    main: ThreadId,
    mut keep_waiting: impl FnMut() -> bool,
    previous: impl FnOnce(),
) {
    if thread::current().id() == main {
        loop {
            match shared.try_lock() {
                Ok(mut session) => {
                    session.finish(Ending::Panic);
                    break;
                }
                Err(TryLockError::Poisoned(poisoned)) => {
                    poisoned.into_inner().finish(Ending::Panic);
                    break;
                }
                Err(TryLockError::WouldBlock) => {
                    if ENDING.with(Cell::get) || !keep_waiting() {
                        break;
                    }
                }
            }
        }
    }
    previous();
}

/// Installs [`end_on_panic`] as the process's panic hook, chaining the hook in place before it.
/// Must be called on the main thread, which it records as the one whose panic ends the session;
/// that panic waits at most [`PANIC_WAIT`] for another thread ending the session. The panic
/// itself still ends the process with 101, as std does for a panic of the main thread (D063).
pub fn install_panic_hook<T: TerminalOps + Send + 'static>(shared: SharedSession<T>) {
    let main = thread::current().id();
    let previous = panic::take_hook();
    panic::set_hook(Box::new(move |info| {
        let deadline = Instant::now() + PANIC_WAIT;
        let keep_waiting = || {
            if Instant::now() >= deadline {
                return false;
            }
            thread::sleep(Duration::from_millis(5));
            true
        };
        end_on_panic(&shared, main, keep_waiting, || previous(info))
    }));
}

#[cfg(test)]
mod tests {
    use std::sync::MutexGuard;

    use signal_hook::consts::{SIGQUIT, SIGTSTP, SIGWINCH};

    use super::super::{Capabilities, Command, CursorShape};
    use super::*;

    #[derive(Debug, PartialEq, Eq, Clone, Copy)]
    enum Step {
        Cmd(Command),
        Recovery,
        Previous,
        Waited,
        Exit(i32),
    }

    type Log = Arc<Mutex<Vec<Step>>>;

    fn lock(log: &Log) -> MutexGuard<'_, Vec<Step>> {
        log.lock().unwrap_or_else(|e| e.into_inner())
    }

    struct FakeTerminal(Log);

    impl TerminalOps for FakeTerminal {
        fn apply(&mut self, command: Command) -> io::Result<()> {
            lock(&self.0).push(Step::Cmd(command));
            Ok(())
        }
    }

    fn shared() -> (SharedSession<FakeTerminal>, Log) {
        let log: Log = Arc::default();
        let hook_log = Arc::clone(&log);
        let session = Session::start(
            FakeTerminal(Arc::clone(&log)),
            &Capabilities::default(),
            false,
            Box::new(move || lock(&hook_log).push(Step::Recovery)),
        )
        .expect("the fake accepts");
        lock(&log).clear();
        (Arc::new(Mutex::new(session)), log)
    }

    const RESTORE: [Step; 4] = [
        Step::Cmd(Command::DisableBracketedPaste),
        Step::Cmd(Command::LeaveAlternateScreen),
        Step::Cmd(Command::DisableRawMode),
        Step::Cmd(Command::ShowCursor),
    ];

    fn poison(shared: &SharedSession<FakeTerminal>) {
        let clone = Arc::clone(shared);
        let _ = std::thread::spawn(move || {
            let _guard = clone.lock();
            panic!("poisons the session on purpose");
        })
        .join();
        assert!(shared.is_poisoned());
    }

    // AC5 (D044, D065): the installed signals.

    #[test]
    fn ac5_handled_signals_are_hup_term_and_int_only() {
        let mut handled = HANDLED_SIGNALS.to_vec();
        handled.sort_unstable();
        let mut expected = vec![SIGHUP, SIGINT, SIGTERM];
        expected.sort_unstable();
        assert_eq!(handled, expected);
        assert!(!HANDLED_SIGNALS.contains(&SIGTSTP));
    }

    // AC3, AC4, AC10, AC11 (D044, D063, D065): the signal thread's handling.

    #[test]
    fn ac4_ac10_signal_loop_recovers_restores_and_exits_with_the_code() {
        for (signal, code, recovers) in [
            (SIGHUP, 129, true),
            (SIGTERM, 143, true),
            (SIGINT, 130, false),
        ] {
            let (shared, log) = shared();
            let exit_log = Arc::clone(&log);
            run_signal_loop([signal], &shared, |c| lock(&exit_log).push(Step::Exit(c)));
            let mut expected = Vec::new();
            if recovers {
                expected.push(Step::Recovery);
            }
            expected.extend(RESTORE);
            expected.push(Step::Exit(code));
            assert_eq!(*lock(&log), expected, "signal {signal}");
        }
    }

    #[test]
    fn ac5_signal_loop_ignores_signals_it_does_not_handle() {
        let (shared, log) = shared();
        let exit_log = Arc::clone(&log);
        run_signal_loop([SIGTSTP, SIGWINCH, SIGQUIT], &shared, |c| {
            lock(&exit_log).push(Step::Exit(c))
        });
        assert!(lock(&log).is_empty());
    }

    #[test]
    fn ac3_signal_after_a_normal_exit_restores_nothing_again() {
        let (shared, log) = shared();
        assert_eq!(end_shared(&shared, Ending::Normal), 0);
        lock(&log).clear();
        let exit_log = Arc::clone(&log);
        run_signal_loop([SIGTERM], &shared, |c| lock(&exit_log).push(Step::Exit(c)));
        assert_eq!(*lock(&log), [Step::Exit(0)]);
    }

    #[test]
    fn ac3_signal_ends_a_poisoned_session() {
        let (shared, log) = shared();
        poison(&shared);
        let exit_log = Arc::clone(&log);
        run_signal_loop([SIGHUP], &shared, |c| lock(&exit_log).push(Step::Exit(c)));
        let mut expected = vec![Step::Recovery];
        expected.extend(RESTORE);
        expected.push(Step::Exit(129));
        assert_eq!(*lock(&log), expected);
    }

    // AC17 of S047 (D063): the user's cursor shape is put back after a signal or a panic.

    fn with_bar() -> (SharedSession<FakeTerminal>, Log) {
        let (shared, log) = shared();
        set_cursor_shape(&shared, CursorShape::Bar).expect("the fake accepts");
        assert_eq!(*lock(&log), [Step::Cmd(Command::BarCursor)]);
        lock(&log).clear();
        (shared, log)
    }

    #[test]
    fn ac17_a_signal_puts_the_user_shape_back() {
        for signal in [SIGHUP, SIGTERM, SIGINT] {
            let (shared, log) = with_bar();
            run_signal_loop([signal], &shared, |_| {});
            let restored: Vec<Step> = lock(&log)
                .iter()
                .copied()
                .filter(|step| *step != Step::Recovery)
                .collect();
            let mut expected = vec![Step::Cmd(Command::UserCursorShape)];
            expected.extend(RESTORE);
            assert_eq!(restored, expected, "signal {signal}");
        }
    }

    #[test]
    fn ac17_a_panic_puts_the_user_shape_back() {
        let (shared, log) = with_bar();
        end_on_panic(&shared, thread::current().id(), || false, || {});
        let mut expected = vec![Step::Recovery, Step::Cmd(Command::UserCursorShape)];
        expected.extend(RESTORE);
        assert_eq!(*lock(&log), expected);
    }

    #[test]
    fn ac17_the_shape_reaches_a_poisoned_session() {
        let (shared, log) = shared();
        poison(&shared);
        set_cursor_shape(&shared, CursorShape::Bar).expect("the fake accepts");
        assert_eq!(*lock(&log), [Step::Cmd(Command::BarCursor)]);
    }

    // AC3, AC4, AC11 (D044, D063): the panic hook.

    /// The hook as it runs on the main thread (the calling one), recording each wait for a
    /// locked session and giving up at once.
    fn handler(shared: &SharedSession<FakeTerminal>, log: &Log) -> impl Fn(&str) {
        let shared = Arc::clone(shared);
        let log = Arc::clone(log);
        move |_message: &str| {
            end_on_panic(
                &shared,
                thread::current().id(),
                || {
                    lock(&log).push(Step::Waited);
                    false
                },
                || lock(&log).push(Step::Previous),
            )
        }
    }

    fn other_thread_id() -> ThreadId {
        thread::spawn(|| thread::current().id())
            .join()
            .expect("the thread returns its id")
    }

    #[test]
    fn ac4_ac11_panic_hook_recovers_restores_then_runs_the_previous_hook() {
        let (shared, log) = shared();
        handler(&shared, &log)("boom");
        let mut expected = vec![Step::Recovery];
        expected.extend(RESTORE);
        expected.push(Step::Previous);
        assert_eq!(*lock(&log), expected);
    }

    #[test]
    fn ac3_panic_hook_after_a_signal_only_runs_the_previous_hook() {
        let (shared, log) = shared();
        end_shared(&shared, Ending::Sigterm);
        lock(&log).clear();
        handler(&shared, &log)("boom");
        assert_eq!(*lock(&log), [Step::Previous]);
    }

    #[test]
    fn ac3_panic_hook_gives_up_on_a_session_locked_past_the_wait() {
        let (shared, log) = shared();
        let hook = handler(&shared, &log);
        let guard = shared.lock().expect("not poisoned");
        hook("boom while another holder keeps the session");
        drop(guard);
        assert_eq!(*lock(&log), [Step::Waited, Step::Previous]);
    }

    #[test]
    fn ac3_panic_off_the_main_thread_leaves_the_session_to_the_main_thread() {
        // A worker's panic is the main thread's to handle (S046 propagates it); ending the
        // session here would leave mend running without a screen.
        let (shared, log) = shared();
        let previous_log = Arc::clone(&log);
        end_on_panic(
            &shared,
            other_thread_id(),
            || true,
            || lock(&previous_log).push(Step::Previous),
        );
        assert_eq!(*lock(&log), [Step::Previous]);
        lock(&log).clear();
        assert_eq!(end_shared(&shared, Ending::Normal), 0);
        assert_eq!(*lock(&log), RESTORE);
    }

    #[test]
    fn ac3_ac11_main_thread_panic_waits_for_the_signal_thread_to_finish() {
        // The signal thread is writing the recovery copies when the main thread panics: the
        // panic must not end the process before the copies and the restore are done.
        let log: Log = Arc::default();
        let (entered_tx, entered_rx) = std::sync::mpsc::channel();
        let (release_tx, release_rx) = std::sync::mpsc::channel::<()>();
        let hook_log = Arc::clone(&log);
        let session = Session::start(
            FakeTerminal(Arc::clone(&log)),
            &Capabilities::default(),
            false,
            Box::new(move || {
                let _ = entered_tx.send(());
                let _ = release_rx.recv();
                lock(&hook_log).push(Step::Recovery);
            }),
        )
        .expect("the fake accepts");
        lock(&log).clear();
        let shared = Arc::new(Mutex::new(session));
        let signal_shared = Arc::clone(&shared);
        let signal_thread = thread::spawn(move || end_shared(&signal_shared, Ending::Sigterm));
        entered_rx
            .recv()
            .expect("the signal thread is ending the session");
        let previous_log = Arc::clone(&log);
        let mut release = Some(release_tx);
        end_on_panic(
            &shared,
            thread::current().id(),
            move || {
                drop(release.take());
                thread::yield_now();
                true
            },
            || lock(&previous_log).push(Step::Previous),
        );
        assert_eq!(signal_thread.join().expect("no panic"), 143);
        let mut expected = vec![Step::Recovery];
        expected.extend(RESTORE);
        expected.push(Step::Previous);
        assert_eq!(*lock(&log), expected);
    }

    #[test]
    fn ac3_panic_hook_ends_a_poisoned_session() {
        let (shared, log) = shared();
        poison(&shared);
        handler(&shared, &log)("boom");
        let mut expected = vec![Step::Recovery];
        expected.extend(RESTORE);
        expected.push(Step::Previous);
        assert_eq!(*lock(&log), expected);
    }

    #[test]
    fn ac3_signal_with_a_panicking_recovery_hook_still_restores() {
        // The recovery hook panics on the thread that holds the session; the panic hook (called
        // here as the hook would be, with this thread as the main one) must not wait for
        // itself, and the restore still follows.
        let log: Log = Arc::default();
        let slot: Arc<Mutex<Option<SharedSession<FakeTerminal>>>> = Arc::default();
        let hook_slot = Arc::clone(&slot);
        let hook_log = Arc::clone(&log);
        let session = Session::start(
            FakeTerminal(Arc::clone(&log)),
            &Capabilities::default(),
            false,
            Box::new(move || {
                let shared = hook_slot.lock().ok().and_then(|s| s.clone());
                if let Some(shared) = shared {
                    let wait_log = Arc::clone(&hook_log);
                    end_on_panic(
                        &shared,
                        thread::current().id(),
                        move || {
                            lock(&wait_log).push(Step::Waited);
                            false
                        },
                        || lock(&hook_log).push(Step::Previous),
                    );
                }
                panic!("the recovery hook fails");
            }),
        )
        .expect("the fake accepts");
        lock(&log).clear();
        let shared = Arc::new(Mutex::new(session));
        *slot.lock().expect("not poisoned") = Some(Arc::clone(&shared));
        let exit_log = Arc::clone(&log);
        run_signal_loop([SIGTERM], &shared, |c| lock(&exit_log).push(Step::Exit(c)));
        let mut expected = vec![Step::Previous];
        expected.extend(RESTORE);
        expected.push(Step::Exit(143));
        assert_eq!(*lock(&log), expected);
    }

    #[test]
    fn ac3_the_real_terminal_session_can_be_shared_with_the_signal_thread() {
        fn shareable<S: Send + Sync + 'static>() {}
        shareable::<SharedSession<crate::app::terminal::CrosstermTerminal<io::Stdout>>>();
    }

    #[test]
    fn ac3_normal_exit_through_the_shared_session_restores_once() {
        let (shared, log) = shared();
        assert_eq!(end_shared(&shared, Ending::Normal), 0);
        assert_eq!(end_shared(&shared, Ending::Sigint), 0);
        assert_eq!(*lock(&log), RESTORE);
    }
}
