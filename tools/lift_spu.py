"""Drive PS3Recomp's SPU lifter for BLES00532 video and audio workloads."""

import json
from pathlib import Path
import subprocess
import sys

SDK_LIFTER = Path(__file__).resolve().parents[1] / "references/ps3recomp/tools/spu_lifter.py"
BINK_IMAGE = "spu_6fc2b320396bd2040379533e64cc08935a1b9141f3b145503f8bc34b35d115b2"
MIXER_IMAGE = "spu_d5256810978f0d42a4a8f7499857098bf37a43d3c62efee2e35941b2c86bf684"
MIXER_EFFECTS = {
    "spu_ce4a3a2217b4b4b0be3f4e24452f9cb1ba75deb48019b24afdd879c4873a5f83": "0x10,0x70,0x218",
    "spu_a9c7e63fd193d5d8148da1b5d2d5bd5372b65622700063f21b737275e5893fdd": "0x10,0x70,0x218",
    "spu_84a30035980ead86652c558ff2cd33e1b76c677cd616b289a89281042c07a269": "0x10,0x70,0x148",
    "spu_877a895fce2c11f44338af108c1592e98b22fa6ca9f2a179ca50c98959d0a81c": "0x10,0x70,0x230",
    # This vocal effect's executable segment starts at 0x80 in its ELF.
    "spu_50512d040db72706b07491fa1a6fccd9d98f428f908883f34af9284f483e5f31": "0x90,0x98,0xf38",
}
# Destinations of the five relative jump tables in this exact decoder image.
# Each table starts immediately after its indirect branch in local store.
BINK_ENTRIES = {
    0x8764, 0x8AB0, 0x8B40, 0x8CB8, 0x9B3C, 0x98E0, 0x9A0C, 0x8F88, 0x936C, 0x91F4,
    0xDA14, 0x8ADC, 0xDBE0, 0xDCF8, 0xDDBC, 0xE028,
    0x10968, 0x10B10, 0x10B7C, 0x10BA4,
    0x12064, 0x124F4, 0x121C8, 0x12444,
    0x12934, 0x12ADC, 0x12B48, 0x12B70,
}


def missing_targets(report):
    starts = {start for start, _ in report["functions"]}
    return set(report["call_targets"] + report["branch_targets"]) - starts


def lift(arguments):
    command = [sys.executable, str(SDK_LIFTER), *arguments]
    image = arguments[arguments.index("--symbol-prefix") + 1].removesuffix("_")
    if image in MIXER_EFFECTS:
        # Multistream loads these images inside its own local store. Preserve
        # the init, setup and process entry points when merging basic blocks.
        command.extend(["--reloc", "--extra-funcs", MIXER_EFFECTS[image]])
    if image in {MIXER_IMAGE, BINK_IMAGE} or image in MIXER_EFFECTS:
        command.extend(["--return-entries", "--merge-chunks"])
    if image != BINK_IMAGE:
        return subprocess.call(command)

    # These three bi $r7 sites dispatch table entries, including macroblock code.
    command.extend(["--force-indirect", "0x10950,0x12050,0x12920"])
    # Splitting a routine turns some local branches into cross-function jumps.
    # Resolve those before the SDK validates the generated registry.
    report = Path(arguments[arguments.index("--report") + 1])
    entries = BINK_ENTRIES.copy()
    while True:
        addresses = ",".join(map(hex, sorted(entries)))
        subprocess.run([*command, "--extra-funcs", addresses], check=True)
        missing = missing_targets(json.loads(report.read_text(encoding="utf-8")))
        if not missing:
            return 0
        if not missing - entries or any(pc % 4 or not 0 <= pc < 0x40000 for pc in missing):
            raise ValueError("Unresolved Bink SPU branch targets")
        entries.update(missing)


if __name__ == "__main__":
    sys.exit(lift(sys.argv[1:]))
