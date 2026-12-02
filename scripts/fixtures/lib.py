"""Shared helpers for the fixture scenarios (S069, D072).

A scenario receives a `Fixture` and builds its state through it: files are written as exact
bytes, every git command runs isolated from the user's configuration, and every commit has the
fixed identity and the date the scenario gives. `finish` sets every working-tree file's time, so
that two runs give the same commits, the same bytes and the same times.
"""

from __future__ import annotations

import os
import subprocess
from pathlib import Path

NAME = "mend fixture"
EMAIL = "fixture@example.invalid"
BRANCH = "main"

# The commit dates the scenarios use, in order: 2026-01-01 at 10:00, 11:00 and 12:00 UTC.
FIRST_DATE = "2026-01-01T10:00:00+00:00"
SECOND_DATE = "2026-01-01T11:00:00+00:00"
THIRD_DATE = "2026-01-01T12:00:00+00:00"

# `git rev-parse --local-env-vars`, and the dates a commit would otherwise inherit.
INHERITED_GIT = frozenset(
    {
        "GIT_ALTERNATE_OBJECT_DIRECTORIES",
        "GIT_CONFIG",
        "GIT_CONFIG_PARAMETERS",
        "GIT_CONFIG_COUNT",
        "GIT_OBJECT_DIRECTORY",
        "GIT_DIR",
        "GIT_WORK_TREE",
        "GIT_IMPLICIT_WORK_TREE",
        "GIT_GRAFT_FILE",
        "GIT_INDEX_FILE",
        "GIT_NO_REPLACE_OBJECTS",
        "GIT_REPLACE_REF_BASE",
        "GIT_PREFIX",
        "GIT_SHALLOW_FILE",
        "GIT_COMMON_DIR",
        "GIT_AUTHOR_DATE",
        "GIT_COMMITTER_DATE",
    }
)


class FixtureError(Exception):
    """A scenario did not reach the state it names."""


class Fixture:
    """The target folder of one scenario and the isolated environment its git commands use."""

    def __init__(self, target: Path, work: Path) -> None:
        self.target = target
        home = work / "home"
        home.mkdir()
        empty = work / "empty-gitconfig"
        empty.write_bytes(b"")
        # Inherited repository variables (as from a git hook) would redirect the fixture.
        env = {k: v for k, v in os.environ.items() if k not in INHERITED_GIT}
        env.update(
            HOME=str(home),
            XDG_CONFIG_HOME=str(home / ".config"),
            GIT_CONFIG_NOSYSTEM="1",
            GIT_CONFIG_GLOBAL=str(empty),
            GIT_AUTHOR_NAME=NAME,
            GIT_AUTHOR_EMAIL=EMAIL,
            GIT_COMMITTER_NAME=NAME,
            GIT_COMMITTER_EMAIL=EMAIL,
            LC_ALL="C",
            TZ="UTC",
        )
        self._env = env

    def git(
        self, *args: str, check: bool = True, extra_env: dict[str, str] | None = None
    ) -> subprocess.CompletedProcess:
        """Run git in the target with the isolated environment, plus `extra_env`."""
        return subprocess.run(
            ["git", *args],
            cwd=self.target,
            env=self._env | (extra_env or {}),
            capture_output=True,
            check=check,
        )

    def init(self) -> None:
        """Make the target a repository on `main` with `core.autocrlf` off."""
        self.git("init", "-q", "-b", BRANCH)
        self.git("config", "core.autocrlf", "false")

    def write(self, path: str, data: bytes) -> None:
        """Write exact bytes to a working-tree file, making its folders."""
        p = self.target / path
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_bytes(data)

    def symlink(self, path: str, points_to: str) -> None:
        """Make a symbolic link in the working tree."""
        p = self.target / path
        p.parent.mkdir(parents=True, exist_ok=True)
        p.symlink_to(points_to)

    def remove(self, path: str) -> None:
        """Delete a working-tree file without telling git."""
        (self.target / path).unlink()

    def commit(self, message: str, date: str) -> None:
        """Stage everything and commit it with the fixed identity at `date`."""
        self.git("add", "-A")
        self.git(
            "commit",
            "-q",
            "--no-verify",
            "-m",
            message,
            extra_env={"GIT_AUTHOR_DATE": date, "GIT_COMMITTER_DATE": date},
        )

    def finish(self, mtime: int) -> None:
        """Give every working-tree file, links included, the modification time `mtime`."""
        for dirpath, dirnames, filenames in os.walk(self.target):
            if Path(dirpath) == self.target and ".git" in dirnames:
                dirnames.remove(".git")
            # os.walk lists a symlink to a folder among dirnames and does not enter it.
            names = filenames + [d for d in dirnames if Path(dirpath, d).is_symlink()]
            for name in names:
                os.utime(Path(dirpath, name), (mtime, mtime), follow_symlinks=False)
