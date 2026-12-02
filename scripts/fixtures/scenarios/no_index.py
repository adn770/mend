"""Two plain folders to compare, no repository."""

from __future__ import annotations

from lib import Fixture

DESCRIPTION = "two plain folders left/ and right/, no repository"


def make(fx: Fixture) -> None:
    """Build in `fx`: two plain folders to compare, no repository."""
    fx.write("left/same.txt", b"the same on both sides\n")
    fx.write("right/same.txt", b"the same on both sides\n")
    fx.write("left/changed.txt", b"one\ntwo\nthree\n")
    fx.write("right/changed.txt", b"one\ntwo, changed\nthree\n")
    fx.write("left/only_left.txt", b"only on the left\n")
    fx.write("right/only_right.txt", b"only on the right\n")
