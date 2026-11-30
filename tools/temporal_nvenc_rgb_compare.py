#!/usr/bin/env python3
"""External NVENC H.264/HEVC RGB 4:4:4 constant-QP probe.

Uses generated RGB only; verifies the coded profile, matrix, range, frame/packet
count, GOP and every decoded RGB sample. This is not an IntraLink runtime codec,
capture, GPU decoding, remote presentation or real-time pipeline qualification.
"""
import argparse
import json
import shutil
import tempfile
from pathlib import Path

import temporal_quality_compare as rgb

ENCODERS = {
    "h264_nvenc": ("h264", "high444p", ("High 4:4:4 Predictive",)),
    "hevc_nvenc": ("hevc", "rext", ("Rext", "Main 4:4:4")),
}
QPS = (18, 28, 38)
PRESETS = ("p1", "p4", "p7")


def options_for(encoder, qp, preset):
    codec, profile, _ = ENCODERS[encoder]
    return codec, [
        "-c:v", encoder, "-preset", preset, "-tune", "ll",
        "-rc", "constqp", "-qp", str(qp), "-rc-lookahead", "0",
        "-g", str(rgb.FPS), "-bf", "0", "-zerolatency", "1",
        "-profile:v", profile, "-pix_fmt", "gbrp",
        "-colorspace", "rgb", "-color_range", "pc",
        "-color_primaries", "bt709", "-color_trc", "bt709",
    ]


def probe(ffprobe, encoded, encoder):
    codec, _, profiles = ENCODERS[encoder]
    streams = rgb.ffprobe_json(ffprobe, [
        "-count_frames", "-count_packets", "-select_streams", "v:0",
        "-show_entries",
        "stream=codec_name,profile,width,height,pix_fmt,color_space,color_range,nb_read_frames,nb_read_packets",
        str(encoded),
    ])["streams"]
    if len(streams) != 1:
        raise ValueError("Unexpected stream count")
    stream = streams[0]
    expected = {
        "codec_name": codec, "width": rgb.WIDTH, "height": rgb.HEIGHT,
        "pix_fmt": "gbrp", "color_space": "gbr", "color_range": "pc",
    }
    observed = {key: stream.get(key) for key in expected}
    if observed != expected or stream.get("profile") not in profiles:
        raise rgb.UnsupportedProfile(f"RGB profile/matrix/range mismatch: {stream}")
    if int(stream["nb_read_frames"]) != rgb.FRAMES or int(stream["nb_read_packets"]) != rgb.FRAMES:
        raise ValueError("Frame or packet count mismatch")
    frames = rgb.ffprobe_json(ffprobe, [
        "-select_streams", "v:0", "-show_entries", "frame=pict_type", str(encoded),
    ])["frames"]
    if [frame["pict_type"] for frame in frames] != ["I"] + ["P"] * (rgb.FRAMES - 1):
        raise ValueError("Unexpected picture order/GOP")
    packets = rgb.ffprobe_json(ffprobe, [
        "-select_streams", "v:0", "-show_entries", "packet=size", str(encoded),
    ])["packets"]
    sizes = [int(packet["size"]) for packet in packets]
    if len(sizes) != rgb.FRAMES or min(sizes) <= 0 or sum(sizes) != encoded.stat().st_size:
        raise ValueError("Packet sizes do not reconcile with payload")
    return stream, sizes


def compare(ffmpeg, ffprobe, source, directory, encoder, qp, preset):
    codec, options = options_for(encoder, qp, preset)
    encoded = directory / f"{encoder}-{preset}-qp{qp}.{codec}"
    row = {
        "encoder": encoder, "preset": preset, "qp": qp, "options": options,
        "requested_pixel_format": "gbrp", "requested_matrix": "gbr",
        "requested_range": "pc",
    }
    try:
        _, enc = rgb.run([
            ffmpeg, "-hide_banner", "-v", "error", "-xerror", "-nostdin",
            "-f", "rawvideo", "-pixel_format", "rgb24",
            "-video_size", f"{rgb.WIDTH}x{rgb.HEIGHT}",
            "-framerate", str(rgb.FPS), "-i", str(source),
            "-frames:v", str(rgb.FRAMES), "-an", "-vf", "format=gbrp",
            *options, "-f", codec, "-n", str(encoded),
        ])
        stream, sizes = probe(ffprobe, encoded, encoder)
        dec, metrics, phases = rgb.decode_and_measure(ffmpeg, source, encoded, directory, sizes)
        payload = encoded.stat().st_size
        return {
            **row, "status": "ok", "stream": stream, **metrics,
            "phase_results": phases, "payload_bytes": payload,
            "actual_payload_bps": payload * 8 * rgb.FPS / rgb.FRAMES,
            "encode_wall_ms": round(enc * 1000, 3),
            "decode_wall_ms": round(dec * 1000, 3),
            "historic_jpeg_q75_comparison": rgb.historic_jpeg_q75_comparison(
                metrics["rgb_psnr_db"], payload),
        }
    except rgb.UnsupportedProfile as error:
        return {**row, "status": "unsupported", "error": str(error)[:rgb.OUTPUT_LIMIT]}
    except (rgb.CommandError, ValueError, KeyError, IndexError, OSError, TypeError) as error:
        return {**row, "status": "failed", "error": str(error)[:rgb.OUTPUT_LIMIT]}
    finally:
        encoded.unlink(missing_ok=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", required=True, type=Path)
    parser.add_argument("--encoder", action="append", choices=tuple(ENCODERS))
    parser.add_argument("--qp", action="append", type=int, choices=QPS)
    parser.add_argument("--preset", default="p4", choices=PRESETS)
    args = parser.parse_args()
    if args.output.exists() or not args.output.parent.is_dir():
        parser.error("Output must be a new file in an existing directory")
    ffmpeg, ffprobe = shutil.which("ffmpeg"), shutil.which("ffprobe")
    if not ffmpeg or not ffprobe:
        parser.error("FFmpeg and FFprobe must already be installed")
    encoders = tuple(dict.fromkeys(args.encoder or ENCODERS))
    qps = tuple(dict.fromkeys(args.qp or QPS))
    with tempfile.TemporaryDirectory(prefix="intralink-nvenc-rgb-") as temp:
        directory = Path(temp)
        source = directory / "generated.rgb"
        phases = [rgb.dense_phase(phase) for phase in range(4)]
        if tuple(digest for _, digest in phases) != rgb.PHASE_DIGESTS:
            raise ValueError("Generated RGB differs from the qualified fixture")
        with source.open("xb") as output:
            for n in range(rgb.FRAMES):
                output.write(phases[n % 4][0])
        if source.stat().st_size != rgb.WIDTH * rgb.HEIGHT * rgb.FRAMES * 3:
            raise ValueError("Unexpected generated source extent")
        version, _ = rgb.run([ffmpeg, "-version"])
        report = {
            "scope": "External NVENC encoder; CPU RGB decode/file wall timings; generated only",
            "ffmpeg": version.splitlines()[0], "width": rgb.WIDTH,
            "height": rgb.HEIGHT, "frames": rgb.FRAMES, "fps": rgb.FPS,
            "source_phase_digests": list(rgb.PHASE_DIGESTS),
            "results": [compare(ffmpeg, ffprobe, source, directory, encoder, qp, args.preset)
                        for encoder in encoders for qp in qps],
        }
    rendered = json.dumps(report, indent=2, allow_nan=False) + "\n"
    with args.output.open("x", encoding="utf-8", newline="\n") as output:
        output.write(rendered)
    print(rendered, end="")
    return 0 if all(row["status"] == "ok" for row in report["results"]) else 1


if __name__ == "__main__":
    raise SystemExit(main())
