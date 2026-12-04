"""Tests of the `demo` fixture scenario, one group per acceptance criterion of S096 (AC1)."""

from __future__ import annotations

import re
from pathlib import Path

import pytest

from conftest import git, make_ok, run_make, snapshot

NAME = "demo"


@pytest.fixture
def repo(made):
    return made(NAME)


def status(repo: Path, home: Path) -> list[str]:
    """The short status lines, every untracked file listed."""
    out = git(repo, home, "status", "--porcelain=v1", "-uall").stdout.decode()
    return out.splitlines()


def head_files(repo: Path, home: Path) -> list[str]:
    return git(repo, home, "ls-tree", "-r", "--name-only", "HEAD").stdout.decode().split()


def test_ac1_list_names_demo_with_a_one_line_description():
    p = run_make("--list")
    assert p.returncode == 0, p.stderr
    lines = [line for line in p.stdout.splitlines() if line.startswith(f"{NAME}  ")]
    assert len(lines) == 1, p.stdout
    assert re.fullmatch(r"demo  \S.*[^ ]", lines[0]), lines


def test_ac1_one_commit_of_three_to_five_source_files(repo, home):
    assert git(repo, home, "rev-list", "--count", "HEAD").stdout.strip() == b"1"
    files = head_files(repo, home)
    assert 3 <= len(files) <= 5, files


def test_ac1_sources_in_two_or_more_languages(repo, home):
    suffixes = {Path(f).suffix for f in head_files(repo, home)}
    assert {".py", ".js"} <= suffixes, suffixes


def test_ac1_the_changes_are_two_modified_files_one_added_and_one_deleted(repo, home):
    # The end-to-end scenes of S096 walk the sidebar in this order.
    assert status(repo, home) == [
        " M src/app.py",
        "A  src/extra.py",
        " D src/legacy.py",
        " M web/site.js",
    ]


def test_ac1_the_comment_the_edit_scene_rewords_sits_on_the_first_change(repo, home):
    text = (repo / "src/app.py").read_text()
    assert "\n    # say hello\n" in text, text
    old = git(repo, home, "show", "HEAD:src/app.py").stdout.decode()
    assert "\n    # say hi\n" in old, old
    # Two changes in the file: the comment with its return line, then the last line.
    assert 'print(greet("world"))' in old
    assert 'print(greet("everyone"))' in text
    assert old.splitlines()[:4] == text.splitlines()[:4], "the first change is the comment"


def test_ac1_the_site_has_two_changes_and_the_legacy_module_a_known_text(repo, home):
    site = (repo / "web/site.js").read_text()
    assert 'const title = "Welcome back";' in site
    old = git(repo, home, "show", "HEAD:web/site.js").stdout.decode()
    assert 'const title = "Welcome";' in old
    assert site.splitlines()[1:3] == old.splitlines()[1:3], "the changes are two, apart"
    legacy = git(repo, home, "show", "HEAD:src/legacy.py").stdout.decode()
    assert legacy == '"""Kept for old callers."""\n\n\ndef old():\n    return 1\n'
    extra = (repo / "src/extra.py").read_text()
    assert extra.startswith('"""Added, not committed yet."""\n')


def test_ac1_two_runs_give_the_same_commit_status_bytes_and_times(tmp_path):
    a, b = tmp_path / "a" / "repo", tmp_path / "b" / "repo"
    a.parent.mkdir()
    b.parent.mkdir()
    make_ok(NAME, a)
    make_ok(NAME, b)
    sa, sb = snapshot(a), snapshot(b)
    assert sa.keys() == sb.keys()
    for name in sa:
        assert sa[name] == sb[name], f"{name} differs between runs"
    h = tmp_path / "h"
    for args in (("rev-parse", "HEAD"), ("status", "--porcelain=v2", "-uall"),
                 ("diff", "--cached", "--binary")):
        assert git(a, h, *args).stdout == git(b, h, *args).stdout, f"git {args} differs"
