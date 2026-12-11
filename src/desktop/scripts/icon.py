#!/usr/bin/env python3
"""The SonoCode app icon as a PNG, zero dependencies: three rounded sound bars (teal, blue,
teal) in a rounded square on a dark gradient, the website's favicon (src/website/static/favicon.svg).

usage: icon.py <size> <out.png> [--full]
  --full   the square fills the image (Linux, Windows); by default it is inset with a
           transparent margin, as macOS icons are drawn
"""
import struct, sys, zlib

# favicon.svg, in its 32-unit box
BG_A, BG_B = (0x1A, 0x21, 0x40), (0x10, 0x13, 0x1C)
BARS = [  # x, y, w, h, colour
    (8.5, 12.0, 3.5, 8.0, (0x5E, 0xE6, 0xC3)),
    (14.25, 7.5, 3.5, 17.0, (0x7C, 0x9C, 0xFF)),
    (20.0, 10.0, 3.5, 12.0, (0x5E, 0xE6, 0xC3)),
]
SQUARE_R = 8.0
BAR_R = 1.75


def inside_rrect(px, py, x, y, w, h, r):
    cx, cy = min(max(px, x + r), x + w - r), min(max(py, y + r), y + h - r)
    return (px - cx) ** 2 + (py - cy) ** 2 <= r * r


def render(size, full):
    ss = 4  # samples per axis
    inset = 0.0 if full else 0.1  # macOS: the square is 80 % of the canvas
    box = size * (1 - 2 * inset)
    off = size * inset
    k = box / 32.0
    rows = []
    for y in range(size):
        row = bytearray()
        for x in range(size):
            r = g = b = a = 0.0
            for sy in range(ss):
                for sx in range(ss):
                    u = (x + (sx + 0.5) / ss - off) / k
                    v = (y + (sy + 0.5) / ss - off) / k
                    if not inside_rrect(u, v, 0, 0, 32, 32, SQUARE_R):
                        continue
                    col = None
                    for bx, by, bw, bh, bc in BARS:
                        if inside_rrect(u, v, bx, by, bw, bh, BAR_R):
                            col = bc
                            break
                    if col is None:
                        t = min(max((u + v) / 64.0, 0.0), 1.0)  # the diagonal gradient
                        col = tuple(BG_A[i] + (BG_B[i] - BG_A[i]) * t for i in range(3))
                    r += col[0]; g += col[1]; b += col[2]; a += 1
            n = ss * ss
            if a:
                row += bytes([int(r / a + 0.5), int(g / a + 0.5), int(b / a + 0.5), int(255 * a / n + 0.5)])
            else:
                row += b"\0\0\0\0"
        rows.append(bytes(row))
    return rows


def png(rows, size, path):
    raw = b"".join(b"\0" + r for r in rows)

    def chunk(t, d):
        c = struct.pack(">I", len(d)) + t + d
        return c + struct.pack(">I", zlib.crc32(t + d) & 0xFFFFFFFF)

    data = (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", struct.pack(">IIBBBBB", size, size, 8, 6, 0, 0, 0))
        + chunk(b"IDAT", zlib.compress(raw, 9))
        + chunk(b"IEND", b"")
    )
    with open(path, "wb") as f:
        f.write(data)


if __name__ == "__main__":
    size, out = int(sys.argv[1]), sys.argv[2]
    png(render(size, "--full" in sys.argv), size, out)
