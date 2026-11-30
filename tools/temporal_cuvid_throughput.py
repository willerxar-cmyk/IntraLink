#!/usr/bin/env python3
"""Generated-only HEVC Rext CPU/CUVID decode timing, separate from hashes.

Timed decode-to-null includes FFmpeg process, decoder output and host delivery,
not hash computation, capture, transport or presentation. Strict explicit
decoders and no automatic conversion; generated source only.
"""
import argparse
import hashlib
import json
import shutil
import tempfile
from pathlib import Path

import temporal_cuvid_plane_parity as parity

WIDTH, HEIGHT, FPS = parity.WIDTH, parity.HEIGHT, parity.FPS
FRAMES = (120, 1200)


def progress_frames(text, expected):
    end = []
    fields = {}
    for line in text.splitlines():
        if "=" not in line:
            continue
        key, value = line.strip().split("=", 1)
        if key == "progress":
            if value not in ("continue", "end"):
                raise ValueError("Invalid FFmpeg progress marker")
            if value == "end":
                end.append(int(fields.get("frame", "-1")))
            fields = {}
        else:
            fields[key] = value.strip()
    if end != [expected]:
        raise ValueError(f"Incorrect final decoded count: {end}")
    return expected


def decoder_args(base, decoder, fmt, encoded):
    return [*base, "-noauto_conversion_filters", "-c:v", decoder, "-i", str(encoded),
            "-map", "0:v:0", "-an", "-sn", "-dn", "-pix_fmt", fmt]


def check_profile(stream):
    required = {"codec_name": "hevc", "profile": "Rext", "width": WIDTH,
                "height": HEIGHT, "pix_fmt": "gbrp", "color_space": "gbr", "color_range": "pc"}
    if any(stream.get(k) != v for k, v in required.items()):
        raise ValueError("Generated stream is not the explicitly qualified GBR profile")


def run_case(ffmpeg, ffprobe, directory, frames):
    encoded = directory / "generated.hevc"
    base = [ffmpeg, "-hide_banner", "-v", "error", "-xerror", "-nostdin"]
    cmd = base + ["-f", "lavfi", "-i", f"testsrc=size={WIDTH}x{HEIGHT}:rate={FPS}",
        "-frames:v", str(frames), "-vf", "format=gbrp", "-c:v", "hevc_nvenc",
        "-preset", "p4", "-tune", "ll", "-rc", "constqp", "-qp", "28",
        "-rc-lookahead", "0", "-g", str(FPS), "-bf", "0", "-zerolatency", "1",
        "-profile:v", "rext", "-pix_fmt", "gbrp", "-colorspace", "rgb",
        "-color_range", "pc", "-color_primaries", "bt709", "-color_trc", "bt709",
        "-f", "hevc", "-n", str(encoded)]
    _, encode_ms = parity.run(cmd)
    report, probe_ms = parity.run([ffprobe, "-v", "error", "-select_streams", "v:0",
        "-count_packets", "-show_entries",
        "stream=codec_name,profile,width,height,pix_fmt,color_space,color_range,nb_read_packets",
        "-of", "json", str(encoded)])
    streams = json.loads(report)["streams"]
    if len(streams) != 1 or int(streams[0]["nb_read_packets"]) != frames:
        raise ValueError("Incorrect stream or packet count")
    stream = streams[0]
    check_profile(stream)
    decoders = []
    for decoder, fmt in (("hevc", "gbrp"), ("hevc_cuvid", "yuv444p")):
        args = decoder_args(base, decoder, fmt, encoded)
        # Separate correctness pass: exact ordered decoded plane SHA256.
        hashes, hash_ms = parity.run(args + ["-f", "framehash", "-hash", "sha256", "-"])
        digests = parity.parse_framehash(hashes, frames)
        decoders.append({"decoder": decoder, "plane_label": fmt,
                         "hash_ms": round(hash_ms, 3), "frame_sha256": digests,
                         "null_decode_ms": []})
    exact = decoders[0]["frame_sha256"] == decoders[1]["frame_sha256"]
    if not exact:
        raise ValueError("Raw plane parity failed; no timing claim")
    # Two runs per decoder, ABBA order, no hash and no synthetic output file.
    for index in (0, 1, 1, 0):
        row = decoders[index]
        args = decoder_args(base, row["decoder"], row["plane_label"], encoded)
        progress, elapsed = parity.run(args + ["-nostats", "-progress", "pipe:1", "-f", "null", "-"])
        progress_frames(progress, frames)
        row["null_decode_ms"].append(round(elapsed, 3))
    for row in decoders:
        row["null_decode_fps"] = [round(frames * 1000 / ms, 3) for ms in row["null_decode_ms"]]
    return {"scope": "generated testsrc; CPU/CUVID explicit host-output decode-to-null, ABBA; separate framehash parity; no transport/presentation",
            "frames": frames, "width": WIDTH, "height": HEIGHT, "stream": stream,
            "payload_bytes": encoded.stat().st_size,
            "encoded_sha256": hashlib.sha256(encoded.read_bytes()).hexdigest(),
            "encode_ms": round(encode_ms, 3), "probe_ms": round(probe_ms, 3),
            "exact_planar_parity": exact, "decoders": decoders}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--frames", type=int, choices=FRAMES, default=120)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    if args.output.exists() or not args.output.parent.is_dir():
        parser.error("Output must be a new file in an existing directory")
    ffmpeg, ffprobe = shutil.which("ffmpeg"), shutil.which("ffprobe")
    if not ffmpeg or not ffprobe:
        parser.error("FFmpeg/FFprobe must already be installed")
    with tempfile.TemporaryDirectory(prefix="intralink-cuvid-null-") as directory:
        try:
            result = run_case(ffmpeg, ffprobe, Path(directory), args.frames)
        except (RuntimeError, ValueError, OSError, KeyError) as error:
            result = {"status": "failed", "frames": args.frames, "error": str(error)}
    result.setdefault("status", "ok")
    with args.output.open("x", encoding="utf-8", newline="\n") as out:
        json.dump(result, out, indent=2, allow_nan=False)
        out.write("\n")
    print(json.dumps({k: v for k, v in result.items() if k != "decoders"}))
    print(json.dumps([{k: v for k, v in row.items() if k != "frame_sha256"} for row in result.get("decoders", [])]))
    return 0 if result["status"] == "ok" else 1


if __name__ == "__main__":
    raise SystemExit(main())
