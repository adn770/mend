"""Tests of the `demo` fixture scenario: S096 AC1, and S097 AC1 (the Rust file of the bands scene)."""

from __future__ import annotations

import hashlib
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


def test_ac1_the_changes_are_three_modified_files_one_added_and_one_deleted(repo, home):
    # The end-to-end scenes of S096 and S097 walk the sidebar in this order.
    assert status(repo, home) == [
        " M src/app.py",
        " M src/config.rs",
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


# ---- S097 AC1: a Rust source file of about 150 lines with six to eight changes ---------------

RUST = "src/config.rs"


def hunks(repo: Path, home: Path) -> list[tuple[int, int, int, int]]:
    """The hunks of the Rust file's working-tree diff, with no context: (old start, old count,
    new start, new count); a count omitted in git's header is 1."""
    out = git(repo, home, "diff", "-U0", "--", RUST).stdout.decode()
    found = []
    for line in out.splitlines():
        m = re.match(r"@@ -(\d+)(?:,(\d+))? \+(\d+)(?:,(\d+))? @@", line)
        if m:
            old, old_n, new, new_n = m.groups()
            found.append((int(old), int(old_n or 1), int(new), int(new_n or 1)))
    return found


def test_ac1_s097_a_rust_file_of_140_to_160_lines_is_modified_in_the_working_tree(repo, home):
    assert RUST in head_files(repo, home)
    assert f" M {RUST}" in status(repo, home)
    lines = (repo / RUST).read_text().splitlines()
    assert 140 <= len(lines) <= 160, len(lines)
    old = git(repo, home, "show", f"HEAD:{RUST}").stdout.decode().splitlines()
    assert 130 <= len(old) <= 170, len(old)
    assert all("\t" not in line for line in lines), "spaces only, so the panes show it as is"
    assert any(line.lstrip().startswith(("fn ", "pub fn ")) for line in lines), "Rust source"


def test_ac1_s097_six_to_eight_changes_spread_through_the_file(repo, home):
    found = hunks(repo, home)
    assert 6 <= len(found) <= 8, found
    lines = len((repo / RUST).read_text().splitlines())
    starts = [new for _, _, new, _ in found]
    # Spread: one in the first third, one in the last third, none of them bunched together.
    assert starts[0] <= lines // 3 and starts[-1] > 2 * lines // 3, (starts, lines)
    assert all(b - a >= 5 for a, b in zip(starts, starts[1:])), starts


def test_ac1_s097_the_first_change_is_within_the_first_19_lines(repo, home):
    # The pane opens on the first change, centred: from the file's top while that change is
    # within the first 19 lines, which the bands scene (AC2, from the top) needs.
    assert hunks(repo, home)[0][2] <= 19, hunks(repo, home)


def test_ac1_s097_the_changes_add_delete_reword_and_turn_three_lines_into_seven(repo, home):
    found = hunks(repo, home)
    assert any(old_n == 0 and new_n >= 2 for _, old_n, _, new_n in found), f"added: {found}"
    assert any(old_n >= 2 and new_n == 0 for _, old_n, _, new_n in found), f"deleted: {found}"
    assert any(old_n == new_n >= 1 for _, old_n, _, new_n in found), f"reworded: {found}"
    assert any((old_n, new_n) == (3, 7) for _, old_n, _, new_n in found), f"three to seven: {found}"


def word_diff_hunks(repo: Path, home: Path) -> list[tuple[tuple[int, int], list[str]]]:
    """The hunks of the Rust file's `--word-diff=porcelain` diff, with no context: (old count,
    new count) and the hunk's fragment lines, each starting with `-`, `+`, ` ` or `~`."""
    out = git(repo, home, "diff", "-U0", "--word-diff=porcelain", "--", RUST).stdout.decode()
    found: list[tuple[tuple[int, int], list[str]]] = []
    for line in out.splitlines():
        m = re.match(r"@@ -\d+(?:,(\d+))? \+\d+(?:,(\d+))? @@", line)
        if m:
            old_n, new_n = m.groups()
            found.append(((int(old_n or 1), int(new_n or 1)), []))
        elif found:
            found[-1][1].append(line)
    return found


def test_ac1_s097_reworded_lines_change_words_not_whole_lines(repo, home):
    # A reworded line is a hunk that keeps its line count, and `git diff --word-diff` shows it
    # as words taken out, words put in and words the two versions share on the same line.
    reworded = [
        fragments
        for (old_n, new_n), fragments in word_diff_hunks(repo, home)
        if old_n == new_n
        and any(f.startswith("-") for f in fragments)
        and any(f.startswith("+") for f in fragments)
        and any(f.startswith(" ") and f.strip() for f in fragments)
    ]
    assert reworded, f"no reworded line: {word_diff_hunks(repo, home)}"


def test_ac1_s097_the_other_files_are_unchanged(repo, home):
    assert RUST in head_files(repo, home)  # the fixture holds the Rust file as well
    sha = lambda data: hashlib.sha256(data).hexdigest()
    assert sha((repo / "src/app.py").read_bytes()) == (
        "93d593316d1793287f51a06d7eb99b95ecc52aeadf767719865a509341e18f6c")
    assert sha((repo / "src/extra.py").read_bytes()) == (
        "9214eda29c9202231bf04743f520301edd15b99f993e6b259b93d83c39371a2c")
    assert sha((repo / "web/site.js").read_bytes()) == (
        "31aa35213d2df8162c30e0b3ae09201d35c4b8e3971fb14e0d0d12187d90dc83")
    old = lambda name: sha(git(repo, home, "show", f"HEAD:{name}").stdout)
    assert old("src/legacy.py") == "b4615641381561001b5dea96ac55970783628d18925a907404b781ad64ce4e06"
    assert old("src/app.py") == "44d3205b4c2ab3da8b6de99a232ba46df480a4f51fd99f2517a975b8cee92fa3"
    assert old("web/site.js") == "1f8f31b45d4efbb29ca2f10a3aaa6c23afbfca3744fae74f7f1e9bb4dfaf4623"
