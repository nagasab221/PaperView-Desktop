"""Builds the Windows download: dist/PaperView-windows-x64.zip, a folder with
the program, PDFium, an installer and the licences — the Windows twin of
scripts/package-linux.sh. The file name has no version so
".../releases/latest/download/PaperView-windows-x64.zip" always points at the
newest release.

Run:  py scripts/package.py   (from the repo root; fetches PDFium if missing
via scripts/fetch-pdfium.sh in Git Bash)
"""

import shutil
import subprocess
import sys
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
NAME = "PaperView-windows-x64"


def main() -> None:
    dll = ROOT / "vendor" / "pdfium" / "pdfium.dll"
    if not dll.exists():
        subprocess.check_call(["sh", "scripts/fetch-pdfium.sh"], cwd=ROOT)

    cargo = shutil.which("cargo") or str(Path.home() / ".cargo" / "bin" / "cargo.exe")
    print("building release…")
    subprocess.check_call([cargo, "build", "--release", "--locked"], cwd=ROOT)
    exe = ROOT / "target" / "release" / "paperview.exe"
    if not exe.exists():
        sys.exit("missing target/release/paperview.exe")

    dist = ROOT / "dist"
    out = dist / NAME
    if dist.exists():
        shutil.rmtree(dist)
    (out / "licenses").mkdir(parents=True)
    shutil.copy2(exe, out / "paperview.exe")
    shutil.copy2(dll, out / "pdfium.dll")
    win = ROOT / "packaging" / "windows"
    for f in ("install.ps1", "install.cmd", "uninstall.ps1", "uninstall.cmd", "README.txt"):
        shutil.copy2(win / f, out / f)

    lic = out / "licenses"
    shutil.copy2(ROOT / "LICENSE", lic / "PaperView.txt")
    shutil.copy2(ROOT / "vendor" / "pdfium" / "LICENSE", lic / "PDFium.txt")
    shutil.copy2(ROOT / "assets" / "fonts" / "OFL.txt", lic / "Noto-fonts-OFL.txt")
    for f in sorted((ROOT / "assets" / "fonts" / "reading").glob("OFL-*.txt")):
        shutil.copy2(f, lic / f"{f.stem.removeprefix('OFL-')}-OFL.txt")

    zip_path = dist / f"{NAME}.zip"
    with zipfile.ZipFile(zip_path, "w", zipfile.ZIP_DEFLATED) as z:
        for p in sorted(out.rglob("*")):
            if p.is_file():
                z.write(p, p.relative_to(dist).as_posix())
    size = zip_path.stat().st_size / 1024 / 1024
    print(f"Built {zip_path.relative_to(ROOT)} ({size:.1f} MB)")


if __name__ == "__main__":
    main()
