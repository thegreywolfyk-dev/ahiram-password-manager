"""Generate simple Strongbox PNG/ICO icons without third-party libraries."""
from __future__ import annotations

import os
import struct
import zlib

ROOT = os.path.join(os.path.dirname(__file__), "..", "src-tauri", "icons")


def png_rgba(width: int, height: int, pixels: bytes) -> bytes:
    def chunk(tag: bytes, data: bytes) -> bytes:
        return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag + data) & 0xFFFFFFFF)

    raw = b""
    stride = width * 4
    for y in range(height):
        raw += b"\x00" + pixels[y * stride : (y + 1) * stride]
    ihdr = struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", ihdr) + chunk(b"IDAT", zlib.compress(raw, 9)) + chunk(b"IEND", b"")


def draw_icon(size: int) -> bytes:
    pixels = bytearray(size * size * 4)
    cx = cy = (size - 1) / 2
    radius = size * 0.46

    def set_px(x: int, y: int, r: int, g: int, b: int, a: int = 255) -> None:
        i = (y * size + x) * 4
        pixels[i : i + 4] = bytes((r, g, b, a))

    for y in range(size):
        for x in range(size):
            dx = x - cx
            dy = y - cy
            if dx * dx + dy * dy <= radius * radius:
                set_px(x, y, 15, 76, 129)
            else:
                set_px(x, y, 0, 0, 0, 0)

    # Lock body
    body_l = int(size * 0.30)
    body_r = int(size * 0.70)
    body_t = int(size * 0.46)
    body_b = int(size * 0.78)
    for y in range(body_t, body_b):
        for x in range(body_l, body_r):
            set_px(x, y, 236, 244, 252)

    # Shackle
    shackle_cx = cx
    shackle_cy = size * 0.40
    outer = size * 0.16
    inner = size * 0.09
    for y in range(int(size * 0.20), int(size * 0.50)):
        for x in range(int(size * 0.28), int(size * 0.72)):
            dx = x - shackle_cx
            dy = y - shackle_cy
            d2 = dx * dx + dy * dy
            if inner * inner <= d2 <= outer * outer and y <= shackle_cy + size * 0.04:
                set_px(x, y, 236, 244, 252)

    # Keyhole
    hole_cx = int(cx)
    hole_cy = int(size * 0.58)
    hole_r = max(1, int(size * 0.045))
    for y in range(hole_cy - hole_r, hole_cy + hole_r + 1):
        for x in range(hole_cx - hole_r, hole_cx + hole_r + 1):
            if (x - hole_cx) ** 2 + (y - hole_cy) ** 2 <= hole_r * hole_r:
                set_px(x, y, 15, 76, 129)
    stem_w = max(1, int(size * 0.03))
    for y in range(hole_cy, int(size * 0.70)):
        for x in range(hole_cx - stem_w, hole_cx + stem_w + 1):
            set_px(x, y, 15, 76, 129)

    return png_rgba(size, size, bytes(pixels))


def write_ico(path: str, png_by_size: dict[int, bytes]) -> None:
    sizes = sorted(png_by_size)
    count = len(sizes)
    offset = 6 + 16 * count
    entries = b""
    blobs = b""
    for size in sizes:
        data = png_by_size[size]
        w = 0 if size >= 256 else size
        h = 0 if size >= 256 else size
        entries += struct.pack("<BBBBHHII", w, h, 0, 0, 1, 32, len(data), offset)
        blobs += data
        offset += len(data)
    with open(path, "wb") as f:
        f.write(struct.pack("<HHH", 0, 1, count) + entries + blobs)


def main() -> None:
    os.makedirs(ROOT, exist_ok=True)
    pngs = {}
    for size, name in [(32, "32x32.png"), (128, "128x128.png"), (256, "128x128@2x.png"), (256, "icon.png")]:
        data = draw_icon(size)
        pngs[size] = data
        with open(os.path.join(ROOT, name), "wb") as f:
            f.write(data)
    ico_pngs = {s: draw_icon(s) for s in (16, 32, 48, 64, 128, 256)}
    write_ico(os.path.join(ROOT, "icon.ico"), ico_pngs)
    print("icons written to", os.path.abspath(ROOT))


if __name__ == "__main__":
    main()
