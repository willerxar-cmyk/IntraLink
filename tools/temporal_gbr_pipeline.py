#!/usr/bin/env python3
"""Generated-only concurrent NVENC + explicit GBR decoder + RGB24 packing.

Measures encoded file relay, explicit CPU/CUVID host-output decoding, bounded
planar interleave and writing packed RGB to a local temporary file. The
verification pass decodes the SAME elementary stream independently with CPU
GBR planes and compares every packed byte. Not a native display or network
benchmark, and never accepts externally provided media.
"""
import argparse
import hashlib
import json
import math
import shutil
import subprocess
import tempfile
import threading
import time
from pathlib import Path

import temporal_nonrepeating_compare as fixture

WIDTH, HEIGHT, FPS = fixture.WIDTH, fixture.HEIGHT, fixture.FPS
PIXELS = WIDTH * HEIGHT
FRAME_BYTES = PIXELS * 3
TIMEOUT = 300
LOG_CAP = 16384
RELAY_MODES = ("buffered", "available")
DECODERS = {"cpu": ("hevc", "gbrp"), "cuvid": ("hevc_cuvid", "yuv444p")}


def pack_gbr(raw, packed, pixels):
    if fixture.np is None:
        raise RuntimeError("The benchmark requires already installed NumPy")
    if pixels <= 0 or len(raw) != pixels * 3 or len(packed) != pixels * 3:
        raise ValueError("Invalid GBR extent")
    planes = fixture.np.frombuffer(raw, dtype=fixture.np.uint8).reshape(3, pixels)
    output = fixture.np.frombuffer(packed, dtype=fixture.np.uint8).reshape(pixels, 3)
    output[:, 0] = planes[2]
    output[:, 1] = planes[0]
    output[:, 2] = planes[1]


def read_frame(stream, raw):
    view = memoryview(raw)
    offset = 0
    while offset < len(view):
        count = stream.readinto(view[offset:])
        if not count:
            if offset == 0:
                return False
            raise ValueError("Truncated decoded planar frame")
        offset += count
    return True


def percentile(values, p):
    if not values:
        raise ValueError("Empty timing sample")
    return sorted(values)[max(0, math.ceil(len(values) * p / 100) - 1)]


def cadence(arrivals, duration):
    full_seconds = int(duration)
    counts = [0] * full_seconds
    for stamp in arrivals:
        index = int(stamp)
        if index < full_seconds:
            counts[index] += 1
    return counts


def decoder_command(ffmpeg, decoder, source):
    name, fmt = DECODERS[decoder]
    return [ffmpeg, "-hide_banner", "-v", "error", "-xerror", "-nostdin",
            "-noauto_conversion_filters", "-c:v", name, "-f", "hevc",
            "-i", str(source), "-map", "0:v:0", "-an", "-sn", "-dn",
            "-pix_fmt", fmt, "-f", "rawvideo", "pipe:1"]


def encoder_command(ffmpeg, source, frames, qp):
    return [ffmpeg, "-hide_banner", "-v", "error", "-xerror", "-nostdin",
            "-f", "rawvideo", "-pixel_format", "rgb24", "-video_size", f"{WIDTH}x{HEIGHT}",
            "-framerate", str(FPS), "-i", str(source), "-frames:v", str(frames),
            "-an", "-vf", "format=gbrp", *fixture.hevc_options(qp), "-f", "hevc", "pipe:1"]


def drain_log(stream, log):
    while chunk := stream.read(4096):
        remaining = LOG_CAP - len(log)
        if remaining > 0:
            log.extend(chunk[:remaining])


def relay_chunks(stream, mode):
    if mode not in RELAY_MODES:
        raise ValueError("Invalid relay mode")
    # read(n) may wait for a full block or EOF; read1(n) returns what
    # a single buffered/raw pipe read makes available.
    read = stream.read if mode == "buffered" else stream.read1
    limit = 1024 * 1024 if mode == "buffered" else 64 * 1024
    while chunk := read(limit):
        yield chunk


def run_pipeline(ffmpeg, source, encoded, packed_path, frames, qp, decoder, relay_mode):
    errors, arrivals, pack_ms = [], [], []
    logs = [bytearray(), bytearray()]
    children, workers = [], []
    start = time.perf_counter()
    deadline = start + TIMEOUT
    try:
        dec = subprocess.Popen(decoder_command(ffmpeg, decoder, "pipe:0"),
                               stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        children.append(dec)
        enc = subprocess.Popen(encoder_command(ffmpeg, source, frames, qp),
                               stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        children.append(enc)
        assert enc.stdout and enc.stderr and dec.stdin and dec.stdout and dec.stderr
        with encoded.open("xb") as bitstream, packed_path.open("xb") as packed_file:
            def relay():
                total = 0
                try:
                    for chunk in relay_chunks(enc.stdout, relay_mode):
                        total += len(chunk)
                        if total > frames * FRAME_BYTES:
                            raise ValueError("Encoded fixture exceeds raw extent bound")
                        bitstream.write(chunk)
                        dec.stdin.write(chunk)
                        if relay_mode == "available":
                            dec.stdin.flush()
                except (OSError, ValueError) as error:
                    errors.append(f"relay: {error}")
                finally:
                    try:
                        dec.stdin.close()
                    except OSError as error:
                        errors.append(f"relay close: {error}")

            def receive():
                raw, packed = bytearray(FRAME_BYTES), bytearray(FRAME_BYTES)
                try:
                    for _ in range(frames):
                        if not read_frame(dec.stdout, raw):
                            raise ValueError("Missing decoded frame")
                        before = time.perf_counter()
                        pack_gbr(raw, packed, PIXELS)
                        pack_ms.append((time.perf_counter() - before) * 1000)
                        packed_file.write(packed)
                        arrivals.append(time.perf_counter() - start)
                    if dec.stdout.read(1):
                        raise ValueError("Unexpected trailing decoded bytes")
                except (OSError, ValueError, RuntimeError) as error:
                    errors.append(f"receive: {error}")

            workers = [threading.Thread(target=relay), threading.Thread(target=receive),
                       threading.Thread(target=drain_log, args=(enc.stderr, logs[0])),
                       threading.Thread(target=drain_log, args=(dec.stderr, logs[1]))]
            for worker in workers:
                worker.start()
            while any(child.poll() is None for child in children) or any(t.is_alive() for t in workers):
                if errors or time.perf_counter() >= deadline:
                    for child in children:
                        if child.poll() is None:
                            child.kill()
                    break
                time.sleep(0.005)
            for child in children:
                child.wait(timeout=10)
            for worker in workers:
                worker.join(timeout=10)
            if any(worker.is_alive() for worker in workers):
                raise RuntimeError("Generated pipeline worker failed to join")
            if errors or any(child.returncode != 0 for child in children):
                raise RuntimeError(f"Pipeline failed: {errors}, codes={[c.returncode for c in children]}, "
                                   + b"\n".join(logs).decode("utf-8", errors="replace"))
            if time.perf_counter() >= deadline:
                raise RuntimeError("Generated pipeline deadline exceeded")
            packed_file.flush()
    finally:
        for child in children:
            if child.poll() is None:
                child.kill()
                child.wait(timeout=10)
    elapsed = time.perf_counter() - start
    if len(arrivals) != frames or packed_path.stat().st_size != frames * FRAME_BYTES:
        raise ValueError("Incorrect decoded extent")
    return {"wall_ms": round(elapsed * 1000, 3), "fps": round(frames / elapsed, 3),
            "first_packed_ms": round(arrivals[0] * 1000, 3),
            "pack_p50_ms": round(percentile(pack_ms, 50), 3),
            "pack_p95_ms": round(percentile(pack_ms, 95), 3),
            "pack_p99_ms": round(percentile(pack_ms, 99), 3),
            "complete_second_counts": cadence(arrivals, elapsed),
            "arrival_ms": [round(x * 1000, 3) for x in arrivals]}


def verify_cpu(ffmpeg, encoded, packed_path, frames):
    # Independent CPU decoding of the exact relayed elementary stream.
    # Bounded by the main verification deadline and fixed frame extent.
    start = time.perf_counter()
    errors, log, digests = [], bytearray(), []
    process = subprocess.Popen(decoder_command(ffmpeg, "cpu", encoded),
                               stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    assert process.stdout and process.stderr
    def verify():
        raw, packed, expected = bytearray(FRAME_BYTES), bytearray(FRAME_BYTES), bytearray(FRAME_BYTES)
        try:
            with packed_path.open("rb") as file:
                for index in range(frames):
                    if not read_frame(process.stdout, raw) or not read_frame(file, expected):
                        raise ValueError("Missing verification frame")
                    pack_gbr(raw, packed, PIXELS)
                    if packed != expected:
                        raise ValueError(f"Packed CPU parity mismatch at frame {index}")
                    digests.append(hashlib.sha256(packed).hexdigest())
                if process.stdout.read(1) or file.read(1):
                    raise ValueError("Unexpected verification tail")
        except (OSError, ValueError, RuntimeError) as error:
            errors.append(str(error))
    workers = [threading.Thread(target=verify),
               threading.Thread(target=drain_log, args=(process.stderr, log))]
    for worker in workers:
        worker.start()
    try:
        while process.poll() is None or any(t.is_alive() for t in workers):
            if errors or time.perf_counter() - start >= TIMEOUT:
                if process.poll() is None:
                    process.kill()
                break
            time.sleep(0.005)
        process.wait(timeout=10)
        for worker in workers:
            worker.join(timeout=10)
        if errors or any(t.is_alive() for t in workers) or process.returncode != 0 or len(digests) != frames:
            raise RuntimeError(f"CPU parity verification failed: {errors}, {log.decode(errors='replace')}")
        if time.perf_counter() - start >= TIMEOUT:
            raise RuntimeError("CPU parity verification deadline exceeded")
    finally:
        if process.poll() is None:
            process.kill()
            process.wait(timeout=10)
    return {"exact_packed_cpu_parity": True, "verified_frames": len(digests),
            "packed_frame_sha256": digests, "verification_ms": round((time.perf_counter()-start)*1000,3)}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--frames", type=int, choices=(120, 1200), default=120)
    parser.add_argument("--workload", choices=fixture.WORKLOADS, default="ui")
    parser.add_argument("--decoder", choices=tuple(DECODERS), action="append")
    parser.add_argument("--qp", type=int, choices=fixture.QPS, default=28)
    parser.add_argument("--relay-mode", choices=RELAY_MODES, default="buffered")
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    if args.output.exists() or not args.output.parent.is_dir():
        parser.error("Output must be a new file in an existing directory")
    ffmpeg, ffprobe = shutil.which("ffmpeg"), shutil.which("ffprobe")
    if not ffmpeg or not ffprobe or fixture.np is None:
        parser.error("Existing FFmpeg, FFprobe and NumPy required")
    if shutil.disk_usage(tempfile.gettempdir()).free < args.frames * FRAME_BYTES * 3 + 1024**3:
        parser.error("Insufficient bounded temporary disk budget")
    with tempfile.TemporaryDirectory(prefix="intralink-gbr-pipeline-") as directory:
        root = Path(directory)
        source = root / "source.rgb"
        source_digests = fixture.write_fixture(source, args.frames, workload=args.workload)
        rows = []
        for decoder in dict.fromkeys(args.decoder or ["cpu", "cuvid"]):
            encoded = root / f"{decoder}.hevc"
            packed = root / f"{decoder}.rgb"
            row = {"decoder": decoder, "plane_label": DECODERS[decoder][1], "qp": args.qp}
            stage = "pipeline"
            try:
                row.update(run_pipeline(ffmpeg, source, encoded, packed, args.frames, args.qp, decoder, args.relay_mode))
                stage = "probe"
                stream, packets = fixture.probe_hevc(ffprobe, encoded, args.frames)
                row.update(stream=stream, payload_bytes=sum(packets))
                with encoded.open("rb") as file:
                    row["encoded_sha256"] = hashlib.file_digest(file, "sha256").hexdigest()
                stage = "verification"
                row.update(verify_cpu(ffmpeg, encoded, packed, args.frames))
                row["status"] = "ok"
            except (OSError, ValueError, RuntimeError, KeyError, subprocess.SubprocessError) as error:
                row.update(status="failed", failed_stage=stage, error=str(error)[:LOG_CAP])
            finally:
                encoded.unlink(missing_ok=True)
                packed.unlink(missing_ok=True)
            rows.append(row)
        report = {"scope": "generated local NVENC encode + explicit host-output decoder + GBR interleave + packed RGB file write; separate CPU byte parity; no network or presentation",
                  "frames": args.frames, "width": WIDTH, "height": HEIGHT, "workload": args.workload,
                  "relay_mode": args.relay_mode,
                  "source_frame_sha256": source_digests, "results": rows}
    with args.output.open("x", encoding="utf-8", newline="\n") as out:
        json.dump(report, out, indent=2, allow_nan=False)
        out.write("\n")
    for row in rows:
        print(json.dumps({k:v for k,v in row.items() if k not in ("arrival_ms", "packed_frame_sha256")}))
    return 0 if all(row["status"] == "ok" for row in rows) else 1


if __name__ == "__main__":
    raise SystemExit(main())
