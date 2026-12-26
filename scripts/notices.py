"""Rebuild THIRD_PARTY_NOTICES.txt with Python 3.10+ and local Cargo sources.

Run after cargo build --locked. Uses the Rust toolchain's rust-docs component.
The output includes build dependencies and the Rust library's own notices.
"""

import html
import json
from pathlib import Path
import re
import struct
import subprocess


ROOT = Path(__file__).resolve().parents[1]
TARGET = "x86_64-pc-windows-msvc"


def command(*args):
    return subprocess.check_output(args, cwd=ROOT, encoding="utf-8").strip()


def dependencies():
    # Metadata alone can also contain packages behind disabled features.
    flags = ["--locked", "--offline"]
    tree = command("cargo", "tree", *flags, "--target", TARGET, "--edges",
                   "normal,build", "--prefix", "none", "--format", "{p}")
    keys = {tuple(row.split()[:2]) for row in tree.splitlines()}
    meta = json.loads(command("cargo", "metadata", *flags, "--format-version",
                              "1", "--filter-platform", TARGET))
    packages = [p for p in meta["packages"] if (p["name"], "v" + p["version"]) in keys]
    if len(packages) != len(keys):
        raise ValueError("Check Cargo dependency names and sources")
    return sorted((p for p in packages if p["id"] != meta["resolve"]["root"]),
                  key=lambda p: (p["name"], p["version"]))


def font_attribution(font):
    # Read English Windows copyright and trademark records from the actual TTF.
    data = font.read_bytes()
    tables = struct.unpack_from(">H", data, 4)[0]
    records = struct.iter_unpack(">4sIII", data[12:12 + 16 * tables])
    start = next(pos for tag, _, pos, _ in records if tag == b"name")
    _, count, offset = struct.unpack_from(">HHH", data, start)
    for i in range(count):
        platform, _, lang, key, size, pos = struct.unpack_from(">6H", data, start + 6 + i * 12)
        if platform == 3 and lang == 0x409 and key in (0, 7):
            begin = start + offset + pos
            yield data[begin:begin + size].decode("utf-16-be")


def read(path):
    return path.read_text(encoding="utf-8-sig").strip()


def main():
    packages = dependencies()
    roots = {p["name"]: Path(p["manifest_path"]).parent for p in packages}
    rust = Path(command("rustc", "--print", "sysroot")) / "share/doc/rust"
    texts = {}

    def reference(contents):
        body = contents.strip()
        if not body:
            raise ValueError("Empty notice")
        return "[%03d]" % texts.setdefault(body, len(texts) + 1)

    out = [
        "StickyCraft · Hinweise zu Drittsoftware",
        "=" * 70,
        "Diese Übersicht enthält die Bibliotheken und Build-Abhängigkeiten für",
        f"{TARGET} sowie die Hinweise der Rust-Standardbibliothek.",
        "Die Nummern in eckigen Klammern verweisen auf die unveränderten Texte",
        "im Anhang. Bei mehreren Lizenzoptionen ohne eigenen Lizenztext im Paket",
        "gilt für diese Verteilung die jeweils unten angegebene Lizenz.",
        "",
        f"1. Cargo-Pakete ({len(packages)})",
        "-" * 70,
    ]
    for pkg in packages:
        name, version = pkg["name"], pkg["version"]
        path = Path(pkg["manifest_path"]).parent
        out.extend(["", f"{name} {version} · {pkg['license']}",
                    f"https://crates.io/crates/{name}/{version}"])
        if pkg["authors"]:
            out.append(", ".join(pkg["authors"]))
        files = [p for p in sorted(path.iterdir()) if p.is_file() and
                 re.match(r"(UN)?LICEN[CS]E|NOTICES?|COPYING|COPYRIGHT", p.name, re.I)]
        if name == "tracing-core":
            files.append(path / "src/spin/LICENSE")
        for file in files:
            out.append(f"{file.relative_to(path).as_posix()} {reference(read(file))}")
        if not files:
            if "Apache-2.0" in pkg["license"]:
                out.append("Apache-2.0 " + reference(read(rust / "licenses/Apache-2.0.txt")))
            elif pkg["license"] == "BSL-1.0":
                out.append("BSL-1.0 " + reference(read(roots["error-code"] / "LICENSE")))
            else:
                raise ValueError(f"Missing license file for {name} {version}")
        if name == "khronos_api":
            for xml in ["egl.xml", "wgl.xml"]:
                registry = read(next(path.rglob(xml)))
                comment = re.search(r"(?:<!--|<comment>)\s*(Copyright.*?)\s*(?:-->|</comment>)",
                                    registry, re.DOTALL)
                out.append(f"{xml} {reference(comment[1])}")
        if name == "epaint_default_fonts":
            for font, notice in [("NotoEmoji-Regular", "OFL.txt"),
                                 ("Ubuntu-Light", "UFL.txt"),
                                 ("Hack-Regular", "Hack-Regular.txt"),
                                 ("emoji-icon-font", "emoji-icon-font-mit-license.txt")]:
                out.append(f"{font} · {notice} {reference(read(path / 'fonts' / notice))}")
                out.extend(font_attribution(path / "fonts" / (font + ".ttf")))

    out.extend(["", "2. Rust-Standardbibliothek", "-" * 70, command("rustc", "--version")])
    for license_id in ["Apache-2.0", "MIT", "BSD-2-Clause", "Unicode-3.0", "LLVM-exception"]:
        out.append(f"{license_id} {reference(read(rust / 'licenses' / (license_id + '.txt')))}")
    # Render the installed library notices as text. Deduplicate identical license
    # blocks across crates and packages, preserving whitespace within each block.
    source = read(rust / "COPYRIGHT-library.html").split("<body>", 1)[1]
    source = re.sub(r"<pre>(.*?)</pre>", lambda m: " " + reference(html.unescape(m[1])),
                    source, flags=re.DOTALL)
    plain = html.unescape(re.sub(r"<[^>]*>", "", source))
    out.extend(line.strip() for line in plain.splitlines() if line.strip())

    out.extend(["", "3. Lizenztexte und Hinweise", "-" * 70])
    for body, number in texts.items():
        out.extend(["", f"[{number:03d}] " + "=" * 64, body])
    path = ROOT / "THIRD_PARTY_NOTICES.txt"
    path.write_text("\n".join(out) + "\n", encoding="utf-8", newline="\n")
    print(f"{path.name}: {len(packages)} Cargo packages, {len(texts)} distinct notices")


if __name__ == "__main__":
    main()
