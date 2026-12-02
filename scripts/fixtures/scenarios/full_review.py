"""A merge stopped on one conflict, beside one change of every other kind."""

from __future__ import annotations

from lib import FIRST_DATE, Fixture

DESCRIPTION = "a stopped merge with one conflict and one change of every other kind"


def make(fx: Fixture) -> None:
    """Build in `fx`: a conflicted merge, then a modified, added, deleted, renamed and binary file.

    The other changes are made after the merge stops, as git allows `add` and `mv` during a
    merge, so the merge itself only ever touches the conflicted file.
    """
    fx.init()
    binary = bytes(range(256)) * 4
    fx.write("conflict.txt", b"first\nmiddle\nlast\n")
    fx.write("modified.txt", b"one\ntwo\nthree\n")
    fx.write("deleted.txt", b"this file\nwill be\ndeleted\n")
    fx.write("old_name.txt", b"".join(f"row {n}\n".encode() for n in range(1, 11)))
    fx.write("image.bin", binary)
    fx.commit("add files", FIRST_DATE)
    fx.conflicted_merge("conflict.txt")

    fx.write("modified.txt", b"one\ntwo changed\nthree\n")
    fx.write("added.txt", b"a file added to the index\n")
    fx.git("add", "added.txt")
    fx.remove("deleted.txt")
    fx.git("mv", "old_name.txt", "new_name.txt")
    fx.write("image.bin", binary[:500] + b"\x00\xff\x00\xff" + binary[504:])

