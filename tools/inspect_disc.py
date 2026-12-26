"""Inspect a local PS3 disc without writing game files to disk."""
import argparse
import hashlib
import json
from pathlib import Path
import shutil
import struct
import subprocess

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


def parse_self(data):
    if data[:4] != b"SCE\0":
        raise ValueError("Expected an SCE executable")
    elf, table = struct.unpack_from(">QQ", data, 0x30)
    if data[elf:elf + 6] != b"\x7fELF\x02\x02":
        raise ValueError("Expected big-endian ELF64")
    machine, _, entry = struct.unpack_from(">HIQ", data, elf + 18)
    stride, count = struct.unpack_from(">HH", data, elf + 54)
    if machine != 21 or stride != 56 or table + count * stride > len(data):
        raise ValueError("Unexpected PPC64 program header table")
    loads = []
    for i in range(count):
        kind, flags, _, va, _, size, mem, _ = struct.unpack_from(">II6Q", data, table + i*stride)
        if kind == 1:
            loads.append(dict(address=hex(va), flags=hex(flags), file_bytes=size, memory_bytes=mem))
    return dict(format="SELF / ELF64 big-endian", machine="PPC64", e_entry=hex(entry),
                program_headers=count, load_segments=loads, sha256=hashlib.sha256(data).hexdigest())


def inspect(iso, seven):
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
    boot = parse_self(read(BOOT))
    with iso.open("rb") as stream:
        digest = hashlib.file_digest(stream, "sha256").hexdigest()
    return dict(iso_bytes=iso.stat().st_size, sha256=digest, sfo=info, executable=boot,
                ark_count=sum(p.startswith(GEN) and p.endswith(".ark") for p in files), files=files)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("iso", type=Path)
    parser.add_argument("--seven-zip", default=shutil.which("7z") or r"C:\Program Files\7-Zip\7z.exe")
    args = parser.parse_args()
    try:
        report = inspect(args.iso.resolve(strict=True), args.seven_zip)
    except (OSError, ValueError, struct.error, subprocess.CalledProcessError) as error:
        parser.error(str(error))
    target = ROOT / "local" / "disc.json"
    target.parent.mkdir(exist_ok=True)
    target.write_text(json.dumps(report, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    print(report["sfo"], report["executable"]["machine"], target)


if __name__ == "__main__":
    main()
