"""Inspect a local PS3 disc without writing game files to disk."""
import argparse
import hashlib
import json
from pathlib import Path
import shutil
import struct
import subprocess
import sys
from types import SimpleNamespace

ROOT = Path(__file__).resolve().parents[1]
SFO = "PS3_GAME/PARAM.SFO"
BOOT = "PS3_GAME/USRDIR/EBOOT.BIN"
GEN = "PS3_GAME/USRDIR/gen/"


def parse_sfo(data):
    magic, _, keys, values, count = struct.unpack_from("<4s4I", data)
    if magic != b"\0PSF" or not 20 + count * 16 <= keys <= values <= len(data):
        raise ValueError("Invalid PARAM.SFO header")
    result = {}
    for i in range(count):
        key, fmt, size, capacity, offset = struct.unpack_from("<HHIII", data, 20 + i*16)
        end = data.index(b"\0", keys + key, values)
        name = data[keys + key:end].decode("ascii")
        start = values + offset
        if size > capacity or start + size > len(data):
            raise ValueError("Invalid SFO value size")
        if fmt == 0x0204 and name in {"TITLE", "TITLE_ID", "APP_VER", "VERSION", "PS3_SYSTEM_VER"}:
            result[name] = data[start:start + size].rstrip(b"\0").decode()
    return result


def parse_self(executable):
    """Delegate SELF parsing to the Rust reader, preserving the inventory schema."""
    result = subprocess.run(
        ["cargo", "run", "--locked", "--quiet", "-p", "inspect-eboot"],
        cwd=ROOT, input=executable, capture_output=True,
    )
    if result.returncode:
        raise ValueError(result.stderr.decode("utf-8", errors="replace").strip())
    header = json.loads(result.stdout)
    header["sha256"] = hashlib.sha256(executable).hexdigest()
    return header


def cross_check(data, report):
    """Compare only public SELF/ELF metadata. No segment bytes go to the lifter."""
    sys.path.insert(0, str(ROOT / "references/ps3recomp/tools"))
    from elf_parser import SELFHeader, ELFHeader, SectionHeader
    from ppu_loader import find_opd

    sce = SELFHeader.parse(data)
    elf = ELFHeader.parse(data, sce.elf_offset)
    # The outer SELF gives the physical section table, distinct from e_shoff.
    table = struct.unpack_from(">Q", data, 0x40)[0]
    sections = [SectionHeader.parse(data, table + i * elf.e_shentsize, elf.is64, elf.big_endian)
                for i in range(elf.e_shnum)]
    base, size = find_opd(SimpleNamespace(section_headers=sections), elf.e_entry)
    entry = report["entry_section"]
    if not entry or (base, size, elf.e_entry) != (
            int(entry["address"], 16), entry["size"], int(report["e_entry"], 16)):
        raise ValueError("PS3Recomp disagrees with SELF entry section")
    return dict(opd_candidate=hex(base), max_descriptor_slots=size // 8,
                executable_sections=sum(bool(s.sh_flags & 4) for s in sections),
                symbol_tables=sum(s.sh_type in (2, 11) for s in sections))


def inspect(iso, seven, check=False):
    def run(action, *args):
        return subprocess.check_output([seven, action, "-tIso", "-sccUTF-8", *args])

    # Force ISO 9660. Automatic detection prefers the separate UDF view.
    listing = run("l", "-slt", "-ba", iso).decode("utf-8").replace("\r\n", "\n")
    files = {}
    for block in listing.strip().split("\n\n"):
        row = dict(line.split(" = ", 1) for line in block.splitlines() if " = " in line)
        if row.get("Folder") == "-":
            files[row["Path"].replace("\\", "/")] = int(row["Size"])

    def read(name):
        if not 0 < files.get(name, 0) <= 64 * 1024**2:
            raise ValueError(f"Missing or unexpected size: {name}")
        data = run("x", "-so", iso, str(Path(name)))
        if len(data) != files[name]:
            raise ValueError(f"Read size mismatch: {name}")
        return data

    info = parse_sfo(read(SFO))
    if info.get("TITLE") != "The Beatles: Rock Band":
        raise ValueError(f"Unexpected title: {info.get('TITLE')}")
    data = read(BOOT)
    boot = parse_self(data)
    if check:
        boot["ps3recomp"] = cross_check(data, boot)
    with iso.open("rb") as stream:
        digest = hashlib.file_digest(stream, "sha256").hexdigest()
    return dict(iso_bytes=iso.stat().st_size, sha256=digest, sfo=info, executable=boot,
                ark_count=sum(p.startswith(GEN) and p.endswith(".ark") for p in files), files=files)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("iso", type=Path)
    parser.add_argument("--check-sdk", action="store_true", help="Verify headers with PS3Recomp")
    parser.add_argument("--seven-zip", default=shutil.which("7z") or r"C:\Program Files\7-Zip\7z.exe")
    args = parser.parse_args()
    try:
        report = inspect(args.iso.resolve(strict=True), args.seven_zip, args.check_sdk)
    except (OSError, ImportError, ValueError, struct.error, subprocess.CalledProcessError) as error:
        parser.error(str(error))
    target = ROOT / "local" / "disc.json"
    target.parent.mkdir(exist_ok=True)
    target.write_text(json.dumps(report, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    print(report["sfo"], report["executable"]["machine"], target)
    if report["executable"]["encrypted_loads"]:
        print("Encrypted PT_LOAD segments. Direct static recompilation unavailable.")


if __name__ == "__main__":
    main()
