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
    DEADLINE_NS, FRAMES, SCENES, compare_corpus, compare_measurements, parse_endurance, require, summarize,
)


# Provisional local trial criteria. These are deliberately separate from
# the zero-miss objective and do not establish application readiness.
TRIAL_PROFILE = {
    "platform_min_on_time_percent": 99,
    "scene_min_on_time_percent": 98,
    "scene_p99_max_ms": 20.0,
    "scene_max_ms": 2 * DEADLINE_NS / 1_000_000,
    "scene_max_consecutive_misses": 6,
}


def evaluate_trial_profile(report):
    """Apply bounded latency criteria to an already reconciled platform report."""
    thresholds = TRIAL_PROFILE
    violations = []
    if report["codec_misses"] * 100 > report["frames"] * (
            100 - thresholds["platform_min_on_time_percent"]):
        violations.append("platform: deadline completion below 99 percent")
    for name in SCENES:
        scene = report["scenes"][name]
        if scene["codec_misses"] * 100 > FRAMES * (
                100 - thresholds["scene_min_on_time_percent"]):
            violations.append(f"{name}: deadline completion below 98 percent")
        if scene["codec_p99_ms"] > thresholds["scene_p99_max_ms"]:
            violations.append(f"{name}: p99 exceeds local trial limit")
        if scene["codec_max_ms"] > thresholds["scene_max_ms"]:
            violations.append(f"{name}: max exceeds two frame periods")
        if scene["longest_codec_miss"] > thresholds["scene_max_consecutive_misses"]:
            violations.append(f"{name}: streak exceeds six consecutive misses")
    return {"passed": not violations, "violations": violations,
            "thresholds": dict(thresholds)}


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
        result["local_trial"] = evaluate_trial_profile(result)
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
        "local_trial_gate_passed": all(p["local_trial"]["passed"] for p in platforms.values()),
        "platforms": platforms,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("windows", "linux", "reference-windows", "reference-linux"):
        parser.add_argument("--" + name, required=True, type=Path)
    parser.add_argument("--profile", choices=("strict", "local-trial"), default="strict",
                        help="strict zero misses (default) or bounded local codec trial")
    args = parser.parse_args()
    try:
        options = vars(args).copy()
        profile = options.pop("profile")
        report = qualify(**options)
        report["profile"] = profile
        print(json.dumps(report, indent=2, sort_keys=True))
        selected = ("codec_gate_passed" if profile == "strict"
                    else "local_trial_gate_passed")
        if not report[selected]:
            print(f"COMPACT_PAIR_DEADLINE_FAILED: {profile} criteria not met on both platforms",
                  file=sys.stderr)
            return 2
    except (OSError, UnicodeError, ValueError) as error:
        print(f"COMPACT_PAIR_VERIFY_FAILED: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
