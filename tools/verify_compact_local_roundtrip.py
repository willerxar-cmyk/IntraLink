"""Reconcile offline generated RGB roundtrip evidence, not application latency.

Recorded fingerprints and hashes identify reported evidence, not provenance.
Retain all samples; timing statistics are descriptive, not certification.
"""
import argparse
import hashlib
import json
import math
from pathlib import Path
import re
import statistics
import sys

from verify_compact_decode_repeatability import evidence_lines, require

CASES = ((960, 540, "Colors2"), (960, 540, "Colors4"),
         (960, 540, "Colors16"), (960, 540, "Diverse"),
         (1920, 1080, "Mixed"), (1920, 1080, "Diverse"))
TRIALS = 4
IMAGES = 4
ARMS = ("reference0", "reference1", "encoder_only", "candidate")
PHASES = ("encode", "reconstruct", "pair")
KEY = r"width=(\d+) height=(\d+) pattern=(\w+)"
SAMPLE = re.compile(r"COMPACT_LOCAL_ROUNDTRIP_SAMPLE " + KEY +
                    r" trial=(\d+) image=(\d+) arm=(\d+)"
                    r" encode_ns=(\d+) reconstruct_ns=(\d+) pair_ns=(\d+)")
CHECK = re.compile(r"COMPACT_LOCAL_ROUNDTRIP_CHECK " + KEY +
                   r" trials=(\d+) bytes=(\d+) pixels=(\d+)"
                   r" output_capacity_sum=(\d+) fingerprint=([0-9a-f]{16})"
                   r" exact_bytes=true exact_pixels=true guards=true capacity_stable=true")
PER_ARM = TRIALS * IMAGES


def label(case):
    width, height, pattern = case
    return f"{width}x{height}/{pattern}"


def case_key(groups):
    return int(groups[0]), int(groups[1]), groups[2]


def parse_matrix(text):
    return _parse_matrix(text, CASES, "compact_generated_local_roundtrip_matrix")


def _parse_matrix(text, cases, test_name):
    records = evidence_lines(text, test_name=test_name)
    require(len(records) == len(cases) * (PER_ARM * len(ARMS) + 1),
            "incomplete or duplicate roundtrip records")
    cursor = iter(records)
    matrix = {}
    for case in cases:
        name = label(case)
        samples = []
        for trial in range(TRIALS):
            for image in range(IMAGES):
                arms = []
                for arm in range(len(ARMS)):
                    match = SAMPLE.fullmatch(next(cursor))
                    require(match is not None, f"{name}: malformed sample")
                    fields = match.groups()
                    ordinal = tuple(map(int, fields[3:6]))
                    require(case_key(fields) == case and ordinal == (trial, image, arm),
                            f"{name}: incorrect, missing or reordered sample identity")
                    encode, reconstruct, pair = map(int, fields[6:])
                    require(0 < encode and 0 < reconstruct and
                            encode + reconstruct == pair <= 3_600_000_000_000,
                            f"{name}: invalid or inconsistent phase duration")
                    arms.append((encode, reconstruct, pair))
                samples.append(arms)
        match = CHECK.fullmatch(next(cursor))
        require(match is not None, f"{name}: missing exact and stable buffer evidence")
        fields = match.groups()
        trials, size, pixels, capacity = map(int, fields[3:7])
        require(case_key(fields) == case and trials == TRIALS,
                f"{name}: incorrect check identity")
        expected = case[0] * case[1] * PER_ARM
        require(pixels == expected * len(ARMS),
                f"{name}: incorrect pixel count")
        require(0 < size <= pixels * 3 and size % len(ARMS) == 0,
                f"{name}: inconsistent payload count")
        # Vec capacity may exceed the requested reservation; do not assert
        # allocator-specific equality or interpret capacity as process RSS.
        require(capacity >= expected * 3 and size <= capacity * len(ARMS),
                f"{name}: inconsistent reported output capacity")
        matrix[case] = {"samples_ns": samples, "checked_pixels": pixels,
                        "checked_payload_bytes": size, "output_capacity_sum": capacity,
                        "fingerprint": fields[7]}
    return matrix


def corpus(row):
    return row["fingerprint"], row["checked_pixels"], row["checked_payload_bytes"]


def distribution(values):
    ordered = sorted(values)
    def rank(q):
        return ordered[math.ceil(q * len(ordered)) - 1]
    return {"count": len(ordered), "median_ns": statistics.median(ordered),
            "p95_ns": rank(0.95), "p99_ns": rank(0.99),
            "min_ns": ordered[0], "max_ns": ordered[-1]}


def phase_report(samples, phase):
    columns = [[sample[arm][phase] for sample in samples] for arm in range(len(ARMS))]
    report = {name: distribution(values) for name, values in zip(ARMS, columns)}
    baseline = [(sample[0][phase] + sample[1][phase]) / 2 for sample in samples]
    report["reference_aa_median_abs_spread_percent"] = statistics.median(
        100 * abs(sample[0][phase] - sample[1][phase]) / base
        for sample, base in zip(samples, baseline))
    for arm in (2, 3):
        values = columns[arm]
        report[ARMS[arm]].update({
            "median_paired_change_percent": statistics.median(
                100 * (value / base - 1) for value, base in zip(values, baseline)),
            "change_of_medians_percent": 100 * (
                statistics.median(values) /
                statistics.mean(statistics.median(column) for column in columns[:2]) - 1),
            "faster_than_both": sum(value < min(a, b) for value, a, b
                                    in zip(values, columns[0], columns[1])),
            "slower_than_both": sum(value > max(a, b) for value, a, b
                                    in zip(values, columns[0], columns[1])),
        })
    changes = [100 * (candidate / encoder - 1)
               for encoder, candidate in zip(columns[2], columns[3])]
    report["candidate_vs_encoder_only"] = {
        "count": len(changes),
        "median_paired_change_percent": statistics.median(changes),
        "paired_change_percent": changes,
        "faster_count": sum(change < 0 for change in changes),
    }
    return report


def worst_pair(samples):
    index = max(range(len(samples)), key=lambda i: samples[i][3][2])
    encode, reconstruct, pair = samples[index][3]
    return {"trial": index // IMAGES, "image": index % IMAGES,
            "encode_ns": encode, "reconstruct_ns": reconstruct,
            "pair_ns": pair, "all_arms_ns": samples[index]}


def summarize(matrix):
    return {
        "results": {label(case): {**row,
            "candidate_worst_pair": worst_pair(row["samples_ns"]), "phases": {
            name: phase_report(row["samples_ns"], index)
            for index, name in enumerate(PHASES)}}
            for case, row in matrix.items()},
        "checked_pixels": sum(row["checked_pixels"] for row in matrix.values()),
        "checked_payload_bytes": sum(row["checked_payload_bytes"] for row in matrix.values()),
        "timing_samples": len(matrix) * PER_ARM * len(ARMS),
    }


def qualify(*, linux=None, windows=None):
    paths = {name: path for name, path in (("linux", linux), ("windows", windows))
             if path is not None}
    require(bool(paths), "at least one evidence log is required")
    reports, matrices = {}, {}
    for name, path in paths.items():
        raw = Path(path).read_bytes()
        digest = hashlib.sha256(raw).hexdigest()
        matrix = parse_matrix(raw.decode("utf-8-sig"))
        for previous in matrices.values():
            require(any(matrix[case]["samples_ns"] != previous[case]["samples_ns"]
                        for case in CASES), "duplicate parsed timing measurements")
            require(all(corpus(matrix[case]) == corpus(previous[case])
                        for case in CASES), "cross-platform corpus mismatch")
        matrices[name] = matrix
        reports[name] = {**summarize(matrix), "evidence_sha256": digest}
    return {
        "scope": "offline_generated_independent_rgb_image_roundtrip",
        "application_certified": False, "performance_certified": False,
        "provenance_authenticated": False,
        "cross_platform_corpus_matched": len(matrices) == 2,
        "total_checked_pixels": sum(r["checked_pixels"] for r in reports.values()),
        "total_checked_payload_bytes": sum(r["checked_payload_bytes"] for r in reports.values()),
        "total_timing_samples": sum(r["timing_samples"] for r in reports.values()),
        "platforms": reports,
        "limitations": ["Only 16 image samples per arm per workload.",
                        "P95 and P99 are nearest-rank descriptive sample statistics.",
                        "The reported capacity is not process peak memory.",
                        "The local roundtrip excludes capture, transport and display."],
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--linux", type=Path)
    parser.add_argument("--windows", type=Path)
    try:
        print(json.dumps(qualify(**vars(parser.parse_args())), indent=2,
                         sort_keys=True, allow_nan=False))
    except (OSError, UnicodeError, ValueError, OverflowError) as error:
        print(f"ROUNDTRIP_VERIFY_FAILED: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
