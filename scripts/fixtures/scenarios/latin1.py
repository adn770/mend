"""A Latin-1 file that is not valid UTF-8, changed."""

from __future__ import annotations

from lib import FIRST_DATE, Fixture

DESCRIPTION = "a Latin-1 encoded file, changed"


def make(fx: Fixture) -> None:
    """Build in `fx`: a Latin-1 file that is not valid UTF-8, changed."""
    fx.init()
    fx.write("latin1.txt", "café\nnaïve\ngarçon\n".encode("latin-1"))
    fx.commit("add Latin-1 file", FIRST_DATE)
    fx.write("latin1.txt", "café\nnaïve\ngarçons à l'école\n".encode("latin-1"))
