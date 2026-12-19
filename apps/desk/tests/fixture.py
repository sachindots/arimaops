"""Launch the Rust test executable for JS runners that invoke Python by name."""
import json
import os
from pathlib import Path
import subprocess
import sys


def launch(name):
    cache = Path.home() / ".cache/arima-build"
    os.environ.setdefault("TMPDIR", str(cache / "tmp"))
    os.environ.setdefault("CARGO_TARGET_DIR", str(cache / "target-arima"))
    os.environ.update(ARIMA_FIXTURE=name, ARIMA_FIXTURE_OPTION=next(iter(sys.argv[1:]), ""))
    result = subprocess.check_output(["cargo", "test", "--offline", "--no-run", "--bin",
                                      "arimaops-desk", "--message-format=json"],
                                     cwd=Path(__file__).resolve().parents[1])
    exe = next(item["executable"] for item in map(json.loads, result.splitlines())
               if item.get("executable") and item["profile"]["test"])
    with subprocess.Popen([exe, "--exact", "bridge::host::serve", "--ignored", "--nocapture"],
                          stdout=subprocess.PIPE) as proc:
        for line in proc.stdout:
            if line.startswith(b"{"):
                sys.stdout.buffer.write(line)
                sys.stdout.buffer.flush()
        sys.exit(proc.wait())
