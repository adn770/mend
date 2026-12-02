"""A UTF-16 file with a byte order mark, changed."""

from __future__ import annotations

from lib import FIRST_DATE, Fixture

DESCRIPTION = "a UTF-16 little-endian file with a byte order mark, changed"


def utf16(text: str) -> bytes:
    """`text` as UTF-16 little-endian after its byte order mark."""
    return b"\xff\xfe" + text.encode("utf-16-le")


def make(fx: Fixture) -> None:
    """Build in `fx`: a UTF-16 file with a byte order mark, changed."""
    fx.init()
    fx.write("utf16.txt", utf16("first line\nsecond line\n"))
    fx.commit("add UTF-16 file", FIRST_DATE)
    fx.write("utf16.txt", utf16("first line\nsecond line, changed\n"))
