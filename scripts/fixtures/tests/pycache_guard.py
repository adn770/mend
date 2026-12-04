"""Bytecode folders under scripts/fixtures, recorded before a run and compared after it (S092)."""

from __future__ import annotations

from pathlib import Path


def snapshot(root: Path) -> dict[Path, int]:
    """Every `__pycache__` folder and file under `root` with its modification time."""
    raise NotImplementedError("S092")


def changes(before: dict[Path, int], after: dict[Path, int]) -> list[Path]:
    """The paths of `after` that are new or changed since `before`."""
    raise NotImplementedError("S092")
