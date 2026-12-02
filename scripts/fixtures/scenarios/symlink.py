"""A tracked symbolic link."""

from __future__ import annotations

from lib import FIRST_DATE, Fixture

DESCRIPTION = "a tracked symbolic link to a file"


def make(fx: Fixture) -> None:
    """Build in `fx`: a tracked symbolic link."""
    fx.init()
    fx.write("target.txt", b"the file the link points to\n")
    fx.symlink("link.txt", "target.txt")
    fx.commit("add file and link", FIRST_DATE)
