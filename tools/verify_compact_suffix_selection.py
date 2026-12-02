"""Reconcile generated offline RGB palette-suffix comparisons."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import statistics
import sys

from verify_compact_decode_repeatability import evidence_lines, require
from verify_compact_image_matrix import TRIAL, SUMMARY, CHECK, IDENTITY, valid_time

TILE_CASES = (
    ("binary", 1024, 2), ("binary_small", 256, 2),
    ("general4", 1024, 4), ("general16", 1024, 16),
    ("general17", 1024, 17), ("early32_4", 1024, 4),
    ("early32_16", 1024, 16), ("middle512_4", 1024, 4),
    ("middle512_16", 1024, 16), ("late896_16", 1024, 16),
    ("late1008_16", 1024, 16), ("early32_17", 1024, 17),
    ("runs", 1024, 4),
)
IMAGE_CASES = ((960, 540, "Colors2"), (960, 540, "Late16"),
               (1920, 1080, "Mixed"), (1920, 1080, "Diverse"),
               (1920, 1080, "Late16"))
TILE_KEY = r"suite=suffix kind=(\w+) colors=(\d+)"
TILE_TRIAL = re.compile(r"COMPACT_STAGED_TRIALS " + TILE_KEY + r" arm=(\d+) ms=(\[.*\])")
TILE_SUMMARY = re.compile(r"COMPACT_STAGED_AB " + TILE_KEY +
                          r" arm=(\d+) tiles_per_trial=(\d+) median_ms=(\d+\.\d{3}) exact_bytes=true")
TILE_CHECK = re.compile(r"COMPACT_STAGED_CHECKED " + TILE_KEY + r" output_bytes=(\d+)")
ARMS = 4
TRIALS = 4
BATCH_TILES = 4096
TILE_EVALUATIONS = ARMS * TRIALS * BATCH_TILES
ROUNDING_MS = 0.00050001


def read_samples(value):
    times = json.loads(value)
    require(isinstance(times, list) and len(times) == TRIALS
            and all(valid_time(v) for v in times), "invalid raw durations")
    return times


def report_case(times):
    medians = [statistics.median(arm) for arm in times]
    reference = statistics.mean(medians[:2])
    return {
        "samples_ms": times,
        "medians_ms": medians,
        "reference_spread_pct": 100 * abs(medians[0] - medians[1]) / reference,
        "change_pct": [100 * (m / reference - 1) for m in medians[2:]],
        "faster_than_both_trials": [
            sum(c < min(a, b) for a, b, c in zip(times[0], times[1], arm))
            for arm in times[2:]
        ],
    }


def parse_tiles(text, *, suite="suffix", cases=TILE_CASES,
                test_name="compact_palette_suffix_tile_matrix"):
    records = evidence_lines(text, test_name=test_name)
    require(len(records) == len(cases) * 9, "wrong tile record count")
    trial_pattern, summary_pattern, check_pattern = (
        re.compile(pattern.pattern.replace("suite=suffix", "suite=" + re.escape(suite)))
        for pattern in (TILE_TRIAL, TILE_SUMMARY, TILE_CHECK)
    )
    rows = iter(records)
    result = {}
    for name, pixels, colors in cases:
        times = []
        for arm in range(ARMS):
            sample = trial_pattern.fullmatch(next(rows))
            require(sample is not None and sample.groups()[:3] == (name, str(colors), str(arm)),
                    "tile trial identity mismatch")
            values = read_samples(sample[4])
            summary = summary_pattern.fullmatch(next(rows))
            require(summary is not None and summary.groups()[:4] ==
                    (name, str(colors), str(arm), str(BATCH_TILES)), "tile summary identity mismatch")
            require(abs(float(summary[5]) - statistics.median(values)) <= ROUNDING_MS,
                    "tile median mismatch")
            times.append(values)
        check = check_pattern.fullmatch(next(rows))
        require(check is not None and check.groups()[:2] == (name, str(colors)),
                "tile exact-byte evidence missing")
        size = int(check[3])
        require(0 < size <= pixels * TILE_EVALUATIONS * 3 and size % ARMS == 0,
                "tile output byte count inconsistent")
        result[name] = {**report_case(times), "checked_bytes": size,
                        "tile_evaluations": TILE_EVALUATIONS,
                        "input_pixel_evaluations": pixels * TILE_EVALUATIONS}
    return result


def parse_images(text, *, suite="suffix", cases=IMAGE_CASES,
                 test_name="compact_palette_suffix_image_matrix"):
    records = evidence_lines(text, test_name=test_name)
    require(len(records) == len(cases) * 10, "wrong image record count")
    rows = iter(records)
    result = {}
    for width, height, pattern in cases:
        key = (suite, str(width), str(height), pattern)
        times = []
        for arm in range(ARMS):
            sample = TRIAL.fullmatch(next(rows))
            require(sample is not None and sample.groups()[:5] == (*key, str(arm)),
                    "image trial identity mismatch")
            values = read_samples(sample[6])
            summary = SUMMARY.fullmatch(next(rows))
            require(summary is not None and summary.groups()[:6] == (*key, str(arm), "4"),
                    "image summary identity mismatch")
            require(abs(float(summary[7]) - statistics.median(values)) <= ROUNDING_MS
                    and abs(float(summary[8]) - max(values)) <= ROUNDING_MS,
                    "image timing summary mismatch")
            times.append(values)
        check = CHECK.fullmatch(next(rows))
        require(check is not None and check.groups()[:4] == key, "image exact evidence missing")
        size, pixels = map(int, check.groups()[4:])
        require(pixels == width * height * ARMS * TRIALS * 4
                and 0 < size <= pixels * 3 and size % ARMS == 0, "image count mismatch")
        identity = IDENTITY.fullmatch(next(rows))
        require(identity is not None and identity.groups()[:4] == key,
                "image fingerprint missing")
        result[f"{width}x{height}/{pattern}"] = {
            **report_case(times), "checked_pixels": pixels,
            "checked_bytes": size, "fingerprint": identity[5],
        }
    return result


def read_log(path, parse):
    data = Path(path).read_bytes()
    return {"sha256": hashlib.sha256(data).hexdigest(),
            "cases": parse(data.decode("utf-8-sig"))}


def qualify(kind, paths, *, parse=None, arms=None):
    require(kind in ("tiles", "images"), "invalid evidence kind")
    if parse is None:
        parse = parse_tiles if kind == "tiles" else parse_images
    if arms is None:
        arms = ["reference", "reference", "suffix128", "suffix512"]
    reports = [read_log(path, parse) for path in paths]
    require(bool(reports), "missing evidence")
    for i, report in enumerate(reports):
        for previous in reports[:i]:
            require(report["sha256"] != previous["sha256"], "duplicate log")
            keys = ("checked_bytes", "fingerprint", "checked_pixels") if kind == "images" else (
                "checked_bytes", "tile_evaluations", "input_pixel_evaluations")
            for name, row in report["cases"].items():
                prior = previous["cases"][name]
                require(all(row[k] == prior[k] for k in keys), "reported corpus mismatch")
                require(row["samples_ms"] != prior["samples_ms"], "duplicate raw samples")
    return {"scope": "offline_generated_rgb_" + kind,
            "application_certified": False, "provenance_authenticated": False,
            "arm_definitions": arms,
            "runs": reports}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("kind", choices=("tiles", "images"))
    parser.add_argument("logs", nargs="+", type=Path)
    args = parser.parse_args()
    try:
        print(json.dumps(qualify(args.kind, args.logs), indent=2, allow_nan=False))
    except (OSError, UnicodeError, ValueError, OverflowError) as exc:
        print(f"SUFFIX_VERIFY_FAILED: {exc}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
