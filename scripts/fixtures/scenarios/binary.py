"""A tracked binary file changed in the working tree."""

from __future__ import annotations

from lib import FIRST_DATE, Fixture

DESCRIPTION = "a binary file with NUL bytes, changed"


def make(fx: Fixture) -> None:
    """Build in `fx`: a tracked binary file changed in the working tree."""
    fx.init()
    data = bytes(range(256)) * 4
    fx.write("image.bin", data)
    fx.write("readme.txt", b"a text file beside the binary one\n")
    fx.commit("add binary", FIRST_DATE)
    fx.write("image.bin", data[:500] + b"\x00\xff\x00\xff" + data[504:])
