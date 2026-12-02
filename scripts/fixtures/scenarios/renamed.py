"""A tracked file renamed and the rename staged."""

from __future__ import annotations

from lib import FIRST_DATE, Fixture

DESCRIPTION = "a tracked file renamed, the rename staged"


def make(fx: Fixture) -> None:
    """Build in `fx`: a tracked file renamed and the rename staged."""
    fx.init()
    fx.write("old_name.txt", b"".join(f"row {n}\n".encode() for n in range(1, 11)))
    fx.commit("add file", FIRST_DATE)
    fx.git("mv", "old_name.txt", "new_name.txt")
