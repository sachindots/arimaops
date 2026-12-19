"""Launcher for the isolated browser journeys. The server is Rust."""
import argparse
import os
from pathlib import Path

parser = argparse.ArgumentParser()
parser.add_argument("--state", required=True)
parser.add_argument("--port", default="7471")
parser.add_argument("--path")
parser.add_argument("projects", nargs="*")
args = parser.parse_args()
if args.path:
    os.environ["PATH"] = args.path + os.pathsep + os.environ["PATH"]
exe = Path(os.environ.get("ARIMA_DESK_BINARY", Path(__file__).resolve().parents[1] / "arimaops-desk"))
os.execv(exe, [str(exe), "--serve-http", args.port, "--state", args.state, *args.projects])
