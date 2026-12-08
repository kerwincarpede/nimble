"""Build every app icon from app-icon.svg and app-icon-small.svg. Needs rsvg-convert, and macOS for iconutil."""

import struct
import subprocess
import tempfile
from pathlib import Path

SOURCE = Path(__file__).resolve().parent
ICONS = SOURCE.parent
APP = ICONS.parents[1]
DOCS = APP.parent / "nimble-docs"

# Small sizes have their own drawings, with edges on whole pixels:
# tile inset, tile radius, main window, second window, stray tile, window radius, stray offset.
DESKTOP = {
    16: (0, 3.5, (3, 3, 4, 10), (8, 9, 5, 4), (8, 3, 5, 5), 1, 0.5),
    24: (0, 5.25, (5, 5, 6, 14), (12, 13, 7, 6), (12, 5, 7, 7), 1.5, 0.75),
    32: (0, 7, (7, 7, 8, 18), (17, 17, 8, 8), (17, 7, 8, 8), 2, 1),
    48: (1, 10, (10, 10, 13, 28), (25, 25, 13, 13), (25, 10, 13, 13), 3.5, 1.75),
}
MACOS = {
    64: (6.25, 11.6, (16, 16, 14, 32), (34, 34, 14, 14), (34, 16, 14, 14), 4, 2),
}


def fitted(size, drawings):
    inset, radius, main, side, stray, corner, offset = drawings[size]
    tile = size - 2 * inset

    def rect(box, fill, extra=""):
        x, y, width, height = box
        return f'<rect x="{x}" y="{y}" width="{width}" height="{height}" rx="{corner}" fill="{fill}" {extra}/>'

    x, y, width, height = stray
    tilt = f'transform="translate({offset} {-offset}) rotate(-13 {x + width / 2} {y + height / 2})"'
    return f"""<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {size} {size}">
<linearGradient id="tile" x2="0.6" y2="1"><stop stop-color="#2b2d30"/><stop offset="1" stop-color="#0a0b0c"/></linearGradient>
<rect x="{inset}" y="{inset}" width="{tile}" height="{tile}" rx="{radius}" fill="url(#tile)"/>
{rect(main, "#ffffff")}{rect(side, "#7c7f84")}{rect(stray, "#8297ff", tilt)}</svg>"""


def macos_tile(svg):
    """Shrink the tile to the 824 px that macOS app icons use in a 1024 px canvas."""
    start = svg.index("</defs>") + len("</defs>")
    scale = 824 / 976
    inset = 512 * (1 - scale)
    return f'{svg[:start]}<g transform="translate({inset} {inset}) scale({scale})">{svg[start:].replace("</svg>", "</g></svg>")}'


def png(svg, size):
    command = ["rsvg-convert", "-w", str(size), "-h", str(size)]
    return subprocess.run(command, input=svg.encode(), stdout=subprocess.PIPE, check=True).stdout


def ico(images):
    offset = 6 + 16 * len(images)
    header, body = struct.pack("<HHH", 0, 1, len(images)), b""
    for size, data in images:
        header += struct.pack("<BBBBHHII", size % 256, size % 256, 0, 0, 1, 32, len(data), offset + len(body))
        body += data
    return header + body


def main():
    full = (SOURCE / "app-icon.svg").read_text()
    small = (SOURCE / "app-icon-small.svg").read_text()

    def desktop(size):
        if size <= 48:
            return png(fitted(min(s for s in DESKTOP if s >= size), DESKTOP), size)
        return png(small if size < 100 else full, size)

    def macos(size):
        return png(fitted(size, MACOS) if size in MACOS else macos_tile(full), size)

    for name, size in {"32x32": 32, "128x128": 128, "128x128@2x": 256, "icon": 512, "StoreLogo": 50}.items():
        (ICONS / f"{name}.png").write_bytes(desktop(size))
    for size in (30, 44, 71, 89, 107, 142, 150, 284, 310):
        (ICONS / f"Square{size}x{size}Logo.png").write_bytes(desktop(size))

    # Tauri uses the first image as the window and tray icon.
    (ICONS / "icon.ico").write_bytes(ico([(size, desktop(size)) for size in (32, 16, 24, 48, 64, 256)]))

    with tempfile.TemporaryDirectory() as folder:
        iconset = Path(folder) / "icon.iconset"
        iconset.mkdir()
        # macOS 26 and later put 16 and 32 px images on a grey plate, so leave them out and let macOS scale down.
        for name, size in {"32x32@2x": 64, "128x128": 128, "128x128@2x": 256, "256x256": 256, "256x256@2x": 512, "512x512": 512, "512x512@2x": 1024}.items():
            (iconset / f"icon_{name}.png").write_bytes(macos(size))
        subprocess.run(["iconutil", "-c", "icns", iconset, "-o", ICONS / "icon.icns"], check=True)

    (APP / "public/icon.png").write_bytes(desktop(32))
    for copy in (DOCS / "src/assets/logo.svg", DOCS / "public/favicon.svg"):
        copy.write_text(full)


if __name__ == "__main__":
    main()
