"""Joint deadline qualification of two local generated Full HD Compact logs.

Platform labels and provenance are supplied by the caller; log checksums
identify evidence bytes, not the machine, source revision or executable.
This is not an application or end-to-end transport certification.
"""
import argparse
import hashlib
import json
from pathlib import Path
import sys

from verify_compact_endurance import (
    DEADLINE_NS, compare_corpus, compare_measurements, parse_endurance, require, summarize,
)


def qualify(windows, linux, reference_windows, reference_linux):
    paths = {"windows": windows, "linux": linux,
             "reference_windows": reference_windows, "reference_linux": reference_linux}
    evidence = {}
    runs = {}
    for name, path in paths.items():
        data = Path(path).read_bytes()
        evidence[name] = hashlib.sha256(data).hexdigest()
        runs[name] = parse_endurance(data.decode("utf-8-sig"))
    require(len(set(evidence.values())) == len(evidence),
            "four distinct evidence logs are required; duplicate bytes are not independent runs")
    compare_corpus(runs["reference_windows"], runs["reference_linux"])
    compare_corpus(runs["reference_windows"], runs["windows"])
    compare_corpus(runs["reference_linux"], runs["linux"])
    compare_corpus(runs["windows"], runs["linux"])
    platforms = {}
    for name in ("windows", "linux"):
        result = summarize(runs[name])
        result["evidence_sha256"] = evidence[name]
        result["reference_sha256"] = evidence["reference_" + name]
        result["codec_gate_passed"] = result["codec_misses"] == 0
        result["source_codec_gate_passed"] = result["source_codec_on_time"] == result["frames"]
        result["comparison"] = compare_measurements(runs["reference_" + name], runs[name])
        platforms[name] = result
    return {
        "scope": "local_generated_rgb_codec_only",
        "provenance_authenticated": False,
        "application_certified": False,
        "deadline_ns": DEADLINE_NS,
        "logged_corpus_matched": True,
        "frames": sum(p["frames"] for p in platforms.values()),
        "checked_pixels": sum(p["checked_pixels"] for p in platforms.values()),
        "codec_gate_passed": all(p["codec_gate_passed"] for p in platforms.values()),
        "source_codec_gate_passed": all(p["source_codec_gate_passed"] for p in platforms.values()),
        "platforms": platforms,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("windows", "linux", "reference-windows", "reference-linux"):
        parser.add_argument("--" + name, required=True, type=Path)
    args = parser.parse_args()
    try:
        report = qualify(**vars(args))
        print(json.dumps(report, indent=2, sort_keys=True))
        if not report["codec_gate_passed"]:
            print("COMPACT_PAIR_DEADLINE_FAILED: both platforms must have zero codec misses",
                  file=sys.stderr)
            return 2
    except (OSError, UnicodeError, ValueError) as error:
        print(f"COMPACT_PAIR_VERIFY_FAILED: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
