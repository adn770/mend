"""A tracked file removed from the working tree."""

from __future__ import annotations

from lib import FIRST_DATE, Fixture

DESCRIPTION = "a tracked file deleted from the working tree"


def make(fx: Fixture) -> None:
    """Build in `fx`: a tracked file removed from the working tree."""
    fx.init()
    fx.write("keep.txt", b"this file stays\n")
    fx.write("gone.txt", b"this file\nwill be\ndeleted\n")
    fx.commit("add two files", FIRST_DATE)
    fx.remove("gone.txt")
