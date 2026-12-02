"""A file with CRLF line endings, changed."""

from __future__ import annotations

from lib import FIRST_DATE, Fixture

DESCRIPTION = "a file with CRLF line endings, changed"


def make(fx: Fixture) -> None:
    """Build in `fx`: a file with CRLF line endings, changed."""
    fx.init()
    fx.write("windows.txt", b"alpha\r\nbeta\r\ngamma\r\n")
    fx.commit("add CRLF file", FIRST_DATE)
    fx.write("windows.txt", b"alpha\r\nbeta, changed\r\ngamma\r\ndelta\r\n")
