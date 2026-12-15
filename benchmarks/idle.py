"""Bounded local Linux smoke test. Run after a locked release build from the root."""

import hashlib
import os
from pathlib import Path
import platform
import statistics
import subprocess
import tempfile
import time

# cargo test --release can replace the normal executable with test features.
build = tempfile.TemporaryDirectory(prefix="inm-smoke-")
subprocess.run(
    ["cargo", "build", "--release", "--workspace", "--locked", "--target-dir", build.name],
    check=True, timeout=600,
)
binary = Path(build.name) / "release/inm-monitor"
print(platform.platform(), "bytes", binary.stat().st_size)
print("sha256", hashlib.sha256(binary.read_bytes()).hexdigest(), flush=True)
print("affinity", len(os.sched_getaffinity(0)), "ticks/s", os.sysconf("SC_CLK_TCK"))
for name in ("cpu.max", "memory.current", "memory.max"):
    path = Path("/sys/fs/cgroup") / name
    if path.exists():
        print(name, path.read_text().strip())
print(next(s for s in Path("/proc/meminfo").read_text().splitlines() if s.startswith("MemAvailable:")))

process = subprocess.Popen([binary, "run"], env={})
proc = Path("/proc") / str(process.pid)


def ticks():
    # Fields 14 and 15, after the parenthesized process name.
    return sum(map(int, (proc / "stat").read_text().rsplit(")", 1)[1].split()[11:13]))


try:
    time.sleep(1)
    start = time.monotonic()
    initial = ticks()
    rss, hwm, threads, fds = [], [], [], []
    for second in range(1, 33):
        time.sleep(max(0, start + second - time.monotonic()))
        if process.poll() is not None:
            raise RuntimeError("unexpected runtime exit")
        fields = dict(line.split(":", 1) for line in (proc / "status").read_text().splitlines())
        rss.append(int(fields["VmRSS"].split()[0]))
        if "VmHWM" in fields:
            hwm.append(int(fields["VmHWM"].split()[0]))
        threads.append(int(fields["Threads"]))
        fds.append(len(list((proc / "fd").iterdir())))
    delta = ticks() - initial
    elapsed = time.monotonic() - start
    print("seconds", elapsed, "samples", len(rss), "threads", sorted(set(threads)))
    print("RSS KiB min/mean/max", min(rss), statistics.mean(rss), max(rss))
    print("FD first/min/max/last", fds[0], min(fds), max(fds), fds[-1])
    print("HWM KiB max observed", max(hwm, default=None),
          "decreases", sum(b < a for a, b in zip(hwm, hwm[1:])))
    print("CPU ticks", delta, "percent", 100 * delta / os.sysconf("SC_CLK_TCK") / elapsed)
    before = time.monotonic()
    process.terminate()
    code = process.wait(timeout=12)
    print("shutdown ms", (time.monotonic() - before) * 1000, "exit", code)
    if code:
        raise RuntimeError("unclean shutdown")
finally:
    if process.poll() is None:
        try:
            process.kill()
        finally:
            process.wait(timeout=5)
