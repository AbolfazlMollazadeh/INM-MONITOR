"""Offline external CLI regression. Pass the built inm-monitor path."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

binary = Path(sys.argv[1]).resolve(strict=True)
with tempfile.TemporaryDirectory() as work:
    os.chdir(work)
    Path("checks.toml").write_text("""
[[source]]
id="probe"
kind="blackbox"
file="input"
max_age_secs=60
""")

    def check(code, status):
        proc = subprocess.run([binary, "external", "checks.toml"],
                              capture_output=True, timeout=5, check=False)
        assert proc.returncode == code, proc.stderr
        record = json.loads(proc.stdout)
        assert record["status"] == status, record
        if status == "fresh":
            assert record["sample"]["value"] == 0
        else:
            assert record["sample"] is None

    data = Path("input")
    state = Path("external-rate.json")
    data.write_text("probe_success 0\n")
    check(0, "fresh")
    check(1, "limited")
    state.unlink()
    os.utime(data, (1, 1))
    check(1, "stale")
    state.unlink()
    data.write_bytes(b"x" * 524289)
    check(1, "unavailable")
    state.unlink()
    data.unlink()
    os.mkfifo(data)
    check(1, "unavailable")
    state.unlink()
    data.unlink()
    data.symlink_to("checks.toml")
    check(1, "unavailable")
print("external CLI fixtures passed")
