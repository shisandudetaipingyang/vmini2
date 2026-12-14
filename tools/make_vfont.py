#!/usr/bin/env python3
"""Pre-bake a TrueType/OpenType font into the KPW4 .vfont format."""

from __future__ import annotations

import argparse
import os
import struct
import sys
from pathlib import Path


HEADER = struct.Struct("<4sHHHHI")
ENTRY = struct.Struct("<IHHHhhI")


def ascii_chars() -> list[str]:
    return [chr(i) for i in range(0x20, 0x7F)]


def gb2312_lite_chars() -> list[str]:
    # Common printable ASCII plus the GB2312 level-1 (first-level) characters.
    chars = ascii_chars()
    for code in range(0xB0A1, 0xF7FF):
        lead, trail = code >> 8, code & 0xFF
        if 0xB0 <= lead <= 0xF7 and 0xA1 <= trail <= 0xFE:
            try:
                chars.append(bytes((lead, trail)).decode("gb2312"))
            except UnicodeDecodeError:
                pass
    return chars


def read_charset(spec: str) -> list[str]:
    if spec == "ascii":
        return ascii_chars()
    if spec == "gb2312-lite":
        return gb2312_lite_chars()
    path = Path(spec)
    data = path.read_text(encoding="utf-8-sig")
    return list(dict.fromkeys(ch for ch in data if ch not in "\r\n"))


def demo_glyph(cp: int) -> tuple[int, int, int, int, int, bytes]:
    if cp == 0x20:
        return 4, 0, 5, 0, 0, b""
    w, h = 8, 12
    pixels = bytearray(w * h)
    for y in range(h):
        for x in range(w):
            if x in (0, w - 1) or y in (0, h - 1) or (x + y + cp) % 7 == 0:
                pixels[y * w + x] = 255
    return w, h, w, 0, h, bytes(pixels)


def render(font_path: str, size: int, codepoints: list[int]):
    try:
        from PIL import ImageFont
    except ImportError:
        raise RuntimeError("Pillow is not installed")

    font = ImageFont.truetype(font_path, size=size)
    ascent, descent = font.getmetrics()
    result = []
    for cp in codepoints:
        ch = chr(cp)
        try:
            bbox = font.getbbox(ch, anchor="ls")
            mask = font.getmask(ch, mode="L")
            advance = int(round(font.getlength(ch)))
        except Exception:
            continue
        if bbox is None:
            continue
        left, top, right, bottom = bbox
        width, height = max(0, right - left), max(0, bottom - top)
        pixels = bytes(mask)
        if width * height != len(pixels):
            # Pillow may expose a stride larger than the visible box.
            raw = bytearray(width * height)
            stride = getattr(mask, "size", (width, height))[0]
            source = bytes(mask)
            for y in range(height):
                raw[y * width:(y + 1) * width] = source[y * stride:y * stride + width]
            pixels = bytes(raw)
        result.append((width, height, max(0, advance), left, -top, pixels))
    return ascent, descent, result


def write_vfont(out_path: str, px_size: int, ascent: int, descent: int, glyphs) -> int:
    glyphs = sorted(glyphs, key=lambda item: item[0])
    blob = bytearray()
    entries = bytearray()
    for cp, width, height, advance, bearing_x, bearing_y, pixels in glyphs:
        offset = len(blob)
        blob.extend(pixels)
        entries.extend(ENTRY.pack(cp, width, height, advance, bearing_x, bearing_y, offset))
    header = HEADER.pack(b"VFNT", 1, px_size, ascent, descent, len(glyphs))
    Path(out_path).write_bytes(header + entries + blob)
    return len(header) + len(entries) + len(blob)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--font", required=False, help="TTF/OTF font path")
    parser.add_argument("--size", type=int, default=28, metavar="PX")
    parser.add_argument("--out", required=True, help="output .vfont path")
    parser.add_argument("--charset", choices=("ascii", "gb2312-lite"), help="built-in charset")
    parser.add_argument("--demo-fallback", action="store_true", help="use built-in ASCII glyphs when Pillow is unavailable")
    parser.add_argument("charset_file", nargs="?", help="UTF-8 charset file, used with --charset file")
    args = parser.parse_args()

    if args.size <= 0 or args.size > 65535:
        parser.error("--size must be between 1 and 65535")
    if args.charset == "file":
        if not args.charset_file:
            parser.error("--charset file requires a positional charset file path")
        charset_spec = args.charset_file
    elif args.charset:
        charset_spec = args.charset
    else:
        charset_spec = "ascii"
    if not args.font and not args.demo_fallback:
        parser.error("--font is required unless --demo-fallback is used")

    codepoints = sorted(set(ord(ch) for ch in read_charset(charset_spec)))
    if args.font:
        try:
            ascent, descent, rendered = render(args.font, args.size, codepoints)
            glyphs = [(cp, *glyph) for cp, glyph in zip(codepoints, rendered)]
        except (ImportError, OSError, RuntimeError) as exc:
            if not args.demo_fallback:
                print(f"error: {exc}", file=sys.stderr)
                return 2
            glyphs = [(cp, *demo_glyph(cp)) for cp in codepoints if cp < 128]
            ascent, descent = args.size, 0
    else:
        glyphs = [(cp, *demo_glyph(cp)) for cp in codepoints if cp < 128]
        ascent, descent = args.size, 0

    size = write_vfont(args.out, args.size, max(0, min(65535, ascent)), max(0, min(65535, descent)), glyphs)
    print(f"glyphs: {len(glyphs)}")
    print(f"file size: {size} bytes")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
