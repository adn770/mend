"""One file with a staged change and a further unstaged change."""

from __future__ import annotations

from lib import FIRST_DATE, Fixture

DESCRIPTION = "a file with both a staged and an unstaged change"


def make(fx: Fixture) -> None:
    """Build in `fx`: one file with a staged change and a further unstaged change."""
    fx.init()
    fx.write("story.txt", b"one\ntwo\nthree\nfour\n")
    fx.commit("add story", FIRST_DATE)
    fx.write("story.txt", b"one\ntwo, staged\nthree\nfour\n")
    fx.git("add", "story.txt")
    fx.write("story.txt", b"one\ntwo, staged\nthree\nfour, unstaged\n")
