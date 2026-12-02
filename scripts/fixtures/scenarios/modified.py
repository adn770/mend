"""Tracked files changed in the working tree, nothing staged."""

from __future__ import annotations

from lib import FIRST_DATE, Fixture

DESCRIPTION = "tracked files changed in the working tree, nothing staged"

LINES = [f"line {n}\n".encode() for n in range(1, 21)]


def make(fx: Fixture) -> None:
    """Build in `fx`: tracked files changed in the working tree, nothing staged."""
    fx.init()
    fx.write("notes.txt", b"".join(LINES))
    fx.write("src/app.py", b"def main():\n    print('hello')\n")
    fx.commit("add notes and app", FIRST_DATE)
    changed = list(LINES)
    changed[4] = b"line 5, changed\n"
    del changed[10]
    changed.insert(15, b"an inserted line\n")
    fx.write("notes.txt", b"".join(changed))
    fx.write("src/app.py", b"def main():\n    print('hello, world')\n")
