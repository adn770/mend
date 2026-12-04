"""Bytecode folders under scripts/fixtures, recorded before a run and compared after it (S092)."""

from __future__ import annotations

import stat
from collections.abc import Callable
from pathlib import Path


def snapshot(root: Path) -> dict[Path, int]:
    """Every `__pycache__` folder and every file inside one under `root`, outside `root/tests`,
    with its modification time in nanoseconds; one that vanishes while it is recorded, as a
    parallel run may remove it, is left out."""
    tests = root / "tests"
    found: dict[Path, int] = {}
    for folder in root.rglob("__pycache__"):
        if tests in folder.parents:
            continue
        stamp = _stamp(folder, stat.S_ISDIR)
        if stamp is None:
            continue
        found[folder] = stamp
        for entry in folder.rglob("*"):
            stamp = _stamp(entry, stat.S_ISREG)
            if stamp is not None:
                found[entry] = stamp
    return found


def _stamp(path: Path, kind: Callable[[int], bool]) -> int | None:
    """The modification time of `path` when it is of `kind`; `None` when it is not or is gone."""
    try:
        status = path.stat()
    except FileNotFoundError:
        return None
    return status.st_mtime_ns if kind(status.st_mode) else None


def changes(before: dict[Path, int], after: dict[Path, int]) -> list[Path]:
    """The paths of `after` that are not in `before` or whose modification time differs."""
    return sorted(path for path, stamp in after.items() if before.get(path) != stamp)
