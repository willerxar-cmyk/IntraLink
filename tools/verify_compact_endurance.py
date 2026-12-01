"""Verify one generated Full HD Compact endurance log; no runtime dependency."""
import argparse
from decimal import Decimal, InvalidOperation
import json
from pathlib import Path
import re
import sys

SCENES = ("Ui", "Mixed", "DenseRuns", "DensePalette", "DenseVariedPalette",
          "HighCardinality", "Transition")
PHASES = ("source", "encode", "apply", "codec", "source_codec", "compare")
FRAMES = 1200
WINDOW = 60
DEADLINE_NS = 16_666_667
PIXELS = 1920 * 1080
MAX_PAYLOAD = 512 * 1024
MAX_TILES = 60 * 34
ROUNDING_MS = Decimal("0.0005")
MARKER = re.compile(r"(?:^| \.\.\. )(COMPACT_ENDURANCE(?:_PHASE|_MISS)?) (.+)$")
SUCCESS = re.compile(r"^test result: ok\. 1 passed; 0 failed; 0 ignored;", re.M)


def require(condition, message):
    if not condition:
        raise ValueError(message)


def fields(line):
    result = {}
    for part in line.split():
        key, sep, value = part.partition("=")
        require(bool(key and sep and value) and key not in result,
                f"invalid or duplicate field: {part}")
        result[key] = value
    return result


def integer(record, name):
    value = record.get(name, "")
    require(bool(re.fullmatch(r"[0-9]+", value)), f"invalid integer: {name}")
    return int(value)


def decimal(record, name):
    value = record.get(name, "")
    try:
        number = Decimal(value)
    except InvalidOperation as error:
        raise ValueError(f"invalid decimal: {name}") from error
    require(number.is_finite() and number >= 0, f"invalid decimal: {name}")
    return number


def longest_streak(frames):
    longest = streak = 0
    previous = -2
    for frame in frames:
        streak = streak + 1 if frame == previous + 1 else 1
        longest = max(longest, streak)
        previous = frame
    return longest


def validate_scene(scene, run):
    summary = run["summary"]
    require(summary is not None, f"{scene}: missing summary")
    require(integer(summary, "frames") == FRAMES and integer(summary, "batch") == 4,
            f"{scene}: wrong corpus size")
    require(integer(summary, "checked_pixels") == (FRAMES + 1) * PIXELS,
            f"{scene}: incomplete pixel comparison")
    require(summary.get("exact_pixels") == "true", f"{scene}: inexact pixels")
    require(bool(re.fullmatch(r"[0-9a-f]{16}", summary.get("fingerprint", ""))),
            f"{scene}: invalid fingerprint")
    maximum = integer(summary, "max_payload")
    payload = integer(summary, "payload_bytes")
    require(0 < maximum <= MAX_PAYLOAD and maximum <= payload <= FRAMES * maximum,
            f"{scene}: invalid payload budget")
    require(0 < integer(summary, "changed_tiles") <= FRAMES * MAX_TILES,
            f"{scene}: invalid tile count")
    require(integer(summary, "buffer_capacity_bytes") > 0,
            f"{scene}: invalid buffer capacity")
    for key in ("codec_fps", "source_codec_fps", "wall_fps", "wall_ms",
                "worst_codec_window_ms", "worst_source_codec_window_ms"):
        require(decimal(summary, key) > 0, f"{scene}: invalid {key}")
    within = integer(summary, "codec_on_time")
    source_within = integer(summary, "source_codec_on_time")
    require(0 <= source_within <= within <= FRAMES, f"{scene}: invalid deadlines")
    windows = FRAMES // WINDOW
    require(integer(summary, "complete_windows") == windows, f"{scene}: wrong window count")

    misses = run["misses"]
    indices = []
    for miss in misses:
        frame = integer(miss, "frame")
        require(1 <= frame <= FRAMES, f"{scene}: invalid missed frame")
        active = scene if scene != "Transition" else SCENES[((frame - 1) // WINDOW) % 6]
        require(miss.get("active_scene") == active, f"{scene}: wrong active scene")
        encode, apply, codec = (integer(miss, name) for name in
                                ("encode_ns", "apply_ns", "codec_ns"))
        require(integer(miss, "limit_ns") == DEADLINE_NS, f"{scene}: changed deadline")
        require(encode + apply == codec and codec > DEADLINE_NS,
                f"{scene}: invalid same-frame duration")
        integer(miss, "source_ns")
        integer(miss, "compare_ns")
        indices.append(frame)
    require(indices == sorted(set(indices)), f"{scene}: unordered or duplicate missed frames")
    require(len(indices) == FRAMES - within, f"{scene}: missing or extra miss records")
    require(integer(summary, "longest_codec_miss") == longest_streak(indices),
            f"{scene}: incorrect longest miss streak")
    on_time_windows = windows - len({(frame - 1) // WINDOW for frame in indices})
    require(integer(summary, "all_codec_on_time_windows") == on_time_windows,
            f"{scene}: incorrect codec window count")
    require(0 <= integer(summary, "all_source_codec_on_time_windows") <= on_time_windows,
            f"{scene}: invalid source+codec window count")

    phases = run["phases"]
    require(set(phases) == set(PHASES), f"{scene}: incomplete phase summaries")
    totals = {}
    maxima = {}
    for phase, record in phases.items():
        require(integer(record, "samples") == FRAMES, f"{scene}/{phase}: wrong sample count")
        quantiles = [decimal(record, key) for key in
                     ("p50_ms", "p95_ms", "p99_ms", "p999_ms", "max_ms")]
        total = decimal(record, "total_ms")
        require(quantiles == sorted(quantiles) and total >= quantiles[-1],
                f"{scene}/{phase}: invalid percentiles or total")
        totals[phase], maxima[phase] = total, quantiles[-1]
    tolerance = 3 * ROUNDING_MS
    require(abs(totals["encode"] + totals["apply"] - totals["codec"]) <= tolerance,
            f"{scene}: codec phase totals disagree")
    require(abs(totals["source"] + totals["codec"] - totals["source_codec"]) <= tolerance,
            f"{scene}: source+codec phase totals disagree")
    if misses:
        largest = Decimal(max(integer(miss, "codec_ns") for miss in misses)) / 1_000_000
        require(abs(largest - maxima["codec"]) <= ROUNDING_MS,
                f"{scene}: largest miss disagrees with codec maximum")
    else:
        require(maxima["codec"] <= Decimal(DEADLINE_NS) / 1_000_000 + ROUNDING_MS,
                f"{scene}: codec maximum exceeds deadline without a recorded miss")


def parse_endurance(text):
    """Reconcile a single complete run, without accepting missing miss evidence."""
    require(len(SUCCESS.findall(text)) == 1, "expected one successful explicit endurance test")
    runs = {scene: {"summary": None, "misses": [], "phases": {}} for scene in SCENES}
    order = []
    for line in text.splitlines():
        match = MARKER.search(line)
        if not match:
            continue
        kind, content = match.groups()
        record = fields(content)
        scene = record.get("scene")
        require(scene in runs, f"unexpected scene: {scene}")
        run = runs[scene]
        if kind == "COMPACT_ENDURANCE":
            require(run["summary"] is None, f"{scene}: duplicate summary")
            run["summary"] = record
            order.append(scene)
        elif kind == "COMPACT_ENDURANCE_MISS":
            run["misses"].append(record)
        else:
            phase = record.get("phase")
            require(phase in PHASES and phase not in run["phases"],
                    f"{scene}: invalid or duplicate phase: {phase}")
            run["phases"][phase] = record
    require(tuple(order) == SCENES, "missing, duplicate or reordered workload")
    for scene, run in runs.items():
        validate_scene(scene, run)
    return runs


def compare_corpus(reference, candidate):
    """Verify logged corpus identity, not cryptographic proof of byte equality."""
    identity = ("frames", "batch", "checked_pixels", "changed_tiles",
                "payload_bytes", "max_payload", "fingerprint", "exact_pixels")
    for scene in SCENES:
        for key in identity:
            require(reference[scene]["summary"][key] == candidate[scene]["summary"][key],
                    f"{scene}: corpus mismatch: {key}")


def miss_attribution(misses):
    counts = dict.fromkeys(("encode_dominant", "apply_dominant", "equal",
                           "encode_alone_over_budget", "apply_alone_over_budget",
                           "neither_phase_alone_over_budget"), 0)
    for miss in misses:
        encode = integer(miss, "encode_ns")
        apply = integer(miss, "apply_ns")
        counts["encode_dominant" if encode > apply else
               "apply_dominant" if apply > encode else "equal"] += 1
        counts["encode_alone_over_budget"] += encode > DEADLINE_NS
        counts["apply_alone_over_budget"] += apply > DEADLINE_NS
        counts["neither_phase_alone_over_budget"] += (
            encode <= DEADLINE_NS and apply <= DEADLINE_NS)
    return counts


def summarize(runs):
    scenes = {}
    all_misses = []
    for scene, run in runs.items():
        summary = run["summary"]
        misses = run["misses"]
        all_misses.extend(misses)
        scenes[scene] = {
            "codec_on_time": integer(summary, "codec_on_time"),
            "codec_misses": len(misses),
            "source_codec_on_time": integer(summary, "source_codec_on_time"),
            "longest_codec_miss": integer(summary, "longest_codec_miss"),
            "codec_p99_ms": float(decimal(run["phases"]["codec"], "p99_ms")),
            "codec_max_ms": float(decimal(run["phases"]["codec"], "max_ms")),
            "fingerprint": summary["fingerprint"],
            "payload_bytes": integer(summary, "payload_bytes"),
            "miss_attribution": miss_attribution(misses),
        }
    return {
        "frames": len(runs) * FRAMES,
        "checked_pixels": sum(integer(run["summary"], "checked_pixels")
                              for run in runs.values()),
        "codec_misses": len(all_misses),
        "codec_on_time": sum(item["codec_on_time"] for item in scenes.values()),
        "source_codec_on_time": sum(item["source_codec_on_time"] for item in scenes.values()),
        "miss_attribution": miss_attribution(all_misses),
        "scenes": scenes,
    }


def measurement_delta(reference, candidate, *, timing=False):
    """Signed candidate-minus-reference difference; null ratio at zero baseline."""
    if timing:
        return {
            "reference": float(reference), "candidate": float(candidate),
            "delta": float(candidate - reference),
            "change_pct": float((candidate - reference) * 100 / reference)
            if reference else None,
        }
    return {"reference": reference, "candidate": candidate,
            "delta": candidate - reference}


def compare_measurements(reference, candidate):
    """Compare reconciled logs only; timing deltas are observations, not causal estimates."""
    compare_corpus(reference, candidate)
    reference_summary = summarize(reference)
    candidate_summary = summarize(candidate)
    result = {
        field: measurement_delta(reference_summary[field], candidate_summary[field])
        for field in ("codec_misses", "codec_on_time", "source_codec_on_time")
    }
    result["scenes"] = {}
    for scene in SCENES:
        before, after = reference[scene], candidate[scene]
        summary_before, summary_after = before["summary"], after["summary"]
        entry = {
            field: measurement_delta(integer(summary_before, field),
                                     integer(summary_after, field))
            for field in ("codec_on_time", "source_codec_on_time",
                          "all_codec_on_time_windows", "all_source_codec_on_time_windows",
                          "longest_codec_miss", "buffer_capacity_bytes")
        }
        entry["codec_misses"] = measurement_delta(len(before["misses"]), len(after["misses"]))
        entry["phases"] = {
            phase: {
                field: measurement_delta(decimal(before["phases"][phase], field),
                                         decimal(after["phases"][phase], field), timing=True)
                for field in ("total_ms", "p50_ms", "p95_ms", "p99_ms", "p999_ms", "max_ms")
            } for phase in PHASES
        }
        result["scenes"][scene] = entry
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("log", type=Path)
    parser.add_argument("--reference", type=Path, help="compare logged corpus identity")
    parser.add_argument("--compare-measurements", action="store_true",
                        help="include signed per-phase deltas; requires --reference")
    parser.add_argument("--require-zero-codec-misses", action="store_true",
                        help="exit 2 for a consistent log with missed codec deadlines")
    args = parser.parse_args()
    if args.compare_measurements and not args.reference:
        parser.error("--compare-measurements requires --reference")
    try:
        run = parse_endurance(args.log.read_text(encoding="utf-8-sig"))
        reference = None
        if args.reference:
            reference = parse_endurance(args.reference.read_text(encoding="utf-8-sig"))
            compare_corpus(reference, run)
        result = summarize(run)
        result["reference_matched"] = args.reference is not None
        if args.compare_measurements:
            result["comparison"] = compare_measurements(reference, run)
        print(json.dumps(result, indent=2, sort_keys=True))
        if args.require_zero_codec_misses and result["codec_misses"]:
            print("COMPACT_ENDURANCE_DEADLINE_FAILED: nonzero codec deadline misses",
                  file=sys.stderr)
            return 2
    except (OSError, UnicodeError, ValueError) as error:
        print(f"COMPACT_ENDURANCE_VERIFY_FAILED: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
