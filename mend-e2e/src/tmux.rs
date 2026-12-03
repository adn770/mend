//! A real tmux between the harness and mend (S077, D074): its command line, its private
//! server and the end of that server with the run.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

/// The configuration file holding the README's settings for tmux (D074).
fn readme_conf() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tmux/readme.conf")
}

/// The tmux server of one run, on a socket inside the run's folder.
pub(crate) struct Tmux {
    command: String,
    socket: PathBuf,
    /// The server's process id, once it is known.
    server: Option<u32>,
}

impl Tmux {
    /// The tmux of a run whose folder is `root`. The socket's name is short: a unix socket's
    /// path is limited to about 104 bytes, and the run's folder already takes most of them.
    pub(crate) fn new(command: &str, root: &Path) -> Tmux {
        Tmux {
            command: command.to_string(),
            socket: root.join("t"),
            server: None,
        }
    }

    /// The socket the server listens on.
    pub(crate) fn socket(&self) -> &Path {
        &self.socket
    }

    /// The program and arguments that start a session running `program` with `args`, its
    /// standard error sent to `stderr` as in a plain run. `-f` makes tmux read the README's
    /// settings and no other configuration; `-u` tells it the terminal takes UTF-8, as the
    /// locale of the owner's terminal does, since the run's environment names no locale.
    pub(crate) fn command_line(
        &self,
        program: &Path,
        args: &[String],
        stderr: &Path,
    ) -> (PathBuf, Vec<String>) {
        let path_of = |p: &Path| p.to_string_lossy().into_owned();
        let mut line = vec![
            "-u".to_string(),
            "-S".to_string(),
            path_of(&self.socket),
            "-f".to_string(),
            path_of(&readme_conf()),
            "new-session".to_string(),
            "--".to_string(),
            "/bin/sh".to_string(),
            "-c".to_string(),
            "exec \"$@\" 2>\"$0\"".to_string(),
            path_of(stderr),
            path_of(program),
        ];
        line.extend(args.iter().cloned());
        (PathBuf::from(&self.command), line)
    }

    /// Runs a tmux command on the run's server and gives its standard output when it succeeds.
    fn run(&self, args: &[&str]) -> Option<String> {
        let output = Command::new(&self.command)
            .arg("-S")
            .arg(&self.socket)
            .args(args)
            .output()
            .ok()?;
        output
            .status
            .success()
            .then(|| String::from_utf8_lossy(&output.stdout).trim().to_string())
    }

    /// Asks the server for its process id, so that the end of the run can wait for it.
    pub(crate) fn find_server(&mut self) {
        self.server = self
            .run(&["display-message", "-p", "#{pid}"])
            .and_then(|pid| pid.parse().ok());
    }

    /// Ends the server, which ends mend and the client, and waits up to `timeout` for the
    /// server's process to be gone.
    pub(crate) fn end(&self, timeout: Duration) {
        // `kill-server` can return before the server has gone (on Linux), so a server never
        // looked up (a start that timed out before its first screen) is looked up now; a start
        // waits the whole timeout before failing, so its server has made its socket by then.
        let server = self.server.or_else(|| {
            self.run(&["display-message", "-p", "#{pid}"])
                .and_then(|pid| pid.parse().ok())
        });
        let _ = self.run(&["kill-server"]);
        let Some(pid) = server else {
            return;
        };
        // The server runs as a daemon, not as a child of the harness: nothing signals its end,
        // so its process is looked for until it is gone.
        let deadline = Instant::now() + timeout;
        while alive(pid) && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

/// Whether the process `pid` exists, by `kill -0`: no story names a crate (`libc`, `nix`) that
/// would ask the system directly.
pub(crate) fn alive(pid: u32) -> bool {
    Command::new("kill")
        .args(["-0", &pid.to_string()])
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}
