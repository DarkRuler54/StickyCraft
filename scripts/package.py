"""Produce a source-only GitHub archive and SHA-256 checksums in dist/."""
from hashlib import file_digest
from pathlib import Path
import tomllib
import zipfile

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "dist"
VERSION = tomllib.loads((ROOT / "Cargo.toml").read_text(encoding="utf-8-sig"))["package"]["version"]
PREFIX = f"StickyCraft-{VERSION}"
SETUP = OUT / f"StickyCraft-Setup-{VERSION}-x64.exe"
SOURCE = OUT / f"{PREFIX}-Source.zip"
FILES = [
    ".cargo/config.toml", ".gitignore", "Cargo.toml", "Cargo.lock", "build.rs",
    "windows.rc", "LICENSE", "THIRD_PARTY_NOTICES.txt", "README.md", "CREDITS.md",
    "DATENSCHUTZ.md", "TESTBERICHT.md", "CHANGELOG.md", "README.en.md", ".gitattributes",
    "assets/stickycraft.ico", "assets/stickycraft.png", "docs/StickyCraft.png",
    "docs/StickyCraft-Notes.png",
    "installer/StickyCraft.iss", "installer/build.py", "installer/README.md",
    "installer/.gitignore", "scripts/notices.py", "scripts/package.py",
    *(p.relative_to(ROOT).as_posix() for p in sorted((ROOT / "src").glob("*.rs"))),
]


def main():
    if not SETUP.is_file():
        raise FileNotFoundError("Bitte zuerst das Setup bauen.")
    with zipfile.ZipFile(SOURCE, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as archive:
        for name in FILES:
            path = ROOT / name
            if not path.is_file() or path.is_symlink() or not path.resolve().is_relative_to(ROOT):
                raise ValueError(f"Unerwartete Datei {name}")
            data = path.read_bytes()
            for item in (ROOT, Path.home()):
                for private in (str(item), item.as_posix()):
                    if private.encode().lower() in data.lower():
                        raise ValueError(f"Privater Pfad in {name}")
            archive.write(path, f"{PREFIX}/{name}")
    with zipfile.ZipFile(SOURCE) as archive:
        if archive.testzip() or len(archive.namelist()) != len(FILES):
            raise ValueError("Archivprüfung fehlgeschlagen.")
        for name in FILES:
            if archive.read(f"{PREFIX}/{name}") != (ROOT / name).read_bytes():
                raise ValueError(f"Archiv weicht ab bei {name}")
    sums = []
    for path in [SETUP, SOURCE]:
        with path.open("rb") as stream:
            sums.append(f"{file_digest(stream, 'sha256').hexdigest()}  {path.name}\n")
    (OUT / "SHA256SUMS.txt").write_text("".join(sums), encoding="utf-8")
    print(f"{len(FILES)} Quelldateien geprüft.")
    print("".join(sums))


if __name__ == "__main__":
    main()
