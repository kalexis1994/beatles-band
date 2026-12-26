"""Generate a minimal synthetic big-endian ELF64 for a PPU -> C -> x64 test."""
import json
from pathlib import Path
import struct
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]
TOOLS = ROOT / "references/ps3recomp/tools"
QUEUE_POLICY = ROOT / "native/multistream_queue.json"
ENTRY = 0x539400
DESCRIPTOR = 0x600000
TOC = 0x608000


def image():
    data = bytearray(0x400)
    ident = b"\x7fELF\x02\x02\x01\x66" + bytes(8)
    struct.pack_into(">16sHHIQQQI6H", data, 0, ident, 2, 21, 1, DESCRIPTOR,
                     64, 0x300, 0, 64, 56, 2, 64, 3, 0)
    # Keep the addi probe and compute (write - read) & 7. Put the compare at
    # the policy's real address to exercise the SDK's instruction validation.
    # addi r3,r3,7 / subf r9,r11,r31 / andi. r9,r9,7 / cmpwi cr7,r9,1 / blr
    code = (0x38630007, 0x7D2BF850, 0x71290007, 0x2F890001, 0x4E800020)
    struct.pack_into(">5I", data, 0x100, *code)
    struct.pack_into(">II", data, 0x200, ENTRY, TOC)
    segments = [(ENTRY, 5, len(code) * 4), (DESCRIPTOR, 6, 8)]
    for i, (addr, flags, size) in enumerate(segments):
        offset = (i + 1) * 0x100
        struct.pack_into(">II6Q", data, 64 + 56*i, 1, flags, offset, addr, addr, size, size, 0x100)
        struct.pack_into(">IIQQQQIIQQ", data, 0x340 + 64*i, 0, 1, 6 if i == 0 else 3,
                         addr, offset, size, 0, 0, 8, 0)
    return data


def main():
    out = ROOT / "build/ppu-probe"
    out.mkdir(parents=True, exist_ok=True)
    (out / "probe.elf").write_bytes(image())
    subprocess.run([sys.executable, TOOLS / "ppu_loader.py", "probe.elf", "-o", "."],
                   cwd=out, check=True)
    info = json.loads((out / "probe.loader.json").read_text())
    if (info["entry_code"], info["entry_toc"], info["function_count"]) != (hex(ENTRY), hex(TOC), 1):
        sys.exit("Unexpected PPU descriptor")
    subprocess.run([sys.executable, TOOLS / "ppu_lifter.py", "probe.elf", "--functions",
                    "probe.functions.json", "--insn-patches", QUEUE_POLICY,
                    "--single-file", "-o", "."], cwd=out, check=True)


if __name__ == "__main__":
    main()
