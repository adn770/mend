"""Tests of scripts/fixtures/make.py, one group per acceptance criterion of S069."""

from __future__ import annotations

import os
import re
import stat
import subprocess
import shutil
import sys
from pathlib import Path
from types import SimpleNamespace

import pytest

from conftest import (
    MAKE, REPOS, REQUIRED, git, isolated_env, load_make, make_ok, run_make, snapshot, tree_files,
)

from pycache_guard import changes as cache_changes, snapshot as snapshot_caches

AUTHOR = "mend fixture <fixture@example.invalid>"


# ---- AC1: arguments and target folder ------------------------------------------------------


def test_ac1_makes_scenario_in_missing_dir(tmp_path):
    target = tmp_path / "a"
    p = run_make("conflict", str(target))
    assert p.returncode == 0, p.stderr
    status = git(target, tmp_path / "h", "status", "--porcelain=v1").stdout.decode()
    unmerged = [l for l in status.splitlines() if l[:2] in
                ("DD", "AU", "UD", "UA", "DU", "AA", "UU")]
    assert len(unmerged) == 1, status


def test_ac1_makes_scenario_in_empty_existing_dir(tmp_path):
    target = tmp_path / "a"
    target.mkdir()
    make_ok("clean", target)
    assert (target / ".git").exists()


def test_ac1_non_empty_dir_exits_2_and_writes_nothing(tmp_path):
    target = tmp_path / "a"
    target.mkdir()
    (target / "keep.txt").write_text("mine\n")
    before = sorted(os.listdir(target))
    p = run_make("clean", str(target))
    assert p.returncode == 2
    lines = p.stderr.strip().splitlines()
    assert len(lines) == 1 and str(target) in lines[0] and "not empty" in lines[0], lines
    assert sorted(os.listdir(target)) == before
    assert (target / "keep.txt").read_text() == "mine\n"


def test_ac1_dir_holding_only_a_hidden_file_is_not_empty(tmp_path):
    target = tmp_path / "a"
    target.mkdir()
    (target / ".hidden").write_text("x")
    p = run_make("clean", str(target))
    assert p.returncode == 2
    assert os.listdir(target) == [".hidden"]


def test_ac1_unknown_scenario_exits_2_and_writes_nothing(tmp_path):
    target = tmp_path / "a"
    p = run_make("no-such-scenario", str(target))
    assert p.returncode == 2
    lines = p.stderr.strip().splitlines()
    assert len(lines) == 1 and "no-such-scenario" in lines[0]
    assert not target.exists()


def assert_refused(p: subprocess.CompletedProcess, *words: str) -> None:
    """make.py exited 2 with one line on standard error holding every one of `words`."""
    assert p.returncode == 2, p.stderr
    lines = p.stderr.strip().splitlines()
    assert len(lines) == 1, lines
    for word in words:
        assert word in lines[0], lines


def test_ac1_target_that_is_a_file_exits_2_and_writes_nothing(tmp_path):
    target = tmp_path / "a"
    target.write_text("mine\n")
    assert_refused(run_make("clean", str(target)), str(target), "not a folder")
    assert target.read_text() == "mine\n"
    assert sorted(os.listdir(tmp_path)) == ["a"]


def test_ac1_dangling_symlink_target_exits_2_and_writes_nothing(tmp_path):
    target = tmp_path / "a"
    target.symlink_to(tmp_path / "nowhere")
    assert_refused(run_make("clean", str(target)), str(target), "not a folder")
    assert sorted(os.listdir(tmp_path)) == ["a"]
    assert not (tmp_path / "nowhere").exists()


def test_ac1_symlink_to_an_empty_folder_is_an_empty_folder(tmp_path):
    real = tmp_path / "real"
    real.mkdir()
    target = tmp_path / "a"
    target.symlink_to(real)
    make_ok("clean", target)
    assert target.is_symlink()
    assert (real / ".git").is_dir()


def test_ac1_missing_parent_folder_exits_2_and_writes_nothing(tmp_path):
    target = tmp_path / "missing" / "a"
    assert_refused(run_make("clean", str(target)), str(target.parent), "does not exist")
    assert not (tmp_path / "missing").exists()


@pytest.mark.parametrize("args", [(), ("clean",), ("clean", "x", "y")])
def test_ac1_wrong_argument_count_exits_2_and_writes_nothing(tmp_path, args):
    p = subprocess.run(
        [sys.executable, str(MAKE), *args], capture_output=True, text=True, cwd=tmp_path
    )
    assert_refused(p, "usage")
    assert os.listdir(tmp_path) == []


def test_ac1_unknown_scenario_leaves_empty_dir_empty(tmp_path):
    target = tmp_path / "a"
    target.mkdir()
    p = run_make("no-such-scenario", str(target))
    assert p.returncode == 2
    assert os.listdir(target) == []


# ---- AC2: --list ---------------------------------------------------------------------------


def listed() -> list[str]:
    p = run_make("--list")
    assert p.returncode == 0, p.stderr
    return p.stdout.splitlines()


def test_ac2_list_format_is_name_two_spaces_description():
    lines = listed()
    assert lines
    for line in lines:
        m = re.fullmatch(r"(\S+)  (\S.*)", line)
        assert m, f"bad line: {line!r}"
        assert not m.group(2).endswith(" ")


def test_ac2_list_is_alphabetical_and_unique():
    names = [l.split("  ", 1)[0] for l in listed()]
    assert names == sorted(names)
    assert len(names) == len(set(names))


def test_ac2_list_is_alphabetical_by_printed_name(monkeypatch, capsys):
    make = load_make(monkeypatch)
    # In module-file order (a1.py before a_b.py) the names would not be alphabetical.
    found = {"a1": SimpleNamespace(DESCRIPTION="one"), "a-b": SimpleNamespace(DESCRIPTION="two")}
    monkeypatch.setattr(make, "scenarios", lambda: found)
    assert make.main(["--list"]) == 0
    assert capsys.readouterr().out.splitlines() == ["a-b  two", "a1  one"]


def test_ac2_list_holds_the_required_scenarios():
    names = {l.split("  ", 1)[0] for l in listed()}
    assert set(REQUIRED) <= names


# ---- AC3: isolated git, fixed identity, dates, branch, autocrlf ----------------------------


WRAPPER = """#!/bin/sh
{
  echo "--"
  echo "HOME=$HOME"
  echo "NOSYSTEM=${GIT_CONFIG_NOSYSTEM-unset}"
  echo "GLOBAL=${GIT_CONFIG_GLOBAL-unset}"
  if [ -n "${GIT_CONFIG_GLOBAL+x}" ]; then
    if [ -e "$GIT_CONFIG_GLOBAL" ]; then
      if [ -s "$GIT_CONFIG_GLOBAL" ]; then echo "GLOBAL_STATE=nonempty"; else echo "GLOBAL_STATE=empty"; fi
    else
      echo "GLOBAL_STATE=missing"
    fi
  fi
} >> "$GIT_WRAPPER_LOG"
exec "$REAL_GIT" "$@"
"""


@pytest.mark.parametrize("scenario", ["clean", "conflict", "renamed"])
def test_ac3_every_git_command_runs_isolated(tmp_path, scenario):
    real_git = shutil.which("git")
    assert real_git
    bindir = tmp_path / "bin"
    bindir.mkdir()
    wrapper = bindir / "git"
    wrapper.write_text(WRAPPER)
    wrapper.chmod(wrapper.stat().st_mode | stat.S_IXUSR)
    log = tmp_path / "git.log"
    tmpdir = tmp_path / "tmpdir"
    tmpdir.mkdir()

    # A hostile user HOME with a config that would change every result if it were read.
    user_home = tmp_path / "userhome"
    user_home.mkdir()
    (user_home / ".gitconfig").write_text(
        "[user]\n\tname = Evil\n\temail = evil@example.com\n"
        "[init]\n\tdefaultBranch = trunk\n[core]\n\tautocrlf = true\n"
    )
    before = sorted(p.name for p in user_home.iterdir())
    env = dict(os.environ)
    env.pop("GIT_CONFIG_GLOBAL", None)
    env.pop("GIT_CONFIG_NOSYSTEM", None)
    env.update(
        HOME=str(user_home),
        PATH=f"{bindir}{os.pathsep}{env['PATH']}",
        GIT_WRAPPER_LOG=str(log),
        REAL_GIT=real_git,
        TMPDIR=str(tmpdir),
    )
    target = tmp_path / "t" / "repo"
    target.parent.mkdir()
    make_ok(scenario, target, env=env)

    blocks = [b for b in log.read_text().split("--\n") if b.strip()]
    assert blocks, "the fixture ran no git command through PATH"
    for b in blocks:
        kv = dict(line.split("=", 1) for line in b.strip().splitlines())
        home = Path(kv["HOME"]).resolve()
        assert tmpdir.resolve() in home.parents, f"HOME is not in the work area: {b}"
        assert target.resolve() not in home.parents and home != target.resolve(), b
        assert kv["NOSYSTEM"] == "1", b
        assert kv["GLOBAL"] != "unset" and kv["GLOBAL_STATE"] == "empty", b
    assert sorted(p.name for p in user_home.iterdir()) == before
    assert os.listdir(tmpdir) == [], "the work area was left behind"

    # The results show none of the hostile configuration.
    h = tmp_path / "inspect"
    log_out = git(target, h, "log", "--all", "--format=%an <%ae>|%cn <%ce>").stdout.decode()
    for line in log_out.splitlines():
        assert line == f"{AUTHOR}|{AUTHOR}"


# 2026-01-01 at 10:00, 11:00 and 12:00 UTC, the dates the scenarios give their commits.
T10, T11, T12 = 1767261600, 1767265200, 1767268800
COMMIT_DATES = {name: [T10] for name in REPOS} | {"clean": [T11, T10], "conflict": [T12, T11, T10]}


@pytest.mark.parametrize("scenario", REPOS)
def test_ac3_identity_dates_branch_autocrlf(made, home, scenario):
    target = made(scenario)
    out = git(
        target, home, "log", "--all", "--date-order", "--format=%an <%ae>|%cn <%ce>|%at|%ct"
    ).stdout.decode()
    lines = out.splitlines()
    assert lines, "no commits"
    dates = []
    for line in lines:
        author, committer, at, ct = line.split("|")
        assert author == AUTHOR and committer == AUTHOR
        assert at == ct, f"author and committer dates differ: {line}"
        dates.append(int(at))
    assert dates == COMMIT_DATES[scenario]
    branch = git(target, home, "symbolic-ref", "--short", "HEAD").stdout.decode().strip()
    assert branch == "main"
    autocrlf = git(target, home, "config", "--get", "core.autocrlf", check=False)
    assert autocrlf.stdout.decode().strip() == "false"


# ---- AC4: determinism ----------------------------------------------------------------------


@pytest.mark.parametrize("scenario", REQUIRED)
def test_ac4_two_runs_are_identical(tmp_path, scenario):
    a, b = tmp_path / "a" / "repo", tmp_path / "b" / "repo"
    a.parent.mkdir()
    b.parent.mkdir()
    make_ok(scenario, a)
    make_ok(scenario, b)
    sa, sb = snapshot(a), snapshot(b)
    assert sa.keys() == sb.keys()
    for name in sa:
        assert sa[name] == sb[name], f"{name} differs between runs"
    if scenario == "no-index":
        return
    h = tmp_path / "h"
    for args in (("rev-parse", "HEAD"), ("status", "--porcelain=v2")):
        ra = git(a, h, *args).stdout
        rb = git(b, h, *args).stdout
        assert ra == rb, f"git {args} differs"


# ---- AC5: the catalogue --------------------------------------------------------------------


def status_lines(target: Path, home: Path, *extra: str) -> list[str]:
    out = git(target, home, "status", "--porcelain=v1", *extra).stdout.decode()
    return out.splitlines()


def worktree_bytes(target: Path) -> dict[str, bytes]:
    return {
        str(r): (target / r).read_bytes() for r in tree_files(target) if not (target / r).is_symlink()
    }


def test_ac5_clean(made, home):
    t = made("clean")
    assert status_lines(t, home, "-uall") == []
    assert git(t, home, "rev-parse", "--verify", "HEAD").returncode == 0


def test_ac5_modified(made, home):
    lines = status_lines(made("modified"), home, "-uall")
    assert lines and all(l[0] == " " and l[1] == "M" for l in lines), lines


def test_ac5_staged_and_unstaged(made, home):
    lines = status_lines(made("staged-and-unstaged"), home, "-uall")
    assert lines == ["MM story.txt"], lines


def test_ac5_untracked(made, home):
    lines = status_lines(made("untracked"), home, "-uall")
    assert lines and all(l.startswith("?? ") for l in lines), lines


def test_ac5_deleted(made, home):
    t = made("deleted")
    lines = status_lines(t, home, "-uall")
    assert lines == [" D gone.txt"], lines


def test_ac5_renamed(made, home):
    lines = status_lines(made("renamed"), home, "-uall")
    assert any(l.startswith("R") and " -> " in l for l in lines), lines


def test_ac5_binary(made):
    t = made("binary")
    assert any(b"\0" in data for data in worktree_bytes(t).values())


def test_ac5_conflict(made, home):
    t = made("conflict")
    assert git(t, home, "rev-parse", "-q", "--verify", "MERGE_HEAD").returncode == 0
    unmerged = {l.split("\t", 1)[1] for l in
                git(t, home, "ls-files", "-u").stdout.decode().splitlines()}
    assert len(unmerged) == 1, unmerged
    (path,) = unmerged
    assert b"<<<<<<<" in (t / path).read_bytes()


def test_ac5_crlf(made, home):
    t = made("crlf")
    lines = status_lines(t, home, "-uall")
    assert lines == [" M windows.txt"], lines
    committed = git(t, home, "show", "HEAD:windows.txt").stdout
    assert committed.count(b"\r\n") == committed.count(b"\n") > 0, committed
    current = (t / "windows.txt").read_bytes()
    assert current.count(b"\r\n") == current.count(b"\n") > 0, current


def test_ac5_latin1(made):
    t = made("latin1")
    found = False
    for data in worktree_bytes(t).values():
        if any(b >= 0x80 for b in data) and b"\0" not in data:
            try:
                data.decode("utf-8")
            except UnicodeDecodeError:
                data.decode("latin-1")
                found = True
    assert found, "no file that is Latin-1 and not UTF-8"


def test_ac5_utf16_bom(made):
    t = made("utf16-bom")
    found = False
    for data in worktree_bytes(t).values():
        if data[:2] in (b"\xff\xfe", b"\xfe\xff"):
            assert len(data) > 2 and data.decode("utf-16")
            found = True
    assert found, "no file starting with a UTF-16 byte order mark"


def test_ac5_wide_chars(made):
    t = made("wide-chars")
    text = ""
    for data in worktree_bytes(t).values():
        try:
            text += data.decode("utf-8")
        except UnicodeDecodeError:
            pass
    assert any("一" <= c <= "鿿" for c in text), "no CJK"
    assert any(ord(c) >= 0x1F300 for c in text), "no emoji"
    assert "\t" in text, "no tab"


def test_ac5_long_lines(made):
    t = made("long-lines")
    longest = max(
        (len(l) for d in worktree_bytes(t).values() for l in d.split(b"\n")), default=0
    )
    assert longest >= 5000, longest


def test_ac5_large_file(made):
    t = made("large-file")
    most = max(d.count(b"\n") for d in worktree_bytes(t).values())
    assert most >= 50_000, most


def test_ac5_symlink(made, home):
    t = made("symlink")
    links = [r for r in tree_files(t) if (t / r).is_symlink()]
    assert links, "no symlink in the working tree"
    modes = git(t, home, "ls-files", "-s").stdout.decode().splitlines()
    assert any(m.startswith("120000 ") for m in modes), "no symlink tracked by git"


def test_ac5_many_files(made, home):
    t = made("many-files")
    lines = status_lines(t, home, "-uall")
    nested = [l for l in lines if l[:2] == " M" and l[3:].count("/") >= 2]
    assert len(nested) >= 200, len(nested)


def test_ac5_no_index(made, home, tmp_path):
    t = made("no-index")
    assert (t / "left").is_dir() and (t / "right").is_dir()
    assert not (t / ".git").exists()
    env = isolated_env(home)
    env["GIT_CEILING_DIRECTORIES"] = str(tmp_path)
    assert subprocess.run(["git", "-C", str(t), "rev-parse"], env=env,
                          capture_output=True).returncode != 0
    d = subprocess.run(["git", "diff", "--no-index", "--quiet", "left", "right"], cwd=t,
                       env=env, capture_output=True)
    assert d.returncode == 1, "left and right do not differ"


# ---- AC6: standard library only, confined to target and work area --------------------------


def test_ac6_writes_only_inside_target_and_work_area(tmp_path):
    parent = tmp_path / "parent"
    parent.mkdir()
    sentinel_home = tmp_path / "realhome"
    sentinel_home.mkdir()
    (sentinel_home / "keep").write_text("x")
    tmpdir = tmp_path / "tmpdir"
    tmpdir.mkdir()
    env = dict(os.environ, HOME=str(sentinel_home), TMPDIR=str(tmpdir))
    env.pop("GIT_CONFIG_GLOBAL", None)
    env.pop("PYTHONDONTWRITEBYTECODE", None)
    target = parent / "repo"
    scripts = MAKE.parent
    caches_before = snapshot_caches(scripts)
    make_ok("conflict", target, env=env)
    assert sorted(os.listdir(parent)) == ["repo"], "wrote beside the target folder"
    assert sorted(os.listdir(sentinel_home)) == ["keep"], "wrote into the user's HOME"
    assert os.listdir(tmpdir) == [], "the work area was left behind"
    caches = cache_changes(caches_before, snapshot_caches(scripts))
    assert caches == [], "wrote bytecode beside the scripts"


# ---- S092 AC4: the bytecode check ignores what other runs left --------------------------------


def make_cache(root: Path, rel: str, *files: str) -> Path:
    folder = root / rel / "__pycache__"
    folder.mkdir(parents=True)
    for name in files:
        (folder / name).write_bytes(b"\0")
    return folder


def test_ac4_a_leftover_empty_pycache_folder_is_not_a_change(tmp_path):
    make_cache(tmp_path, "scenarios")
    before = snapshot_caches(tmp_path)
    assert cache_changes(before, snapshot_caches(tmp_path)) == []


def test_ac4_leftover_folders_with_bytecode_are_not_a_change(tmp_path):
    make_cache(tmp_path, ".", "lib.cpython-312.pyc")
    make_cache(tmp_path, "scenarios", "a.cpython-312.pyc")
    before = snapshot_caches(tmp_path)
    assert len(before) == 4
    assert cache_changes(before, snapshot_caches(tmp_path)) == []


def test_ac4_a_bytecode_file_written_by_the_run_is_a_change(tmp_path):
    folder = make_cache(tmp_path, "scenarios")
    before = snapshot_caches(tmp_path)
    written = folder / "new.cpython-312.pyc"
    written.write_bytes(b"\0")
    # The folder's own time moves with the new entry, so it may be named too.
    assert written in cache_changes(before, snapshot_caches(tmp_path))


def test_ac4_a_new_pycache_folder_is_a_change(tmp_path):
    before = snapshot_caches(tmp_path)
    folder = make_cache(tmp_path, "scenarios")
    assert cache_changes(before, snapshot_caches(tmp_path)) == [folder]


def test_ac4_a_rewritten_bytecode_file_is_a_change(tmp_path):
    folder = make_cache(tmp_path, ".", "lib.cpython-312.pyc")
    file = folder / "lib.cpython-312.pyc"
    before = snapshot_caches(tmp_path)
    stamp = file.stat().st_mtime_ns + 5_000_000_000
    os.utime(file, ns=(stamp, stamp))
    assert cache_changes(before, snapshot_caches(tmp_path)) == [file]


def test_ac4_the_tests_folder_is_not_recorded(tmp_path):
    make_cache(tmp_path, "tests", "t.pyc")
    assert snapshot_caches(tmp_path) == {}


def test_ac4_an_entry_that_vanishes_while_recorded_is_skipped(tmp_path, monkeypatch):
    # A parallel run may remove a folder or file between its listing and its stat: here both
    # are listed, and their stat finds them gone.
    kept = make_cache(tmp_path, "scenarios", "a.cpython-312.pyc")
    gone_folder = make_cache(tmp_path, "gone")
    gone_file = kept / "gone.cpython-312.pyc"
    gone_file.write_bytes(b"\0")
    gone = {gone_folder, gone_file}
    real_stat = Path.stat

    def stat(self, *args, **kwargs):
        if self in gone:
            raise FileNotFoundError(self)
        return real_stat(self, *args, **kwargs)

    monkeypatch.setattr(Path, "stat", stat)
    found = snapshot_caches(tmp_path)
    assert sorted(found) == [kept, kept / "a.cpython-312.pyc"]


def test_ac4_other_files_and_folders_are_not_recorded(tmp_path):
    (tmp_path / "scenarios").mkdir()
    (tmp_path / "scenarios" / "a.py").write_text("x")
    (tmp_path / "make.py").write_text("x")
    assert snapshot_caches(tmp_path) == {}


@pytest.mark.parametrize("scenario", REQUIRED)
def test_ac6_runs_with_the_standard_library_alone(tmp_path, scenario):
    # -I ignores the environment and the user's site, -S skips site-packages altogether, so
    # only the standard library can be imported.
    target = tmp_path / "repo"
    p = subprocess.run(
        [sys.executable, "-I", "-S", str(MAKE), scenario, str(target)],
        capture_output=True,
        text=True,
    )
    assert p.returncode == 0, p.stderr
    assert any(target.iterdir())


def test_ac6_list_runs_with_the_standard_library_alone():
    p = subprocess.run(
        [sys.executable, "-I", "-S", str(MAKE), "--list"], capture_output=True, text=True
    )
    assert p.returncode == 0, p.stderr
    assert p.stdout == run_make("--list").stdout


FAILING_GIT = """#!/bin/sh
for arg in "$@"; do
  if [ "$arg" = "$FAIL_ON" ]; then echo "fatal: refused by the test" >&2; exit 128; fi
done
exec "$REAL_GIT" "$@"
"""


def run_with_failing_git(tmp_path: Path, fail_on: str, scenario: str, target: Path):
    """Run make.py with a git that fails every command holding the argument `fail_on`."""
    bindir = tmp_path / "bin"
    bindir.mkdir()
    wrapper = bindir / "git"
    wrapper.write_text(FAILING_GIT)
    wrapper.chmod(wrapper.stat().st_mode | stat.S_IXUSR)
    tmpdir = tmp_path / "tmpdir"
    tmpdir.mkdir()
    env = dict(
        os.environ,
        PATH=f"{bindir}{os.pathsep}{os.environ['PATH']}",
        REAL_GIT=shutil.which("git"),
        FAIL_ON=fail_on,
        TMPDIR=str(tmpdir),
    )
    p = run_make(scenario, str(target), env=env)
    assert os.listdir(tmpdir) == [], "the work area was left behind"
    return p


def assert_failed(p: subprocess.CompletedProcess) -> None:
    """make.py exited 1 with one line on standard error and no traceback."""
    assert p.returncode == 1, p.stderr
    lines = p.stderr.strip().splitlines()
    assert len(lines) == 1 and lines[0].startswith("make.py: "), lines


def test_ac6_a_failed_git_command_leaves_no_target_behind(tmp_path):
    target = tmp_path / "repo"
    p = run_with_failing_git(tmp_path, "commit", "clean", target)
    assert_failed(p)
    assert "refused by the test" in p.stderr
    assert not target.exists()


def test_ac6_a_failed_git_command_leaves_an_empty_target_empty(tmp_path):
    target = tmp_path / "repo"
    target.mkdir()
    p = run_with_failing_git(tmp_path, "commit", "clean", target)
    assert_failed(p)
    assert os.listdir(target) == []


def test_ac6_a_merge_that_fails_without_a_conflict_fails_the_fixture(tmp_path):
    target = tmp_path / "repo"
    p = run_with_failing_git(tmp_path, "merge", "conflict", target)
    assert_failed(p)
    assert not target.exists()


def test_ac6_missing_git_fails_in_one_line_and_leaves_no_target(tmp_path):
    target = tmp_path / "repo"
    env = dict(os.environ, PATH=str(tmp_path / "empty-bin"))
    p = run_make("clean", str(target), env=env)
    assert_failed(p)
    assert not target.exists()
