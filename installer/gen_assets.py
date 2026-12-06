"""Génère les assets de l'installeur Unslop (clics clavier, icône, bitmaps).

Sortie : installer/assets/. Aucune dépendance externe (stdlib uniquement).
"""

import math
import os
import random
import struct
import zlib

HERE = os.path.dirname(os.path.abspath(__file__))
ASSETS = os.path.join(HERE, "assets")
os.makedirs(ASSETS, exist_ok=True)

SAMPLE_RATE = 22050


# --------------------------------------------------------------------------- #
# Clics de clavier mécanique
# --------------------------------------------------------------------------- #
def write_wav(path, samples):
    peak = max(1e-9, max(abs(s) for s in samples))
    gain = 0.82 / peak
    frames = b"".join(
        struct.pack("<h", int(max(-1.0, min(1.0, s * gain)) * 32767)) for s in samples
    )
    with open(path, "wb") as fh:
        fh.write(b"RIFF")
        fh.write(struct.pack("<I", 36 + len(frames)))
        fh.write(b"WAVEfmt ")
        fh.write(struct.pack("<IHHIIHH", 16, 1, 1, SAMPLE_RATE, SAMPLE_RATE * 2, 2, 16))
        fh.write(b"data")
        fh.write(struct.pack("<I", len(frames)))
        fh.write(frames)


def keyclick(seed):
    rnd = random.Random(seed)
    duration = 0.075
    n = int(SAMPLE_RATE * duration)
    out = [0.0] * n

    click_freq = rnd.uniform(1900.0, 3400.0)
    thock_freq = rnd.uniform(150.0, 260.0)
    click_decay = rnd.uniform(28.0, 46.0)
    thock_decay = rnd.uniform(14.0, 24.0)
    click_amp = rnd.uniform(0.55, 0.85)

    for i in range(n):
        t = i / SAMPLE_RATE
        # Claquement : sinus rapide + bruit blanc très court.
        click = (
            math.sin(2.0 * math.pi * click_freq * t)
            + 0.6 * math.sin(2.0 * math.pi * click_freq * 1.63 * t)
        ) * math.exp(-click_decay * t) * click_amp
        # Bruit de contact, filtré par une décroissance encore plus rapide.
        noise = (rnd.random() * 2.0 - 1.0) * math.exp(-180.0 * t) * 0.45
        # « Thock » grave du switch.
        thock = math.sin(2.0 * math.pi * thock_freq * t) * math.exp(-thock_decay * t) * 0.5
        out[i] = click + noise + thock

    # Fondu de sortie pour éviter tout clic numérique.
    fade = int(SAMPLE_RATE * 0.006)
    for i in range(fade):
        out[n - 1 - i] *= i / fade
    return out


for index in range(1, 6):
    write_wav(os.path.join(ASSETS, f"key{index}.wav"), keyclick(index * 977))

# Variante grave pour la barre d'espace / les gros blocs.
write_wav(os.path.join(ASSETS, "key_thock.wav"), keyclick(424242))


# --------------------------------------------------------------------------- #
# Icône .ico (PNG encapsulés, supportés depuis Windows Vista)
# --------------------------------------------------------------------------- #
def png_bytes(width, height, pixels):
    """pixels : liste de (r, g, b, a) ligne par ligne."""
    raw = b""
    for y in range(height):
        raw += b"\x00"
        for x in range(width):
            r, g, b, a = pixels[y * width + x]
            raw += bytes((r, g, b, a))

    def chunk(tag, data):
        return (
            struct.pack(">I", len(data))
            + tag
            + data
            + struct.pack(">I", zlib.crc32(tag + data) & 0xFFFFFFFF)
        )

    return (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0))
        + chunk(b"IDAT", zlib.compress(raw, 9))
        + chunk(b"IEND", b"")
    )


def lerp(a, b, t):
    return int(round(a + (b - a) * t))


def gradient(t):
    """Cyan électrique -> magenta -> vert néon."""
    t = max(0.0, min(1.0, t))
    if t < 0.56:
        k = t / 0.56
        return lerp(0, 214, k), lerp(226, 60, k), lerp(255, 255, k)
    k = (t - 0.56) / 0.44
    return lerp(214, 72, k), lerp(60, 255, k), lerp(255, 138, k)


def icon_pixels(size):
    """« U » stylisé sur fond noir, avec dégradé."""
    pixels = [(0, 0, 0, 255)] * (size * size)
    margin = max(2, size // 8)
    stroke = max(2, size // 9)
    radius = max(1, size // 10)
    bottom = size - margin

    left = margin
    right = size - margin - stroke
    top = margin

    for y in range(size):
        for x in range(size):
            inside = False
            # Branches verticales.
            if left <= x < left + stroke and top <= y < bottom - radius:
                inside = True
            if right <= x < right + stroke and top <= y < bottom - radius:
                inside = True
            # Barre du bas.
            if left <= x < right + stroke and bottom - radius <= y < bottom:
                if y >= bottom - radius and left + stroke <= x < right:
                    inside = True
            # Arrondi bas (demi-cercle intérieur).
            cx = (left + right + stroke) / 2.0
            cy = bottom - radius
            dist = math.hypot(x + 0.5 - cx, y + 0.5 - cy)
            if bottom - radius <= y < bottom:
                if radius - stroke <= dist <= radius:
                    inside = True
            if inside:
                t = (x / max(1, size - 1) + (1.0 - y / max(1, size - 1))) / 2.0
                r, g, b = gradient(t)
                pixels[y * size + x] = (r, g, b, 255)
    return pixels


def write_ico(path, sizes):
    images = [(s, png_bytes(s, s, icon_pixels(s))) for s in sizes]
    header = struct.pack("<HHH", 0, 1, len(images))
    offset = 6 + 16 * len(images)
    entries = b""
    payload = b""
    for size, data in images:
        entries += struct.pack(
            "<BBBBHHII",
            0 if size >= 256 else size,
            0 if size >= 256 else size,
            0,
            0,
            1,
            32,
            len(data),
            offset,
        )
        offset += len(data)
        payload += data
    with open(path, "wb") as fh:
        fh.write(header + entries + payload)


write_ico(os.path.join(ASSETS, "unslop.ico"), [256, 64, 48, 32, 16])


# --------------------------------------------------------------------------- #
# Bitmaps de l'assistant (24 bits, fond noir, accents dégradé)
# --------------------------------------------------------------------------- #
def write_bmp(path, width, height, pixel_fn):
    row_pad = (4 - (width * 3) % 4) % 4
    rows = []
    for y in range(height):
        row = bytearray()
        for x in range(width):
            r, g, b = pixel_fn(x, y)
            row += bytes((b, g, r))  # BMP = BGR
        row += b"\x00" * row_pad
        rows.append(bytes(row))
    data = b"".join(reversed(rows))

    file_size = 14 + 40 + len(data)
    header = b"BM" + struct.pack("<IHHI", file_size, 0, 0, 54)
    info = struct.pack("<IiiHHIIiiII", 40, width, height, 1, 24, 0, len(data), 2835, 2835, 0, 0)
    with open(path, "wb") as fh:
        fh.write(header + info + data)


def large_pixels(x, y):
    """164 x 314 : noir profond, filet dégradé, marques discrètes."""
    r, g, b = 6, 8, 12
    t = y / 313.0
    gr, gg, gb = gradient(t)
    if 40 <= x <= 43:
        r, g, b = gr // 3, gg // 3, gb // 3
    if (y % 46) == 0 and 16 <= x <= 148:
        r, g, b = 18, 22, 28
    if 118 <= y <= 246 and 62 <= x <= 102:
        # petit bloc « terminal » très sombre
        if 122 <= y <= 242 and 66 <= x <= 98:
            r, g, b = 10, 13, 18
    return r, g, b


def small_pixels(x, y):
    size = 58
    cx, cy = (size - 1) / 2.0, (size - 1) / 2.0
    dist = math.hypot(x - cx, y - cy)
    if dist <= 27:
        t = (x / (size - 1) + y / (size - 1)) / 2.0
        gr, gg, gb = gradient(t)
        if dist >= 22:
            return gr, gg, gb
        return 6, 9, 14
    return 6, 8, 12


write_bmp(os.path.join(ASSETS, "wizard-large.bmp"), 164, 314, large_pixels)
write_bmp(os.path.join(ASSETS, "wizard-small.bmp"), 58, 58, small_pixels)

print("assets générés dans", ASSETS)
for name in sorted(os.listdir(ASSETS)):
    print(" -", name, os.path.getsize(os.path.join(ASSETS, name)), "octets")
