import json
import re
import subprocess
import sys
from pathlib import Path

sys.stdout.reconfigure(encoding="utf-8")
print("Inter · https://fonts.google.com/specimen/Inter")
print(Path("fonts/OFL.txt").read_text(encoding="utf-8"))
host = subprocess.check_output(["rustc", "-vV"], text=True)
target = next(line.split()[1] for line in host.splitlines() if line.startswith("host: "))
data = json.loads(subprocess.check_output([
    "cargo", "metadata", "--locked", "--format-version", "1",
    "--filter-platform", target,
]))

def license_files(package):
    root = Path(package["manifest_path"]).parent
    for path in sorted(root.iterdir()):
        if path.name.lower().startswith(("license", "licence", "copying", "notice", "copyright")):
            for f in sorted(path.rglob("*")) if path.is_dir() else [path]:
                if f.is_file() and f.suffix not in (".png", ".pdf"):
                    yield f.read_text(errors="replace").strip()

packages = [p for p in data["packages"] if p["source"] is not None]
licenses = {}
for p in packages:
    name, version = p["name"], p["version"]
    source = f"https://crates.io/api/v1/crates/{name}/{version}/download"
    print(f'{name} {version} — {p["license"]}\nSource: {source}')
    texts = list(license_files(p))
    if not texts:
        authors = ", ".join(re.sub(r"\s*<.*?>", "", a) for a in p["authors"])
        print("Attribution:", authors or f"{name} contributors")
        if p["license"] == "MIT":
            print("Copyright ©", authors or f"{name} contributors")
            print("MIT License — see below.")
    for text in texts:
        licenses.setdefault(text, []).append(f"{name} {version}")

print("\nUnmodified MPL-2.0 components: source available from the exact crate URLs above.")
for text, names in licenses.items():
    print("\n\n", ", ".join(names), "\n\n", text, sep="")
