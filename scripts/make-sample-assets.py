"""Regenerate original sample artwork and the bundled clip using Python and ffmpeg."""
import json
from pathlib import Path
import struct
import subprocess
import zlib

ROOT = Path(__file__).resolve().parent.parent
ASSETS = ROOT / "samples" / "gallery" / "assets"


def png(path, width, height, pixel):
    path.parent.mkdir(parents=True, exist_ok=True)
    raw = bytearray()
    for y in range(height):
        raw.append(0)
        for x in range(width):
            raw.extend(pixel(x / width, y / height))

    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))

    header = struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0)
    path.write_bytes(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header) + chunk(b"IDAT", zlib.compress(raw)) + chunk(b"IEND", b""))


def cover(app):
    themes = {
        "gallery": ((31, 24, 59), (216, 191, 248)),
        "fallingBlocks": ((18, 32, 52), (98, 232, 214)),
    }
    background, accent = themes[app]

    def pixel(x, y):
        square = lambda l, t, r, b: l < x < r and t < y < b
        if app == "fallingBlocks":
            paint = square(0.31, 0.31, 0.48, 0.68) or square(0.52, 0.51, 0.69, 0.68)
        else:
            paint = sum(square(l, t, r, b) for l, t, r, b in [
                (0.26, 0.26, 0.47, 0.47), (0.53, 0.26, 0.74, 0.47),
                (0.26, 0.53, 0.47, 0.74), (0.53, 0.53, 0.74, 0.74),
            ]) > 0
        if paint:
            return accent
        return tuple(min(255, int(value + 23 * x + 9 * (1 - y))) for value in background)

    return pixel


def main():
    for app in ("gallery", "fallingBlocks"):
        sample = ROOT / "samples" / ("gallery" if app == "gallery" else "falling-blocks")
        png(sample / "android/app" / "src/main/res/drawable/app_icon.png", 192, 192, cover(app))
        catalog = sample / "ios/Assets.xcassets"
        icon = catalog / "AppIcon.appiconset"
        png(icon / "icon.png", 1024, 1024, cover(app))
        (catalog / "Contents.json").write_text(json.dumps({"info": {"author": "xcode", "version": 1}}) + "\n")
        (icon / "Contents.json").write_text(json.dumps({
            "images": [{"filename": "icon.png", "idiom": "universal", "platform": "ios", "size": "1024x1024"}],
            "info": {"author": "xcode", "version": 1},
        }) + "\n")

    png(ASSETS / "gallery_mark.png", 640, 360, cover("gallery"))
    video = ASSETS / "video"
    video.mkdir(parents=True, exist_ok=True)
    subprocess.run([
        "ffmpeg", "-y", "-loglevel", "error", "-f", "lavfi", "-i",
        "nullsrc=s=640x360:r=24,format=gbrp,geq="
        "r='40+25*sin(X/43+T)':g='72+40*sin((X+Y)/48+T)':b='109+58*sin(hypot(X-320,Y-180)/29-T*2)'",
        "-f", "lavfi", "-i", "sine=frequency=220:sample_rate=44100",
        "-af", "volume=0.16,afade=t=in:d=1,afade=t=out:st=7:d=1",
        "-t", "8", "-c:v", "libx264", "-crf", "21", "-pix_fmt", "yuv420p",
        "-c:a", "aac", "-movflags", "+faststart", str(video / "orbit_lines.mp4"),
    ], check=True)
    subprocess.run([
        "ffmpeg", "-y", "-loglevel", "error", "-ss", "1", "-i", str(video / "orbit_lines.mp4"),
        "-frames:v", "1", str(ASSETS / "orbit_poster.png"),
    ], check=True)


if __name__ == "__main__":
    main()
