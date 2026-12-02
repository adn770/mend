"""Lines far wider than any terminal, changed."""

from __future__ import annotations

from lib import FIRST_DATE, Fixture

DESCRIPTION = "lines of several thousand characters, changed"


def make(fx: Fixture) -> None:
    """Build in `fx`: lines far wider than any terminal, changed."""
    fx.init()
    long = b"".join(f"word{n} ".encode() for n in range(1000))
    fx.write("long.txt", b"short line\n" + long + b"\nanother short line\n")
    fx.commit("add long lines", FIRST_DATE)
    fx.write("long.txt", b"short line\n" + long + b"changed at the end\nanother short line\n")
