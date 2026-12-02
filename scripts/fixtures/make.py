#!/usr/bin/env python3
"""Make a named fixture repository: `make.py <scenario> <dir>` or `make.py --list` (S069)."""

from __future__ import annotations

import sys


def main(argv: list[str]) -> int:
    """Run the command line; returns the process exit status."""
    raise NotImplementedError("S069")


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
