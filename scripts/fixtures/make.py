#!/usr/bin/env python3
"""Make a named fixture repository: `make.py <scenario> <dir>` or `make.py --list` (S069).

Each scenario is a module in `scenarios/`, named after the scenario with `_` for `-`, holding a
one-line `DESCRIPTION` and a `make(fixture)` function (D072). Git runs with a HOME and an empty
global configuration inside a temporary work area, removed when the fixture is made.
"""

from __future__ import annotations

import importlib
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path
from types import ModuleType

HERE = Path(__file__).resolve().parent
# The scripts must write nothing beside themselves, not even bytecode caches.
sys.dont_write_bytecode = True
if str(HERE) not in sys.path:
    sys.path.insert(0, str(HERE))

from lib import Fixture, FixtureError  # noqa: E402

USAGE = "usage: make.py <scenario> <dir> | make.py --list"
# Working-tree files get this modification time: 2026-01-02 00:00:00 UTC.
MTIME = 1767312000


def scenarios() -> dict[str, ModuleType]:
    """Every scenario module, by scenario name."""
    found = {}
    for path in (HERE / "scenarios").glob("*.py"):
        if path.stem.startswith("_"):
            continue
        found[path.stem.replace("_", "-")] = importlib.import_module(f"scenarios.{path.stem}")
    return found


def fail(message: str) -> int:
    """Report a usage problem on one line of standard error."""
    print(f"make.py: {message}", file=sys.stderr)
    return 2


def target_problem(target: Path) -> str | None:
    """Why `target` cannot receive a fixture, or None when it can."""
    # A dangling symlink does not exist for `exists`, yet nothing can be made in its place.
    if (target.exists() or target.is_symlink()) and not target.is_dir():
        return f"{target} exists and is not a folder"
    if target.is_dir() and any(target.iterdir()):
        return f"{target} is not empty"
    if not target.exists() and not target.parent.is_dir():
        return f"the folder holding {target} does not exist"
    return None


def main(argv: list[str]) -> int:
    """Run the command line; returns the process exit status."""
    catalogue = scenarios()
    if argv == ["--list"]:
        for name in sorted(catalogue):
            print(f"{name}  {catalogue[name].DESCRIPTION}")
        return 0
    if len(argv) != 2:
        return fail(USAGE)
    name, folder = argv
    module = catalogue.get(name)
    if module is None:
        return fail(f"unknown scenario {name!r} (see make.py --list)")
    target = Path(folder).absolute()
    problem = target_problem(target)
    if problem is not None:
        return fail(problem)

    created = not target.is_dir()
    try:
        target.mkdir(exist_ok=True)
        with tempfile.TemporaryDirectory(prefix="mend-fixture-") as work:
            fixture = Fixture(target, Path(work))
            module.make(fixture)
            fixture.finish(MTIME)
    except subprocess.CalledProcessError as e:
        undo(target, created)
        return failed(f"{' '.join(e.cmd)} failed: {first_line(e.stderr)}")
    except (OSError, FixtureError) as e:
        undo(target, created)
        return failed(str(e))
    return 0


def failed(message: str) -> int:
    """Report a scenario that could not be made on one line of standard error."""
    print(f"make.py: {message}", file=sys.stderr)
    return 1


def first_line(output: bytes | None) -> str:
    """The first non-blank line of a command's output, or a placeholder."""
    lines = (output or b"").decode(errors="replace").strip().splitlines()
    return lines[0] if lines else "(no message)"


def undo(target: Path, created: bool) -> None:
    """Take away what a failed run made: the target if it made it, else its contents."""
    if created:
        shutil.rmtree(target, ignore_errors=True)
        return
    for child in target.iterdir():
        if child.is_dir() and not child.is_symlink():
            shutil.rmtree(child, ignore_errors=True)
        else:
            child.unlink(missing_ok=True)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
