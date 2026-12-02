"""240 files in nested folders, all changed."""

from __future__ import annotations

from lib import FIRST_DATE, Fixture

DESCRIPTION = "240 changed files in nested folders"


def paths() -> list[str]:
    """The 240 file paths, three levels deep."""
    return [
        f"dir{a}/sub{b}/file{c:02}.txt" for a in range(4) for b in range(6) for c in range(10)
    ]


def make(fx: Fixture) -> None:
    """Build in `fx`: 240 files in nested folders, all changed."""
    fx.init()
    for path in paths():
        fx.write(path, f"{path}\noriginal\n".encode())
    fx.commit("add many files", FIRST_DATE)
    for path in paths():
        fx.write(path, f"{path}\nchanged\n".encode())
