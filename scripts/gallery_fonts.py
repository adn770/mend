#!/usr/bin/env python3
"""Keeps the IosevkaTerm fonts of the end-to-end gallery in the user's cache (S073, D072).

`gallery_fonts.py ensure` prints the folder holding the Regular and Bold fonts. When they are not
there, it downloads the Nerd Fonts archive named by `gallery_fonts.json` (or by the manifest
`MEND_E2E_FONTS_MANIFEST` names), checks its SHA-256, and keeps only the two fonts and the
licence. The archive is downloaded into a temporary folder, so a failed check leaves the cache
untouched. Standard library only.
"""

from __future__ import annotations

import fcntl
import hashlib
import json
import lzma
import os
import shutil
import sys
import tarfile
import tempfile
import urllib.parse
import urllib.request
from pathlib import Path
from typing import Mapping

# The script must write nothing beside itself, not even bytecode caches.
sys.dont_write_bytecode = True

HERE = Path(__file__).resolve().parent
MANIFEST = HERE / "gallery_fonts.json"
FONTS = ("IosevkaTermNerdFontMono-Regular.ttf", "IosevkaTermNerdFontMono-Bold.ttf")
# The licence travels with the fonts.
KEPT = (*FONTS, "LICENSE.md")
USAGE = "usage: gallery_fonts.py ensure"
# Seconds a stalled connection is waited on before the download fails.
TIMEOUT = 60.0


class FontsError(Exception):
    """Why the fonts cannot be had; its text is said on one line."""


def cache_dir(platform: str, env: Mapping[str, str]) -> Path:
    """The folder holding the fonts for `platform` (`sys.platform`) and environment `env`."""
    home = Path(env.get("HOME") or Path.home())
    if platform == "darwin":
        return home / "Library" / "Caches" / "mend-e2e" / "fonts"
    xdg = env.get("XDG_CACHE_HOME")
    base = Path(xdg) if xdg else home / ".cache"
    return base / "mend-e2e" / "fonts"


def read_manifest(path: Path) -> tuple[str, str]:
    """The archive's URL and its SHA-256, in lower case."""
    try:
        manifest = json.loads(path.read_text(encoding="utf-8"))
        return str(manifest["url"]), str(manifest["sha256"]).lower()
    except (OSError, ValueError, KeyError, TypeError) as e:
        raise FontsError(f"cannot read the manifest {path}: {e}") from e


def download(url: str, target: Path) -> str:
    """Writes the file at `url` to `target`; gives its SHA-256."""
    digest = hashlib.sha256()
    try:
        with (
            urllib.request.urlopen(url, timeout=TIMEOUT) as response,
            target.open("wb") as out,
        ):
            while chunk := response.read(1 << 20):
                digest.update(chunk)
                out.write(chunk)
    except OSError as e:
        raise FontsError(f"cannot download {url}: {e}") from e
    return digest.hexdigest()


def extract(archive: Path, name: str, into: Path) -> None:
    """Writes the archive's top-level files in `KEPT` into `into`, by name only."""
    try:
        with tarfile.open(archive, "r:xz") as tar:
            for file in KEPT:
                member = tar.getmember(file)
                data = tar.extractfile(member) if member.isfile() else None
                if data is None:
                    raise FontsError(f"{name} holds no file {file}")
                with data, (into / file).open("wb") as out:
                    shutil.copyfileobj(data, out)
    except KeyError as e:
        raise FontsError(f"{name} lacks {e}") from e
    except (OSError, EOFError, lzma.LZMAError, tarfile.TarError) as e:
        raise FontsError(f"cannot extract {name}: {e}") from e


def has_fonts(cache: Path) -> bool:
    """Whether `cache` holds both fonts."""
    return all((cache / font).is_file() for font in FONTS)


def lock_path(cache: Path) -> Path:
    """The lock file of `cache`: in the temporary folder, so that the cache only ever holds the
    fonts; named after the cache, so that separate caches do not wait on each other."""
    key = hashlib.sha256(str(cache.resolve()).encode()).hexdigest()[:16]
    return Path(tempfile.gettempdir()) / f"mend-e2e-fonts-{key}.lock"


def ensure(cache: Path, manifest: Path) -> Path:
    """Makes sure `cache` holds the fonts; gives the folder. Runs started together (one per test
    process) take turns, so that only the first downloads."""
    if has_fonts(cache):
        return cache
    try:
        lock = lock_path(cache).open("a")
    except OSError as e:
        raise FontsError(f"cannot lock the font cache: {e}") from e
    with lock:
        # Released by the system too, should the process die holding it.
        fcntl.flock(lock, fcntl.LOCK_EX)
        if not has_fonts(cache):
            install(cache, manifest)
    return cache


def install(cache: Path, manifest: Path) -> None:
    """Downloads the archive, checks it and moves the kept files into `cache`."""
    url, expected = read_manifest(manifest)
    name = Path(urllib.parse.urlparse(url).path).name or "the archive"
    with tempfile.TemporaryDirectory(prefix="mend-e2e-fonts-") as work:
        archive = Path(work) / name
        actual = download(url, archive)
        if actual != expected:
            raise FontsError(f"{name}: SHA-256 {actual} is not the manifest's {expected}")
        staged = Path(work) / "fonts"
        staged.mkdir()
        extract(archive, name, staged)
        try:
            cache.mkdir(parents=True, exist_ok=True)
            for file in KEPT:
                # Moved file by file under a name of this process's own, so that no process
                # ever sees half a font.
                part = cache / f".{file}.{os.getpid()}.part"
                shutil.move(str(staged / file), str(part))
                os.replace(part, cache / file)
        except OSError as e:
            raise FontsError(f"cannot write the fonts into {cache}: {e}") from e


def main(argv: list[str]) -> int:
    """Runs the command line; returns the exit code."""
    if argv != ["ensure"]:
        print(USAGE, file=sys.stderr)
        return 2
    manifest = Path(os.environ.get("MEND_E2E_FONTS_MANIFEST") or MANIFEST)
    try:
        folder = ensure(cache_dir(sys.platform, os.environ), manifest)
    except FontsError as e:
        print(f"gallery_fonts.py: {e}", file=sys.stderr)
        return 1
    print(folder)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
