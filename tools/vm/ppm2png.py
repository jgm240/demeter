#!/usr/bin/env python3
"""Convert a binary PPM (QEMU `screendump`) to PNG. Usage: ppm2png.py in.ppm out.png"""
import struct
import sys
import zlib


def ppm_to_png(data):
    parts, i = [], 0
    while len(parts) < 4:  # magic, width, height, maxval (comments are not expected from QEMU)
        while data[i:i + 1].isspace():
            i += 1
        j = i
        while not data[j:j + 1].isspace():
            j += 1
        parts.append(data[i:j])
        i = j
    i += 1  # single whitespace after maxval
    if parts[0] != b"P6" or parts[3] != b"255":
        raise ValueError("not an 8-bit binary PPM")
    w, h = int(parts[1]), int(parts[2])
    pix = data[i:i + w * h * 3]
    if len(pix) != w * h * 3:
        raise ValueError("truncated PPM")
    raw = b"".join(b"\0" + pix[y * w * 3:(y + 1) * w * 3] for y in range(h))
    def chunk(k, b):
        return struct.pack(">I", len(b)) + k + b + struct.pack(">I", zlib.crc32(k + b))
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(raw, 6)) + chunk(b"IEND", b""))


if __name__ == "__main__":
    with open(sys.argv[1], "rb") as f, open(sys.argv[2], "wb") as g:
        g.write(ppm_to_png(f.read()))
