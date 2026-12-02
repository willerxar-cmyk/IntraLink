"""Verify recorded, local generated RGB image-matrix evidence.

Platform names and log origin are caller assertions. Fingerprints identify
reported ordered payloads; neither they nor log hashes authenticate provenance.
The measured times cover independent tile encoding, not application latency.
"""
import argparse
import hashlib
import json
import math
from pathlib import Path
import re
import statistics
import sys


WORKLOADS = (
    (960, 540, "Colors2"), (960, 540, "Colors4"),
    (960, 540, "Colors16"), (960, 540, "Colors17"),
    (960, 540, "Diverse"), (97, 79, "Diverse"),
    (1920, 1080, "Mixed"), (1920, 1080, "Diverse"),
)
SUITES = ("combined", "rejection")
CASES = tuple((suite, *workload) for workload in WORKLOADS for suite in SUITES)
ARMS = 4
TRIALS = 4
FRAMES_PER_TRIAL = 4
REPEATS = ARMS * TRIALS * FRAMES_PER_TRIAL
ROUNDING_MS = 0.00050001

KEY = r"suite=(\w+) width=(\d+) height=(\d+) pattern=(\w+)"
TRIAL = re.compile(r"COMPACT_MULTIBIT_IMAGE_TRIALS " + KEY + r" arm=(\d+) ms=(\[.*\])")
SUMMARY = re.compile(r"COMPACT_MULTIBIT_IMAGE " + KEY +
                     r" arm=(\d+) frames_per_trial=(\d+) median_ms=(\d+\.\d{3}) max_trial_ms=(\d+\.\d{3})")
CHECK = re.compile(r"COMPACT_MULTIBIT_IMAGE_CHECK " + KEY +
                   r" bytes=(\d+) pixels=(\d+) exact_bytes=true exact_pixels=true")
IDENTITY = re.compile(r"COMPACT_COMBINED_IMAGE_ID " + KEY + r" fingerprint=([0-9a-f]{16})")
SUCCESS = re.compile(r"test result: ok\. 1 passed; 0 failed; 0 ignored; 0 measured; \d+ filtered out; finished in \d+(?:\.\d+)?s")


def require(condition, message):
    if not condition:
        raise ValueError(message)


def case_key(groups):
    suite, width, height, pattern = groups[:4]
    return suite, int(width), int(height), pattern


def label(case):
    suite, width, height, pattern = case
    return f"{suite}/{width}x{height}/{pattern}"


def valid_time(value):
    return (type(value) in (int, float) and
            0 < value <= 1_000_000_000 and math.isfinite(value))


def evidence_lines(text):
    records = []
    completions = []
    saw_exit = False
    for line in text.splitlines():
        line = line.strip()
        if line.startswith("test "):
            prefix, separator, tail = line.partition(" ... ")
            if separator and prefix.endswith("::compact_combined_generated_image_matrix"):
                line = tail
        if line.startswith("COMPACT_"):
            require(not completions, "matrix evidence after completion")
            records.append(line)
        elif "COMPACT_" in line:
            raise ValueError("unexpected embedded matrix marker")
        elif line.startswith("test result:"):
            completions.append(line)
        elif "CHILD_EXIT=" in line:
            require(not saw_exit and bool(completions) and
                    line.split().count("CHILD_EXIT=0") == 1 and
                    sum(token.startswith("CHILD_EXIT=") for token in line.split()) == 1,
                    "invalid child exit evidence")
            saw_exit = True
    require(len(completions) == 1 and SUCCESS.fullmatch(completions[0]),
            "missing or unsuccessful single-test completion")
    return records


def parse_matrix(text):
    """Require the complete ordered matrix and reconcile every raw sample."""
    lines = evidence_lines(text)
    expected_records = len(CASES) * (ARMS * 2 + 2)
    require(len(lines) == expected_records, "unexpected number of matrix records")
    cursor = iter(lines)
    result = {}
    for case in CASES:
        name = label(case)
        arms = []
        for arm in range(ARMS):
            trial = TRIAL.fullmatch(next(cursor))
            require(trial is not None, f"{name}: invalid trial record")
            groups = trial.groups()
            require(case_key(groups) == case and int(groups[4]) == arm,
                    f"{name}: missing, duplicated or reordered trial")
            times = json.loads(groups[5])
            require(isinstance(times, list) and len(times) == TRIALS and
                    all(valid_time(value) for value in times),
                    f"{name}: invalid trial durations")
            summary = SUMMARY.fullmatch(next(cursor))
            require(summary is not None, f"{name}: invalid timing summary")
            groups = summary.groups()
            require(case_key(groups) == case and int(groups[4]) == arm and
                    int(groups[5]) == FRAMES_PER_TRIAL,
                    f"{name}: wrong summary identity or image count")
            median = statistics.median(times)
            maximum = max(times)
            require(abs(float(groups[6]) - median) <= ROUNDING_MS and
                    abs(float(groups[7]) - maximum) <= ROUNDING_MS,
                    f"{name}: summary disagrees with raw trial durations")
            arms.append({"trial_ms": times, "median_ms": median, "max_trial_ms": maximum,
                         "logged_median_ms": float(groups[6])})
        check = CHECK.fullmatch(next(cursor))
        require(check is not None, f"{name}: missing exact byte/pixel evidence")
        groups = check.groups()
        require(case_key(groups) == case, f"{name}: wrong count record")
        payload, pixels = int(groups[4]), int(groups[5])
        require(pixels == case[1] * case[2] * REPEATS,
                f"{name}: inconsistent pixel count")
        require(0 < payload <= pixels * 3 and payload % ARMS == 0,
                f"{name}: inconsistent payload byte count")
        identity = IDENTITY.fullmatch(next(cursor))
        require(identity is not None and case_key(identity.groups()) == case,
                f"{name}: missing or invalid fingerprint record")
        result[case] = {"arms": arms, "checked_pixels": pixels,
                        "checked_payload_bytes": payload,
                        "fingerprint": identity.group(5)}
    for workload in WORKLOADS:
        first, second = (result[(suite, *workload)] for suite in SUITES)
        require(corpus(first) == corpus(second),
                f"{workload}: the two comparison suites used different reported corpora")
    return result


def corpus(row):
    return (row["fingerprint"], row["checked_pixels"], row["checked_payload_bytes"])


def summarize(matrix):
    results = {}
    for case, row in matrix.items():
        arms = row["arms"]
        reference = statistics.mean(arm["median_ms"] for arm in arms[:2])
        # Retain raw trial totals and quantify A/A variation rather than
        # applying a performance gate to a small sample.
        results[label(case)] = {
            "fingerprint": row["fingerprint"],
            "checked_pixels": row["checked_pixels"],
            "checked_payload_bytes": row["checked_payload_bytes"],
            "reference_batch_median_ms": reference,
            "reference_aa_difference_percent": 100 * (arms[1]["median_ms"] / arms[0]["median_ms"] - 1),
            "arms": {
                str(i): {**arm, "change_percent": 100 * (arm["median_ms"] / reference - 1)}
                for i, arm in enumerate(arms)
            },
        }
    return {
        "scope": "local_generated_independent_image_tile_encoding",
        "application_certified": False,
        "provenance_authenticated": False,
        "cases": len(matrix), "distinct_workloads": len(WORKLOADS),
        "timing_samples": len(matrix) * ARMS * TRIALS,
        "images_per_trial": FRAMES_PER_TRIAL,
        "checked_pixels": sum(row["checked_pixels"] for row in matrix.values()),
        "checked_payload_bytes": sum(row["checked_payload_bytes"] for row in matrix.values()),
        "within_log_corpus_matched": True,
        "results": results,
    }


def qualify(*, linux=None, windows=None):
    paths = {name: path for name, path in (("linux", linux), ("windows", windows))
             if path is not None}
    require(bool(paths), "at least one evidence log is required")
    matrices = {}
    reports = {}
    hashes = set()
    for name, path in paths.items():
        raw = Path(path).read_bytes()
        sha = hashlib.sha256(raw).hexdigest()
        require(sha not in hashes, "duplicate evidence logs are not independent runs")
        hashes.add(sha)
        matrix = parse_matrix(raw.decode("utf-8-sig"))
        matrices[name] = matrix
        reports[name] = {**summarize(matrix), "evidence_sha256": sha}
    paired = len(paths) == 2
    if paired:
        require(matrices["linux"] != matrices["windows"],
                "identical parsed measurements are not independent evidence")
        for case in CASES:
            require(corpus(matrices["linux"][case]) == corpus(matrices["windows"][case]),
                    f"{label(case)}: cross-platform reported corpus mismatch")
    return {
        "scope": "local_generated_independent_image_tile_encoding",
        "application_certified": False,
        "provenance_authenticated": False,
        "platforms_present": list(paths),
        "cross_platform_corpus_matched": paired,
        "total_checked_pixels": sum(r["checked_pixels"] for r in reports.values()),
        "total_checked_payload_bytes": sum(r["checked_payload_bytes"] for r in reports.values()),
        "platforms": reports,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--linux", type=Path)
    parser.add_argument("--windows", type=Path)
    args = parser.parse_args()
    try:
        print(json.dumps(qualify(**vars(args)), indent=2, sort_keys=True, allow_nan=False))
    except (OSError, UnicodeError, ValueError, OverflowError) as error:
        print(f"IMAGE_MATRIX_VERIFY_FAILED: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
