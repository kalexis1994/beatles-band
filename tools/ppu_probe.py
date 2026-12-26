"""Generate a minimal synthetic big-endian ELF64 for a PPU -> C -> x64 test."""
import json
from pathlib import Path
import struct
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]
TOOLS = ROOT / "references/ps3recomp/tools"


def image():
    data = bytearray(0x400)
    ident = b"\x7fELF\x02\x02\x01\x66" + bytes(8)
    struct.pack_into(">16sHHIQQQI6H", data, 0, ident, 2, 21, 1, 0x20000,
                     64, 0x300, 0, 64, 56, 2, 64, 3, 0)
    # addi r3,r3,7 ; blr
    struct.pack_into(">II", data, 0x100, 0x38630007, 0x4e800020)
    struct.pack_into(">II", data, 0x200, 0x10000, 0x28000)
    for i, (addr, flags) in enumerate([(0x10000, 5), (0x20000, 6)]):
        offset = (i + 1) * 0x100
        struct.pack_into(">II6Q", data, 64 + 56*i, 1, flags, offset, addr, addr, 8, 8, 0x100)
        struct.pack_into(">IIQQQQIIQQ", data, 0x340 + 64*i, 0, 1, 6 if i == 0 else 3,
                         addr, offset, 8, 0, 0, 8, 0)
    return data


def main():
    out = ROOT / "build/ppu-probe"
    out.mkdir(parents=True, exist_ok=True)
    (out / "probe.elf").write_bytes(image())
    subprocess.run([sys.executable, TOOLS / "ppu_loader.py", "probe.elf", "-o", "."],
                   cwd=out, check=True)
    info = json.loads((out / "probe.loader.json").read_text())
    if (info["entry_code"], info["entry_toc"], info["function_count"]) != ("0x10000", "0x28000", 1):
        sys.exit("Unexpected PPU descriptor")
    subprocess.run([sys.executable, TOOLS / "ppu_lifter.py", "probe.elf", "--functions",
                    "probe.functions.json", "--single-file", "-o", "."], cwd=out, check=True)


if __name__ == "__main__":
    main()
