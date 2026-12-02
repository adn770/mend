"""New files that git does not track yet."""

from __future__ import annotations

from lib import FIRST_DATE, Fixture

DESCRIPTION = "new files that git does not track"


def make(fx: Fixture) -> None:
    """Build in `fx`: new files that git does not track yet."""
    fx.init()
    fx.write("tracked.txt", b"already tracked\n")
    fx.commit("add tracked file", FIRST_DATE)
    fx.write("new.txt", b"a new file\n")
    fx.write("drafts/idea.md", b"# Idea\n\nNot added yet.\n")
