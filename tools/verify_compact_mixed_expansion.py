"""Verify recorded local mixed RGB expansion evidence and repeated runs.

No inference about authenticated provenance, application latency, or sustained
performance is made. All timing totals and outliers remain in the report.
"""
import argparse
import hashlib
import json
from pathlib import Path
import re
import sys

from verify_compact_decode_repeatability import (
    BATCHES, REPEATS, TILES, TRIALS, evidence_lines, require,
    summarize_timings,
)


MIXES = ("binary", "binary_heavy", "two_bit_heavy", "four_bit_heavy", "balanced", "partial")
METHODS = ("all", "conservative")
TRIAL = re.compile(
    r"COMPACT_MIXED_EXPANSION_TRIAL mix=(\w+) trial=(\d+) tiles_per_arm=(\d+)"
    r" a0_ns=(\d+) a1_ns=(\d+) all_ns=(\d+) conservative_ns=(\d+)"
)
CHECK = re.compile(
    r"COMPACT_MIXED_EXPANSION_CHECK mix=(\w+) trials=(\d+) batches=(\d+)"
    r" bytes=(\d+) checked_pixels=(\d+) binary=(\d+) two_bit=(\d+) four_bit=(\d+)"
    r" fingerprint=([0-9a-f]{16}) exact_pixels=true guards=true balanced=true"
)
# Every generated sample occurs in half the batches and all four arms.
MULTIPLICITY = BATCHES // 2 * 4


def parse_matrix(text):
    records = evidence_lines(text, test_name="compact_mixed_expansion_matrix")
    require(len(records) == len(MIXES) * (TRIALS + 1), "incomplete or duplicate records")
    cursor = iter(records)
    matrix = {}
    for mix in MIXES:
        times = []
        for trial in range(TRIALS):
            match = TRIAL.fullmatch(next(cursor))
            require(match is not None, f"{mix}: invalid trial record")
            name, ordinal, tiles, *values = match.groups()
            values = tuple(map(int, values))
            require((name, int(ordinal), int(tiles)) == (mix, trial, TILES),
                    f"{mix}: wrong trial identity or tile count")
            require(all(0 < value <= 3_600_000_000_000 for value in values),
                    f"{mix}: invalid timed duration")
            times.append(values)
        match = CHECK.fullmatch(next(cursor))
        require(match is not None, f"{mix}: invalid exact/balanced check")
        name, trials, batches, size, pixels, binary, two, four, identity = match.groups()
        trials, batches, size, pixels, binary, two, four = map(
            int, (trials, batches, size, pixels, binary, two, four)
        )
        require((name, trials, batches) == (mix, TRIALS, BATCHES),
                f"{mix}: inconsistent check identity")
        require(binary + two + four == REPEATS, f"{mix}: wrong tile count")
        require(all(v % MULTIPLICITY == 0 for v in (size, pixels, binary, two, four)),
                f"{mix}: counts disagree with repeated sample multiplicity")
        lower, upper = (17, 127) if mix == "partial" else (32, 1024)
        require(lower * REPEATS <= pixels <= upper * REPEATS,
                f"{mix}: impossible pixel count")
        # Conservative bounds from per-palette headers and bit widths.
        minimum = sum(count * (header + (lower * width + 7) // 8)
                      for count, header, width in ((binary, 7, 1), (two, 10, 2), (four, 16, 4)))
        maximum = sum(count * (header + (upper * width + 7) // 8)
                      for count, header, width in ((binary, 7, 1), (two, 13, 2), (four, 49, 4)))
        require(minimum <= size <= maximum, f"{mix}: impossible payload count")
        require((binary == REPEATS and two == four == 0) if mix == "binary"
                else binary > 0 and two > 0 and four > 0,
                f"{mix}: inconsistent palette distribution")
        dominant = {"binary_heavy": binary, "two_bit_heavy": two, "four_bit_heavy": four}
        if mix in dominant:
            require(dominant[mix] * 2 > REPEATS, f"{mix}: declared majority is absent")
        matrix[mix] = {"times": times, "checked_pixels": pixels, "checked_bytes": size,
                       "palette_counts": {"binary": binary, "two_bit": two, "four_bit": four},
                       "fingerprint": identity}
    # Only the lengths differ between these two generated workloads.
    require(matrix["balanced"]["palette_counts"] == matrix["partial"]["palette_counts"],
            "balanced and partial have inconsistent palette counts")
    return matrix


def corpus(row):
    return (row["checked_pixels"], row["checked_bytes"], row["palette_counts"], row["fingerprint"])


def summarize(matrix):
    cases = {}
    for mix, row in matrix.items():
        cases[mix] = {
            **{key: value for key, value in row.items() if key != "times"},
            **summarize_timings(row["times"], METHODS),
        }
    return {
        "cases": len(matrix), "timing_samples": len(matrix) * TRIALS * 4,
        "timed_tile_decodes": len(matrix) * REPEATS,
        "checked_pixels": sum(row["checked_pixels"] for row in matrix.values()),
        "checked_bytes": sum(row["checked_bytes"] for row in matrix.values()),
        "results": cases,
    }


def qualify(*, linux=None, windows=None, repeat_linux=None, repeat_windows=None):
    inputs = {name: path for name, path in (
        ("linux", linux), ("windows", windows),
        ("repeat_linux", repeat_linux), ("repeat_windows", repeat_windows),
    ) if path is not None}
    require(bool(inputs), "at least one evidence log is required")
    require(repeat_linux is None or linux is not None, "Linux repeat requires initial Linux log")
    require(repeat_windows is None or windows is not None, "Windows repeat requires initial Windows log")
    matrices, reports, hashes = {}, {}, set()
    for name, path in inputs.items():
        data = Path(path).read_bytes()
        sha = hashlib.sha256(data).hexdigest()
        require(sha not in hashes, "duplicate evidence bytes")
        hashes.add(sha)
        matrix = parse_matrix(data.decode("utf-8-sig"))
        for previous in matrices.values():
            require(matrix != previous, "duplicate parsed measurements")
            for mix in MIXES:
                require(corpus(matrix[mix]) == corpus(previous[mix]),
                        f"{mix}: reported corpus mismatch")
        matrices[name] = matrix
        reports[name] = {**summarize(matrix), "evidence_sha256": sha}
    comparisons = {}
    for os in ("linux", "windows"):
        repeat = "repeat_" + os
        if repeat not in reports:
            continue
        comparisons[os] = {}
        for mix in MIXES:
            before = reports[os]["results"][mix]
            after = reports[repeat]["results"][mix]
            comparisons[os][mix] = {}
            for method in METHODS:
                a, b = before["methods"][method], after["methods"][method]
                comparisons[os][mix][method] = {
                    "initial_median_change_percent": a["median_paired_change_percent"],
                    "repeat_median_change_percent": b["median_paired_change_percent"],
                    "median_difference_percentage_points": (
                        b["median_paired_change_percent"] - a["median_paired_change_percent"]
                    ),
                    "faster_than_both_trials": a["faster_than_both_trials"] + b["faster_than_both_trials"],
                    "slower_than_both_trials": a["slower_than_both_trials"] + b["slower_than_both_trials"],
                    "min_change_percent": min(a["min_change_percent"], b["min_change_percent"]),
                    "max_change_percent": max(a["max_change_percent"], b["max_change_percent"]),
                    "trials": TRIALS * 2,
                }
    return {
        "scope": "local_generated_independent_mixed_rgb_tile_expansion",
        "provenance_authenticated": False, "performance_certified": False,
        "application_certified": False,
        "cross_platform_corpus_matched": "linux" in matrices and "windows" in matrices,
        "runs_present": list(inputs),
        "same_platform_repeats": comparisons,
        "total_checked_pixels": sum(r["checked_pixels"] for r in reports.values()),
        "total_checked_bytes": sum(r["checked_bytes"] for r in reports.values()),
        "total_timed_tile_decodes": sum(r["timed_tile_decodes"] for r in reports.values()),
        "total_timing_samples": sum(r["timing_samples"] for r in reports.values()),
        "runs": reports,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("linux", "windows", "repeat-linux", "repeat-windows"):
        parser.add_argument("--" + name, type=Path)
    try:
        print(json.dumps(qualify(**vars(parser.parse_args())), indent=2, sort_keys=True,
                         allow_nan=False))
    except (OSError, UnicodeError, ValueError, OverflowError) as error:
        print(f"MIXED_EXPANSION_VERIFY_FAILED: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
