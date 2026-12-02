"""CJK, emoji and tabs, changed."""

from __future__ import annotations

from lib import FIRST_DATE, Fixture

DESCRIPTION = "CJK characters, emoji and tabs, changed"


def make(fx: Fixture) -> None:
    """Build in `fx`: CJK, emoji and tabs, changed."""
    fx.init()
    fx.write("wide.txt", "中文文本\n\tindented\n\U0001f600 smile\n".encode())
    fx.commit("add wide characters", FIRST_DATE)
    fx.write(
        "wide.txt",
        "中文文本。\n\tindented\tand tabbed\n\U0001f600 smile \U0001f389\n"
        .encode(),
    )
