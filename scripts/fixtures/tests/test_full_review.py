"""Tests of the `full-review` fixture scenario, one group per acceptance criterion of S076."""

from __future__ import annotations

import os
import re
from pathlib import Path

import pytest

from conftest import git, load_make, make_ok, run_make, snapshot

NAME = "full-review"


def v2_entries(target: Path, home: Path) -> list[str]:
    """The entry lines of `git status --porcelain=v2` with every untracked file listed."""
    out = git(target, home, "status", "--porcelain=v2", "-uall").stdout.decode()
    return [line for line in out.splitlines() if not line.startswith("#")]


def entries_with(lines: list[str], prefix: str) -> list[str]:
    return [line for line in lines if line.startswith(prefix)]


def path_of(line: str) -> str:
    """The (new) path of one porcelain v2 entry line, without a rename's old path."""
    fields = {"1": 8, "2": 9, "u": 10}[line[0]]
    return line.split(" ", fields)[fields].split("\t")[0]


@pytest.fixture
def repo(made):
    return made(NAME)


# ---- AC1: one entry of each kind and one conflict -----------------------------------------


def test_ac1_repository_is_in_the_middle_of_a_merge(repo, home):
    assert git(repo, home, "rev-parse", "-q", "--verify", "MERGE_HEAD").returncode == 0


def test_ac1_exactly_one_file_has_a_merge_conflict(repo, home):
    lines = entries_with(v2_entries(repo, home), "u ")
    assert len(lines) == 1, lines
    assert lines[0].split(" ")[1] == "UU", lines
    assert b"<<<<<<<" in (repo / path_of(lines[0])).read_bytes()


def test_ac1_a_modified_text_file_in_the_working_tree(repo, home):
    lines = entries_with(v2_entries(repo, home), "1 .M")
    texts = [line for line in lines if b"\0" not in (repo / path_of(line)).read_bytes()]
    assert len(texts) == 1, lines


def test_ac1_a_file_added_to_the_index(repo, home):
    lines = entries_with(v2_entries(repo, home), "1 A.")
    assert len(lines) == 1, lines


def test_ac1_a_tracked_file_deleted_from_the_working_tree(repo, home):
    lines = entries_with(v2_entries(repo, home), "1 .D")
    assert len(lines) == 1, lines
    assert not (repo / path_of(lines[0])).exists()


def test_ac1_a_renamed_file_with_the_rename_staged(repo, home):
    lines = entries_with(v2_entries(repo, home), "2 R.")
    assert len(lines) == 1, lines
    new, old = lines[0].split(" ", 9)[9].split("\t")
    assert new != old
    assert (repo / new).exists() and not (repo / old).exists()


def test_ac1_a_changed_binary_file(repo, home):
    lines = entries_with(v2_entries(repo, home), "1 .M")
    binaries = [line for line in lines if b"\0" in (repo / path_of(line)).read_bytes()]
    assert len(binaries) == 1, lines
    head = git(repo, home, "show", f"HEAD:{path_of(binaries[0])}").stdout
    assert head != (repo / path_of(binaries[0])).read_bytes()


def test_ac1_one_entry_of_each_kind_and_no_other_entry(repo, home):
    lines = v2_entries(repo, home)
    kinds = sorted(" ".join(line.split(" ")[:2]) for line in lines)
    assert kinds == ["1 .D", "1 .M", "1 .M", "1 A.", "2 R.", "u UU"], lines


def test_ac1_the_kinds_are_different_files(repo, home):
    paths = [path_of(line) for line in v2_entries(repo, home)]
    assert len(paths) == len(set(paths)), paths


def test_ac1_no_untracked_or_ignored_files(repo, home):
    out = git(repo, home, "status", "--porcelain=v2", "-uall", "--ignored").stdout.decode()
    assert not [line for line in out.splitlines() if line[:1] in "?!"], out


def test_ac1_a_merge_that_does_not_conflict_is_refused(tmp_path, monkeypatch):
    # The helper full-review stops its merge with must refuse a merge that goes through.
    make = load_make(monkeypatch)
    target, work = tmp_path / "repo", tmp_path / "work"
    target.mkdir()
    work.mkdir()
    fx = make.Fixture(target, work)
    fx.init()
    fx.write("a.txt", b"a\n")
    fx.commit("add a", "2026-01-01T10:00:00+00:00")
    fx.git("switch", "-q", "-c", "topic")
    fx.write("b.txt", b"b\n")
    fx.commit("add b", "2026-01-01T11:00:00+00:00")
    fx.git("switch", "-q", "main")
    with pytest.raises(make.FixtureError, match="exited 0 without the expected conflict"):
        fx.merge_stopping_on_conflict("topic")


# ---- AC2: listed, and the same twice -------------------------------------------------------


def test_ac2_list_names_full_review_with_a_one_line_description():
    p = run_make("--list")
    assert p.returncode == 0, p.stderr
    lines = [line for line in p.stdout.splitlines() if line.startswith(f"{NAME}  ")]
    assert len(lines) == 1, p.stdout
    assert re.fullmatch(r"full-review  \S.*[^ ]", lines[0]), lines


def test_ac2_two_runs_give_the_same_commits_status_bytes_and_times(tmp_path):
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
    for args in (
        ("rev-parse", "HEAD"),
        ("rev-parse", "MERGE_HEAD"),
        ("log", "--all", "--format=%H"),
        ("status", "--porcelain=v2", "-uall"),
        ("diff", "--cached", "--binary"),
    ):
        assert git(a, h, *args).stdout == git(b, h, *args).stdout, f"git {args} differs"


def test_ac2_working_tree_files_have_the_fixed_time(repo, monkeypatch):
    mtime = load_make(monkeypatch).MTIME
    times = {os.lstat(repo / p).st_mtime_ns for p in snapshot(repo) if p}
    assert times == {mtime * 10**9}, times
