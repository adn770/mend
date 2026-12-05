"""Tests of scripts/publish-demos.sh, one group per acceptance criterion of S101 (AC3 to AC5; D078).

Conventions these tests fix (the story leaves them to the script, so the script follows them):

- the script runs from anywhere in the repository and finds the four GIFs in `target/demos/` at
  its root; it is run as `sh scripts/publish-demos.sh` or under `dash`;
- `git` on `PATH` is a logging wrapper of the real one, so the tests can read every command the
  script ran (`worktree add`, `push`);
- the script's output (standard output and error together) holds the push command on one line,
  and, on a failure, a message that names the missing file;
- a failed run exits with a status other than 0 and leaves the `demos` branch as it was (absent,
  or at the commit it had);
- the commit message is `demos: <git rev-parse --short main>`, a blank line and the trailer
  `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>` as its last line.

Each run uses a temporary `HOME` and `TMPDIR`; nothing touches the network.
"""

from __future__ import annotations

import os
import shutil
import subprocess
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parent.parent.parent
SCRIPT = ROOT / "scripts" / "publish-demos.sh"
REAL_GIT = shutil.which("git")
NAMES = ["review.gif", "edit.gif", "history.gif", "bands.gif"]
TRAILER = "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
PUSH = "git push --force origin demos"
SHELLS = ["sh"] + (["dash"] if shutil.which("dash") else [])


class Rig:
    def __init__(self, root: Path, shell: str = "sh"):
        self.root = root
        self.shell = shutil.which(shell) or shell
        self.repo = root / "repo"
        self.tools = root / "tools"
        self.tmp = root / "tmpdir"
        self.up = root / "up.git"
        self.log = root / "git.log"
        for d in (self.repo, self.tools, self.tmp, root / "home"):
            d.mkdir()
        wrapper = self.tools / "git"
        wrapper.write_text(f'#!/bin/sh\nprintf \'%s\\n\' "$*" >> "{self.log}"\nexec {REAL_GIT} "$@"\n')
        wrapper.chmod(0o755)
        self.log.write_text("")
        self.env = {
            "PATH": f"{self.tools}:{os.environ.get('PATH', '')}",
            "HOME": str(root / "home"),
            "TMPDIR": str(self.tmp),
            "GIT_CONFIG_GLOBAL": "/dev/null",
            "GIT_CONFIG_NOSYSTEM": "1",
            "GIT_AUTHOR_NAME": "t",
            "GIT_AUTHOR_EMAIL": "t@example.com",
            "GIT_COMMITTER_NAME": "t",
            "GIT_COMMITTER_EMAIL": "t@example.com",
        }
        self.git("init", "-q", "-b", "main", ".")
        (self.repo / ".gitignore").write_text("/target\n")
        (self.repo / "README.md").write_text("one\n")
        self.git("add", ".gitignore", "README.md")
        self.git("commit", "-q", "-m", "first")
        (self.repo / "more.txt").write_text("two\n")
        self.git("add", "more.txt")
        self.git("commit", "-q", "-m", "second")
        subprocess.run([REAL_GIT, "init", "-q", "--bare", str(self.up)], check=True)
        self.git("remote", "add", "origin", str(self.up))
        self.demos = self.repo / "target" / "demos"
        self.demos.mkdir(parents=True)
        self.film("one")

    def film(self, tag: str) -> None:
        """Writes the four GIFs (not real pictures: the script only commits the files)."""
        for name in NAMES:
            (self.demos / name).write_bytes(f"GIF89a {name} {tag}\n".encode() * 50)

    def git(self, *args: str) -> str:
        p = subprocess.run(
            [REAL_GIT, *args], cwd=self.repo, env=self.env, capture_output=True, text=True
        )
        assert p.returncode == 0, f"git {args}: {p.stderr}"
        return p.stdout.strip()

    def try_git(self, *args: str) -> subprocess.CompletedProcess[str]:
        return subprocess.run(
            [REAL_GIT, *args], cwd=self.repo, env=self.env, capture_output=True, text=True
        )

    def run(self, cwd: Path | None = None) -> subprocess.CompletedProcess[str]:
        self.log.write_text("")
        return subprocess.run(
            [self.shell, str(SCRIPT)],
            cwd=cwd or self.repo,
            env=self.env,
            capture_output=True,
            text=True,
            timeout=60,
            check=False,
        )

    def logged(self) -> list[str]:
        return self.log.read_text().splitlines()

    def branch_commit(self, name: str = "demos") -> str | None:
        p = self.try_git("rev-parse", "--verify", "--quiet", f"refs/heads/{name}")
        return p.stdout.strip() if p.returncode == 0 else None

    def snapshot(self) -> dict[str, str]:
        """What must not change: HEAD, the branch checked out, the index and the working tree."""
        return {
            "head": self.git("rev-parse", "HEAD"),
            "branch": self.git("symbolic-ref", "HEAD"),
            "index": self.git("write-tree"),
            "staged": self.git("diff", "--cached", "--name-status"),
            "status": self.git("status", "--porcelain", "--ignored"),
            "files": ",".join(sorted(p.name for p in self.repo.iterdir())),
        }


@pytest.fixture(params=SHELLS)
def rig(request: pytest.FixtureRequest, tmp_path: Path) -> Rig:
    return Rig(tmp_path, request.param)


def output(p: subprocess.CompletedProcess[str]) -> str:
    return p.stdout + p.stderr


# ---- AC3: one new commit without a parent, holding the four GIFs --------------------------------


def test_ac3_demos_is_one_commit_without_a_parent_holding_exactly_the_four_gifs(rig: Rig):
    p = rig.run()
    assert p.returncode == 0, output(p)
    assert rig.git("rev-list", "--count", "demos") == "1"
    assert rig.git("rev-list", "--parents", "-n", "1", "demos").split() == [
        rig.git("rev-parse", "demos")
    ]
    listing = rig.git("ls-tree", "-r", "--name-only", "demos").splitlines()
    assert sorted(listing) == sorted(NAMES)
    for name in NAMES:
        shown = subprocess.run(
            [REAL_GIT, "show", f"demos:{name}"], cwd=rig.repo, env=rig.env, capture_output=True
        ).stdout
        assert shown == (rig.demos / name).read_bytes(), name


def test_ac3_the_main_worktree_its_index_and_its_branch_are_unchanged(rig: Rig):
    (rig.repo / "staged.txt").write_text("staged\n")
    rig.git("add", "staged.txt")
    (rig.repo / "README.md").write_text("one, edited\n")
    (rig.repo / "loose.txt").write_text("untracked\n")
    before = rig.snapshot()
    readme = (rig.repo / "README.md").read_text()
    p = rig.run()
    assert p.returncode == 0, output(p)
    assert rig.snapshot() == before
    assert (rig.repo / "README.md").read_text() == readme
    assert rig.git("branch", "--show-current") == "main"


def test_ac3_it_works_while_another_branch_is_checked_out(rig: Rig):
    rig.git("switch", "-q", "-c", "topic")
    before = rig.snapshot()
    p = rig.run()
    assert p.returncode == 0, output(p)
    assert rig.snapshot() == before
    assert rig.git("branch", "--show-current") == "topic"
    assert rig.branch_commit() is not None


def test_ac3_run_from_a_subfolder_it_publishes_the_gifs_of_the_repositorys_root(rig: Rig):
    sub = rig.repo / "src" / "deep"
    sub.mkdir(parents=True)
    p = rig.run(cwd=sub)
    assert p.returncode == 0, output(p)
    files = rig.git("ls-tree", "--name-only", "demos").splitlines()
    assert sorted(files) == sorted(NAMES)


def test_ac3_the_temporary_worktree_is_outside_the_repository_and_removed_afterwards(rig: Rig):
    p = rig.run()
    assert p.returncode == 0, output(p)
    adds = [line for line in rig.logged() if "worktree add" in line]
    assert adds, rig.logged()
    words = adds[0].split("worktree add", 1)[1].split()
    path = next(w for w in words if not w.startswith("-"))
    assert os.path.isabs(path), path
    resolved = Path(path).resolve()
    assert not resolved.is_relative_to(rig.repo.resolve()), path
    assert not Path(path).exists(), "the temporary worktree was not removed"
    assert len(rig.git("worktree", "list").splitlines()) == 1
    assert list(rig.tmp.iterdir()) == [], "something was left in the temporary folder"


def test_ac3_run_again_it_replaces_the_commit_and_demos_stays_one_commit(rig: Rig):
    assert rig.run().returncode == 0
    first = rig.branch_commit()
    rig.film("two")
    before = rig.snapshot()
    p = rig.run()
    assert p.returncode == 0, output(p)
    second = rig.branch_commit()
    assert second is not None and second != first
    assert rig.git("rev-list", "--count", "demos") == "1"
    assert rig.git("rev-list", "--parents", "-n", "1", "demos").split() == [second]
    shown = subprocess.run(
        [REAL_GIT, "show", "demos:review.gif"], cwd=rig.repo, env=rig.env, capture_output=True
    ).stdout
    assert shown == (rig.demos / "review.gif").read_bytes()
    assert sorted(rig.git("ls-tree", "-r", "--name-only", "demos").splitlines()) == sorted(NAMES)
    assert rig.snapshot() == before
    assert len(rig.git("worktree", "list").splitlines()) == 1


def test_ac3_a_stale_demos_branch_with_other_files_is_replaced_whole(rig: Rig):
    rig.git("switch", "-q", "--orphan", "demos")
    (rig.repo / "old.txt").write_text("old\n")
    rig.git("add", "old.txt")
    rig.git("commit", "-q", "-m", "old")
    rig.git("switch", "-q", "main")
    p = rig.run()
    assert p.returncode == 0, output(p)
    assert sorted(rig.git("ls-tree", "-r", "--name-only", "demos").splitlines()) == sorted(NAMES)
    assert rig.git("rev-list", "--count", "demos") == "1"


# ---- AC4: never pushes, prints the push, fails naming the missing file ---------------------------


def test_ac4_it_never_pushes_and_prints_the_push_command(rig: Rig):
    p = rig.run()
    assert p.returncode == 0, output(p)
    assert PUSH in [line.strip() for line in output(p).splitlines()], output(p)
    assert not [line for line in rig.logged() if line.split()[:1] == ["push"] or " push" in line]
    refs = subprocess.run(
        [REAL_GIT, "for-each-ref"], cwd=rig.up, capture_output=True, text=True
    ).stdout
    assert refs == "", "the remote received something"


@pytest.mark.parametrize("name", NAMES)
def test_ac4_a_missing_gif_fails_naming_it_and_leaves_demos_as_it_was(rig: Rig, name: str):
    (rig.demos / name).unlink()
    assert rig.branch_commit() is None
    before = rig.snapshot()
    p = rig.run()
    assert p.returncode != 0
    assert name in output(p), output(p)
    assert PUSH not in output(p)
    assert rig.branch_commit() is None
    assert rig.snapshot() == before
    assert len(rig.git("worktree", "list").splitlines()) == 1


@pytest.mark.parametrize("name", NAMES)
def test_ac4_a_missing_gif_keeps_an_existing_demos_commit(rig: Rig, name: str):
    assert rig.run().returncode == 0
    kept = rig.branch_commit()
    (rig.demos / name).unlink()
    p = rig.run()
    assert p.returncode != 0
    assert name in output(p), output(p)
    assert rig.branch_commit() == kept


def test_ac4_a_missing_target_demos_folder_fails_and_leaves_demos_absent(rig: Rig):
    shutil.rmtree(rig.demos)
    p = rig.run()
    assert p.returncode != 0
    assert "review.gif" in output(p), output(p)
    assert rig.branch_commit() is None


def test_ac4_the_commit_message_is_demos_and_the_short_id_of_mains_head_then_the_trailer(rig: Rig):
    p = rig.run()
    assert p.returncode == 0, output(p)
    short = rig.git("rev-parse", "--short", "main")
    assert rig.git("log", "-1", "--format=%s", "demos") == f"demos: {short}"
    body = rig.git("log", "-1", "--format=%B", "demos").rstrip("\n").splitlines()
    assert body[-1] == TRAILER, body


def test_ac4_the_message_names_the_head_of_main_even_when_another_branch_is_checked_out(rig: Rig):
    rig.git("switch", "-q", "-c", "topic")
    (rig.repo / "topic.txt").write_text("t\n")
    rig.git("add", "topic.txt")
    rig.git("commit", "-q", "-m", "topic work")
    p = rig.run()
    assert p.returncode == 0, output(p)
    short = rig.git("rev-parse", "--short", "main")
    assert rig.git("log", "-1", "--format=%s", "demos") == f"demos: {short}"
