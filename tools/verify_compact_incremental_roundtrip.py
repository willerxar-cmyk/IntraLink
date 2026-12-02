"""Verify incremental offline RGB roundtrip matrices against optimized controls."""
import argparse
import hashlib
import json
from pathlib import Path
import sys

from verify_compact_local_roundtrip import _parse_matrix, corpus, require, summarize

CASES = ((960, 540, "Colors2"), (960, 540, "Colors4"),
         (960, 540, "Colors16"), (960, 540, "Colors17"),
         (960, 540, "Diverse"), (1920, 1080, "Mixed"),
         (1920, 1080, "Diverse"), (1920, 1080, "Colors17"))
TEST = "compact_incremental_local_roundtrip_matrix"


def parse_incremental(text):
    headers = [line for line in text.splitlines()
               if line.startswith("test ") and f"::{TEST} ..." in line]
    require(len(headers) == 1, "incremental test identity missing or duplicated")
    return _parse_matrix(text, CASES, TEST)


def qualify(**paths):
    reports, matrices = {}, {}
    for name, path in paths.items():
        if path is None:
            continue
        raw = Path(path).read_bytes()
        matrix = parse_incremental(raw.decode("utf-8-sig"))
        for prior in matrices.values():
            require(any(matrix[c]["samples_ns"] != prior[c]["samples_ns"]
                        for c in CASES), "duplicate timing observations")
            require(all(corpus(matrix[c]) == corpus(prior[c]) for c in CASES),
                    "reported corpus mismatch")
        matrices[name] = matrix
        reports[name] = {**summarize(matrix),
                         "evidence_sha256": hashlib.sha256(raw).hexdigest()}
    require(bool(reports), "at least one log required")
    for name in ("linux", "windows"):
        require(f"{name}_repeat" not in reports or name in reports,
                "repeat without initial measurement")
    return {
        "scope": "offline_incremental_generated_rgb_roundtrip",
        "application_certified": False,
        "performance_certified": False,
        "provenance_authenticated": False,
        "arm_definitions": {
            "reference0": "adaptive encoder and optimized palette expansion",
            "reference1": "identical optimized control",
            "encoder_only": "control with multicolor word cutoff",
            "candidate": "same word cutoff plus direct raw row reconstruction",
        },
        "all_corpora_matched": len(reports) > 1,
        "total_checked_pixels": sum(r["checked_pixels"] for r in reports.values()),
        "total_checked_payload_bytes": sum(r["checked_payload_bytes"] for r in reports.values()),
        "total_timing_samples": sum(r["timing_samples"] for r in reports.values()),
        "runs": reports,
        "limitations": ["Generated RGB images, independent tile payloads.",
                        "No capture, transport, display or application latency.",
                        "Each arm has only 16 image observations per case and run.",
                        "P95/P99 are descriptive nearest-rank sample estimates."],
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("linux", "windows", "linux-repeat", "windows-repeat"):
        parser.add_argument(f"--{name}", type=Path)
    try:
        print(json.dumps(qualify(**vars(parser.parse_args())), indent=2,
                         sort_keys=True, allow_nan=False))
    except (OSError, UnicodeError, ValueError, OverflowError) as exc:
        print(f"INCREMENTAL_VERIFY_FAILED: {exc}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
