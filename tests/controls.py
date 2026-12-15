"""Use the real Rust validator from a temporary, private management directory."""
import os
from pathlib import Path
import runpy
import subprocess
import sys
import tempfile

api=runpy.run_path("web/dashboard.py")
api["run"].__globals__["ENGINE"]=Path(sys.argv[1]).resolve(strict=True)
rules=Path("configs/alerts.toml").read_text()
targets=Path("configs/inm-monitor.toml").read_text()
with tempfile.TemporaryDirectory() as work:
    os.chdir(work)
    for endpoint,path,text in [("/rules","alerts.toml",rules),("/targets","config.toml",targets)]:
        api["control"](endpoint,{"text":text})
        try:
            api["control"](endpoint,{"text":"unsupported_field = 1"})
        except subprocess.CalledProcessError:
            pass
        else:
            raise AssertionError("invalid input accepted")
        assert Path(path).read_text()==text
    try:
        api["control"]("/panel",dict(adapter="marzban-0.8.4",host="blocked.invalid",ip="169.254.169.254",port=443,allow_private=True,token="fixture"))
    except subprocess.CalledProcessError:
        pass
    else:
        raise AssertionError("invalid source")
    assert not Path("panel.toml").exists()
    assert "cpu.busy_bp" in api["sample"]()["values"]
print("Validated rules, local configuration preservation, denied panel and actual collection")
