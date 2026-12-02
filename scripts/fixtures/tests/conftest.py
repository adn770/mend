"""Shared helpers for the fixture script tests (S069)."""

from __future__ import annotations

import importlib.util
import os
import subprocess
import sys
from pathlib import Path
from types import ModuleType

import pytest

MAKE = Path(__file__).resolve().parent.parent / "make.py"

# AC5: the scenarios the catalogue must hold.
REQUIRED = [
    "clean", "modified", "staged-and-unstaged", "untracked", "deleted", "renamed", "binary",
    "conflict", "crlf", "latin1", "utf16-bom", "wide-chars", "long-lines", "large-file",
    "symlink", "many-files", "no-index",
]
# Scenarios that are a git repository (all but no-index).
REPOS = [n for n in REQUIRED if n != "no-index"]


def isolated_env(home: Path) -> dict[str, str]:
    """The environment a test uses to inspect a fixture with git, free of user config."""
    env = dict(os.environ)
    empty = home / "empty-gitconfig"
    home.mkdir(parents=True, exist_ok=True)
    empty.write_text("")
    env.update(
        HOME=str(home),
        GIT_CONFIG_GLOBAL=str(empty),
        GIT_CONFIG_NOSYSTEM="1",
        GIT_OPTIONAL_LOCKS="0",
    )
    return env


def run_make(*args: str, env: dict[str, str] | None = None) -> subprocess.CompletedProcess:
    """Run make.py with the current interpreter and capture text output."""
    return subprocess.run(
        [sys.executable, str(MAKE), *args], capture_output=True, text=True, env=env
    )


def make_ok(scenario: str, target: Path, env: dict[str, str] | None = None) -> Path:
    """Make a scenario, failing the test with make.py's stderr if it does not exit 0."""
    p = run_make(scenario, str(target), env=env)
    assert p.returncode == 0, f"make.py {scenario} exited {p.returncode}: {p.stderr}"
    return target


def git(target: Path, home: Path, *args: str, check: bool = True) -> subprocess.CompletedProcess:
    """Run git in a fixture under an isolated environment."""
    p = subprocess.run(
        ["git", "-C", str(target), *args],
        capture_output=True,
        env=isolated_env(home),
    )
    if check:
        assert p.returncode == 0, f"git {args} failed: {p.stderr!r}"
    return p


def tree_files(root: Path) -> list[Path]:
    """Every file or symlink under root, outside .git, as sorted relative paths."""
    out = []
    for dirpath, dirnames, filenames in os.walk(root):
        if ".git" in dirnames and Path(dirpath) == root:
            dirnames.remove(".git")
        for f in filenames:
            out.append(Path(dirpath, f).relative_to(root))
        for d in dirnames:
            p = Path(dirpath, d)
            if p.is_symlink():
                out.append(p.relative_to(root))
    return sorted(out)


def snapshot(target: Path) -> dict[str, tuple[bytes, int]]:
    """Every working-tree file of a fixture, by relative path: its bytes (a link's target) and
    its modification time in nanoseconds."""
    out = {}
    for rel in tree_files(target):
        p = target / rel
        st = p.lstat()
        data = os.readlink(p).encode() if p.is_symlink() else p.read_bytes()
        out[str(rel)] = (data, st.st_mtime_ns)
    return out


def load_make(monkeypatch) -> ModuleType:
    """Import make.py in this process without writing bytecode beside it.

    make.py puts its folder on `sys.path`; the test's copy of the path is restored afterwards.
    """
    monkeypatch.setattr(sys, "dont_write_bytecode", True)
    monkeypatch.setattr(sys, "path", list(sys.path))
    spec = importlib.util.spec_from_file_location("make_under_test", MAKE)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


@pytest.fixture
def home(tmp_path: Path) -> Path:
    """A throwaway HOME for inspecting fixtures."""
    return tmp_path / "inspect-home"


@pytest.fixture
def made(tmp_path: Path):
    """Factory: make a scenario in a fresh folder and return that folder."""
    count = [0]

    def _make(scenario: str) -> Path:
        count[0] += 1
        target = tmp_path / f"fx{count[0]}" / "repo"
        target.parent.mkdir()
        return make_ok(scenario, target)

    return _make
