"""Draws src-tauri/icons/icon.ico with the standard library only."""

import struct
import zlib
from pathlib import Path

BACKGROUND = (91, 76, 219)
BOLT_COLOUR = (255, 209, 59)
BOLT = (
    (0.58, 0.10),
    (0.24, 0.57),
    (0.46, 0.57),
    (0.40, 0.90),
    (0.76, 0.41),
    (0.53, 0.41),
)
SIZES = (16, 32, 48, 256)


def inside_bolt(x: float, y: float) -> bool:
    """Even-odd rule: a ray to the right crosses the outline an odd number of times."""
    inside = False
    for (x1, y1), (x2, y2) in zip(BOLT, BOLT[1:] + BOLT[:1]):
        if (y1 > y) != (y2 > y) and x < x1 + (y - y1) * (x2 - x1) / (y2 - y1):
            inside = not inside
    return inside


def pixel(x: float, y: float) -> tuple[int, int, int, int]:
    """Colour at a point of the unit square: a rounded tile with a bolt."""
    radius = 0.22
    dx = max(radius - x, x - (1 - radius), 0)
    dy = max(radius - y, y - (1 - radius), 0)
    if dx * dx + dy * dy > radius * radius:
        return (0, 0, 0, 0)
    if inside_bolt(x, y):
        return (*BOLT_COLOUR, 255)
    return (*BACKGROUND, 255)


def png(size: int) -> bytes:
    samples = 4  # per axis, for smooth edges
    rows = bytearray()
    for row in range(size):
        rows.append(0)  # no filter
        for column in range(size):
            colours = [
                pixel(
                    (column + (i + 0.5) / samples) / size,
                    (row + (j + 0.5) / samples) / size,
                )
                for i in range(samples)
                for j in range(samples)
            ]
            alpha = sum(c[3] for c in colours)
            for channel in range(3):
                weighted = sum(c[channel] * c[3] for c in colours)
                rows.append(round(weighted / alpha) if alpha else 0)
            rows.append(round(alpha / len(colours)))

    def chunk(kind: bytes, data: bytes) -> bytes:
        body = kind + data
        return struct.pack(">I", len(data)) + body + struct.pack(">I", zlib.crc32(body))

    header = struct.pack(">IIBBBBB", size, size, 8, 6, 0, 0, 0)
    return (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", header)
        + chunk(b"IDAT", zlib.compress(bytes(rows), 9))
        + chunk(b"IEND", b"")
    )


def ico() -> bytes:
    images = [png(size) for size in SIZES]
    offset = 6 + 16 * len(images)
    directory = struct.pack("<HHH", 0, 1, len(images))
    for size, image in zip(SIZES, images):
        directory += struct.pack(
            "<BBBBHHII", size % 256, size % 256, 0, 0, 1, 32, len(image), offset
        )
        offset += len(image)
    return directory + b"".join(images)


if __name__ == "__main__":
    target = Path(__file__).resolve().parent.parent / "src-tauri" / "icons" / "icon.ico"
    target.parent.mkdir(parents=True, exist_ok=True)
    target.write_bytes(ico())
    print(f"wrote {target}")
