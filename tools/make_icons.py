"""بيولّد ملفات icon.ico من لوجو البرنامج الأصلي (icon-512.png).

المقاسات الكبيرة (32 وطالع) = اللوجو كامل زي ما هو، مع اسم «بسيط».
المقاسات الصغيرة (16/24) = نفس اللوجو مقصوص على الميزان، عشان الميزان
يبان واضح بالبكسل المتاح (على 16 و24 الاسم مش مقروء أصلًا).

مفيش أي رسم جديد ولا شكل تاني — كل الإطارات ناتجة من تحجيم صورة اللوجو الأصلية.

الإطارات بتتكتب بصيغة BMP زي الملفات القديمة (أوسع توافق على ويندوز).

الاستخدام:  python3 tools/make_icons.py
"""
import os
import struct
import sys

from PIL import Image

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SOURCE = os.path.join(ROOT, 'src-tauri', 'icons', 'icon-512.png')
TARGETS = [
    os.path.join(ROOT, 'src-tauri', 'icons', 'icon.ico'),
    os.path.join(ROOT, 'installer', 'icons', 'icon.ico'),
    os.path.join(ROOT, 'uninstaller', 'icons', 'icon.ico'),
]
SMALL = (16, 24)
LARGE = (32, 48, 64, 128, 256)


def content_bbox(img):
    w, h = img.size
    px = img.load()
    x0, y0, x1, y1 = w, h, -1, -1
    for y in range(h):
        for x in range(w):
            r, g, b, a = px[x, y]
            if a > 20 and (r < 240 or g < 240 or b < 240):
                x0 = min(x0, x)
                x1 = max(x1, x)
                y0 = min(y0, y)
                y1 = max(y1, y)
    return x0, y0, x1, y1


def row_runs(img):
    w, h = img.size
    px = img.load()
    runs, start = [], None
    for y in range(h):
        has = False
        for x in range(w):
            r, g, b, a = px[x, y]
            if a > 20 and (r < 240 or g < 240 or b < 240):
                has = True
                break
        if has and start is None:
            start = y
        elif not has and start is not None:
            runs.append((start, y - 1))
            start = None
    if start is not None:
        runs.append((start, h - 1))
    return runs


def scale_square(src):
    """مربع فيه الميزان لوحده (أول شريحة محتوى في اللوجو) مع هامش بسيط."""
    runs = row_runs(src)
    top, bottom = runs[0]
    w = src.size[0]
    x0, _, x1, _ = content_bbox(src.crop((0, top, w, bottom + 1)))
    band = src.crop((x0, top, x1 + 1, bottom + 1))
    side = max(band.size)
    pad = int(round(side * 0.06))
    out = Image.new('RGBA', (side + 2 * pad, side + 2 * pad), (0, 0, 0, 0))
    out.paste(band, ((out.size[0] - band.size[0]) // 2, (out.size[1] - band.size[1]) // 2))
    return out


def bmp_frame(img):
    """إطار ICO بصيغة BMP: رأس 40 بايت + بكسل BGRA من تحت لفوق + قناع شفافية."""
    img = img.convert('RGBA')
    w, h = img.size
    px = img.load()
    xor = bytearray()
    for y in range(h - 1, -1, -1):
        for x in range(w):
            r, g, b, a = px[x, y]
            xor += bytes((b, g, r, a))
    mask_row = ((w + 31) // 32) * 4
    and_mask = bytearray()
    for y in range(h - 1, -1, -1):
        row = bytearray(mask_row)
        for x in range(w):
            if px[x, y][3] == 0:
                row[x // 8] |= 0x80 >> (x % 8)
        and_mask += row
    header = struct.pack('<IiiHHIIiiII', 40, w, h * 2, 1, 32, 0, len(xor) + len(and_mask), 0, 0, 0, 0)
    return bytes(header) + bytes(xor) + bytes(and_mask)


def write_ico(path, frames):
    sizes = sorted(frames)
    images = [bmp_frame(frames[n]) for n in sizes]
    header = struct.pack('<HHH', 0, 1, len(sizes))
    offset = len(header) + 16 * len(sizes)
    entries = b''
    for n, data in zip(sizes, images):
        entries += struct.pack('<BBBBHHII', n % 256, n % 256, 0, 0, 1, 32, len(data), offset)
        offset += len(data)
    with open(path, 'wb') as fh:
        fh.write(header + entries + b''.join(images))


def main():
    src = Image.open(SOURCE).convert('RGBA')
    crop = scale_square(src)
    frames = {}
    for n in SMALL:
        frames[n] = crop.resize((n, n), Image.LANCZOS)
    for n in LARGE:
        frames[n] = src.resize((n, n), Image.LANCZOS)

    sizes = sorted(frames)
    for target in TARGETS:
        write_ico(target, frames)
        print('wrote', os.path.relpath(target, ROOT))

    ok = True
    for target in TARGETS:
        ico = Image.open(target)
        got = sorted(s[0] for s in ico.info.get('sizes', []))
        if got != sizes:
            print('  ! sizes mismatch in', target, got)
            ok = False
            continue
        for n in sizes:
            im = Image.open(target)
            im.size = (n, n)
            im.load()
            same = im.convert('RGBA').tobytes() == frames[n].tobytes()
            print('  %-11s %dx%d %s' % (os.path.basename(os.path.dirname(target)), n, n,
                                        'ok' if same else 'DIFFERENT'))
            ok = ok and same
    return 0 if ok else 1


if __name__ == '__main__':
    sys.exit(main())
