#!/usr/bin/env python3
"""Developer-only CUVID RGB-plane parity on local generated HEVC.

For a verified gbr/full-range HEVC Rext stream, the explicit CUVID decoder
can expose its three decoded planes under the yuv444p format label. Compare
the bytes with the CPU gbrp planar reference, without applying a YUV matrix.
No claims about arbitrary streams, decoder security, GPU-resident display,
or runtime support. Uses only existing local FFmpeg/FFprobe.
"""
import argparse
import hashlib
import json
import shutil
import subprocess
import tempfile
import time
from pathlib import Path

WIDTH, HEIGHT, FPS = 1920, 1080, 60
MAX_OUTPUT = 512 * 1024
TIMEOUT = 180


def run(cmd):
    start = time.perf_counter()
    # Local generated input only. Output is bounded by the fixed frame count.
    with tempfile.TemporaryFile() as output:
        result = subprocess.run(cmd, stdin=subprocess.DEVNULL, stdout=output,
                                stderr=subprocess.STDOUT, timeout=TIMEOUT)
        output.seek(0, 2)
        extent = output.tell()
        output.seek(0)
        data = output.read(MAX_OUTPUT + 1)
    if extent > MAX_OUTPUT:
        raise ValueError("External diagnostic output exceeds cap")
    text = data.decode("utf-8", errors="replace")
    if result.returncode:
        raise RuntimeError(f"Exit {result.returncode}: {text[-4000:]}")
    return text, (time.perf_counter() - start) * 1000


def parse_framehash(text, count):
    rows = []
    for line in text.splitlines():
        if line.startswith("#") or not line.strip():
            continue
        fields = [x.strip() for x in line.split(",")]
        if len(fields) != 6:
            raise ValueError("Unexpected framehash row")
        stream, dts, pts, duration, size, digest = fields
        if (int(stream) != 0 or int(dts) != len(rows) or int(pts) != len(rows)
                or int(duration) != 1 or int(size) != WIDTH * HEIGHT * 3
                or len(digest) != 64 or any(c not in "0123456789abcdef" for c in digest)):
            raise ValueError("Invalid frame extent, order or digest")
        rows.append(digest)
    if len(rows) != count:
        raise ValueError("Decoded frame count differs")
    return rows


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--frames", type=int, choices=(60, 120, 300), default=120)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    if args.output.exists() or not args.output.parent.is_dir():
        parser.error("Output must be a new file in an existing directory")
    ffmpeg, ffprobe = shutil.which("ffmpeg"), shutil.which("ffprobe")
    if not ffmpeg or not ffprobe:
        parser.error("FFmpeg and FFprobe must already be installed")
    base = [ffmpeg, "-hide_banner", "-v", "error", "-xerror", "-nostdin"]
    with tempfile.TemporaryDirectory(prefix="intralink-cuvid-parity-") as directory:
        encoded = Path(directory) / "generated.hevc"
        command = base + ["-f", "lavfi", "-i", f"testsrc=size={WIDTH}x{HEIGHT}:rate={FPS}",
            "-frames:v", str(args.frames), "-vf", "format=gbrp", "-c:v", "hevc_nvenc",
            "-preset", "p4", "-tune", "ll", "-rc", "constqp", "-qp", "28",
            "-rc-lookahead", "0", "-g", str(FPS), "-bf", "0", "-zerolatency", "1",
            "-profile:v", "rext", "-pix_fmt", "gbrp", "-colorspace", "rgb",
            "-color_range", "pc", "-color_primaries", "bt709", "-color_trc", "bt709",
            "-f", "hevc", "-n", str(encoded)]
        _, encode_ms = run(command)
        probe, probe_ms = run([ffprobe, "-v", "error", "-select_streams", "v:0",
            "-show_entries", "stream=codec_name,profile,width,height,pix_fmt,color_space,color_range",
            "-of", "json", str(encoded)])
        streams = json.loads(probe)["streams"]
        expected = {"codec_name": "hevc", "profile": "Rext", "width": WIDTH,
                    "height": HEIGHT, "pix_fmt": "gbrp", "color_space": "gbr",
                    "color_range": "pc"}
        if len(streams) != 1 or any(streams[0].get(k) != v for k, v in expected.items()):
            raise ValueError(f"Unexpected encoded profile: {streams}")
        results = []
        for decoder, fmt in (("hevc", "gbrp"), ("hevc_cuvid", "yuv444p")):
            row = {"decoder": decoder, "output_plane_label": fmt}
            try:
                raw, elapsed = run(base + ["-c:v", decoder, "-i", str(encoded),
                    "-map", "0:v:0", "-frames:v", str(args.frames), "-an",
                    "-pix_fmt", fmt, "-f", "framehash", "-hash", "sha256", "-"])
                hashes = parse_framehash(raw, args.frames)
                row.update(status="ok", wall_ms=round(elapsed, 3),
                           frames_per_second=round(args.frames * 1000 / elapsed, 3),
                           frame_sha256=hashes)
            except (RuntimeError, ValueError, subprocess.TimeoutExpired) as error:
                row.update(status="failed", error=str(error))
            results.append(row)
        exact = all(x["status"] == "ok" for x in results) and (
            results[0]["frame_sha256"] == results[1]["frame_sha256"])
        report = {"scope": "generated FFmpeg testsrc; separate encode/decode wall times, raw plane SHA256, no runtime or presentation",
                  "frames": args.frames, "width": WIDTH, "height": HEIGHT,
                  "payload_bytes": encoded.stat().st_size,
                  "encoded_sha256": hashlib.sha256(encoded.read_bytes()).hexdigest(),
                  "encode_wall_ms": round(encode_ms, 3), "profile_probe_ms": round(probe_ms, 3),
                  "stream": streams[0], "decoders": results, "exact_planar_parity": exact}
    with args.output.open("x", encoding="utf-8", newline="\n") as out:
        json.dump(report, out, indent=2, allow_nan=False)
        out.write("\n")
    print(json.dumps({k: v for k, v in report.items() if k != "decoders"}))
    print(json.dumps([{k: v for k, v in row.items() if k != "frame_sha256"} for row in results]))
    return 0 if exact else 1


if __name__ == "__main__":
    raise SystemExit(main())
