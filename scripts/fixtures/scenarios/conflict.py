"""A merge stopped on one conflicted file."""

from __future__ import annotations

from lib import FIRST_DATE, SECOND_DATE, THIRD_DATE, Fixture, FixtureError

DESCRIPTION = "an unmerged merge with one conflicted file"


def make(fx: Fixture) -> None:
    """Build in `fx`: a merge stopped on one conflicted file."""
    fx.init()
    fx.write("shared.txt", b"first\nmiddle\nlast\n")
    fx.write("other.txt", b"untouched by the conflict\n")
    fx.commit("add files", FIRST_DATE)
    fx.git("switch", "-q", "-c", "topic")
    fx.write("shared.txt", b"first\nmiddle from topic\nlast\n")
    fx.commit("change middle on topic", SECOND_DATE)
    fx.git("switch", "-q", "main")
    fx.write("shared.txt", b"first\nmiddle from main\nlast\n")
    fx.commit("change middle on main", THIRD_DATE)
    # The merge stops on the conflict and exits 1, which is the state wanted; anything else
    # (another exit status, or no unmerged file) means the scenario was not made.
    merge = fx.git("merge", "--no-edit", "topic", check=False)
    unmerged = fx.git("ls-files", "--unmerged").stdout
    if merge.returncode != 1 or not unmerged:
        detail = merge.stderr.decode(errors="replace").strip().splitlines()
        raise FixtureError(
            f"git merge exited {merge.returncode} without the expected conflict"
            + (f": {detail[0]}" if detail else "")
        )
