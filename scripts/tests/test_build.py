"""Tests of scripts/build.sh, one group per acceptance criterion of S093 (AC1 to AC7; D077).

Conventions these tests fix (the story leaves them to the script, so the script follows them):

- the test-only environment variables are `MEND_BUILD_MEND_URL` and `MEND_BUILD_EDTUI_URL` (the
  URLs of the two clones, standing in for GitHub) and `MEND_BUILD_OS_RELEASE` (the path of
  `/etc/os-release`); a missing file there means "no os-release", and the system is then told by
  `uname -s` (`Darwin` for macOS);
- the plan, the warnings and the PATH line go to standard output or error, either one: the tests
  read both; a warning is a line holding the word `warning`; a failure is one message, the first
  line of which begins `build.sh: `;
- the stand-ins for `cargo`, `rustc`, `cc` and `uname` (and a logging wrapper of the real `git`)
  are the only tools on `PATH` besides plain utilities, so a tool missing is a tool absent here.

Each run uses a temporary `HOME`; nothing touches the network.
"""

from __future__ import annotations

import fcntl
import json
import os
import pty
import re
import select
import shutil
import subprocess
import termios
import time
from dataclasses import dataclass
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parent.parent.parent
SCRIPT = ROOT / "scripts" / "build.sh"
BUILD_MD = ROOT / "BUILD.md"
REAL_GIT = shutil.which("git")

OPTIONS = {"--dir", "--bin-dir", "--no-refresh", "--no-install", "--yes", "--help"}
PACMAN = "pacman -S --needed base-devel git rustup"
APT = "apt install build-essential git curl"
XCODE = "xcode-select --install"
UTILITIES = (
    "awk basename cat chmod cmp cp cut date diff dirname env expr find grep head id install ln ls "
    "mkdir mktemp mv od printf pwd readlink realpath rm rmdir sed sleep sort stat tail tee test "
    "touch tr true false uniq wc xargs cksum"
).split()

SHELLS = ["sh"] + (["dash"] if shutil.which("dash") else [])


# ---- the rig ---------------------------------------------------------------------------------


@dataclass
class Result:
    returncode: int
    stdout: str
    stderr: str

    @property
    def text(self) -> str:
        return self.stdout + self.stderr

    def lines(self) -> list[str]:
        return self.text.splitlines()


def real_git(cwd: Path | None, *args: str) -> str:
    env = {
        "PATH": os.environ.get("PATH", ""),
        "GIT_CONFIG_GLOBAL": "/dev/null",
        "GIT_CONFIG_NOSYSTEM": "1",
        "GIT_AUTHOR_NAME": "t",
        "GIT_AUTHOR_EMAIL": "t@example.com",
        "GIT_COMMITTER_NAME": "t",
        "GIT_COMMITTER_EMAIL": "t@example.com",
    }
    p = subprocess.run(
        [REAL_GIT, *args], cwd=cwd, env=env, capture_output=True, text=True, check=False
    )
    assert p.returncode == 0, f"git {args}: {p.stderr}"
    return p.stdout.strip()


def tree(path: Path) -> dict[str, bytes | None]:
    """Every path below `path` (relative, `.git` and a top-level `target` excluded) with its bytes,
    `None` for folders."""
    out: dict[str, bytes | None] = {}
    if not path.exists():
        return out
    for p in sorted(path.rglob("*")):
        rel = p.relative_to(path)
        if ".git" in rel.parts or rel.parts[0] == "target":
            continue
        out[str(rel)] = None if p.is_dir() else p.read_bytes()
    return out


def warnings(text: str) -> list[str]:
    return [line for line in text.splitlines() if re.search(r"(?i)warning", line)]


class Rig:
    def __init__(self, root: Path, shell: str = "sh"):
        self.root = root
        self.shell = shutil.which(shell) or shell
        self.home = root / "home"
        self.work = root / "work"
        self.tools = root / "tools"
        self.up = root / "up"
        self.logs = root / "logs"
        self.tmp = root / "tmpdir"
        self.parent = root / "p"
        for d in (self.home, self.work, self.tools, self.up, self.logs, self.tmp):
            d.mkdir()
        self.git_log = self.logs / "git.log"
        self.cargo_log = self.logs / "cargo.log"
        self.os_release = root / "os-release"  # absent unless a test writes it
        self.mend_url = self.up / "mend.git"
        self.edtui_url = self.up / "edtui.git"
        self.install_utilities()
        self.stand_in("git", f'printf \'%s\\n\' "$*" >> "$MEND_TEST_GIT_LOG"\nexec {REAL_GIT} "$@"')
        self.stand_in("cc", "exit 0")
        self.stand_in("cargo", CARGO)
        self.stand_in(
            "uname",
            'case "$1" in -m) echo x86_64;; *) echo "${MEND_TEST_UNAME:-Linux}";; esac',
        )
        self.set_rustc("1.89.0")
        self.make_upstream()

    # -- tools

    def install_utilities(self) -> None:
        for name in UTILITIES + ["sh", "dash"]:
            found = shutil.which(name)
            if found and not (self.tools / name).exists():
                (self.tools / name).symlink_to(found)

    def stand_in(self, name: str, body: str) -> None:
        path = self.tools / name
        if path.exists() or path.is_symlink():
            path.unlink()
        path.write_text(f"#!/bin/sh\n{body}\n")
        path.chmod(0o755)

    def remove_tool(self, name: str) -> None:
        (self.tools / name).unlink()

    def set_rustc(self, version: str) -> None:
        self.stand_in(
            "rustc",
            f"""case "$*" in
*-v*|*--verbose*)
    echo "rustc {version} (abcdef012 2025-08-04)"
    echo "binary: rustc"
    echo "release: {version}"
    ;;
*) echo "rustc {version} (abcdef012 2025-08-04)" ;;
esac""",
        )

    # -- upstream

    def make_upstream(self) -> None:
        w = self.up / "w-mend"
        w.mkdir()
        real_git(w, "init", "-q", "-b", "main")
        (w / "README.md").write_text("mend upstream\n")
        (w / ".gitignore").write_text("target/\n")
        (w / "scripts").mkdir()
        shutil.copy(SCRIPT, w / "scripts" / "build.sh")
        real_git(w, "add", ".")
        real_git(w, "commit", "-q", "-m", "mend 1")
        real_git(self.up, "init", "-q", "--bare", "-b", "main", str(self.mend_url))
        real_git(w, "push", "-q", str(self.mend_url), "main")
        real_git(w, "remote", "add", "origin", str(self.mend_url))

        e = self.up / "w-edtui"
        e.mkdir()
        real_git(e, "init", "-q", "-b", "main")
        (e / "README.md").write_text("edtui upstream\n")
        real_git(e, "add", ".")
        real_git(e, "commit", "-q", "-m", "edtui 1")
        real_git(e, "switch", "-q", "-c", "mend")
        (e / "fork.txt").write_text("the fork\n")
        real_git(e, "add", ".")
        real_git(e, "commit", "-q", "-m", "edtui fork")
        real_git(self.up, "init", "-q", "--bare", "-b", "main", str(self.edtui_url))
        real_git(e, "push", "-q", str(self.edtui_url), "main", "mend")
        real_git(e, "remote", "add", "origin", str(self.edtui_url))

    def push_upstream(self, name: str, filename: str = "new.txt") -> str:
        """Commits a new file on the branch the script expects and pushes it; gives its sha."""
        w = self.up / f"w-{name}"
        (w / filename).write_text(f"new upstream {filename}\n")
        real_git(w, "add", filename)
        real_git(w, "commit", "-q", "-m", f"{name} upstream {filename}")
        branch = "main" if name == "mend" else "mend"
        real_git(w, "push", "-q", "origin", branch)
        return real_git(w, "rev-parse", "HEAD")

    def clone_both(self) -> None:
        self.parent.mkdir(exist_ok=True)
        real_git(None, "clone", "-q", "-b", "main", str(self.mend_url), str(self.parent / "mend"))
        real_git(None, "clone", "-q", "-b", "mend", str(self.edtui_url), str(self.parent / "edtui"))

    def clone(self, name: str) -> Path:
        return self.parent / name

    def upstream_head(self, name: str) -> str:
        bare = self.mend_url if name == "mend" else self.edtui_url
        return real_git(bare, "rev-parse", "main" if name == "mend" else "mend")

    # -- running

    def env(self, extra_path: tuple[Path, ...] = (), **more: str) -> dict[str, str]:
        env = {
            "HOME": str(self.home),
            "PATH": ":".join([str(self.tools), *map(str, extra_path)]),
            "LC_ALL": "C",
            "TMPDIR": str(self.tmp),
            "GIT_CONFIG_GLOBAL": "/dev/null",
            "GIT_CONFIG_NOSYSTEM": "1",
            "GIT_AUTHOR_NAME": "t",
            "GIT_AUTHOR_EMAIL": "t@example.com",
            "GIT_COMMITTER_NAME": "t",
            "GIT_COMMITTER_EMAIL": "t@example.com",
            "GIT_TERMINAL_PROMPT": "0",
            "MEND_BUILD_MEND_URL": str(self.mend_url),
            "MEND_BUILD_EDTUI_URL": str(self.edtui_url),
            "MEND_BUILD_OS_RELEASE": str(self.os_release),
            "MEND_TEST_GIT_LOG": str(self.git_log),
            "MEND_TEST_CARGO_LOG": str(self.cargo_log),
        }
        env.update(more)
        return env

    def run(
        self,
        *args: str,
        text: bool = False,
        script: Path | None = None,
        cwd: Path | None = None,
        extra_path: tuple[Path, ...] = (),
        timeout: int = 60,
        **env: str,
    ) -> Result:
        """Runs the script (by path, or as `sh -c "$(cat script)" -- args` with `text`)."""
        if text:
            cmd = [self.shell, "-c", SCRIPT.read_text(), "--", *args]
        else:
            cmd = [self.shell, str(script or SCRIPT), *args]
        p = subprocess.run(
            cmd,
            cwd=cwd or self.work,
            env=self.env(extra_path, **env),
            stdin=subprocess.DEVNULL,
            capture_output=True,
            text=True,
            timeout=timeout,
            preexec_fn=lambda: os.umask(0o077),
            check=False,
        )
        return Result(p.returncode, p.stdout, p.stderr)

    def go(self, *args: str, **kw) -> Result:
        """A run that installs into `home/bin`, which exists and is on PATH, without asking."""
        (self.home / "bin").mkdir(exist_ok=True)
        return self.run(
            "--dir", str(self.parent), "--yes", *args, extra_path=(self.home / "bin",), **kw
        )

    def cargo_builds(self) -> list[tuple[Path, list[str]]]:
        if not self.cargo_log.exists():
            return []
        out = []
        for line in self.cargo_log.read_text().splitlines():
            m = re.fullmatch(r"cwd=(.*) args=(build.*)", line)
            if m:
                out.append((Path(m.group(1)).resolve(), m.group(2).split()))
        return out

    def git_calls(self) -> list[list[str]]:
        if not self.git_log.exists():
            return []
        return [line.split() for line in self.git_log.read_text().splitlines()]

    def installed(self, bindir: Path) -> Path:
        return bindir / "mend"

    def snapshot_root(self) -> set[str]:
        """Every path of the rig except the logs and the temporary folder of the run."""
        return {
            str(p.relative_to(self.root))
            for p in self.root.rglob("*")
            if p.relative_to(self.root).parts[0] not in ("logs", "tmpdir")
        }


CARGO = """printf 'cwd=%s args=%s\\n' "$(pwd)" "$*" >> "$MEND_TEST_CARGO_LOG"
case "$1" in
--version|-V) echo "cargo 1.89.0 (abc 2025-01-01)" ;;
build)
    if [ -n "$MEND_TEST_CARGO_FAIL" ]; then
        echo "error: stand-in build failure" >&2
        exit 101
    fi
    mkdir -p target/release
    printf '#!/bin/sh\\necho mend stand-in\\n' > target/release/mend
    chmod 700 target/release/mend
    ;;
esac"""


@pytest.fixture(params=SHELLS)
def rig(tmp_path: Path, request) -> Rig:
    return Rig(tmp_path, request.param)


def git_state(repo: Path) -> dict:
    return {
        "branch": real_git(repo, "rev-parse", "--abbrev-ref", "HEAD"),
        "head": real_git(repo, "rev-parse", "HEAD"),
        "heads": real_git(repo, "for-each-ref", "refs/heads"),
        "status": real_git(repo, "status", "--porcelain"),
        "stash": real_git(repo, "stash", "list"),
        "files": tree(repo),
    }


def assert_built_and_installed(rig: Rig, bindir: Path) -> None:
    builds = rig.cargo_builds()
    assert len(builds) == 1, rig.cargo_log.read_text() if rig.cargo_log.exists() else "no cargo run"
    assert rig.installed(bindir).is_file(), f"nothing installed in {bindir}"


# ---- AC1: where, clone, build, install -------------------------------------------------------


def test_ac1_clones_both_into_dir_and_builds_and_installs(rig: Rig):
    p = rig.go()
    assert p.returncode == 0, p.text
    mend, edtui = rig.clone("mend"), rig.clone("edtui")
    assert real_git(mend, "rev-parse", "--abbrev-ref", "HEAD") == "main"
    assert real_git(edtui, "rev-parse", "--abbrev-ref", "HEAD") == "mend"
    assert real_git(mend, "rev-parse", "HEAD") == rig.upstream_head("mend")
    assert real_git(edtui, "rev-parse", "HEAD") == rig.upstream_head("edtui")
    assert (edtui / "fork.txt").is_file(), "the fork's mend branch is not the one checked out"
    assert_built_and_installed(rig, rig.home / "bin")


def test_ac1_dir_is_created(rig: Rig):
    assert not rig.parent.exists()
    p = rig.go()
    assert p.returncode == 0, p.text
    assert rig.parent.is_dir()


@pytest.mark.parametrize("shell", SHELLS)
def test_ac1_runs_under_posix_shells(tmp_path: Path, shell: str):
    rig = Rig(tmp_path, shell)
    p = rig.go()
    assert p.returncode == 0, p.text
    assert_built_and_installed(rig, rig.home / "bin")


@pytest.mark.parametrize("how", ["root", "scripts-dir", "absolute"])
def test_ac1_without_dir_uses_the_checkouts_parent(rig: Rig, how: str):
    rig.parent.mkdir()
    real_git(None, "clone", "-q", "-b", "main", str(rig.mend_url), str(rig.parent / "mend"))
    checkout = rig.parent / "mend"
    (rig.home / "bin").mkdir()
    extra = (rig.home / "bin",)
    if how == "root":
        p = rig.run("--yes", script=Path("scripts/build.sh"), cwd=checkout, extra_path=extra)
    elif how == "scripts-dir":
        p = rig.run("--yes", script=Path("build.sh"), cwd=checkout / "scripts", extra_path=extra)
    else:
        p = rig.run("--yes", script=checkout / "scripts" / "build.sh", extra_path=extra)
    assert p.returncode == 0, p.text
    edtui = rig.parent / "edtui"
    assert real_git(edtui, "rev-parse", "--abbrev-ref", "HEAD") == "mend"
    assert [d for d in rig.cargo_builds()] == [
        (checkout.resolve(), ["build", "--release", "--locked"])
    ]
    assert not (rig.home / "src").exists()


def test_ac1_curl_style_run_uses_home_src(rig: Rig):
    (rig.home / "bin").mkdir()
    p = rig.run("--yes", text=True, extra_path=(rig.home / "bin",))
    assert p.returncode == 0, p.text
    src = rig.home / "src"
    assert real_git(src / "mend", "rev-parse", "--abbrev-ref", "HEAD") == "main"
    assert real_git(src / "edtui", "rev-parse", "--abbrev-ref", "HEAD") == "mend"
    assert_built_and_installed(rig, rig.home / "bin")


@pytest.mark.parametrize("where", ["downloads/build.sh", "copy/scripts/build.sh"])
def test_ac1_a_script_outside_a_checkout_uses_home_src(rig: Rig, where: str):
    script = rig.work / where
    script.parent.mkdir(parents=True)
    shutil.copy(SCRIPT, script)
    (rig.home / "bin").mkdir()
    p = rig.run("--yes", script=script, extra_path=(rig.home / "bin",))
    assert p.returncode == 0, p.text
    src = rig.home / "src"
    assert real_git(src / "mend", "rev-parse", "--abbrev-ref", "HEAD") == "main"
    assert real_git(src / "edtui", "rev-parse", "--abbrev-ref", "HEAD") == "mend"
    assert sorted(os.listdir(rig.work)) == [where.split("/")[0]]
    assert_built_and_installed(rig, rig.home / "bin")


def test_ac1_curl_style_run_passes_arguments_after_double_dash(rig: Rig):
    p = rig.run("--dir", str(rig.parent), "--yes", "--no-install", text=True)
    assert p.returncode == 0, p.text
    assert rig.clone("mend").is_dir() and rig.clone("edtui").is_dir()
    assert not (rig.home / "src").exists()


@pytest.mark.parametrize("name", ["mend", "edtui"])
def test_ac1_foreign_folder_stops_before_any_change_and_names_it(rig: Rig, name: str):
    rig.parent.mkdir()
    foreign = rig.parent / name
    foreign.mkdir()
    (foreign / "mine.txt").write_text("not a clone\n")
    (rig.home / "bin").mkdir()
    before = rig.snapshot_root()
    p = rig.go()
    assert p.returncode != 0, p.text
    assert str(foreign) in p.text, p.text
    assert any(line.startswith("build.sh: ") for line in p.lines()), p.text
    assert (foreign / "mine.txt").read_text() == "not a clone\n"
    other = "edtui" if name == "mend" else "mend"
    assert not (rig.parent / other).exists(), "the other clone was made before the stop"
    assert rig.cargo_builds() == []
    assert rig.snapshot_root() == before


def test_ac1_folder_that_is_a_clone_of_something_else_stops(rig: Rig):
    rig.parent.mkdir()
    other = rig.up / "other-source"
    other.mkdir()
    real_git(other, "init", "-q", "-b", "main")
    (other / "x").write_text("x\n")
    real_git(other, "add", "x")
    real_git(other, "commit", "-q", "-m", "x")
    real_git(None, "clone", "-q", str(other), str(rig.parent / "mend"))
    (rig.home / "bin").mkdir()
    before = rig.snapshot_root()
    p = rig.go()
    assert p.returncode != 0, p.text
    assert str(rig.parent / "mend") in p.text, p.text
    assert not (rig.parent / "edtui").exists()
    assert rig.cargo_builds() == []
    assert rig.snapshot_root() == before


# ---- AC2: refreshing ------------------------------------------------------------------------


@pytest.mark.parametrize("name", ["mend", "edtui"])
def test_ac2_clean_clone_behind_is_fast_forwarded(rig: Rig, name: str):
    rig.clone_both()
    new = rig.push_upstream(name)
    p = rig.go()
    assert p.returncode == 0, p.text
    clone = rig.clone(name)
    assert real_git(clone, "rev-parse", "HEAD") == new
    assert (clone / "new.txt").is_file()
    assert real_git(clone, "status", "--porcelain") == ""
    assert warnings(p.text) == []
    assert_built_and_installed(rig, rig.home / "bin")


@pytest.mark.parametrize("name", ["mend", "edtui"])
def test_ac2_clone_ahead_stays_ahead(rig: Rig, name: str):
    rig.clone_both()
    clone = rig.clone(name)
    (clone / "local.txt").write_text("mine\n")
    real_git(clone, "add", "local.txt")
    real_git(clone, "commit", "-q", "-m", "local")
    before = git_state(clone)
    p = rig.go()
    assert p.returncode == 0, p.text
    assert git_state(clone) == before
    assert real_git(clone, "rev-list", "--count", "@{upstream}..HEAD") == "1"
    assert_built_and_installed(rig, rig.home / "bin")


def leave_other_branch(rig: Rig, name: str) -> str:
    clone = rig.clone(name)
    real_git(clone, "switch", "-q", "-c", "topic")
    (clone / "topic.txt").write_text("on topic\n")
    real_git(clone, "add", "topic.txt")
    real_git(clone, "commit", "-q", "-m", "topic")
    rig.push_upstream(name)
    return "topic"


def leave_dirty(rig: Rig, name: str) -> str:
    clone = rig.clone(name)
    (clone / "README.md").write_text("edited by hand\n")
    rig.push_upstream(name)
    return "uncommitted"


def leave_dirty_staged(rig: Rig, name: str) -> str:
    clone = rig.clone(name)
    (clone / "staged.txt").write_text("staged\n")
    real_git(clone, "add", "staged.txt")
    rig.push_upstream(name)
    return "uncommitted"


def leave_diverged(rig: Rig, name: str) -> str:
    clone = rig.clone(name)
    (clone / "local.txt").write_text("mine\n")
    real_git(clone, "add", "local.txt")
    real_git(clone, "commit", "-q", "-m", "local")
    rig.push_upstream(name)
    return "diverged"


@pytest.mark.parametrize("name", ["mend", "edtui"])
@pytest.mark.parametrize(
    "leave", [leave_other_branch, leave_dirty, leave_dirty_staged, leave_diverged]
)
def test_ac2_clone_not_fast_forwardable_is_left_as_it_was_with_one_warning(
    rig: Rig, name: str, leave
):
    rig.clone_both()
    reason = leave(rig, name)
    clone = rig.clone(name)
    before = git_state(clone)
    other = "edtui" if name == "mend" else "mend"
    other_before = git_state(rig.clone(other))
    p = rig.go()
    assert p.returncode == 0, p.text
    assert git_state(clone) == before
    assert git_state(rig.clone(other)) == other_before
    warns = warnings(p.text)
    assert len(warns) == 1, p.text
    assert name in warns[0], warns[0]
    assert reason in warns[0].lower(), warns[0]
    assert_built_and_installed(rig, rig.home / "bin")


@pytest.mark.parametrize("name", ["mend", "edtui"])
def test_ac2_a_failed_fetch_leaves_the_clone_as_it_was_with_one_warning(rig: Rig, name: str):
    rig.clone_both()
    clone = rig.clone(name)
    before = git_state(clone)
    bare = rig.mend_url if name == "mend" else rig.edtui_url
    bare.rename(bare.with_name(bare.name + ".gone"))
    p = rig.go()
    assert p.returncode == 0, p.text
    assert git_state(clone) == before
    warns = warnings(p.text)
    assert len(warns) == 1, p.text
    assert str(clone) in warns[0] and "fetch" in warns[0].lower(), warns[0]
    assert_built_and_installed(rig, rig.home / "bin")


@pytest.mark.parametrize("name", ["mend", "edtui"])
def test_ac2_an_origin_without_the_branch_is_reported_as_not_found(rig: Rig, name: str):
    rig.clone_both()
    clone = rig.clone(name)
    branch = "main" if name == "mend" else "mend"
    bare = rig.mend_url if name == "mend" else rig.edtui_url
    other = "keep"
    real_git(bare, "branch", other, branch)
    real_git(bare, "symbolic-ref", "HEAD", f"refs/heads/{other}")
    real_git(bare, "branch", "-D", branch)
    real_git(clone, "update-ref", "-d", f"refs/remotes/origin/{branch}")
    before = git_state(clone)
    p = rig.go()
    assert p.returncode == 0, p.text
    assert git_state(clone) == before
    warns = warnings(p.text)
    assert len(warns) == 1, p.text
    assert str(clone) in warns[0], warns[0]
    assert f"origin/{branch}" in warns[0] and "not found" in warns[0].lower(), warns[0]
    assert "diverged" not in warns[0], warns[0]
    assert_built_and_installed(rig, rig.home / "bin")


@pytest.mark.parametrize("name", ["mend", "edtui"])
def test_ac2_untracked_file_that_does_not_collide_does_not_block_the_fast_forward(
    rig: Rig, name: str
):
    rig.clone_both()
    clone = rig.clone(name)
    (clone / "notes.txt").write_text("my own notes\n")
    new = rig.push_upstream(name)
    p = rig.go()
    assert p.returncode == 0, p.text
    assert real_git(clone, "rev-parse", "HEAD") == new
    assert (clone / "new.txt").is_file()
    assert (clone / "notes.txt").read_text() == "my own notes\n"
    assert warnings(p.text) == [], p.text
    assert_built_and_installed(rig, rig.home / "bin")


@pytest.mark.parametrize("name", ["mend", "edtui"])
def test_ac2_untracked_file_the_incoming_commit_adds_leaves_the_clone_with_one_warning(
    rig: Rig, name: str
):
    rig.clone_both()
    clone = rig.clone(name)
    (clone / "new.txt").write_text("my own new.txt\n")
    rig.push_upstream(name)
    before = git_state(clone)
    p = rig.go()
    assert p.returncode == 0, p.text
    assert git_state(clone) == before
    assert (clone / "new.txt").read_text() == "my own new.txt\n"
    warns = warnings(p.text)
    assert len(warns) == 1, p.text
    assert name in warns[0], warns[0]
    assert_built_and_installed(rig, rig.home / "bin")


def test_ac2_other_branch_keeps_the_local_expected_branch_too(rig: Rig):
    rig.clone_both()
    clone = rig.clone("mend")
    real_git(clone, "switch", "-q", "-c", "topic")
    main_before = real_git(clone, "rev-parse", "main")
    rig.push_upstream("mend")
    p = rig.go()
    assert p.returncode == 0, p.text
    assert real_git(clone, "rev-parse", "main") == main_before
    assert real_git(clone, "rev-parse", "--abbrev-ref", "HEAD") == "topic"
    assert len(warnings(p.text)) == 1, p.text


def test_ac2_both_clones_left_alone_give_one_warning_each(rig: Rig):
    rig.clone_both()
    leave_dirty(rig, "mend")
    leave_diverged(rig, "edtui")
    p = rig.go()
    assert p.returncode == 0, p.text
    warns = warnings(p.text)
    assert len(warns) == 2, p.text
    assert any("edtui" in w for w in warns)
    assert_built_and_installed(rig, rig.home / "bin")


def test_ac2_refresh_fetches_and_no_refresh_does_not(rig: Rig):
    rig.clone_both()
    new = rig.push_upstream("mend")
    p = rig.go()
    assert p.returncode == 0, p.text
    assert any("fetch" in call for call in rig.git_calls()), "a normal run must fetch"
    assert real_git(rig.clone("mend"), "rev-parse", "HEAD") == new

    rig.git_log.unlink()
    rig.cargo_log.unlink()
    newer = rig.push_upstream("mend", "newer.txt")
    p = rig.go("--no-refresh")
    assert p.returncode == 0, p.text
    calls = rig.git_calls()
    assert not any(c for c in calls if {"fetch", "pull", "merge"} & set(c)), calls
    assert real_git(rig.clone("mend"), "rev-parse", "HEAD") == new != newer
    assert_built_and_installed(rig, rig.home / "bin")


def test_ac2_no_refresh_still_clones_what_is_missing(rig: Rig):
    rig.parent.mkdir()
    real_git(None, "clone", "-q", "-b", "main", str(rig.mend_url), str(rig.parent / "mend"))
    p = rig.go("--no-refresh")
    assert p.returncode == 0, p.text
    assert (rig.clone("edtui") / "fork.txt").is_file()
    assert_built_and_installed(rig, rig.home / "bin")


# ---- AC3: the checks ------------------------------------------------------------------------


def message_lines(p: Result) -> list[str]:
    return [line for line in p.lines() if line.startswith("build.sh: ")]


def assert_nothing_done(rig: Rig, p: Result, before: set[str]) -> None:
    assert p.returncode != 0, p.text
    assert not rig.parent.exists(), "something was cloned"
    assert rig.cargo_builds() == []
    assert rig.snapshot_root() == before
    assert os.listdir(rig.home) == [], "HOME was written"


@pytest.mark.parametrize("tool", ["git", "cargo", "rustc", "cc"])
def test_ac3_a_missing_tool_is_named_and_nothing_is_done(rig: Rig, tool: str):
    rig.remove_tool(tool)
    before = rig.snapshot_root()
    p = rig.run("--dir", str(rig.parent), "--yes")
    assert_nothing_done(rig, p, before)
    assert len(message_lines(p)) == 1, p.text
    assert re.search(rf"\b{tool}\b", p.text), p.text


def test_ac3_every_problem_is_listed_in_one_message(rig: Rig):
    for tool in ("git", "cargo", "cc"):
        rig.remove_tool(tool)
    rig.set_rustc("1.88.0")
    before = rig.snapshot_root()
    p = rig.run("--dir", str(rig.parent), "--yes")
    assert_nothing_done(rig, p, before)
    assert len(message_lines(p)) == 1, p.text
    for tool in ("git", "cargo", "cc"):
        assert re.search(rf"\b{tool}\b", p.text), p.text
    assert "1.88" in p.text, p.text
    assert min_rust() in p.text, p.text


def test_ac3_all_four_tools_missing_are_listed_together(rig: Rig):
    for tool in ("git", "cargo", "rustc", "cc"):
        rig.remove_tool(tool)
    before = rig.snapshot_root()
    p = rig.run("--dir", str(rig.parent), "--yes")
    assert_nothing_done(rig, p, before)
    assert len(message_lines(p)) == 1, p.text
    for tool in ("git", "cargo", "rustc", "cc"):
        assert re.search(rf"\b{tool}\b", p.text), p.text


def min_rust() -> str:
    """The minimum Rust cargo reports for the workspace: every member declares the same one."""
    p = subprocess.run(
        ["cargo", "metadata", "--no-deps", "--offline", "--format-version", "1"],
        cwd=ROOT,
        capture_output=True,
        text=True,
        check=False,
    )
    assert p.returncode == 0, p.stderr
    versions = {pkg["name"]: pkg["rust_version"] for pkg in json.loads(p.stdout)["packages"]}
    assert set(versions.values()) != {None}, f"no member declares a rust-version: {versions}"
    assert len(set(versions.values())) == 1, f"the members disagree: {versions}"
    return next(iter(versions.values()))


def test_ac7_every_workspace_member_declares_rust_1_89():
    assert min_rust() == "1.89"


def previous_minor(version: str) -> str:
    major, minor = version.split(".")[:2]
    return f"{major}.{int(minor) - 1}.0"


def test_ac3_a_rustc_reporting_no_version_is_named_so(rig: Rig):
    rig.stand_in("rustc", "exit 0")
    before = rig.snapshot_root()
    p = rig.run("--dir", str(rig.parent), "--yes")
    assert_nothing_done(rig, p, before)
    assert len(message_lines(p)) == 1, p.text
    assert "rustc  " not in p.text, p.text
    assert re.search(r"rustc did not report (its|a) version", p.text), p.text
    assert "rustup update" in p.text, p.text


def test_ac3_rust_1_88_is_outdated_and_told_to_rustup_update(rig: Rig):
    rig.set_rustc("1.88.0")
    before = rig.snapshot_root()
    p = rig.run("--dir", str(rig.parent), "--yes")
    assert_nothing_done(rig, p, before)
    assert "rustup update" in p.text, p.text
    assert "1.88" in p.text, p.text
    assert len(message_lines(p)) == 1, p.text


@pytest.mark.parametrize(
    "version", ["1.89.0", "1.89.1", "1.90.2", "1.100.0", "2.0.0", "1.90.0-nightly"]
)
def test_ac3_rust_at_least_the_minimum_passes(rig: Rig, version: str):
    rig.set_rustc(version)
    p = rig.go()
    assert p.returncode == 0, p.text
    assert_built_and_installed(rig, rig.home / "bin")


@pytest.mark.parametrize("version", ["1.88.0", "1.88.9", "1.9.0", "1.70.0", "0.99.0"])
def test_ac3_rust_below_the_minimum_fails(rig: Rig, version: str):
    rig.set_rustc(version)
    p = rig.go()
    assert p.returncode != 0, p.text
    assert "rustup update" in p.text, p.text
    assert rig.cargo_builds() == []
    assert not rig.parent.exists()


def test_ac3_the_minimum_in_cargo_toml_is_the_one_the_script_checks(rig: Rig):
    minimum = min_rust()
    rig.set_rustc(f"{minimum}.0")
    assert rig.go().returncode == 0
    rig.set_rustc(previous_minor(minimum))
    shutil.rmtree(rig.parent)
    p = rig.go()
    assert p.returncode != 0, p.text
    assert "rustup update" in p.text


def write_os_release(rig: Rig, text: str) -> None:
    rig.os_release.write_text(text)


HINT_CASES = [
    ("ID=arch\n", PACMAN, [APT, XCODE]),
    ('ID=cachyos\nID_LIKE="arch"\n', PACMAN, [APT, XCODE]),
    ("ID=manjaro\nID_LIKE='arch'\n", PACMAN, [APT, XCODE]),
    ("ID=debian\n", APT, [PACMAN, XCODE]),
    ("ID=ubuntu\nID_LIKE=debian\n", APT, [PACMAN, XCODE]),
    ('ID=pop\nID_LIKE="ubuntu debian"\n', APT, [PACMAN, XCODE]),
    ("ID=linuxmint\nID_LIKE=ubuntu\n", APT, [PACMAN, XCODE]),
]


@pytest.mark.parametrize("osr, expected, absent", HINT_CASES)
def test_ac3_hints_follow_os_release(rig: Rig, osr: str, expected: str, absent: list):
    write_os_release(rig, osr)
    for tool in ("git", "cargo", "rustc", "cc"):
        rig.remove_tool(tool)
    p = rig.run("--dir", str(rig.parent), "--yes")
    assert p.returncode != 0, p.text
    assert expected in p.text, p.text
    assert "rustup" in p.text, p.text
    for other in absent:
        assert other not in p.text, p.text


def test_ac3_hint_on_macos_is_xcode_select(rig: Rig):
    for tool in ("git", "cc"):
        rig.remove_tool(tool)
    p = rig.run("--dir", str(rig.parent), "--yes", MEND_TEST_UNAME="Darwin")
    assert p.returncode != 0, p.text
    assert XCODE in p.text, p.text
    assert "rustup" in p.text, p.text
    assert PACMAN not in p.text and APT not in p.text, p.text


def test_ac3_other_systems_get_the_generic_hint(rig: Rig):
    write_os_release(rig, "ID=fedora\nID_LIKE=\"rhel centos\"\n")
    for tool in ("git", "cc"):
        rig.remove_tool(tool)
    p = rig.run("--dir", str(rig.parent), "--yes")
    assert p.returncode != 0, p.text
    assert "rustup" in p.text, p.text
    for other in (PACMAN, APT, XCODE):
        assert other not in p.text, p.text


def test_ac3_a_missing_os_release_on_linux_gets_the_generic_hint(rig: Rig):
    rig.remove_tool("cc")
    p = rig.run("--dir", str(rig.parent), "--yes")
    assert p.returncode != 0, p.text
    assert re.search(r"\bcc\b", p.text), p.text
    for other in (PACMAN, APT, XCODE):
        assert other not in p.text, p.text


def test_ac3_the_script_never_installs_anything(rig: Rig):
    write_os_release(rig, "ID=arch\n")
    for tool in ("git", "cargo", "rustc", "cc"):
        rig.remove_tool(tool)
    before = rig.snapshot_root()
    p = rig.run("--dir", str(rig.parent), "--yes")
    assert p.returncode != 0
    assert PACMAN in p.text, p.text
    assert rig.snapshot_root() == before
    assert not any((rig.tools / t).exists() for t in ("git", "cargo", "rustc", "cc"))


# ---- AC4: installing ------------------------------------------------------------------------


def make_bins(rig: Rig, names: list[str]) -> dict[str, Path]:
    dirs = {
        "bin": rig.home / "bin",
        "local": rig.home / ".local" / "bin",
        "cargo": rig.home / ".cargo" / "bin",
    }
    for n in names:
        dirs[n].mkdir(parents=True)
    return dirs


def path_lines(text: str) -> list[str]:
    return [line for line in text.splitlines() if "PATH=" in line]


def mentions(line: str, folder: Path, home: Path) -> bool:
    return str(folder) in line or str(folder).replace(str(home), "$HOME") in line


# existing folders, folders on PATH, expected folder, whether the PATH line is printed
BIN_CASES = [
    (["bin", "local", "cargo"], ["bin", "local", "cargo"], "bin", False),
    (["bin", "local", "cargo"], ["local", "cargo"], "local", False),
    (["bin", "local", "cargo"], ["cargo"], "cargo", False),
    (["local", "cargo"], ["cargo"], "cargo", False),
    (["bin", "local"], [], "bin", True),
    (["local", "cargo"], [], "local", True),
    (["cargo"], [], "cargo", True),
    (["bin", "cargo"], ["cargo"], "cargo", False),
    ([], [], "local", True),
]


@pytest.mark.parametrize("existing, on_path, expected, line", BIN_CASES)
def test_ac4_bin_folder_choice(rig: Rig, existing, on_path, expected, line):
    dirs = make_bins(rig, existing)
    p = rig.run(
        "--dir",
        str(rig.parent),
        "--yes",
        extra_path=tuple(dirs[n] for n in on_path),
    )
    assert p.returncode == 0, p.text
    chosen = {
        "bin": rig.home / "bin",
        "local": rig.home / ".local" / "bin",
        "cargo": rig.home / ".cargo" / "bin",
    }[expected]
    assert rig.installed(chosen).is_file(), f"not installed in {chosen}"
    for name, d in {
        "bin": rig.home / "bin",
        "local": rig.home / ".local" / "bin",
        "cargo": rig.home / ".cargo" / "bin",
    }.items():
        if d != chosen:
            assert not (d / "mend").exists(), f"also installed in {d}"
    lines = path_lines(p.text)
    if line:
        assert any(mentions(x, chosen, rig.home) for x in lines), p.text
    else:
        assert lines == [], p.text


def test_ac4_installed_file_is_a_copy_of_the_build_with_mode_755(rig: Rig):
    p = rig.go()
    assert p.returncode == 0, p.text
    built = rig.clone("mend") / "target" / "release" / "mend"
    installed = rig.home / "bin" / "mend"
    assert built.stat().st_mode & 0o777 == 0o700
    assert installed.read_bytes() == built.read_bytes()
    assert installed.stat().st_mode & 0o777 == 0o755
    assert installed.is_file() and not installed.is_symlink()


def test_ac4_an_older_installed_binary_is_replaced_with_mode_755(rig: Rig):
    (rig.home / "bin").mkdir()
    old = rig.home / "bin" / "mend"
    old.write_text("old binary\n")
    old.chmod(0o644)
    p = rig.go()
    assert p.returncode == 0, p.text
    assert old.read_bytes() == (rig.clone("mend") / "target/release/mend").read_bytes()
    assert old.stat().st_mode & 0o777 == 0o755


def test_ac4_the_build_command_is_cargo_build_release_locked_in_mend(rig: Rig):
    p = rig.go()
    assert p.returncode == 0, p.text
    assert rig.cargo_builds() == [
        (rig.clone("mend").resolve(), ["build", "--release", "--locked"])
    ]


def test_ac4_bin_dir_wins(rig: Rig):
    make_bins(rig, ["bin", "local", "cargo"])
    custom = rig.root / "custom-bin"
    custom.mkdir()
    p = rig.run(
        "--dir",
        str(rig.parent),
        "--bin-dir",
        str(custom),
        "--yes",
        extra_path=(rig.home / "bin", rig.home / ".local" / "bin"),
    )
    assert p.returncode == 0, p.text
    assert (custom / "mend").is_file()
    assert (custom / "mend").stat().st_mode & 0o777 == 0o755
    for d in (rig.home / "bin", rig.home / ".local" / "bin", rig.home / ".cargo" / "bin"):
        assert not (d / "mend").exists()
    assert any(mentions(x, custom, rig.home) for x in path_lines(p.text)), p.text


def test_ac4_bin_dir_on_path_prints_no_path_line(rig: Rig):
    custom = rig.root / "custom-bin"
    custom.mkdir()
    p = rig.run(
        "--dir", str(rig.parent), "--bin-dir", str(custom), "--yes", extra_path=(custom,)
    )
    assert p.returncode == 0, p.text
    assert (custom / "mend").is_file()
    assert path_lines(p.text) == [], p.text


def test_ac4_no_install_builds_and_copies_nothing(rig: Rig):
    dirs = make_bins(rig, ["bin", "local"])
    before = tree(rig.home)
    p = rig.run("--dir", str(rig.parent), "--yes", "--no-install", extra_path=(dirs["bin"],))
    assert p.returncode == 0, p.text
    assert len(rig.cargo_builds()) == 1
    assert (rig.clone("mend") / "target" / "release" / "mend").is_file()
    assert tree(rig.home) == before
    assert path_lines(p.text) == [], p.text


def test_ac4_no_install_without_any_bin_folder_creates_none(rig: Rig):
    p = rig.run("--dir", str(rig.parent), "--yes", "--no-install")
    assert p.returncode == 0, p.text
    assert os.listdir(rig.home) == []


def test_ac4_writes_only_the_parent_the_bin_folder_and_nothing_else_in_home(rig: Rig):
    before_root = rig.snapshot_root()
    (rig.home / "keep.txt").write_text("keep\n")
    home_before = tree(rig.home)
    p = rig.run("--dir", str(rig.parent), "--yes")
    assert p.returncode == 0, p.text
    new = rig.snapshot_root() - before_root - {"home/keep.txt"}
    allowed_prefixes = ("p/", "home/.local")
    stray = {n for n in new if not (n == "p" or n.startswith(allowed_prefixes))}
    assert stray == set(), stray
    after_home = tree(rig.home)
    for k, v in home_before.items():
        assert after_home[k] == v, k
    extra = {k for k in after_home if k not in home_before}
    assert extra <= {".local", ".local/bin", ".local/bin/mend"}, extra


# ---- AC5: the plan and the question ---------------------------------------------------------


def test_ac5_the_plan_is_printed_before_acting(rig: Rig):
    rig.parent.mkdir()
    real_git(None, "clone", "-q", "-b", "main", str(rig.mend_url), str(rig.parent / "mend"))
    (rig.home / "bin").mkdir()
    p = rig.run("--dir", str(rig.parent), "--yes", extra_path=(rig.home / "bin",))
    assert p.returncode == 0, p.text
    assert str(rig.parent) in p.text
    assert str(rig.home / "bin") in p.text
    lines = [line.lower() for line in p.lines()]
    assert any("refresh" in line and "mend" in line for line in lines), p.text
    assert any("clone" in line and "edtui" in line for line in lines), p.text
    assert any("main" in line for line in lines), p.text


class Tty:
    """A run whose standard input is a pseudo-terminal."""

    def __init__(self, rig: Rig, *args: str, controlling: bool = False):
        self.rig = rig
        self.master, slave = pty.openpty()

        def child() -> None:
            os.umask(0o077)
            if controlling:
                os.setsid()
                fcntl.ioctl(0, termios.TIOCSCTTY, 0)

        self.proc = subprocess.Popen(
            [rig.shell, str(SCRIPT), *args],
            cwd=rig.work,
            env=rig.env((rig.home / "bin",)),
            stdin=slave,
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            preexec_fn=child,
        )
        os.close(slave)
        self.out = b""

    def pump(self, wait: float) -> bool:
        """Reads what is ready; gives False at the end of the run's output.

        What the terminal echoes (`^C`) is read from the master side and dropped, as a terminal
        would show it: unread, it keeps a session leader from exiting on some systems."""
        fd = self.proc.stdout.fileno()
        ready, _, _ = select.select([fd, self.master], [], [], wait)
        if self.master in ready:
            try:
                os.read(self.master, 4096)
            except OSError:
                pass
        if fd in ready:
            chunk = os.read(fd, 4096)
            if not chunk:
                return False
            self.out += chunk
        return True

    def read_until(self, needle: str, timeout: float = 15) -> bool:
        deadline = time.monotonic() + timeout
        while needle.encode() not in self.out and time.monotonic() < deadline:
            if not self.pump(0.1):
                break
        return needle.encode() in self.out

    def finish(self, timeout: float = 30) -> int:
        deadline = time.monotonic() + timeout
        while self.proc.poll() is None and time.monotonic() < deadline:
            self.pump(0.1)
        if self.proc.poll() is None:
            self.proc.kill()
            self.proc.wait()
            raise subprocess.TimeoutExpired(self.proc.args, timeout)
        self.out += self.proc.stdout.read()
        os.close(self.master)
        return self.proc.returncode

    @property
    def text(self) -> str:
        return self.out.decode(errors="replace")


def tty_rig(rig: Rig, *args: str, controlling: bool = False) -> Tty:
    (rig.home / "bin").mkdir(exist_ok=True)
    return Tty(rig, "--dir", str(rig.parent), *args, controlling=controlling)


def assert_aborted_with_nothing_done(rig: Rig, t: Tty) -> None:
    assert not rig.parent.exists(), "something was cloned"
    assert rig.cargo_builds() == []
    assert not (rig.home / "bin" / "mend").exists()


PROMPT = "Press RETURN"


def test_ac5_with_a_terminal_it_waits_for_return_then_acts(rig: Rig):
    t = tty_rig(rig)
    assert t.read_until(PROMPT), "no question asked: " + t.text
    assert str(rig.parent) in t.text, "no plan printed: " + t.text
    # The question is up; a run that does not wait would go on cloning meanwhile.
    time.sleep(0.5)
    assert t.proc.poll() is None, "it did not wait for RETURN: " + t.text
    assert_aborted_with_nothing_done(rig, t)
    os.write(t.master, b"\n")
    assert t.finish() == 0, t.text
    assert rig.clone("mend").is_dir() and rig.clone("edtui").is_dir()
    assert (rig.home / "bin" / "mend").is_file()


def test_ac5_end_of_input_at_the_question_leaves_nothing_done(rig: Rig):
    t = tty_rig(rig)
    assert t.read_until(PROMPT), "no question asked: " + t.text
    os.write(t.master, b"\x04")
    t.finish()
    assert_aborted_with_nothing_done(rig, t)
    assert str(rig.home / "bin") in t.text, "the plan lacks the bin folder: " + t.text


def test_ac5_ctrl_c_at_the_question_leaves_nothing_done(rig: Rig):
    t = tty_rig(rig, controlling=True)
    assert t.read_until(PROMPT), "no question asked: " + t.text
    # The pseudo-terminal is the run's controlling terminal: the ctrl+c byte becomes SIGINT.
    os.write(t.master, b"\x03")
    code = t.finish()
    assert code != 0
    assert_aborted_with_nothing_done(rig, t)
    assert str(rig.home / "bin") in t.text, "the plan lacks the bin folder: " + t.text


def test_ac5_yes_does_not_wait_even_with_a_terminal(rig: Rig):
    t = tty_rig(rig, "--yes")
    assert t.finish(timeout=30) == 0, t.text
    assert rig.clone("mend").is_dir()
    assert (rig.home / "bin" / "mend").is_file()


def test_ac5_a_run_without_a_terminal_does_not_wait(rig: Rig):
    (rig.home / "bin").mkdir()
    p = rig.run("--dir", str(rig.parent), extra_path=(rig.home / "bin",), timeout=30)
    assert p.returncode == 0, p.text
    assert str(rig.parent) in p.text, "no plan printed: " + p.text
    assert (rig.home / "bin" / "mend").is_file()


# ---- AC6: help, usage and failures ----------------------------------------------------------


def test_ac6_help_prints_every_option_and_exits_0(rig: Rig):
    p = rig.run("--help")
    assert p.returncode == 0, p.text
    assert set(re.findall(r"--[a-z][a-z-]*", p.stdout)) >= OPTIONS, p.stdout
    assert rig.cargo_builds() == [] and not rig.parent.exists()


def test_ac6_help_needs_no_tool(rig: Rig):
    for tool in ("git", "cargo", "rustc", "cc"):
        rig.remove_tool(tool)
    p = rig.run("--help")
    assert p.returncode == 0, p.text
    assert "--no-refresh" in p.stdout


@pytest.mark.parametrize(
    "args",
    [
        ["--bogus"],
        ["--dir"],
        ["--bin-dir"],
        ["--yes", "--dir"],
        ["--dir", "x", "--nope"],
        ["--dir", ""],
        ["--bin-dir", "", "--yes"],
    ],
)
def test_ac6_unknown_option_or_missing_value_exits_2_with_the_usage(rig: Rig, args: list):
    # Run as text: a script that wrongly went on would fall back to the temporary $HOME/src, not
    # to the parent of this checkout.
    p = rig.run(*args, text=True)
    assert p.returncode == 2, p.text
    assert message_lines(p), p.text
    assert set(re.findall(r"--[a-z][a-z-]*", p.text)) >= OPTIONS - {"--help"}, p.text
    assert rig.cargo_builds() == [] and not rig.parent.exists()


def test_ac6_usage_error_comes_before_the_tool_checks(rig: Rig):
    rig.remove_tool("git")
    p = rig.run("--bogus")
    assert p.returncode == 2, p.text


def assert_fails_with_message(p: Result) -> None:
    assert p.returncode != 0, p.text
    assert p.returncode != 2 or "--" in p.text
    assert message_lines(p), p.text


def test_ac6_failure_when_dir_cannot_be_created(rig: Rig):
    blocker = rig.root / "a-file"
    blocker.write_text("x\n")
    p = rig.run("--dir", str(blocker / "sub"), "--yes")
    assert_fails_with_message(p)
    assert str(blocker) in p.text, p.text
    assert rig.cargo_builds() == []


def test_ac6_failure_when_home_is_not_set(rig: Rig):
    env = rig.env()
    del env["HOME"]
    p = subprocess.run(
        [rig.shell, "-c", SCRIPT.read_text(), "--", "--yes"],
        cwd=rig.work,
        env=env,
        stdin=subprocess.DEVNULL,
        capture_output=True,
        text=True,
        timeout=60,
        check=False,
    )
    result = Result(p.returncode, p.stdout, p.stderr)
    assert_fails_with_message(result)
    assert "HOME" in result.text, result.text
    assert all(line.startswith("build.sh: ") for line in result.stderr.splitlines()), result.text
    assert rig.cargo_builds() == []


def test_ac6_failure_when_a_clone_fails(rig: Rig):
    p = rig.go(MEND_BUILD_MEND_URL=str(rig.root / "no-such-repository.git"))
    assert_fails_with_message(p)
    assert rig.cargo_builds() == []
    assert not (rig.home / "bin" / "mend").exists()
    assert "mend" in p.text


def test_ac6_failure_when_the_build_fails(rig: Rig):
    p = rig.go(MEND_TEST_CARGO_FAIL="1")
    assert_fails_with_message(p)
    assert len(rig.cargo_builds()) == 1
    assert not (rig.home / "bin" / "mend").exists()
    assert "stand-in build failure" in p.text, "the cargo output must stay visible: " + p.text


# ---- AC7: BUILD.md and the minimum Rust version ---------------------------------------------


def build_md() -> str:
    assert BUILD_MD.is_file(), "BUILD.md does not exist"
    return BUILD_MD.read_text()


def option_table_options(text: str) -> set[str]:
    found: set[str] = set()
    for line in text.splitlines():
        if not line.lstrip().startswith("|"):
            continue
        cells = [c.strip() for c in line.strip().strip("|").split("|")]
        if not cells:
            continue
        for span in re.findall(r"`([^`]+)`", cells[0]):
            m = re.match(r"(--[a-z][a-z-]*)", span)
            if m:
                found.add(m.group(1))
    return found


def test_ac7_build_md_options_table_matches_help(rig: Rig):
    p = rig.run("--help")
    assert p.returncode == 0, p.text
    helped = set(re.findall(r"--[a-z][a-z-]*", p.stdout))
    assert helped == OPTIONS, helped
    assert option_table_options(build_md()) == helped


def test_ac7_the_minimum_rust_version_is_the_same_everywhere(rig: Rig):
    minimum = min_rust()
    assert minimum == "1.89"
    text = build_md()
    assert any(
        re.search(r"(?i)rust", line) and re.search(rf"\b{re.escape(minimum)}\b", line)
        for line in text.splitlines()
    ), "BUILD.md does not state the minimum Rust version"
    stated = {
        m.group(1)
        for m in re.finditer(r"(?i)rust(?:c)?\s+(?:version\s+)?(?:at least\s+)?(1\.\d+)", text)
    }
    assert stated <= {minimum}, stated
    rig.set_rustc(f"{minimum}.0")
    ok = rig.go()
    assert ok.returncode == 0, ok.text
    rig.set_rustc(previous_minor(minimum))
    shutil.rmtree(rig.parent)
    bad = rig.go()
    assert bad.returncode != 0, bad.text
