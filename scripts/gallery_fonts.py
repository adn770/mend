#!/usr/bin/env python3
"""Keeps the IosevkaTerm fonts of the end-to-end gallery in the user's cache (S073, D072).

Signatures only, until the implementation.
"""

from __future__ import annotations

from collections.abc import Mapping
from pathlib import Path

HERE = Path(__file__).resolve().parent
MANIFEST = HERE / "gallery_fonts.json"
FONTS = ("IosevkaTermNerdFontMono-Regular.ttf", "IosevkaTermNerdFontMono-Bold.ttf")
KEPT = (*FONTS, "LICENSE.md")
USAGE = "usage: gallery_fonts.py ensure"
TIMEOUT = 60.0


class FontsError(Exception):
    """Why the fonts could not be made available."""


def cache_dir(platform: str, env: Mapping[str, str]) -> Path:
    raise NotImplementedError("S073")


def read_manifest(path: Path) -> tuple[str, str]:
    raise NotImplementedError("S073")


def download(url: str, target: Path) -> str:
    raise NotImplementedError("S073")


def extract(archive: Path, name: str, into: Path) -> None:
    raise NotImplementedError("S073")


def has_fonts(cache: Path) -> bool:
    raise NotImplementedError("S073")


def ensure(cache: Path, manifest: Path) -> Path:
    raise NotImplementedError("S073")


def main(argv: list[str]) -> int:
    raise NotImplementedError("S073")


if __name__ == "__main__":
    import sys

    sys.exit(main(sys.argv[1:]))
