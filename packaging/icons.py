"""Render the shared PNG, macOS icon and Windows icon from Brisa.svg on macOS."""

from pathlib import Path
import struct
import subprocess
import tempfile
import xml.etree.ElementTree as ET

root = Path(__file__).resolve().parents[1]
sizes = (16, 20, 24, 30, 32, 36, 40, 48, 60, 64, 72, 80, 96, 128, 256)
directory = bytearray(struct.pack("<HHH", 0, 1, len(sizes)))
images = bytearray()
with tempfile.TemporaryDirectory() as folder:
    source = root / "icons/Brisa.png"
    frame = Path(folder) / "frame.png"
    subprocess.run(["sips", "-s", "format", "png", root / "Brisa.svg", "--out", source], check=True)
    iconset = Path(folder) / "Brisa.iconset"
    iconset.mkdir()
    for size in (16, 32, 128, 256, 512):
        for scale, suffix in ((1, ""), (2, "@2x")):
            target = iconset / f"icon_{size}x{size}{suffix}.png"
            subprocess.run(["sips", "-Z", str(size * scale), source, "--out", target], check=True)
    subprocess.run(["iconutil", "-c", "icns", iconset, "-o", root / "icons/Brisa.icns"], check=True)
    ET.register_namespace("", "http://www.w3.org/2000/svg")
    svg = ET.parse(root / "Brisa.svg")
    plate = svg.find("{http://www.w3.org/2000/svg}rect")
    svg.getroot().set("viewBox", " ".join(plate.attrib[k] for k in ("x", "y", "width", "height")))
    windows = Path(folder) / "windows.svg"
    svg.write(windows)
    for size in sizes:
        subprocess.run(["sips", "-s", "format", "png", "-Z", str(size), windows, "--out", frame], check=True)
        png = frame.read_bytes()
        offset = 6 + 16 * len(sizes) + len(images)
        edge = size % 256
        directory.extend(struct.pack("<BBBBHHII", edge, edge, 0, 0, 1, 32, len(png), offset))
        images.extend(png)

(root / "icons/Brisa.ico").write_bytes(directory + images)
