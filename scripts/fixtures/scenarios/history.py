"""A repository with a history: a root commit, renames, a merge, tags, and many commits."""

from __future__ import annotations

from datetime import datetime, timedelta

from lib import BRANCH, EMAIL, FIRST_DATE, NAME, Fixture

DESCRIPTION = "a history of over 520 commits with a rename, a binary file, tags and a merge"

# The root commit is at FIRST_DATE; each commit after it is one hour later than the one before.
START = datetime.fromisoformat(FIRST_DATE)
# fast-import writes the root commit (number 0, at START) and then BULK commits numbered 1 to
# BULK, so BULK + 1 commits in all, older than the newest 20. Right after the import the root
# is main~BULK, which is where the tag v0.1 goes.
BULK = 520
ADA = "Ada Author <ada@example.invalid>"

APP = b"".join(
    line.encode() + b"\n"
    for line in [
        '"""A small application."""',
        "",
        "",
        "def greet(name):",
        '    return f"hello, {name}"',
        "",
        "",
        "def main():",
        '    print(greet("world"))',
        "",
        "",
        'if __name__ == "__main__":',
        "    main()",
    ]
)

LONG_SUBJECT = (
    "rework how the application greets people so that every name it is given is greeted"
    " in full, politely and only once"
)
LONG_LINE = "a line much longer than a terminal: " + "the greeting grows, " * 9 + "and stops."
LONG_MESSAGE = (
    f"{LONG_SUBJECT}\n\n"
    "The first paragraph says why the change was made, over two lines\n"
    "of ordinary width.\n\n"
    f"{LONG_LINE}\n\n"
    "The third paragraph closes the message.\n"
)


def when(hour: int, minutes: int = 0) -> datetime:
    """The moment `hour` hours and `minutes` minutes after START."""
    return START + timedelta(hours=hour, minutes=minutes)


def raw(hour: int) -> str:
    """The date `hour` hours after START in git's raw format, the one fast-import reads."""
    return f"{int(when(hour).timestamp())} +0000"


class Clock:
    """The dates of the commits made one by one, an hour apart, after the bulk ones."""

    def __init__(self, hour: int) -> None:
        self.hour = hour

    def tick(self) -> str:
        """The next commit's date, one hour after the previous one, as an ISO string."""
        self.hour += 1
        return when(self.hour).isoformat()

    def before(self, minutes: int) -> str:
        """The date `minutes` minutes before the last date `tick` gave, as an ISO string."""
        return when(self.hour, -minutes).isoformat()


def data(payload: bytes) -> bytes:
    """A fast-import `data` command holding `payload`."""
    return b"data %d\n%s\n" % (len(payload), payload)


def bulk_history() -> bytes:
    """A fast-import stream of the root commit and the BULK commits after it, on main."""
    out = []
    for n in range(BULK + 1):
        ident = f"{NAME} <{EMAIL}> {raw(n)}".encode()
        out.append(b"commit refs/heads/%s\n" % BRANCH.encode())
        out.append(b"author %s\ncommitter %s\n" % (ident, ident))
        if n == 0:
            out.append(data(b"add the readme and the application"))
            out.append(b"M 100644 inline README.md\n" + data(b"# history\n\nA fixture.\n"))
            out.append(b"M 100644 inline src/app.py\n" + data(APP))
        else:
            out.append(data(b"record change %d" % n))
            out.append(b"M 100644 inline CHANGES.txt\n" + data(b"change %d\n" % n))
    return b"".join(out)


def make(fx: Fixture) -> None:
    """Build in `fx`: the history of D076 (S083).

    The root and the bulk of the commits come from fast-import; the newest commits, which hold
    every case history mode must show, are made one by one, an hour apart.
    """
    fx.init()
    fx.git("fast-import", "--quiet", stdin=bulk_history())
    fx.git("reset", "-q", "--hard")
    fx.git("tag", "v0.1", f"{BRANCH}~{BULK}")
    clock = Clock(BULK)

    fx.git("mv", "src/app.py", "src/main.py")
    fx.write("src/main.py", APP.replace(b"hello", b"hello there"))
    fx.commit("rename the application to main", clock.tick())

    fx.write("assets/logo.png", b"\x89PNG\r\n\x1a\n" + bytes(range(256)) * 2)
    fx.write("run.sh", b"#!/bin/sh\nexec python3 src/main.py\n")
    fx.commit("add the logo and the run script", clock.tick())

    (fx.target / "run.sh").chmod(0o755)
    fx.commit("make the run script executable", clock.tick())

    fx.write("docs/guide.md", b"# Guide\n\nRun `run.sh`.\n")
    fx.write("docs/index.md", b"# Documentation\n\n- [Guide](guide.md)\n")
    fx.commit("add the documentation", clock.tick())

    fx.write("docs/guide.md", b"# Guide\n\nRun `run.sh` to be greeted.\n")
    fx.write("src/main.py", APP.replace(b"hello", b"hello there").replace(b"world", b"reader"))
    fx.commit("greet the reader and say so in the guide", clock.tick())

    # Written by Ada half an hour before the fixture commits it.
    committed = clock.tick()
    ada_date = clock.before(30)
    fx.write("README.md", b"# history\n\nA fixture with a history.\n")
    fx.commit("describe the fixture in the readme", committed, ADA, ada_date)

    fx.write("src/main.py", APP.replace(b"hello", b"hello there").replace(b"world", b"you"))
    fx.commit(LONG_MESSAGE, clock.tick())

    fx.git("switch", "-q", "-c", "topic")
    fx.write("src/main.py", APP.replace(b"hello", b"hello there").replace(b"world", b"topic"))
    fx.commit("greet the topic", clock.tick())
    fx.write("docs/topic.md", b"# Topic\n\nWork done on a branch.\n")
    fx.commit("document the topic", clock.tick())
    fx.git("switch", "-q", BRANCH)

    merged = clock.tick()
    fx.merge_no_ff("topic", merged)
    fx.tag_annotated("v1.0", "version 1.0", merged)
