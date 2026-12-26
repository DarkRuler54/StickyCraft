"""Compile StickyCraft and build its offline Windows x64 installer."""
import argparse
import ctypes
import hashlib
import os
from pathlib import Path
import re
import shutil
import struct
import subprocess
import tempfile
import tomllib

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
VERSION = tomllib.loads((ROOT / "Cargo.toml").read_text(encoding="utf-8-sig"))["package"]["version"]
SETUP = ROOT / "dist" / f"StickyCraft-Setup-{VERSION}-x64.exe"
SCRIPT = HERE / "StickyCraft.iss"
FILES = {
    "StickyCraft.exe": ROOT / "target/release/StickyCraft.exe",
    "Datenschutz.txt": ROOT / "DATENSCHUTZ.md",
    "Lizenz.txt": ROOT / "LICENSE",
    "THIRD_PARTY_NOTICES.txt": ROOT / "THIRD_PARTY_NOTICES.txt",
}


def sha256(path):
    with path.open("rb") as file:
        return hashlib.file_digest(file, "sha256").hexdigest()


def file_version(path):
    api = ctypes.WinDLL("version", use_last_error=True)
    size = api.GetFileVersionInfoSizeW(str(path), None)
    data = ctypes.create_string_buffer(size)
    if not size or not api.GetFileVersionInfoW(str(path), 0, size, data):
        raise ctypes.WinError(ctypes.get_last_error())
    fixed = ctypes.POINTER(ctypes.c_uint32)()
    length = ctypes.c_uint()
    if not api.VerQueryValueW(data, "\\", ctypes.byref(fixed), ctypes.byref(length)):
        raise ValueError(f"{path} lacks VS_FIXEDFILEINFO")
    return f"{fixed[2] >> 16}.{fixed[2] & 65535}.{fixed[3] >> 16}"


def find_dumpbin():
    if exe := shutil.which("dumpbin"):
        return exe
    vswhere = Path(os.environ["ProgramFiles(x86)"]) / "Microsoft Visual Studio/Installer/vswhere.exe"
    paths = subprocess.check_output(
        [vswhere, "-products", "*", "-utf8", "-find", r"VC\Tools\MSVC\*\bin\Hostx64\x64\dumpbin.exe"],
        encoding="utf-8-sig",
    ).splitlines()
    if not paths:
        raise FileNotFoundError("DUMPBIN fehlt. Installieren Sie die MSVC x64-Buildtools.")
    return paths[0]


def check_native(path, dumpbin):
    version = file_version(path)
    if version != VERSION:
        raise ValueError(f"Falsche Version in {path} ({version} statt {VERSION})")
    with path.open("rb") as file:
        file.seek(0x3C)
        file.seek(struct.unpack("<I", file.read(4))[0])
        if file.read(6) != b"PE\0\0\x64\x86":
            raise ValueError(f"Keine Windows-x64-Datei: {path}")
    output = subprocess.check_output([dumpbin, "/nologo", "/dependents", path]).decode("mbcs", errors="replace")
    deps = sorted(set(re.findall(r"^\s+([\w.\-]+\.dll)\s*$", output.lower(), re.M)))
    if not deps:
        raise ValueError(f"Keine Systembibliotheken erkannt: {path}")
    for lib in deps:
        if lib.startswith(("api-ms-", "ext-ms-")):
            continue
        if (re.match(r"^(msvcp\d|vcruntime|concrt|mfc\d|msvcr\d)", lib)
                or not (Path(os.environ["SystemRoot"]) / "System32" / lib).is_file()):
            raise ValueError(f"Zusätzliche Laufzeitdatei erforderlich: {lib}")
    print(f"{path.name} {version} x64 | {', '.join(deps)}", flush=True)


def test_payload(compile_command):
    # This separate compilation never requests elevation, creates shortcuts or
    # registers an installation. The production setup is never executed here.
    with tempfile.TemporaryDirectory(prefix="payload-", dir=HERE) as temp:
        folder = Path(temp)
        env = dict(os.environ, TEMP=temp, TMP=temp)
        subprocess.run([*compile_command, "/DPayloadTest", f"/O{temp}", SCRIPT], env=env, check=True)
        payload = folder / "payload"
        profile = folder / "AppData" / "Local" / "StickyCraft"
        profile.mkdir(parents=True)
        env["LOCALAPPDATA"] = str(profile.parent)
        sentinel = profile / "notizen.dat"
        sentinel.write_bytes(b"synthetic profile marker")
        original = sha256(sentinel)
        for stage in ("Erstinstallation", "Erneute Installation"):
            if payload.exists():
                # Simulate an existing installation with outdated contents.
                for name in FILES:
                    (payload / name).write_bytes(b"old test file")
            subprocess.run([folder / "PayloadTest.exe", "/VERYSILENT", "/NORESTART",
                            "/SUPPRESSMSGBOXES", "/SP-", "/NOICONS"],
                           env=env, timeout=90, check=True)
            if {path.name for path in payload.iterdir()} != FILES.keys():
                raise ValueError("Unerwarteter Inhalt im Testordner.")
            if sha256(sentinel) != original or set(profile.iterdir()) != {sentinel}:
                raise ValueError("Das Testprofil wurde verändert.")
            for name, source in FILES.items():
                digest = sha256(source)
                if digest != sha256(payload / name):
                    raise ValueError(f"Inhalt weicht ab: {name}")
                print(f"{stage} | SHA-256 OK | {name} | {digest}")
            print(f"{stage} | Testprofil unverändert")



def reject_private_paths(path,replacements):
    raw = path.read_bytes().lower()
    for folder,_ in replacements:
        for name in (str(folder),folder.as_posix()):
            for encoding in ("utf-8","utf-16-le"):
                if name.encode(encoding).lower() in raw:
                    raise ValueError(f"Lokaler Pfad in {path.name}. Verteilung abgebrochen.")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--compiler", type=Path, default=Path(os.environ["ProgramFiles"]) / "Inno Setup 7/ISCC.exe")
    parser.add_argument("--test", action="store_true", help="Probeentpackung ohne Installation")
    args = parser.parse_args()
    if not args.compiler.is_file():
        parser.error("Inno Setup 7 fehlt. Geben Sie den Pfad zu ISCC.exe mit --compiler an.")
    # Cargo diagnostics embedded in dependencies can include absolute local paths.
    # Rust's encoded flag format supports user names and folders containing spaces.
    home = Path.home()
    cargo = Path(os.environ.get("CARGO_HOME", home / ".cargo"))
    replacements = [(home,"/user"),(cargo,"/cargo"),(ROOT,"/stickycraft")]
    flags = ["-C", "target-feature=+crt-static"]
    for folder, code in replacements:
        flags.append(f"--remap-path-prefix={folder}={code}")
    env = dict(os.environ, CARGO_ENCODED_RUSTFLAGS="\x1f".join(flags))
    subprocess.run(["cargo","build","--release","--locked"],cwd=ROOT,env=env,check=True)
    for path in FILES.values():
        if not path.stat().st_size:
            raise ValueError(f"Leere Datei: {path}")
        reject_private_paths(path, replacements)
    dumpbin = find_dumpbin()
    check_native(FILES["StickyCraft.exe"], dumpbin)
    command = [args.compiler, "/Q", f"/DProductVersion={VERSION}"]
    if args.test:
        test_payload(command)
    subprocess.run([*command, SCRIPT], check=True)
    check_native(SETUP, dumpbin)
    reject_private_paths(SETUP,replacements)
    print(f"SHA-256 | {SETUP.name} | {sha256(SETUP)}")


if __name__ == "__main__":
    main()
