"""Consolidate the recorded December 2026 local Compact qualification cohorts.

The selected logs represent different experimental binaries and workloads.
This report never adds their timing gains, pixel counts, or throughput into
one product-wide performance claim. It checks reported evidence only.
"""
import argparse
import hashlib
import json
from pathlib import Path
import sys

import qualify_compact_pair as endurance
import verify_compact_image_matrix as images
import verify_compact_decode_repeatability as decoder
import verify_compact_mixed_expansion as mixed


# Explicit historical evidence selection, not an automatic latest-run search.
COHORTS = {
    "image_encoding": {
        "linux": "compact-combined-image-matrix-linux-20261202.txt",
        "windows": "compact-combined-image-matrix-windows-20261202.txt",
    },
    "uniform_expansion": {
        "linux": "compact-multibit-repeatability-matrix-linux-20261202.txt",
        "windows": "compact-multibit-repeatability-matrix-windows-20261202.txt",
    },
    "mixed_expansion": {
        "linux": "compact-mixed-expansion-matrix-linux-20261202.txt",
        "windows": "compact-mixed-expansion-matrix-windows-20261202.txt",
        "repeat_linux": "compact-mixed-expansion-repeat-linux-20261202.txt",
        "repeat_windows": "compact-mixed-expansion-repeat-windows-20261202.txt",
    },
    "historical_endurance": {
        "linux": "compact-single-fill-direct-endurance-linux-20261202.txt",
        "windows": "compact-single-fill-direct-endurance-windows-20261202.txt",
        "reference_linux": "compact-aligned-canvas-endurance-linux-20261201.txt",
        "reference_windows": "compact-aligned-canvas-endurance-windows-20261201.txt",
    },
}


def require(condition, message):
    if not condition:
        raise ValueError(message)


def manifest_digest(entries):
    # Stable identifier for the evidence bytes and explicit cohort/role
    # assignment, not an identity or authenticity attestation.
    canonical = json.dumps(entries, sort_keys=True, separators=(",", ":"),
                           ensure_ascii=True).encode("ascii")
    return hashlib.sha256(canonical).hexdigest()


def build_report(benchmarks):
    root = Path(benchmarks)
    paths = {}
    entries = []
    digests = set()
    for cohort, names in COHORTS.items():
        paths[cohort] = {}
        for role, filename in names.items():
            path = root / filename
            sha = hashlib.sha256(path.read_bytes()).hexdigest()
            require(sha not in digests, "duplicate evidence across selected cohorts")
            digests.add(sha)
            entries.append({"cohort": cohort, "role": role,
                            "file": filename, "sha256": sha})
            paths[cohort][role] = path

    reports = {
        "image_encoding": images.qualify(**paths["image_encoding"]),
        "uniform_expansion": decoder.qualify(**paths["uniform_expansion"]),
        "mixed_expansion": mixed.qualify(**paths["mixed_expansion"]),
        "historical_endurance": endurance.qualify(
            **paths["historical_endurance"], require_direct_aligned=True),
    }
    # Cross-check the digests actually used by each verifier, not merely the
    # initial inventory. A changed file must not silently enter the report.
    for entry in entries:
        cohort, role = entry["cohort"], entry["role"]
        report = reports[cohort]
        if cohort == "mixed_expansion":
            verified = report["runs"][role]["evidence_sha256"]
        elif cohort == "historical_endurance" and role.startswith("reference_"):
            verified = report["platforms"][role.removeprefix("reference_")]["reference_sha256"]
        else:
            verified = report["platforms"][role]["evidence_sha256"]
        require(verified == entry["sha256"],
                f"{entry['file']}: evidence changed while verifying")

    require(all(reports[name]["cross_platform_corpus_matched"] for name in
                ("image_encoding", "uniform_expansion", "mixed_expansion")),
            "missing paired corpus evidence")
    historical = reports["historical_endurance"]
    require(historical["logged_corpus_matched"] and
            historical["direct_aligned_evidence_required"],
            "historical endurance evidence not reconciled")
    return {
        "schema_version": 1,
        "scope": "historical_local_generated_rgb_qualification",
        "evidence_set_sha256": manifest_digest(entries),
        "evidence_files": entries,
        "all_selected_evidence_reconciled": True,
        "single_binary_qualified": False,
        "provenance_authenticated": False,
        "performance_certified": False,
        "application_certified": False,
        "historical_deadline_results": {
            "strict_codec_gate_passed": historical["codec_gate_passed"],
            "bounded_local_trial_gate_passed": historical["local_trial_gate_passed"],
            "source_and_codec_gate_passed": historical["source_codec_gate_passed"],
        },
        "cohorts": reports,
        "limitations": [
            "Different experimental revisions and workloads are not additive.",
            "Repeated comparisons are not unique pixels or unique source images.",
            "Independent tile expansion does not establish frame or application latency.",
            "Historical deadline evidence predates later experimental tile methods.",
            "Log hashes and reported fingerprints do not authenticate execution provenance.",
        ],
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--benchmarks", type=Path,
                        default=Path(__file__).resolve().parents[1] / "benchmarks")
    args = parser.parse_args()
    try:
        print(json.dumps(build_report(args.benchmarks), indent=2, sort_keys=True,
                         allow_nan=False))
    except (OSError, UnicodeError, ValueError, OverflowError, KeyError) as error:
        print(f"COMPACT_EVIDENCE_VERIFY_FAILED: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
