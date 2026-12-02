"""A file of 60 000 lines with a few changes."""

from __future__ import annotations

from lib import FIRST_DATE, Fixture

DESCRIPTION = "a file of 60 000 lines with a few changes"

COUNT = 60_000


def make(fx: Fixture) -> None:
    """Build in `fx`: a file of 60 000 lines with a few changes."""
    fx.init()
    lines = [f"line {n}\n".encode() for n in range(1, COUNT + 1)]
    fx.write("large.txt", b"".join(lines))
    fx.commit("add large file", FIRST_DATE)
    for n in (99, 29_999, 59_000):
        lines[n] = f"line {n + 1}, changed\n".encode()
    fx.write("large.txt", b"".join(lines))
