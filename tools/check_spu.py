"""Run ps3recomp synthetic SPU tests with its standalone LS-watch fixture."""
import os
from pathlib import Path
import subprocess
import sys
import tempfile

root = Path(__file__).resolve().parents[1]
tools = root / "references/ps3recomp/tools"
source = (tools / "test_spu_program_pipeline.py").read_text(encoding="utf-8")
# GCC on Windows references LS-watch symbols even in the standalone test.
# Include upstream's fail-fast fixture in just one translation unit.
for old, new in [
    ("TOOLS = Path(__file__).resolve().parent", f"TOOLS = Path({str(tools)!r})"),
    (" + tls + channels)", ' + tls + channels + chr(10) + (TOOLS.parent / "tests/spu_ls_watch_fixture.h").read_text())'),
]:
    if source.count(old) != 1:
        sys.exit("Unexpected ps3recomp test layout. Review the fixture before running.")
    source = source.replace(old, new)

with tempfile.TemporaryDirectory() as tmp:
    runner = Path(tmp) / "test_spu_program_pipeline.py"
    runner.write_text(source, encoding="utf-8")
    subprocess.run([sys.executable, runner], check=True, env=dict(os.environ, CI="1", PYTHONUTF8="1"))
