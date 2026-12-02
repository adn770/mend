"""A repository with two commits and nothing changed."""

from __future__ import annotations

from lib import FIRST_DATE, SECOND_DATE, Fixture

DESCRIPTION = "a repository with history and a clean working tree"


def make(fx: Fixture) -> None:
    """Build in `fx`: a repository with two commits and nothing changed."""
    fx.init()
    fx.write("README.md", b"# Fixture\n\nA clean repository.\n")
    fx.write("src/main.c", b"int main(void)\n{\n\treturn 0;\n}\n")
    fx.commit("add readme and main", FIRST_DATE)
    fx.write("README.md", b"# Fixture\n\nA clean repository, second revision.\n")
    fx.commit("revise readme", SECOND_DATE)
