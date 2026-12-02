"""The fixture of the tests of scripts/gallery_fonts.py (S073)."""

from pathlib import Path

import pytest

from fonts_support import Setup


@pytest.fixture
def setup(tmp_path: Path) -> Setup:
    return Setup(tmp_path)
