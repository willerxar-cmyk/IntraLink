"""Reconcile local generated RGB decoder repeatability logs.

Checks recorded evidence structure and corpus identity, not authenticated
provenance. Timing statistics are descriptive; no application or performance
certification is inferred from a local expansion microbenchmark.
"""
import argparse
import hashlib
import json
from pathlib import Path
import re
import statistics
import sys


CASES = tuple((n, c) for n in (32, 96, 256, 1024) for c in (2, 3, 4, 8, 16))
TRIALS = 12
BATCHES = 120
BATCH = 64
ARMS = ("reference0", "reference1", "explicit", "lookup")
TILES = BATCHES * BATCH
REPEATS = TILES * TRIALS * len(ARMS)
KEY = r"pixels=(\d+) colors=(\d+)"
TRIAL = re.compile(r"COMPACT_DECODE_REPEAT_TRIAL " + KEY +
                   r" trial=(\d+) tiles_per_arm=(\d+) a0_ns=(\d+) a1_ns=(\d+) explicit_ns=(\d+) lookup_ns=(\d+)")
CHECK = re.compile(r"COMPACT_DECODE_REPEAT_CHECK " + KEY +
                   r" trials=(\d+) batches=(\d+) bytes=(\d+) checked_pixels=(\d+) fingerprint=([0-9a-f]{16}) exact_pixels=true guards=true balanced=true")
SUCCESS = re.compile(r"test result: ok\. 1 passed; 0 failed; 0 ignored; 0 measured; \d+ filtered out; finished in \d+(?:\.\d+)?s")


def require(condition, message):
    if not condition:
        raise ValueError(message)


def payload_size(n, count):
    width = 1 if count == 2 else 2 if count <= 4 else 4
    return 1 + 3 * count + (n * width + 7) // 8


def evidence_lines(text, *, test_name="compact_multibit_decode_repeatability_matrix"):
    records = []
    completions = []
    saw_exit = False
    for line in text.splitlines():
        line = line.strip()
        if line.startswith("test "):
            prefix, separator, tail = line.partition(" ... ")
            if separator and prefix.endswith("::" + test_name):
                line = tail
        if line.startswith("COMPACT_"):
            require(not completions, "records after completion")
            records.append(line)
        elif "COMPACT_" in line:
            raise ValueError("unexpected embedded evidence marker")
        elif line.startswith("test result:"):
            completions.append(line)
        elif "CHILD_EXIT=" in line:
            require(not saw_exit and bool(completions)
                    and line.split().count("CHILD_EXIT=0") == 1
                    and sum(token.startswith("CHILD_EXIT=") for token in line.split()) == 1,
                    "invalid child exit evidence")
            saw_exit = True
    require(len(completions) == 1 and SUCCESS.fullmatch(completions[0]),
            "missing successful single-test completion")
    return records


def parse_matrix(text):
    records = evidence_lines(text)
    require(len(records) == len(CASES) * (TRIALS + 1), "incomplete or duplicate records")
    cursor = iter(records)
    matrix = {}
    for n, count in CASES:
        label = f"{n}/{count}"
        times = []
        for trial in range(TRIALS):
            match = TRIAL.fullmatch(next(cursor))
            require(match is not None, f"{label}: invalid trial")
            pixels, colors, ordinal, tiles, *values = map(int, match.groups())
            require((pixels, colors, ordinal, tiles) == (n, count, trial, TILES),
                    f"{label}: wrong trial identity or tile count")
            require(all(0 < v <= 3_600_000_000_000 for v in values),
                    f"{label}: invalid timed duration")
            times.append(tuple(values))
        check = CHECK.fullmatch(next(cursor))
        require(check is not None, f"{label}: missing exact/balanced check")
        pixels, colors, trials, batches, size, checked = map(int, check.groups()[:6])
        require((pixels, colors, trials, batches) == (n, count, TRIALS, BATCHES),
                f"{label}: invalid check identity")
        require(checked == n * REPEATS and size == payload_size(n, count) * REPEATS,
                f"{label}: inconsistent measured corpus counts")
        matrix[n, count] = {"times": times, "checked_pixels": checked,
                            "checked_bytes": size, "fingerprint": check.group(7)}
    return matrix


def corpus(row):
    return row["checked_pixels"], row["checked_bytes"], row["fingerprint"]


def summarize_timings(times, method_names):
    """Descriptive paired statistics; retain every recorded trial."""
    baselines = [(a + b) / 2 for a, b, _, _ in times]
    spreads = [100 * abs(a - b) / baseline
               for (a, b, _, _), baseline in zip(times, baselines)]
    methods = {}
    for arm, name in enumerate(method_names, start=2):
        changes = [100 * (sample[arm] / baseline - 1)
                   for sample, baseline in zip(times, baselines)]
        methods[name] = {
            "median_paired_change_percent": statistics.median(changes),
            "min_change_percent": min(changes),
            "max_change_percent": max(changes),
            "faster_than_both_trials": sum(sample[arm] < min(sample[:2]) for sample in times),
            "slower_than_both_trials": sum(sample[arm] > max(sample[:2]) for sample in times),
            "median_ns_per_tile": statistics.median(sample[arm] / TILES for sample in times),
        }
    return {
        "reference_median_abs_spread_percent": statistics.median(spreads),
        "reference_max_abs_spread_percent": max(spreads),
        "reference_median_ns_per_tile": statistics.median(baselines) / TILES,
        "trial_totals_ns": times,
        "methods": methods,
    }


def summarize(matrix):
    cases = {}
    for (n, count), row in matrix.items():
        cases[f"{n}/{count}"] = {
            "fingerprint": row["fingerprint"],
            "checked_pixels": row["checked_pixels"],
            "checked_bytes": row["checked_bytes"],
            **summarize_timings(row["times"], ARMS[2:]),
        }
    return {
        "cases": len(matrix), "timing_samples": len(matrix) * TRIALS * len(ARMS),
        "timed_tile_decodes": len(matrix) * REPEATS,
        "checked_pixels": sum(row["checked_pixels"] for row in matrix.values()),
        "checked_bytes": sum(row["checked_bytes"] for row in matrix.values()),
        "results": cases,
    }

def qualify(*, linux=None, windows=None):
    inputs = {os: path for os, path in (("linux", linux), ("windows", windows))
              if path is not None}
    require(bool(inputs), "at least one evidence log is required")
    matrices, reports, hashes = {}, {}, set()
    for os, path in inputs.items():
        raw = Path(path).read_bytes()
        sha = hashlib.sha256(raw).hexdigest()
        require(sha not in hashes, "duplicate evidence bytes")
        hashes.add(sha)
        matrix = parse_matrix(raw.decode("utf-8-sig"))
        matrices[os] = matrix
        reports[os] = {**summarize(matrix), "evidence_sha256": sha}
    paired = len(inputs) == 2
    if paired:
        require(matrices["linux"] != matrices["windows"], "duplicate parsed measurements")
        for case in CASES:
            require(corpus(matrices["linux"][case]) == corpus(matrices["windows"][case]),
                    f"{case}: reported corpus mismatch")
    return {
        "scope": "local_generated_independent_rgb_tile_expansion",
        "application_certified": False, "provenance_authenticated": False,
        "performance_certified": False,
        "cross_platform_corpus_matched": paired,
        "platforms_present": list(inputs),
        "total_checked_pixels": sum(r["checked_pixels"] for r in reports.values()),
        "total_checked_bytes": sum(r["checked_bytes"] for r in reports.values()),
        "total_timed_tile_decodes": sum(r["timed_tile_decodes"] for r in reports.values()),
        "platforms": reports,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--linux", type=Path)
    parser.add_argument("--windows", type=Path)
    try:
        print(json.dumps(qualify(**vars(parser.parse_args())), indent=2, sort_keys=True,
                         allow_nan=False))
    except (OSError, UnicodeError, ValueError, OverflowError) as error:
        print(f"DECODE_REPEAT_VERIFY_FAILED: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
