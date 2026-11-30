#!/usr/bin/env python3
"""Compare JPEG and NVENC HEVC on a deterministic non-repeating RGB source.

The fixture is generated locally, not downloaded: integer pixel formulas, a tiny
bitmap ticker, moving detail, dense texture, and 30-frame scene cuts produce one
unique SHA-256 digest per frame.  NumPy is used when already installed; it is
optional and no dependency is added.  This is an external workstation benchmark,
not an IntraLink runtime, capture, network, decoder-safety, or display test.
"""
import argparse
import hashlib
import io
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

try:
    from PIL import Image
except ImportError:
    Image = None


WIDTH, HEIGHT, FPS = 1920, 1080, 60
FRAME_CHOICES = (60, 120, 300, 1200)
DEFAULT_FRAMES = 120
QPS = (28, 32, 36)
WINDOW_FRAMES = FPS
PROCESS_TIMEOUT = 300
OUTPUT_LIMIT = 16 * 1024
MIN_TEMP_HEADROOM = 2 * 1024 * 1024 * 1024
FONT = {
    "A": ("01110", "10001", "10001", "11111", "10001", "10001", "10001"),
    "B": ("11110", "10001", "11110", "10001", "10001", "10001", "11110"),
    "C": ("01111", "10000", "10000", "10000", "10000", "10000", "01111"),
    "E": ("11111", "10000", "11110", "10000", "10000", "10000", "11111"),
    "G": ("01111", "10000", "10111", "10001", "10001", "10001", "01110"),
    "I": ("11111", "00100", "00100", "00100", "00100", "00100", "11111"),
    "K": ("10001", "10010", "11100", "10100", "10010", "10001", "10001"),
    "L": ("10000", "10000", "10000", "10000", "10000", "10000", "11111"),
    "N": ("10001", "11001", "10101", "10011", "10001", "10001", "10001"),
    "R": ("11110", "10001", "10001", "11110", "10100", "10010", "10001"),
    "T": ("11111", "00100", "00100", "00100", "00100", "00100", "00100"),
    "X": ("10001", "01010", "00100", "00100", "00100", "01010", "10001"),
    "0": ("01110", "10001", "10011", "10101", "11001", "10001", "01110"),
    "6": ("01110", "10000", "11110", "10001", "10001", "10001", "01110"),
    " ": ("00000",) * 7,
}
TICKER = "INTRALINK RGB 60"


class CommandError(RuntimeError):
    """A bounded external-tool failure suitable for the JSON report."""


class UnsupportedProfile(RuntimeError):
    """The requested NVENC RGB profile was not actually emitted."""


def frame_bytes(width=WIDTH, height=HEIGHT):
    return width * height * 3


def draw_ticker(data, frame, width, height):
    """Overlay moving, crisp 5x7 text-like detail without external font files."""
    scale = max(1, min(width // 180, height // 70))
    glyph_width = 6 * scale
    text_width = len(TICKER) * glyph_width
    origin_x = (frame * 11) % max(1, width + text_width) - text_width
    origin_y = height // 9 + (frame * 3) % max(1, height // 5)
    colour = ((frame * 47 + 240) & 255, (frame * 31 + 90) & 255, (frame * 19 + 30) & 255)
    for glyph_index, character in enumerate(TICKER):
        for row, bits in enumerate(FONT[character]):
            for column, bit in enumerate(bits):
                if bit != "1":
                    continue
                for dy in range(scale):
                    y = origin_y + row * scale + dy
                    if not 0 <= y < height:
                        continue
                    for dx in range(scale):
                        x = origin_x + glyph_index * glyph_width + column * scale + dx
                        if 0 <= x < width:
                            offset = (y * width + x) * 3
                            data[offset:offset + 3] = bytes(colour)


def generated_frame(frame, width=WIDTH, height=HEIGHT):
    """Return one deterministic RGB24 frame; `frame` is never reduced modulo a phase."""
    if frame < 0 or width <= 0 or height <= 0:
        raise ValueError("frame and extent must be positive")
    scene, within_scene = divmod(frame, 30)
    motion_x, motion_y = (frame * 13) % width, (frame * 7) % height
    if np is not None:
        y, x = np.indices((height, width), dtype=np.int64)
        texture = ((x * 17 + y * 31) ^ (x * y) ^ (frame * 97) ^ (scene * 61)) & 255
        red = (texture + x * (scene + 3) + y * 5 + frame * 11) & 255
        green = ((texture >> 1) + y * (scene + 5) + x * 3 + frame * 7) & 255
        blue = ((texture * 3) + x * 7 + y * (scene + 9) + frame * 17) & 255
        moving = ((x + y * 3 + frame * 29) % 37 < 3) | (((x - motion_x) ** 2 + (y - motion_y) ** 2) % 257 < 9)
        red, green, blue = np.where(moving, 255 - red, red), np.where(moving, 255 - green, green), np.where(moving, 255 - blue, blue)
        if within_scene >= 24:
            wipe = ((x * 5 + y * 3 + frame * 23) & 255) < (within_scene - 23) * 43
            red, green, blue = np.where(wipe, blue, red), np.where(wipe, red, green), np.where(wipe, green, blue)
        pixels = np.empty((height, width, 3), dtype=np.uint8)
        pixels[:, :, 0], pixels[:, :, 1], pixels[:, :, 2] = red, green, blue
        data = bytearray(pixels.tobytes())
    else:
        data = bytearray(frame_bytes(width, height))
        offset = 0
        for y in range(height):
            for x in range(width):
                texture = ((x * 17 + y * 31) ^ (x * y) ^ (frame * 97) ^ (scene * 61)) & 255
                red = (texture + x * (scene + 3) + y * 5 + frame * 11) & 255
                green = ((texture >> 1) + y * (scene + 5) + x * 3 + frame * 7) & 255
                blue = ((texture * 3) + x * 7 + y * (scene + 9) + frame * 17) & 255
                moving = ((x + y * 3 + frame * 29) % 37 < 3 or
                          ((x - motion_x) ** 2 + (y - motion_y) ** 2) % 257 < 9)
                if moving:
                    red, green, blue = 255 - red, 255 - green, 255 - blue
                if within_scene >= 24 and ((x * 5 + y * 3 + frame * 23) & 255) < (within_scene - 23) * 43:
                    red, green, blue = blue, red, green
                data[offset:offset + 3] = bytes((red, green, blue))
                offset += 3
    draw_ticker(data, frame, width, height)
    return bytes(data)


WORKLOADS = ("dense", "ui", "mixed")


def ui_frame(frame, width=WIDTH, height=HEIGHT):
    """Static panels, sharp grid and a small changing cursor/ticker.
    This is generated UI-like content, not a screenshot or real desktop.
    """
    if frame < 0 or width < 4 or height < 2:
        raise ValueError("Invalid generated UI extent")
    data = bytearray()
    for y in range(height):
        if y < height // 12:
            row = bytes((23, 45, 70)) * width
        elif y % 32 == 0:
            row = bytes((172, 181, 190)) * width
        else:
            left = width // 4
            row = bytes((38, 51, 65)) * left + bytes((235, 238, 242)) * (width - left)
        data.extend(row)
    x0 = (frame * 3) % max(1, width - min(16, width))
    y0 = height // 2 + (frame // 30) % max(1, height // 4)
    for y in range(y0, min(height, y0 + 16)):
        offset = (y * width + x0) * 3
        data[offset:offset + min(16, width-x0)*3] = bytes((245, 70, 30)) * min(16, width-x0)
    draw_ticker(data, frame, width, height)
    # A bounded frame identifier makes even otherwise identical UI frames
    # distinct; it changes only two pixels and is counted in the metrics.
    data[-6:-2] = frame.to_bytes(4, "big")
    return bytes(data)


def workload_frame(frame, width, height, workload):
    if workload == "dense":
        return generated_frame(frame, width, height)
    if workload == "ui" or (workload == "mixed" and (frame // FPS) % 2 == 0):
        return ui_frame(frame, width, height)
    if workload == "mixed":
        return generated_frame(frame, width, height)
    raise ValueError("Unknown workload")


def write_fixture(path, frames, width=WIDTH, height=HEIGHT, workload="dense"):
    """Write and hash every frame, rejecting collisions rather than assuming uniqueness."""
    digests = []
    with path.open("xb") as output:
        for frame in range(frames):
            data = workload_frame(frame, width, height, workload)
            if len(data) != frame_bytes(width, height):
                raise ValueError("Generated frame extent mismatch")
            digest = hashlib.sha256(data).hexdigest()
            if digest in digests:
                raise ValueError(f"Generated frame SHA-256 collision at frame {frame}")
            digests.append(digest)
            output.write(data)
    expected = frame_bytes(width, height) * frames
    if path.stat().st_size != expected:
        raise ValueError("Generated source extent mismatch")
    return digests


def run(command, timeout=PROCESS_TIMEOUT, output_limit=OUTPUT_LIMIT):
    """Bound diagnostic memory and never parse truncated probe JSON."""
    output = bytearray()
    truncated = False
    start = time.perf_counter()
    with subprocess.Popen(command, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE,
                          stderr=subprocess.STDOUT) as process:
        assert process.stdout is not None
        def drain():
            nonlocal truncated
            while chunk := process.stdout.read(4096):
                remaining = output_limit - len(output)
                if remaining > 0:
                    output.extend(chunk[:remaining])
                truncated |= len(chunk) > remaining
        reader = threading.Thread(target=drain, daemon=True)
        reader.start()
        try:
            code = process.wait(timeout=timeout)
        except subprocess.TimeoutExpired as error:
            process.kill()
            process.wait()
            reader.join()
            raise CommandError(f"timed out after {timeout}s: {command[0]}") from error
        reader.join()
    text = output.decode("utf-8", errors="replace")
    if code:
        raise CommandError(f"exit={code}: {text[-OUTPUT_LIMIT:]}")
    if truncated:
        raise CommandError(f"external tool exceeded {output_limit} output bytes")
    return text, time.perf_counter() - start


def ffprobe_json(ffprobe, arguments):
    # At most 1200 picture/packet entries plus one fixed stream record.
    output, _ = run([ffprobe, "-v", "error", *arguments, "-of", "json"],
                    output_limit=512 * 1024)
    return json.loads(output)


def metric_state():
    return {"pixels": 0, "absolute": [0, 0, 0], "squared": [0, 0, 0]}


def observe_rgb(state, reference, decoded):
    if len(reference) != len(decoded) or len(reference) % 3:
        raise ValueError("RGB frame length mismatch")
    if np is not None:
        expected = np.frombuffer(reference, dtype=np.uint8).reshape(-1, 3)
        actual = np.frombuffer(decoded, dtype=np.uint8).reshape(-1, 3)
        difference = expected.astype(np.int16) - actual.astype(np.int16)
        absolute = np.abs(difference).sum(axis=0, dtype=np.int64)
        squared = np.square(difference, dtype=np.int32).sum(axis=0, dtype=np.int64)
        for channel in range(3):
            state["absolute"][channel] += int(absolute[channel])
            state["squared"][channel] += int(squared[channel])
    else:
        for channel in range(3):
            for expected, actual in zip(reference[channel::3], decoded[channel::3]):
                difference = expected - actual
                state["absolute"][channel] += abs(difference)
                state["squared"][channel] += difference * difference
    state["pixels"] += len(reference) // 3


def merge_metrics(target, source):
    target["pixels"] += source["pixels"]
    for channel in range(3):
        target["absolute"][channel] += source["absolute"][channel]
        target["squared"][channel] += source["squared"][channel]


def complete_metrics(state):
    if not state["pixels"]:
        raise ValueError("No decoded RGB pixels")
    samples = state["pixels"] * 3
    squared, absolute = sum(state["squared"]), sum(state["absolute"])
    return {
        "rgb_psnr_db": "inf" if squared == 0 else 10 * math.log10(255 * 255 * samples / squared),
        "rgb_mae": absolute / samples,
    }


def checked_source_frames(source, frames, digests):
    size = frame_bytes()
    with source.open("rb") as stream:
        for index in range(frames):
            data = stream.read(size)
            if len(data) != size or hashlib.sha256(data).hexdigest() != digests[index]:
                raise ValueError(f"Source frame {index} does not match its generated SHA-256")
            yield data
        if stream.read(1):
            raise ValueError("Unexpected trailing source RGB data")


def measured_frames(source, decoded, frames, digests):
    expected_size = frame_bytes() * frames
    if decoded.stat().st_size != expected_size:
        raise ValueError(f"Decoded RGB extent mismatch: expected {expected_size} bytes")
    aggregate, window = metric_state(), metric_state()
    per_frame, windows = [], []
    size = frame_bytes()
    with decoded.open("rb") as actual:
        for index, reference in enumerate(checked_source_frames(source, frames, digests)):
            restored = actual.read(size)
            if len(restored) != size:
                raise ValueError("Truncated decoded RGB frame")
            one = metric_state()
            observe_rgb(one, reference, restored)
            merge_metrics(aggregate, one)
            merge_metrics(window, one)
            per_frame.append({"frame": index, **complete_metrics(one)})
            if (index + 1) % WINDOW_FRAMES == 0 or index + 1 == frames:
                windows.append({"start_frame": index + 1 - window["pixels"] // (WIDTH * HEIGHT),
                                "frames": window["pixels"] // (WIDTH * HEIGHT), **complete_metrics(window)})
                window = metric_state()
        if actual.read(1):
            raise ValueError("Unexpected trailing decoded RGB data")
    return {"aggregate": complete_metrics(aggregate), "per_frame": per_frame, "windows": windows}


def jpeg_pillow(source, frames, digests):
    """Use Pillow's documented quality=75/subsampling=0 baseline when available."""
    aggregate, window = metric_state(), metric_state()
    per_frame, windows, payloads = [], [], []
    encode_seconds = decode_seconds = 0.0
    for index, reference in enumerate(checked_source_frames(source, frames, digests)):
        image = Image.frombytes("RGB", (WIDTH, HEIGHT), reference)
        encoded = io.BytesIO()
        encode_start = time.perf_counter()
        image.save(encoded, format="JPEG", quality=75, subsampling=0, optimize=False, progressive=False)
        encode_seconds += time.perf_counter() - encode_start
        payload = encoded.getvalue()
        decode_start = time.perf_counter()
        with Image.open(io.BytesIO(payload)) as image:
            restored = image.convert("RGB").tobytes()
        decode_seconds += time.perf_counter() - decode_start
        one = metric_state()
        observe_rgb(one, reference, restored)
        merge_metrics(aggregate, one)
        merge_metrics(window, one)
        payloads.append(len(payload))
        per_frame.append({"frame": index, "payload_bytes": len(payload), **complete_metrics(one)})
        if (index + 1) % WINDOW_FRAMES == 0 or index + 1 == frames:
            windows.append({"start_frame": index + 1 - window["pixels"] // (WIDTH * HEIGHT),
                            "frames": window["pixels"] // (WIDTH * HEIGHT), **complete_metrics(window)})
            window = metric_state()
    return {"status": "ok", "encoder": "Pillow JPEG", "quality": 75, "subsampling": 0,
            "payload_bytes": sum(payloads), "payload_bps": sum(payloads) * 8 * FPS / frames, "per_frame_payload_bytes": payloads,
            "metrics": {"aggregate": complete_metrics(aggregate), "per_frame": per_frame, "windows": windows},
            "encode_wall_ms": round(encode_seconds * 1000, 3),
            "decode_wall_ms": round(decode_seconds * 1000, 3)}


def jpeg_ffmpeg(ffmpeg, source, directory, frames, digests):
    """Fallback is explicitly qscale 5, not claimed to equal historical JPEG Q75."""
    encoded, decoded = directory / "baseline.mjpg", directory / "baseline.rgb"
    try:
        _, encode_seconds = run([ffmpeg, "-hide_banner", "-v", "error", "-xerror", "-nostdin", "-f", "rawvideo",
            "-pixel_format", "rgb24", "-video_size", f"{WIDTH}x{HEIGHT}", "-framerate", str(FPS), "-i", str(source),
            "-frames:v", str(frames), "-an", "-c:v", "mjpeg", "-q:v", "5", "-pix_fmt", "yuvj444p", "-f", "mjpeg", "-n", str(encoded)])
        _, decode_seconds = run([ffmpeg, "-hide_banner", "-v", "error", "-xerror", "-nostdin", "-f", "mjpeg", "-i", str(encoded),
            "-frames:v", str(frames), "-an", "-vf", "format=rgb24", "-f", "rawvideo", "-n", str(decoded)])
        return {"status": "ok", "encoder": "FFmpeg mjpeg", "qscale": 5,
                "quality_label": "FFmpeg qscale=5 fallback; not asserted to be exact JPEG quality=75",
                "payload_bytes": encoded.stat().st_size, "payload_bps": encoded.stat().st_size * 8 * FPS / frames,
                "metrics": measured_frames(source, decoded, frames, digests),
                "encode_wall_ms": round(encode_seconds * 1000, 3), "decode_wall_ms": round(decode_seconds * 1000, 3)}
    finally:
        encoded.unlink(missing_ok=True)
        decoded.unlink(missing_ok=True)


def hevc_options(qp):
    return ["-c:v", "hevc_nvenc", "-preset", "p4", "-tune", "ll", "-rc", "constqp", "-qp", str(qp),
            "-rc-lookahead", "0", "-g", str(FPS), "-bf", "0", "-zerolatency", "1", "-forced-idr", "1",
            "-profile:v", "rext", "-pix_fmt", "gbrp", "-colorspace", "rgb", "-color_range", "pc",
            "-color_primaries", "bt709", "-color_trc", "bt709"]


def probe_hevc(ffprobe, encoded, frames):
    # One demux/decode pass, not three. Counts and entries are still
    # independently reconciled against the exact generated frame extent.
    result = ffprobe_json(ffprobe, [
        "-count_frames", "-count_packets", "-select_streams", "v:0",
        "-show_packets", "-show_frames", "-show_streams", "-show_entries",
        "stream=codec_name,profile,width,height,pix_fmt,color_space,color_range,nb_read_frames,nb_read_packets:packet=size:frame=pict_type",
        str(encoded)])
    streams = result["streams"]
    if len(streams) != 1:
        raise ValueError("Unexpected stream count")
    stream = streams[0]
    expected = {"codec_name": "hevc", "profile": "Rext", "width": WIDTH, "height": HEIGHT,
                "pix_fmt": "gbrp", "color_space": "gbr", "color_range": "pc"}
    if {key: stream.get(key) for key in expected} != expected:
        raise UnsupportedProfile(f"HEVC RGB Rext full-range mismatch: {stream}")
    if int(stream["nb_read_frames"]) != frames or int(stream["nb_read_packets"]) != frames:
        raise ValueError("HEVC frame or packet count mismatch")
    entries = result["packets_and_frames"]
    if len(entries) != frames * 2:
        raise ValueError("HEVC packet/frame entry count mismatch")
    pictures, sizes = [], []
    for entry in entries:
        if entry.get("type") == "frame":
            pictures.append(entry["pict_type"])
        elif entry.get("type") == "packet":
            sizes.append(int(entry["size"]))
        else:
            raise ValueError("Unexpected probe entry type")
    expected_pictures = ["I" if frame % FPS == 0 else "P" for frame in range(frames)]
    if pictures != expected_pictures:
        raise ValueError("Unexpected HEVC GOP/picture order")
    if len(sizes) != frames or any(size <= 0 for size in sizes) or sum(sizes) != encoded.stat().st_size:
        raise ValueError("HEVC packet sizes do not reconcile with the elementary stream")
    return stream, sizes


def _drain(stream, sink, errors):
    try:
        while chunk := stream.read(1024 * 1024):
            sink.write(chunk)
    except (BrokenPipeError, OSError) as error:
        errors.append(str(error))
    finally:
        try:
            sink.close()
        except (BrokenPipeError, OSError):
            pass


def _relay(stream, destination, copy, errors):
    try:
        while chunk := stream.read(1024 * 1024):
            copy.write(chunk)
            destination.write(chunk)
    except (BrokenPipeError, OSError) as error:
        errors.append(str(error))
    finally:
        try:
            destination.close()
        except (BrokenPipeError, OSError):
            pass


def _collect(stream, output):
    while chunk := stream.read(4096):
        if len(output) < OUTPUT_LIMIT:
            output.extend(chunk[:OUTPUT_LIMIT - len(output)])


def concurrent_pipe(ffmpeg, source, encoded, decoded, frames, qp):
    """Run the real encoder and decoder concurrently, saving the exact piped HEVC stream."""
    encoder_command = [ffmpeg, "-hide_banner", "-v", "error", "-xerror", "-nostdin", "-f", "rawvideo",
        "-pixel_format", "rgb24", "-video_size", f"{WIDTH}x{HEIGHT}", "-framerate", str(FPS), "-i", str(source),
        "-frames:v", str(frames), "-an", "-vf", "format=gbrp", *hevc_options(qp), "-f", "hevc", "pipe:1"]
    decoder_command = [ffmpeg, "-hide_banner", "-v", "error", "-xerror", "-nostdin", "-f", "hevc", "-i", "pipe:0",
        "-frames:v", str(frames), "-an", "-vf", "format=rgb24", "-f", "rawvideo", "pipe:1"]
    start = time.perf_counter()
    decoder = subprocess.Popen(decoder_command, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    decoder_start = time.perf_counter()
    encoder = subprocess.Popen(encoder_command, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    encoder_start = time.perf_counter()
    assert encoder.stdout and encoder.stderr and decoder.stdin and decoder.stdout and decoder.stderr
    relay_errors, encoder_log, decoder_log = [], bytearray(), bytearray()
    with encoded.open("xb") as encoded_file, decoded.open("xb") as decoded_file:
        relay = threading.Thread(target=_relay, args=(encoder.stdout, decoder.stdin, encoded_file, relay_errors), daemon=True)
        receive = threading.Thread(target=_drain, args=(decoder.stdout, decoded_file, relay_errors), daemon=True)
        encoder_stderr = threading.Thread(target=_collect, args=(encoder.stderr, encoder_log), daemon=True)
        decoder_stderr = threading.Thread(target=_collect, args=(decoder.stderr, decoder_log), daemon=True)
        for thread in (relay, receive, encoder_stderr, decoder_stderr):
            thread.start()
        try:
            encoder.wait(timeout=PROCESS_TIMEOUT)
            encoder_end = time.perf_counter()
            remaining = max(0.1, PROCESS_TIMEOUT - (encoder_end - start))
            decoder.wait(timeout=remaining)
            decoder_end = time.perf_counter()
        except subprocess.TimeoutExpired as error:
            encoder.kill()
            decoder.kill()
            encoder.wait()
            decoder.wait()
            raise CommandError(f"concurrent HEVC pipeline timed out after {PROCESS_TIMEOUT}s") from error
        finally:
            for thread in (relay, receive, encoder_stderr, decoder_stderr):
                thread.join(timeout=5)
    if encoder.returncode or decoder.returncode or relay_errors:
        details = (encoder_log + b"\n" + decoder_log).decode("utf-8", errors="replace")[-OUTPUT_LIMIT:]
        raise CommandError(f"concurrent HEVC pipeline failed: {details or relay_errors}")
    return {"encode_wall_ms": round((encoder_end - encoder_start) * 1000, 3),
            "decode_wall_ms": round((decoder_end - decoder_start) * 1000, 3),
            "concurrent_pipeline_wall_ms": round((decoder_end - start) * 1000, 3)}


def compare_hevc(ffmpeg, ffprobe, source, directory, frames, digests, qp):
    encoded, decoded = directory / f"hevc-rgb-qp{qp}.h265", directory / f"hevc-rgb-qp{qp}.rgb"
    row = {"encoder": "hevc_nvenc", "preset": "p4", "tune": "ll", "rate_control": "constqp", "qp": qp,
           "options": hevc_options(qp), "input_pixel_format": "rgb24", "expected_profile": "Rext",
           "expected_pixel_format": "gbrp", "expected_color_space": "gbr", "expected_color_range": "pc"}
    stage = "pipeline"
    try:
        row.update(concurrent_pipe(ffmpeg, source, encoded, decoded, frames, qp))
        row["pipeline_completed"] = True
        row["unverified_payload_bytes"] = encoded.stat().st_size
        stage = "probe"
        start = time.perf_counter()
        stream, packet_sizes = probe_hevc(ffprobe, encoded, frames)
        row["probe_wall_ms"] = round((time.perf_counter() - start) * 1000, 3)
        stage = "metrics"
        start = time.perf_counter()
        metrics = measured_frames(source, decoded, frames, digests)
        row["metrics_wall_ms"] = round((time.perf_counter() - start) * 1000, 3)
        payload = row.pop("unverified_payload_bytes")
        return {**row, "status": "ok", "stream": stream, "payload_bytes": payload,
                "payload_bps": payload * 8 * FPS / frames, "per_frame_payload_bytes": packet_sizes,
                "metrics": metrics}
    except UnsupportedProfile as error:
        return {**row, "status": "unsupported", "failed_stage": stage, "error": str(error)[:OUTPUT_LIMIT]}
    except (CommandError, OSError, ValueError, KeyError, json.JSONDecodeError) as error:
        return {**row, "status": "failed", "failed_stage": stage, "error": str(error)[:OUTPUT_LIMIT]}
    finally:
        encoded.unlink(missing_ok=True)
        decoded.unlink(missing_ok=True)


def build_parser():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, required=True, help="New JSON report path")
    parser.add_argument("--frames", type=int, choices=FRAME_CHOICES, default=DEFAULT_FRAMES,
                        help="Fixture frames; 1200 is explicitly opt-in and needs substantial temporary disk/time")
    parser.add_argument("--qp", type=int, choices=QPS, action="append", help="NVENC constant QP; repeat to select")
    parser.add_argument("--workload", choices=WORKLOADS, default="dense")
    return parser


def main():
    args = build_parser().parse_args()
    if args.output.exists() or not args.output.parent.is_dir():
        raise SystemExit("Output must be a new file in an existing directory")
    ffmpeg, ffprobe = shutil.which("ffmpeg"), shutil.which("ffprobe")
    if not ffmpeg or not ffprobe:
        raise SystemExit("FFmpeg and FFprobe must already be installed")
    qps = tuple(dict.fromkeys(args.qp or QPS))
    temporary_root = Path(tempfile.gettempdir())
    raw_bytes = frame_bytes() * args.frames
    if shutil.disk_usage(temporary_root).free < raw_bytes * 2 + MIN_TEMP_HEADROOM:
        raise SystemExit("Insufficient temporary disk for source and decoded RGB fixture")
    version, _ = run([ffmpeg, "-version"])
    with tempfile.TemporaryDirectory(prefix="intralink-temporal-nonrepeating-") as temporary:
        directory = Path(temporary)
        source = directory / "nonrepeating.rgb"
        digests = write_fixture(source, args.frames, workload=args.workload)
        baseline = jpeg_pillow(source, args.frames, digests) if Image is not None else jpeg_ffmpeg(
            ffmpeg, source, directory, args.frames, digests)
        report = {
            "scope": "external generated RGB only; no runtime dependency, capture, network, or display qualification",
            "fixture": {"workload": args.workload, "deterministic_generation": "dense: original RGB formulas; ui: static panels and bounded motion; mixed: alternates 60-frame UI and dense segments; every source frame SHA-256 checked", "numpy_accelerated": np is not None, "width": WIDTH, "height": HEIGHT, "fps": FPS, "frames": args.frames, "frame_sha256": digests},
            "ffmpeg": version.splitlines()[0], "jpeg_baseline": baseline,
            "nvenc_hevc_rgb": [compare_hevc(ffmpeg, ffprobe, source, directory, args.frames, digests, qp) for qp in qps],
        }
    rendered = json.dumps(report, indent=2, allow_nan=False) + "\n"
    with args.output.open("x", encoding="utf-8", newline="\n") as output:
        output.write(rendered)
    print(json.dumps({"report": str(args.output), "frames": args.frames,
        "jpeg": {k: baseline.get(k) for k in ("status", "payload_bytes")},
        "hevc": [{k: row.get(k) for k in ("qp", "status", "payload_bytes", "concurrent_pipeline_wall_ms", "error")}
                 for row in report["nvenc_hevc_rgb"]]}, indent=2))
    return 0 if baseline["status"] == "ok" and all(row["status"] == "ok" for row in report["nvenc_hevc_rgb"]) else 1


if __name__ == "__main__":
    raise SystemExit(main())
