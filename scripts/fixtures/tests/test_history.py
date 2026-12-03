"""Tests of the `history` fixture scenario, one group per acceptance criterion of S083."""

from __future__ import annotations

import time
from pathlib import Path

import pytest

from conftest import git, make_ok, run_make, snapshot

NAME = "history"
ADA = "Ada Author <ada@example.invalid>"
MEND = "mend fixture"


def out(repo: Path, home: Path, *args: str) -> str:
    """Standard output of git in the fixture, as text."""
    return git(repo, home, *args).stdout.decode()


@pytest.fixture
def repo(made):
    """The `history` scenario, made in a temporary folder."""
    return made(NAME)


def newest(repo: Path, home: Path, count: int = 20) -> list[str]:
    """The hashes of the newest `count` commits on main, newest first."""
    return out(repo, home, "rev-list", f"-{count}", "main").split()


def first_parent_oldest_first(repo: Path, home: Path) -> list[str]:
    """The newest 20 commits of main's first-parent chain, oldest first."""
    return list(reversed(out(repo, home, "rev-list", "--first-parent", "-20", "main").split()))


def changes(repo: Path, home: Path, commit: str) -> list[list[str]]:
    """`git diff-tree -M` name-status rows of a commit against its first parent."""
    text = out(repo, home, "diff-tree", "-M", "-r", "--no-commit-id", "--name-status", commit)
    return [line.split("\t") for line in text.splitlines()]


def paths(rows: list[list[str]]) -> set[str]:
    """Every path named in `changes` rows, old and new paths of renames alike."""
    return {p for row in rows for p in row[1:]}


def is_rename(repo, home, c) -> bool:
    """Whether `c` only renames src/app.py to src/main.py, with a small change."""
    rows = changes(repo, home, c)
    return (
        len(rows) == 1
        and rows[0][0][0] == "R"
        and 50 <= int(rows[0][0][1:]) < 100
        and rows[0][1:] == ["src/app.py", "src/main.py"]
    )


def is_binary_add(repo, home, c) -> bool:
    """Whether `c` adds assets/logo.png and git counts it as binary."""
    rows = changes(repo, home, c)
    if ["A", "assets/logo.png"] not in rows:
        return False
    stat = out(repo, home, "diff-tree", "-r", "--no-commit-id", "--numstat", c)
    return any(
        line.endswith("\tassets/logo.png") and line.startswith("-\t-\t")
        for line in stat.splitlines()
    )


def is_mode_change(repo, home, c) -> bool:
    """Whether `c` changes the mode of run.sh from 644 to 755."""
    raw = out(repo, home, "diff-tree", "-r", "--no-commit-id", "--raw", c)
    return any(
        line.startswith(":100644 100755 ") and line.endswith("\trun.sh")
        for line in raw.splitlines()
    )


def is_docs_only(repo, home, c) -> bool:
    """Whether `c` changes files under docs/ and nothing else."""
    ps = paths(changes(repo, home, c))
    return bool(ps) and all(p.startswith("docs/") for p in ps)


def is_docs_and_main(repo, home, c) -> bool:
    """Whether `c` changes docs/guide.md and src/main.py together."""
    return {"docs/guide.md", "src/main.py"} <= paths(changes(repo, home, c))


def split_identity(repo, home, c) -> tuple[str, str, int, int]:
    """The author, committer name, author date and committer date (seconds) of `c`."""
    text = out(repo, home, "log", "-1", "--format=%an <%ae>%n%cn%n%at%n%ct", c).splitlines()
    return text[0], text[1], int(text[2]), int(text[3])


def is_split_author(repo, home, c) -> bool:
    """Whether Ada authored `c` and the fixture committed it later."""
    author, committer, adate, cdate = split_identity(repo, home, c)
    return author == ADA and committer == MEND and cdate > adate


def is_long_message(repo, home, c) -> bool:
    """Whether `c` has a subject over 100 characters and a three-paragraph body with a line
    over 200 characters."""
    subject = out(repo, home, "log", "-1", "--format=%s", c).rstrip("\n")
    body = out(repo, home, "log", "-1", "--format=%b", c).strip("\n")
    lines = body.splitlines()
    return (
        len(subject) > 100
        and len(body.split("\n\n")) == 3
        and any(len(line) > 200 for line in lines)
    )


def is_merge(repo, home, c) -> bool:
    """Whether `c` has two parents."""
    return len(out(repo, home, "log", "-1", "--format=%P", c).split()) == 2


# ---- AC1: the scenario is listed and made like every scenario ------------------------------


def test_ac1_list_includes_history_with_a_description():
    p = run_make("--list")
    assert p.returncode == 0, p.stderr
    rows = [
        line.split("  ", 1) for line in p.stdout.splitlines() if line.startswith(f"{NAME}  ")
    ]
    assert len(rows) == 1, p.stdout
    assert rows[0][1].strip(), "the listing needs a one-line description"


def test_ac1_make_exits_zero_in_a_missing_folder(tmp_path):
    make_ok(NAME, tmp_path / "h")
    assert (tmp_path / "h" / ".git").is_dir()


def test_ac1_two_runs_give_the_same_commits_refs_and_files(tmp_path, home):
    a, b = tmp_path / "a", tmp_path / "b"
    make_ok(NAME, a)
    make_ok(NAME, b)
    for args in (
        ("rev-parse", "HEAD"),
        ("log", "--all", "--format=%H"),
        ("for-each-ref", "--format=%(refname) %(objectname)"),
    ):
        assert out(a, home, *args) == out(b, home, *args), args
    assert snapshot(a) == snapshot(b)


# ---- AC2: more than a page of commits, root commit last ------------------------------------


def log_rows(repo: Path, home: Path) -> list[tuple[str, int, int]]:
    """Hash, author date and committer date (seconds) of every commit on main, newest first."""
    text = out(repo, home, "log", "--format=%H %at %ct", "main")
    return [(h, int(a), int(c)) for h, a, c in (line.split() for line in text.splitlines())]


def test_ac2_main_has_at_least_520_commits(repo, home):
    assert len(log_rows(repo, home)) >= 520


def test_ac2_commit_dates_are_distinct(repo, home):
    rows = log_rows(repo, home)
    assert len({r[1] for r in rows}) == len(rows), "author dates are not distinct"
    assert len({r[2] for r in rows}) == len(rows), "committer dates are not distinct"


def test_ac2_log_lists_newest_first(repo, home):
    commit_dates = [r[2] for r in log_rows(repo, home)]
    assert commit_dates == sorted(commit_dates, reverse=True)


def test_ac2_oldest_commit_is_a_root_adding_readme_and_app(repo, home):
    oldest = out(repo, home, "rev-list", "--max-parents=0", "main").split()
    assert len(oldest) == 1, oldest
    assert out(repo, home, "log", "--format=%H", "main").split()[-1] == oldest[0]
    text = out(
        repo, home, "diff-tree", "--root", "-r", "--no-commit-id", "--name-status", oldest[0]
    )
    assert sorted(line.split("\t") for line in text.splitlines()) == [
        ["A", "README.md"],
        ["A", "src/app.py"],
    ]


# ---- AC3: the cases among the newest 20 ----------------------------------------------------


def test_ac3_cases_appear_oldest_to_newest_in_the_story_order(repo, home):
    chain = first_parent_oldest_first(repo, home)
    order = [
        ("rename", is_rename),
        ("binary add", is_binary_add),
        ("mode change", is_mode_change),
        ("docs only", is_docs_only),
        ("docs and main", is_docs_and_main),
        ("split author", is_split_author),
        ("long message", is_long_message),
        ("merge", is_merge),
    ]
    at = 0
    for name, predicate in order:
        hit = next((i for i in range(at, len(chain)) if predicate(repo, home, chain[i])), None)
        assert hit is not None, f"no {name} commit after position {at} of {chain}"
        at = hit + 1


def test_ac3_rename_is_detected_with_a_small_change(repo, home):
    assert any(is_rename(repo, home, c) for c in newest(repo, home))


def test_ac3_a_commit_adds_a_binary_logo(repo, home):
    assert any(is_binary_add(repo, home, c) for c in newest(repo, home))


def test_ac3_a_commit_makes_run_sh_executable(repo, home):
    assert any(is_mode_change(repo, home, c) for c in newest(repo, home))


def test_ac3_a_commit_changes_only_docs(repo, home):
    assert any(is_docs_only(repo, home, c) for c in newest(repo, home))


def test_ac3_a_commit_changes_the_guide_and_main_together(repo, home):
    assert any(is_docs_and_main(repo, home, c) for c in newest(repo, home))


def test_ac3_author_differs_from_committer_with_a_later_commit_date(repo, home):
    assert any(is_split_author(repo, home, c) for c in newest(repo, home))


def test_ac3_split_author_has_one_fixed_date_half_an_hour_before_the_commit(repo, home):
    split = [c for c in newest(repo, home) if is_split_author(repo, home, c)]
    assert len(split) == 1, split
    _, _, adate, cdate = split_identity(repo, home, split[0])
    # Committed 526 hours after the root (2026-01-01 10:00 UTC), authored 30 minutes earlier.
    assert out(repo, home, "log", "-1", "--format=%aI", split[0]).strip() == (
        "2026-01-23T07:30:00Z"
    )
    assert cdate - adate == 30 * 60


def test_ac3_a_commit_has_a_long_subject_and_a_three_paragraph_body(repo, home):
    assert any(is_long_message(repo, home, c) for c in newest(repo, home))


def merge_of_topic(repo: Path, home: Path) -> str:
    """The one merge commit among the newest 20 on main."""
    merges = [c for c in newest(repo, home) if is_merge(repo, home, c)]
    assert len(merges) == 1, merges
    return merges[0]


def test_ac3_merge_commit_is_a_no_ff_merge_of_topic(repo, home):
    merge = merge_of_topic(repo, home)
    parents = out(repo, home, "log", "-1", "--format=%P", merge).split()
    assert parents[1] == out(repo, home, "rev-parse", "topic").strip()
    # Fast-forward was possible (topic grew from main's tip): only --no-ff gives a merge commit.
    assert out(repo, home, "merge-base", parents[0], parents[1]).strip() == parents[0]
    assert out(repo, home, "log", "-1", "--format=%s", merge).strip() == "Merge branch 'topic'"


def test_ac3_merge_first_parent_is_the_previous_commit_on_main(repo, home):
    merge = merge_of_topic(repo, home)
    chain = out(repo, home, "rev-list", "--first-parent", "-20", "main").split()
    first = out(repo, home, "rev-parse", f"{merge}^1").strip()
    assert chain[chain.index(merge) + 1] == first


def test_ac3_topic_has_two_commits_of_its_own_one_changing_main_py(repo, home):
    merge = merge_of_topic(repo, home)
    own = out(repo, home, "rev-list", f"{merge}^1..{merge}^2").split()
    assert len(own) == 2, own
    touched = [paths(changes(repo, home, c)) for c in own]
    assert sum("src/main.py" in p for p in touched) >= 1


# ---- AC4: refs and a clean tree ------------------------------------------------------------


def test_ac4_head_is_main_at_or_after_the_merge(repo, home):
    assert out(repo, home, "symbolic-ref", "HEAD").strip() == "refs/heads/main"
    merge = merge_of_topic(repo, home)
    ancestor = git(repo, home, "merge-base", "--is-ancestor", merge, "HEAD", check=False)
    assert ancestor.returncode == 0


def test_ac4_v1_0_is_an_annotated_tag_on_a_recent_commit(repo, home):
    assert out(repo, home, "cat-file", "-t", "v1.0").strip() == "tag"
    target = out(repo, home, "rev-parse", "v1.0^{commit}").strip()
    assert target in newest(repo, home)


def test_ac4_v0_1_is_a_lightweight_tag_on_the_root_commit(repo, home):
    assert out(repo, home, "cat-file", "-t", "v0.1").strip() == "commit"
    root = out(repo, home, "rev-list", "--max-parents=0", "main").strip()
    assert out(repo, home, "rev-parse", "v0.1").strip() == root


def test_ac4_topic_branch_still_exists(repo, home):
    topic = git(repo, home, "rev-parse", "-q", "--verify", "refs/heads/topic", check=False)
    assert topic.returncode == 0


def test_ac4_working_tree_and_index_are_clean(repo, home):
    assert out(repo, home, "status", "--porcelain=v2", "-uall", "--ignored") == ""


def test_ac4_index_is_refreshed_so_diff_index_sees_no_change(repo, home):
    # Without a refresh the index still holds the times before `finish` set them, so git
    # commands that read the index without refreshing it (as mend does) see stat changes.
    assert out(repo, home, "diff-index", "--numstat", "HEAD") == ""


# ---- AC5: speed ----------------------------------------------------------------------------


def test_ac5_making_the_scenario_takes_under_ten_seconds(tmp_path):
    start = time.monotonic()
    make_ok(NAME, tmp_path / "h")
    assert time.monotonic() - start < 10
