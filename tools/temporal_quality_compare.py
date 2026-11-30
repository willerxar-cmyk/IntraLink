#!/usr/bin/env python3
"""Developer-only external libx264rgb quality comparison for the dense fixture.

This is not an IntraLink runtime dependency, capture test, decoder qualification,
or an NVENC capability claim.  It generates the same four RGB phases as
temporal_dense_compare.py, encodes them with libx264rgb High 4:4:4 Predictive,
and measures the complete decoded RGB output.  FFmpeg and FFprobe must already
be installed on the machine that runs it.
"""
import argparse
import json
import math
import shutil
import subprocess
import tempfile
import threading
import time
from pathlib import Path

try:
    import numpy as np
except ImportError:
    np = None


WIDTH, HEIGHT, FPS, FRAMES = 1920, 1080, 60, 60
MASK = (1 << 64) - 1
PHASE_DIGESTS = (
    "159480d24fdc8836", "39c7f22fdccdaf36",
    "2e90074a20603e36", "fb9b8d7d76d33d36",
)
QPS = (18, 12, 0)
QUALIFIED_QPS = (0, 12, 18, 24, 30, 36, 38, 39, 40, 41, 42)
QUALIFIED_PRESETS = ("ultrafast", "veryfast", "fast")
HISTORIC_JPEG_Q75 = {"rgb_psnr_db": 29.422, "payload_bytes": 31034970}
HISTORIC_JPEG_Q75_TOLERANCE = {"rgb_psnr_db": 0.0005, "payload_bytes": 0}
QUALITY_MATCH_TOLERANCE_DB = 0.5
PROCESS_TIMEOUT = 120
OUTPUT_LIMIT = 16 * 1024


class CommandError(RuntimeError):
    """A bounded external-tool failure suitable for the JSON report."""


class UnsupportedProfile(RuntimeError):
    """The requested RGB H.264 profile was not actually available."""


def dense_phase(phase):
    """Match host_calibration::dense_fixture and codec_temporal_fixture::scene."""
    if not 0 <= phase < 4:
        raise ValueError("phase outside generated fixture")
    data = bytearray(WIDTH * HEIGHT * 3)
    offset = 0
    digest = 0xCBF29CE484222325
    for y in range(HEIGHT):
        for x in range(WIDTH):
            if abs(x - WIDTH // 2) < WIDTH // 8 and abs(y - HEIGHT // 2) < HEIGHT // 8:
                red, green, blue = 70, 120, 180
            else:
                tx, ty = (x, y) if y < HEIGHT // 4 else (x // 8, y // 8)
                texture = ((tx * 17 + ty * 29) ^ (tx * ty)) & 255
                red = (x // 8) ^ texture ^ (phase * 53)
                green = (y // 4) ^ (texture // 2) ^ (phase * 31)
                blue = x // 16 + y // 16
                red, green, blue = red & 255, green & 255, blue & 255
            data[offset:offset + 3] = bytes((red, green, blue))
            offset += 3
            digest = ((digest ^ ((red << 16) | (green << 8) | blue)) * 0x100000001B3) & MASK
    return bytes(data), f"{digest:016x}"


def run(command, timeout=PROCESS_TIMEOUT):
    """Run a tool with a deadline and retain at most OUTPUT_LIMIT diagnostic bytes."""
    output = bytearray()
    truncated = False
    start = time.perf_counter()
    with subprocess.Popen(
        command, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
    ) as process:
        assert process.stdout is not None

        def drain():
            nonlocal truncated
            while chunk := process.stdout.read(4096):
                remaining = OUTPUT_LIMIT - len(output)
                if remaining > 0:
                    output.extend(chunk[:remaining])
                truncated |= len(chunk) > remaining

        reader = threading.Thread(target=drain, daemon=True)
        reader.start()
        try:
            code = process.wait(timeout=timeout)
        except subprocess.TimeoutExpired:
            process.kill()
            process.wait()
            reader.join()
            raise CommandError(f"timed out after {timeout}s: {command[0]}")
        reader.join()
    elapsed = time.perf_counter() - start
    text = output.decode("utf-8", errors="replace")
    if truncated:
        text += "\n[tool output truncated]"
    if code:
        raise CommandError(f"exit={code}: {text[-OUTPUT_LIMIT:]}")
    return text, elapsed


def metric_state():
    return {"pixels": 0, "absolute": [0, 0, 0], "squared": [0, 0, 0]}


def observe_rgb(state, reference, decoded):
    """Accumulate exact RGB error, rejecting a non-RGB or partial frame."""
    if len(reference) != len(decoded) or len(reference) % 3:
        raise ValueError("RGB frame length mismatch")
    if reference == decoded:
        state["pixels"] += len(reference) // 3
        return
    if np is not None:
        expected = np.frombuffer(reference, dtype=np.uint8).reshape(-1, 3)
        actual = np.frombuffer(decoded, dtype=np.uint8).reshape(-1, 3)
        difference = expected.astype(np.int16) - actual.astype(np.int16)
        absolute = np.abs(difference).sum(axis=0, dtype=np.int64)
        squared = np.square(difference, dtype=np.int32).sum(axis=0, dtype=np.int64)
        for channel in range(3):
            state["absolute"][channel] += int(absolute[channel])
            state["squared"][channel] += int(squared[channel])
        state["pixels"] += len(reference) // 3
        return
    for channel in range(3):
        absolute = squared = 0
        for expected, actual in zip(reference[channel::3], decoded[channel::3]):
            difference = expected - actual
            absolute += abs(difference)
            squared += difference * difference
        state["absolute"][channel] += absolute
        state["squared"][channel] += squared
    state["pixels"] += len(reference) // 3


def psnr(squared, samples):
    if squared == 0:
        return "inf"
    return 10 * math.log10((255 * 255 * samples) / squared)


def complete_metrics(state):
    pixels = state["pixels"]
    if not pixels:
        raise ValueError("No decoded RGB pixels")
    absolute, squared = state["absolute"], state["squared"]
    return {
        "rgb_psnr_db": psnr(sum(squared), pixels * 3),
        "rgb_mae": sum(absolute) / (pixels * 3),
        "rgb_channel_psnr_db": {
            name: psnr(squared[index], pixels)
            for index, name in enumerate(("r", "g", "b"))
        },
        "rgb_channel_mae": {
            name: absolute[index] / pixels
            for index, name in enumerate(("r", "g", "b"))
        },
    }


def historic_jpeg_q75_comparison(rgb_psnr_db, payload_bytes):
    """Compare measured totals with the historic JPEG Q75 reference, not a qualification."""
    quality_delta = (rgb_psnr_db - HISTORIC_JPEG_Q75["rgb_psnr_db"]
                     if isinstance(rgb_psnr_db, (int, float)) else rgb_psnr_db)
    quality_matches = (isinstance(quality_delta, (int, float))
                       and abs(quality_delta) <= HISTORIC_JPEG_Q75_TOLERANCE["rgb_psnr_db"])
    bytes_delta = payload_bytes - HISTORIC_JPEG_Q75["payload_bytes"]
    bytes_match = abs(bytes_delta) <= HISTORIC_JPEG_Q75_TOLERANCE["payload_bytes"]
    equal_within_tolerance = quality_matches and bytes_match
    near_quality = (isinstance(quality_delta, (int, float))
                    and abs(quality_delta) <= QUALITY_MATCH_TOLERANCE_DB)
    return {
        "reference": HISTORIC_JPEG_Q75,
        "tolerance": HISTORIC_JPEG_Q75_TOLERANCE,
        "actual": {"rgb_psnr_db": rgb_psnr_db, "payload_bytes": payload_bytes},
        "delta": {"rgb_psnr_db": quality_delta, "payload_bytes": bytes_delta},
        "equal_within_tolerance": equal_within_tolerance,
        "quality_match_tolerance_db": QUALITY_MATCH_TOLERANCE_DB,
        "quality_match_within_db": near_quality,
        "payload_ratio_to_jpeg": payload_bytes / HISTORIC_JPEG_Q75["payload_bytes"],
        "quality_at_least_jpeg": rgb_psnr_db == "inf" or (
            isinstance(quality_delta, (int, float)) and quality_delta >= 0
        ),
        "status": "equal_within_tolerance" if equal_within_tolerance else "not_equal",
    }


def selected_qps(qps):
    return tuple(dict.fromkeys(qps or QPS))


def ffprobe_json(ffprobe, arguments):
    output, _ = run([ffprobe, "-v", "error", *arguments, "-of", "json"])
    return json.loads(output)


def profile_and_packets(ffprobe, encoded):
    stream = ffprobe_json(ffprobe, [
        "-count_frames", "-count_packets", "-select_streams", "v:0",
        "-show_entries", "stream=codec_name,profile,width,height,pix_fmt,nb_read_frames,nb_read_packets",
        str(encoded),
    ])["streams"][0]
    expected = {
        "codec_name": "h264", "profile": "High 4:4:4 Predictive",
        "width": WIDTH, "height": HEIGHT, "pix_fmt": "gbrp",
    }
    observed = {name: stream.get(name) for name in expected}
    if observed != expected:
        raise UnsupportedProfile(f"requested RGB High 4:4:4, observed {observed}")
    if int(stream["nb_read_frames"]) != FRAMES or int(stream["nb_read_packets"]) != FRAMES:
        raise ValueError("Unexpected encoded frame or packet count")
    pictures = ffprobe_json(ffprobe, [
        "-select_streams", "v:0", "-show_entries", "frame=pict_type", str(encoded),
    ])["frames"]
    picture_types = [picture["pict_type"] for picture in pictures]
    if picture_types != ["I"] + ["P"] * (FRAMES - 1):
        raise ValueError("Unexpected GOP; packet order cannot be assigned to generated phases")
    packets = ffprobe_json(ffprobe, [
        "-select_streams", "v:0", "-show_entries", "packet=size", str(encoded),
    ])["packets"]
    if len(packets) != FRAMES:
        raise ValueError("Unexpected packet table length")
    sizes = [int(packet["size"]) for packet in packets]
    if any(size <= 0 for size in sizes):
        raise ValueError("Non-positive packet size")
    if sum(sizes) != encoded.stat().st_size:
        raise ValueError("Packet sizes do not equal actual elementary-stream bytes")
    return stream, sizes


def decode_and_measure(ffmpeg, source, encoded, directory, packet_sizes):
    decoded = directory / "decoded.rgb"
    try:
        _, decode_seconds = run([
            ffmpeg, "-hide_banner", "-v", "error", "-xerror", "-nostdin",
            "-i", str(encoded), "-frames:v", str(FRAMES), "-an",
            "-vf", "format=rgb24", "-f", "rawvideo", "-n", str(decoded),
        ])
        frame_bytes = WIDTH * HEIGHT * 3
        expected_bytes = frame_bytes * FRAMES
        if decoded.stat().st_size != expected_bytes:
            raise ValueError(f"Decoded RGB extent mismatch: expected {expected_bytes} bytes")
        phases = [metric_state() for _ in range(4)]
        with source.open("rb") as reference, decoded.open("rb") as actual:
            for frame in range(FRAMES):
                original = reference.read(frame_bytes)
                restored = actual.read(frame_bytes)
                if len(original) != frame_bytes or len(restored) != frame_bytes:
                    raise ValueError("Truncated decoded RGB frame")
                observe_rgb(phases[frame % 4], original, restored)
            if reference.read(1) or actual.read(1):
                raise ValueError("Unexpected trailing RGB data")
        total = {
            "pixels": sum(phase["pixels"] for phase in phases),
            "absolute": [sum(phase["absolute"][c] for phase in phases) for c in range(3)],
            "squared": [sum(phase["squared"][c] for phase in phases) for c in range(3)],
        }
        return decode_seconds, complete_metrics(total), [
            {
                "phase": phase, "frames": FRAMES // 4,
                "payload_bytes": sum(packet_sizes[phase::4]),
                **complete_metrics(phases[phase]),
            }
            for phase in range(4)
        ]
    finally:
        decoded.unlink(missing_ok=True)


def unavailable(error):
    text = str(error)
    return any(marker in text.lower() for marker in (
        "unknown encoder", "not supported", "invalid pixel format", "no such encoder",
    ))


def compare_qp(ffmpeg, ffprobe, source, directory, qp, preset, compare_historic_jpeg_q75):
    encoded = directory / f"libx264rgb-qp{qp}.h264"
    options = [
        "-c:v", "libx264rgb", "-preset", preset, "-tune", "zerolatency",
        "-qp", str(qp), "-g", str(FPS), "-keyint_min", str(FPS), "-bf", "0",
        "-profile:v", "high444", "-x264-params", "scenecut=0:open-gop=0",
    ]
    row = {
        "encoder": "libx264rgb", "qp": qp, "preset": preset, "input_pixel_format": "rgb24",
        "expected_coded_pixel_format": "gbrp",
        "expected_profile": "High 4:4:4 Predictive", "options": options,
    }
    try:
        _, encode_seconds = run([
            ffmpeg, "-hide_banner", "-v", "error", "-xerror", "-nostdin",
            "-f", "rawvideo", "-pixel_format", "rgb24", "-video_size", f"{WIDTH}x{HEIGHT}",
            "-framerate", str(FPS), "-i", str(source), "-frames:v", str(FRAMES), "-an",
            *options, "-f", "h264", "-n", str(encoded),
        ])
        stream, packet_sizes = profile_and_packets(ffprobe, encoded)
        decode_seconds, metrics, phase_results = decode_and_measure(
            ffmpeg, source, encoded, directory, packet_sizes,
        )
        if qp == 0 and metrics["rgb_mae"] != 0:
            raise ValueError("QP 0 did not preserve exact RGB")
        payload_bytes = encoded.stat().st_size
        result = {
            **row, "status": "ok", "stream": stream, **metrics,
            "payload_bytes": payload_bytes,
            "actual_payload_bps": payload_bytes * 8 * FPS / FRAMES,
            "exact_rgb": metrics["rgb_mae"] == 0,
            "phase_results": phase_results,
            "encode_wall_ms": round(encode_seconds * 1000, 3),
            "decode_wall_ms": round(decode_seconds * 1000, 3),
        }
        if compare_historic_jpeg_q75:
            result["historic_jpeg_q75_comparison"] = historic_jpeg_q75_comparison(
                result["rgb_psnr_db"], payload_bytes,
            )
        return result
    except UnsupportedProfile as error:
        return {**row, "status": "unsupported", "error": str(error)[:OUTPUT_LIMIT]}
    except (CommandError, KeyError, OSError, ValueError, json.JSONDecodeError) as error:
        status = "unsupported" if unavailable(error) else "failed"
        return {**row, "status": status, "error": str(error)[:OUTPUT_LIMIT]}


def build_parser():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, required=True, help="New JSON report path")
    parser.add_argument(
        "--qp", dest="qps", type=int, choices=QUALIFIED_QPS, action="append",
        help=("QP to run; repeat to select from 0, 12, 18, 24, 30, 36, 38, 39, 40, 41, or 42 "
              "(default: 18, 12, 0)"),
    )
    parser.add_argument(
        "--preset", choices=QUALIFIED_PRESETS, default="ultrafast",
        help="libx264rgb preset (default: ultrafast)",
    )
    parser.add_argument(
        "--compare-historic-jpeg-q75", action="store_true",
        help="Compare actual RGB PSNR and payload bytes with historic JPEG Q75 (29.422 dB, 31034970 bytes)",
    )
    return parser


def main():
    parser = build_parser()
    args = parser.parse_args()
    qps = selected_qps(args.qps)
    if args.output.exists():
        parser.error("Refusing to overwrite report")
    if not args.output.parent.is_dir():
        parser.error("Output parent directory must already exist")
    ffmpeg, ffprobe = shutil.which("ffmpeg"), shutil.which("ffprobe")
    if not ffmpeg or not ffprobe:
        parser.error("FFmpeg and FFprobe must already be installed")
    try:
        version, _ = run([ffmpeg, "-version"])
        run([ffmpeg, "-hide_banner", "-h", "encoder=libx264rgb"])
    except (CommandError, OSError) as error:
        report = {
            "scope": "external generated RGB only; no runtime dependency, capture, network, or display",
            "libx264rgb": {"status": "unsupported", "error": str(error)[:OUTPUT_LIMIT]},
            "nvenc_444": {"status": "not_tested", "reason": "No explicit 4:4:4 capability probe or quality claim."},
        }
    else:
        with tempfile.TemporaryDirectory(prefix="intralink-temporal-quality-") as temporary:
            directory = Path(temporary)
            source = directory / "generated.rgb"
            phases = [dense_phase(phase) for phase in range(4)]
            if tuple(digest for _, digest in phases) != PHASE_DIGESTS:
                raise ValueError("Generated RGB differs from the qualified Rust fixture")
            with source.open("xb") as stream:
                for frame in range(FRAMES):
                    stream.write(phases[frame % 4][0])
            if source.stat().st_size != WIDTH * HEIGHT * FRAMES * 3:
                raise ValueError("Generated RGB extent mismatch")
            report = {
                "scope": "external generated RGB only; no runtime dependency, capture, network, or display",
                "ffmpeg": version.splitlines()[0], "width": WIDTH, "height": HEIGHT,
                "fps": FPS, "frames": FRAMES, "source_phase_digests": list(PHASE_DIGESTS),
                "quality_modes": "libx264rgb constant QP; lower is higher quality; QP 0 is lossless when the verified profile is available",
                "selected_qps": list(qps), "selected_preset": args.preset,
                "results": [
                    compare_qp(ffmpeg, ffprobe, source, directory, qp, args.preset,
                               args.compare_historic_jpeg_q75)
                    for qp in qps
                ],
                "nvenc_444": {
                    "status": "not_tested",
                    "reason": "This tool makes no NVENC 4:4:4 support or quality claim without a separate explicit capability qualification.",
                },
            }
            if args.compare_historic_jpeg_q75:
                report["historic_jpeg_q75"] = {
                    "reference": HISTORIC_JPEG_Q75,
                    "tolerance": HISTORIC_JPEG_Q75_TOLERANCE,
                    "note": "Historical PSNR-only quality match within 0.5 dB; not perceptual equivalence. Payload ratio is independent. Exact equality uses the stricter tolerances.",
                }
    rendered = json.dumps(report, indent=2, allow_nan=False) + "\n"
    with args.output.open("x", encoding="utf-8", newline="\n") as output:
        output.write(rendered)
    print(rendered, end="")
    results = report.get("results", ())
    return 0 if (any(result.get("status") == "ok" for result in results)
                 and all(result.get("status") in ("ok", "unsupported") for result in results)) else 1


if __name__ == "__main__":
    raise SystemExit(main())
