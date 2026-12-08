#!/usr/bin/env python3
"""Prepare an older base checkout for simulated Command-drag screenshots."""

import argparse
from pathlib import Path

WATCH = Path("src/nimble/src-tauri/src/tiling/watch.rs")
LEGACY = "CGEventSourceFlagsState(1)"
CURRENT = "CGEventSourceFlagsState(MODIFIER_STATE)"


def prepare(checkout: Path) -> None:
    watch = checkout / WATCH
    source = watch.read_text(encoding="utf-8")
    if CURRENT in source and LEGACY not in source:
        return
    if source.count(LEGACY) != 2 or CURRENT in source:
        raise ValueError("Could not identify the two legacy drag modifier reads.")
    watch.write_text(
        source.replace(LEGACY, 'CGEventSourceFlagsState(if cfg!(feature = "simulated-keys") { 0 } else { 1 })'),
        encoding="utf-8",
    )


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("checkout", type=Path)
    prepare(parser.parse_args().checkout)


if __name__ == "__main__":
    main()
