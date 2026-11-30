#!/usr/bin/env python3
"""Developer-only H.264 comparison on the Rust dense four-phase generated fixture.

No capture, network, driver changes or runtime dependency. FFmpeg/FFprobe must
already be installed. Source generation and encode/decode are separate; wall
timings include process startup and file IO, not native capture latency.
"""
import argparse
import json
import math
import shutil
import subprocess
import tempfile
import time
from pathlib import Path

WIDTH, HEIGHT, FPS, FRAMES = 1920, 1080, 60, 60
MASK = (1 << 64) - 1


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
                r, g, b = 70, 120, 180
            else:
                tx, ty = (x, y) if y < HEIGHT // 4 else (x // 8, y // 8)
                texture = ((tx * 17 + ty * 29) ^ (tx * ty)) & 255
                r = (x // 8) ^ texture ^ (phase * 53)
                g = (y // 4) ^ (texture // 2) ^ (phase * 31)
                b = x // 16 + y // 16
                r, g, b = r & 255, g & 255, b & 255
            data[offset] = r
            data[offset + 1] = g
            data[offset + 2] = b
            offset += 3
            digest = ((digest ^ ((r << 16) | (g << 8) | b)) * 0x100000001B3) & MASK
    return bytes(data), f"{digest:016x}"


def run(args, timeout=120):
    start = time.perf_counter()
    result = subprocess.run(
        args, stdin=subprocess.DEVNULL, capture_output=True, text=True,
        encoding="utf-8", errors="replace", timeout=timeout, check=True,
    )
    return result, time.perf_counter() - start


def benchmark(ffmpeg, ffprobe, source, directory, encoder, bitrate):
    dest = directory / f"{encoder}-{bitrate}.h264"
    common = [
        "-b:v", str(bitrate), "-maxrate", str(bitrate),
        "-bufsize", str(bitrate // 8), "-g", str(FPS), "-bf", "0",
        "-profile:v", "high", "-colorspace", "bt709", "-color_range", "tv",
        "-color_primaries", "bt709", "-color_trc", "bt709",
    ]
    options = (
        ["-preset", "p4", "-tune", "ull", "-rc", "cbr"]
        if encoder == "h264_nvenc"
        else ["-preset", "ultrafast", "-tune", "zerolatency", "-threads", "4",
              "-x264-params", "scenecut=0"]
    )
    raw = ["-f", "rawvideo", "-pixel_format", "rgb24", "-video_size",
           f"{WIDTH}x{HEIGHT}", "-framerate", str(FPS), "-i", str(source)]
    row = {"encoder": encoder, "bitrate": bitrate, "options": options + common}
    try:
        _, enc_s = run([
            ffmpeg, "-hide_banner", "-v", "error", "-nostdin", *raw,
            "-frames:v", str(FRAMES), "-an",
            "-vf", "scale=in_range=pc:out_range=tv:out_color_matrix=bt709,format=yuv420p",
            "-c:v", encoder, *options, *common, "-f", "h264", str(dest),
        ])
        probe, _ = run([
            ffprobe, "-v", "error", "-count_frames", "-select_streams", "v:0",
            "-show_entries", "stream=nb_read_frames,width,height,codec_name,pix_fmt,color_space,color_range",
            "-of", "json", str(dest),
        ])
        info = json.loads(probe.stdout)["streams"][0]
        assert info["codec_name"] == "h264" and info["width"] == WIDTH and info["height"] == HEIGHT
        assert int(info["nb_read_frames"]) == FRAMES
        assert info["color_space"] == "bt709" and info["color_range"] == "tv"
        pictures, _ = run([
            ffprobe, "-v", "error", "-select_streams", "v:0",
            "-show_entries", "frame=pict_type", "-of", "csv=p=0", str(dest),
        ])
        counts = {kind: sum(line.startswith(kind) for line in pictures.stdout.splitlines())
                  for kind in ("I", "P", "B")}
        assert sum(counts.values()) == FRAMES and counts["B"] == 0 and counts["I"] > 0
        _, dec_s = run([
            ffmpeg, "-hide_banner", "-v", "error", "-xerror", "-nostdin",
            "-i", str(dest), "-frames:v", str(FRAMES), "-an", "-f", "null", "-",
        ])
        quality, _ = run([
            ffmpeg, "-hide_banner", "-nostats", "-xerror", "-nostdin",
            "-i", str(dest), *raw, "-filter_complex",
            "[0:v]scale=in_color_matrix=bt709:in_range=tv:out_range=pc,format=gbrp,setpts=N/(60*TB)[d];"
            "[1:v]format=gbrp,setpts=N/(60*TB)[r];[d][r]psnr=shortest=1",
            "-frames:v", str(FRAMES), "-an", "-f", "null", "-",
        ])
        line = next(line for line in quality.stderr.splitlines() if "PSNR" in line and "average:" in line)
        psnr = float(line.split("average:", 1)[1].split()[0])
        assert math.isfinite(psnr)
        return {**row, "status": "ok", "stream": info, "picture_counts": counts,
                "payload_bytes": dest.stat().st_size, "rgb_psnr_db": psnr,
                "encode_wall_ms": round(enc_s * 1000, 3), "decode_wall_ms": round(dec_s * 1000, 3)}
    except (subprocess.CalledProcessError, subprocess.TimeoutExpired, AssertionError,
            KeyError, ValueError, StopIteration, OSError) as error:
        return {**row, "status": "failed", "error": str(error)[:1200],
                "stderr": str(getattr(error, "stderr", ""))[-1800:]}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    if args.output.exists():
        parser.error("Refusing to overwrite report")
    ffmpeg, ffprobe = shutil.which("ffmpeg"), shutil.which("ffprobe")
    if not ffmpeg or not ffprobe:
        parser.error("FFmpeg and FFprobe must already be installed")
    with tempfile.TemporaryDirectory(prefix="intralink-dense-codec-") as temp:
        directory = Path(temp)
        source = directory / "generated.rgb"
        phases = [dense_phase(i) for i in range(4)]
        with source.open("xb") as stream:
            for n in range(FRAMES):
                stream.write(phases[n % 4][0])
        assert source.stat().st_size == WIDTH * HEIGHT * FRAMES * 3
        version, _ = run([ffmpeg, "-version"])
        report = {
            "scope": "generated RGB, external H264, no network or presentation",
            "ffmpeg": version.stdout.splitlines()[0],
            "width": WIDTH, "height": HEIGHT, "fps": FPS, "frames": FRAMES,
            "source_phase_digests": [digest for _, digest in phases],
            "results": [
                benchmark(ffmpeg, ffprobe, source, directory, codec, bitrate)
                for bitrate in (8_000_000, 16_000_000)
                for codec in ("h264_nvenc", "libx264")
            ],
        }
    rendered = json.dumps(report, indent=2) + "\n"
    with args.output.open("x", encoding="utf-8", newline="\n") as out:
        out.write(rendered)
    print(rendered, end="")
    return 0 if all(row["status"] == "ok" for row in report["results"]) else 1


if __name__ == "__main__":
    raise SystemExit(main())
