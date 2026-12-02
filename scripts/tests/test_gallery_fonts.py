"""Tests of scripts/gallery_fonts.py, one group per acceptance criterion of S073 (AC1, AC2)."""

from __future__ import annotations

import json
import re
from pathlib import Path

import pytest

import gallery_fonts
from fonts_support import ARCHIVE, BOLD, MANIFEST, REGULAR, Server, Setup, Stalled, sha256


# ---- AC1: ensure -----------------------------------------------------------------------------


def test_ac1_ensure_downloads_checks_and_extracts_the_two_fonts(setup: Setup):
    p = setup.ensure()
    assert p.returncode == 0, p.stderr
    assert p.stdout.strip() == str(setup.cache)
    assert (setup.cache / REGULAR).read_bytes() == setup.files[REGULAR]
    assert (setup.cache / BOLD).read_bytes() == setup.files[BOLD]


def test_ac1_ensure_prints_only_the_folder(setup: Setup):
    p = setup.ensure()
    assert p.returncode == 0, p.stderr
    assert p.stdout == f"{setup.cache}\n"


def test_ac1_ensure_removes_the_archive_and_keeps_no_other_font(setup: Setup):
    assert setup.ensure().returncode == 0
    kept = {str(f) for f in setup.everything_cached()}
    names = {Path(f).name for f in kept}
    assert REGULAR in names and BOLD in names
    assert ARCHIVE not in names, "the downloaded archive must not stay in the cache"
    assert not any(n.endswith((".tar.xz", ".tar", ".part")) for n in names), names
    assert not any("Italic" in n for n in names), names
    assert "README.md" not in names


def test_ac1_ensure_keeps_the_licence_beside_the_fonts(setup: Setup):
    # The orchestrator's note in owner-notes.md: LICENSE.md stays beside the two fonts.
    assert setup.ensure().returncode == 0
    assert (setup.cache / "LICENSE.md").read_bytes() == setup.files["LICENSE.md"]


def test_ac1_cached_fonts_are_not_downloaded_again(setup: Setup):
    assert setup.ensure().returncode == 0
    setup.archive.unlink()  # a second download could not succeed
    p = setup.ensure()
    assert p.returncode == 0, p.stderr
    assert p.stdout == f"{setup.cache}\n"


def test_ac1_a_cache_holding_one_font_only_is_filled_again(setup: Setup):
    assert setup.ensure().returncode == 0
    (setup.cache / BOLD).unlink()
    p = setup.ensure()
    assert p.returncode == 0, p.stderr
    assert (setup.cache / BOLD).read_bytes() == setup.files[BOLD]


def test_ac1_a_hash_mismatch_exits_1_naming_the_file_and_writes_nothing(setup: Setup):
    setup.write_manifest("0" * 64)
    p = setup.ensure()
    assert p.returncode == 1
    assert ARCHIVE in p.stderr
    assert p.stdout == ""
    assert setup.everything_cached() == []
    assert not (setup.cache / REGULAR).exists()


def test_ac1_the_manifest_hash_may_be_written_in_capitals(setup: Setup):
    digest = json.loads(setup.manifest.read_text())["sha256"]
    setup.write_manifest(digest.upper())
    p = setup.ensure()
    assert p.returncode == 0, p.stderr


def test_ac1_the_repository_manifest_pins_the_3_5_1_archive():
    manifest = json.loads(MANIFEST.read_text())
    assert manifest["url"] == (
        "https://github.com/ryanoasis/nerd-fonts/releases/download/v3.5.1/IosevkaTerm.tar.xz"
    )
    assert manifest["sha256"] == (
        "054a4a369cdcc5d57e9bc91ea56dfefd66c71c253dcb0c0d7b72c0810373da26"
    )


# ---- AC2: the cache folder and the standard library ------------------------------------------


def test_ac2_macos_keeps_the_fonts_under_library_caches():
    env = {"HOME": "/Users/someone", "XDG_CACHE_HOME": "/ignored"}
    assert gallery_fonts.cache_dir("darwin", env) == Path(
        "/Users/someone/Library/Caches/mend-e2e/fonts"
    )


def test_ac2_elsewhere_xdg_cache_home_wins():
    env = {"HOME": "/home/someone", "XDG_CACHE_HOME": "/var/xdg"}
    assert gallery_fonts.cache_dir("linux", env) == Path("/var/xdg/mend-e2e/fonts")


def test_ac2_elsewhere_without_xdg_cache_home_it_is_dot_cache():
    assert gallery_fonts.cache_dir("linux", {"HOME": "/home/someone"}) == Path(
        "/home/someone/.cache/mend-e2e/fonts"
    )


def test_ac2_an_empty_xdg_cache_home_counts_as_unset():
    env = {"HOME": "/home/someone", "XDG_CACHE_HOME": ""}
    assert gallery_fonts.cache_dir("linux", env) == Path("/home/someone/.cache/mend-e2e/fonts")


def test_ac2_the_script_runs_with_the_standard_library_only(setup: Setup):
    # `Setup.ensure` runs `python3 -I -S`: no site packages, so a third-party import would fail.
    p = setup.ensure()
    assert p.returncode == 0, p.stderr
    assert re.search(r"ModuleNotFoundError|ImportError", p.stderr) is None


# ---- AC1: failed downloads, runs started together, a stalled connection ----------------------


def test_ac1_a_missing_archive_exits_1_and_leaves_the_cache_empty(setup: Setup):
    setup.write_manifest(sha256(setup.archive), url=(setup.root / "nowhere.tar.xz").as_uri())
    p = setup.ensure()
    assert p.returncode == 1
    assert p.stdout == ""
    assert setup.everything_cached() == []


def test_ac1_a_truncated_archive_exits_1_and_leaves_the_cache_empty(setup: Setup):
    data = setup.archive.read_bytes()
    setup.archive.write_bytes(data[: len(data) // 2])
    # Even with the truncated file's own hash in the manifest, it cannot be extracted.
    setup.write_manifest(sha256(setup.archive))
    p = setup.ensure()
    assert p.returncode == 1
    assert ARCHIVE in p.stderr
    assert setup.everything_cached() == []


def test_ac1_runs_started_together_download_the_archive_once(setup: Setup):
    server = Server(setup.archive)
    try:
        setup.write_manifest(sha256(setup.archive), url=server.url)
        runs = [setup.start_ensure() for _ in range(6)]
        results = [(run.wait(timeout=60), *run.communicate()) for run in runs]
    finally:
        server.close()
    for code, out, err in results:
        assert code == 0, err
        assert out == f"{setup.cache}\n"
    assert server.downloads == 1
    names = sorted(p.name for p in setup.cache.iterdir())
    assert names == sorted([BOLD, "LICENSE.md", REGULAR]), names


def test_ac1_a_stalled_download_fails_instead_of_hanging(tmp_path: Path, monkeypatch):
    import threading

    monkeypatch.setattr(gallery_fonts, "TIMEOUT", 0.5, raising=False)
    stalled = Stalled()
    outcome: list[BaseException] = []

    def run():
        try:
            gallery_fonts.download(stalled.url, tmp_path / ARCHIVE)
        except BaseException as e:  # noqa: BLE001 (recorded for the assertion)
            outcome.append(e)

    worker = threading.Thread(target=run, daemon=True)
    worker.start()
    worker.join(10)
    stalled.close()
    assert not worker.is_alive(), "the download still waits on a stalled connection"
    assert outcome and isinstance(outcome[0], gallery_fonts.FontsError), outcome
