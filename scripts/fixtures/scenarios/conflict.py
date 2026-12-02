"""A merge stopped on one conflicted file."""

from __future__ import annotations

from lib import FIRST_DATE, Fixture

DESCRIPTION = "an unmerged merge with one conflicted file"


def make(fx: Fixture) -> None:
    """Build in `fx`: a merge stopped on one conflicted file."""
    fx.init()
    fx.write("shared.txt", b"first\nmiddle\nlast\n")
    fx.write("other.txt", b"untouched by the conflict\n")
    fx.commit("add files", FIRST_DATE)
    fx.conflicted_merge("shared.txt")
