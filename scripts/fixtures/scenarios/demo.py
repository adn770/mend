"""A small project with several kinds of change, filmed by the demo scenes (S096, D078)."""

from __future__ import annotations

from lib import FIRST_DATE, Fixture

DESCRIPTION = "a small Python and JavaScript project: modified, added and deleted files"

APP = b'''"""A tiny greeter."""


def greet(name):
    # say hi
    return "hi, " + name


print(greet("world"))
'''

APP_CHANGED = b'''"""A tiny greeter."""


def greet(name):
    # say hello
    return "hello, " + name + "!"


print(greet("everyone"))
'''

LEGACY = b'''"""Kept for old callers."""


def old():
    return 1
'''

SITE = b"""const title = "Welcome";

function show(name) {
  return title + ", " + name;
}
"""

SITE_CHANGED = b"""const title = "Welcome back";

function show(name) {
  return title + ", " + name + "!";
}
"""

EXTRA = b'''"""Added, not committed yet."""


def extra():
    return 2
'''


def make(fx: Fixture) -> None:
    """Build in `fx`: two modified files, one staged addition and one deleted file."""
    fx.init()
    fx.write("src/app.py", APP)
    fx.write("src/legacy.py", LEGACY)
    fx.write("web/site.js", SITE)
    fx.commit("add the greeter, the site and the legacy module", FIRST_DATE)
    # The edit scene rewords the comment on app.py's first change.
    fx.write("src/app.py", APP_CHANGED)
    fx.write("web/site.js", SITE_CHANGED)
    fx.write("src/extra.py", EXTRA)
    fx.git("add", "src/extra.py")
    fx.remove("src/legacy.py")
