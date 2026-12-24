"""Regenerate the Windows executable and installer icon on macOS."""

from pathlib import Path
import struct
import subprocess
import tempfile

root = Path(__file__).resolve().parents[1]
sizes = (16, 20, 24, 32, 40, 48, 64, 96, 128, 256)
directory = bytearray(struct.pack("<HHH", 0, 1, len(sizes)))
images = bytearray()
with tempfile.TemporaryDirectory() as folder:
    source = Path(folder) / "source.png"
    frame = Path(folder) / "frame.png"
    subprocess.run(["sips", "-s", "format", "png", root / "Brisa.svg", "--out", source], check=True)
    for size in sizes:
        subprocess.run(["sips", "-Z", str(size), source, "--out", frame], check=True)
        png = frame.read_bytes()
        offset = 6 + 16 * len(sizes) + len(images)
        edge = size % 256
        directory.extend(struct.pack("<BBBBHHII", edge, edge, 0, 0, 1, 32, len(png), offset))
        images.extend(png)

(root / "icons/Brisa.ico").write_bytes(directory + images)
