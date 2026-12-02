"""Reconcile offline generated RGB run-aware suffix evidence."""
import argparse
import json
from pathlib import Path
import sys

from verify_compact_suffix_selection import (
    TILE_CASES, parse_tiles, parse_images, qualify as qualify_suffix,
)

SUITE = "run_aware_suffix"
CASES = TILE_CASES + (
    ("runs16", 1024, 16), ("short_runs4", 1024, 4),
    ("short_runs16", 1024, 16),
)
ARMS = ["reference", "reference", "suffix128", "run_aware_cached"]


def parse_run_tiles(text):
    return parse_tiles(text, suite=SUITE, cases=CASES,
                       test_name="compact_run_aware_suffix_tile_matrix")


def parse_run_images(text):
    return parse_images(text, suite=SUITE,
                        test_name="compact_run_aware_suffix_image_matrix")


def qualify(kind, paths):
    parse = parse_run_tiles if kind == "tiles" else parse_run_images
    report = qualify_suffix(kind, paths, parse=parse, arms=ARMS)
    report.update({
        "scope": "offline_run_aware_generated_rgb_" + kind,
        "performance_certified": False,
        "limitations": [
            "Generated RGB inputs and independent local tile encoding only.",
            "Tile benchmark records verify counts, not authenticated input fingerprints.",
            "Image benchmark records include reported payload fingerprints.",
            "Timing changes are descriptive, not application latency.",
        ],
    })
    return report


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("kind", choices=("tiles", "images"))
    parser.add_argument("logs", nargs="+", type=Path)
    args = parser.parse_args()
    try:
        print(json.dumps(qualify(args.kind, args.logs), indent=2, allow_nan=False))
    except (OSError, UnicodeError, ValueError, OverflowError) as exc:
        print(f"RUN_AWARE_VERIFY_FAILED: {exc}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
