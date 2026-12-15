"""Supervised loopback test and short resource sample of the release executables."""
import json
import os
from pathlib import Path
import shutil
import socket
import ssl
import subprocess
import tempfile
import time
from contextlib import contextmanager, ExitStack

base = Path(os.environ.get("CARGO_TARGET_DIR", "target")).resolve() / "release"
monitor, agent = base / "inm-monitor", base / "inm-agent"


def call(directory, *args, data=b"", success=True):
    r = subprocess.run(args, cwd=directory, input=data, capture_output=True, timeout=15)
    assert (r.returncode == 0) == success, (args, r.stderr)
    return r.stdout


@contextmanager
def process(directory, name, *args):
    with subprocess.Popen(args, cwd=directory, stdout=subprocess.DEVNULL,
                          stderr=subprocess.DEVNULL) as p:
        try:
            yield p
            start = time.monotonic()
            p.terminate()
            assert p.wait(timeout=3) == 0
            print(name, "stop ms", round(1000*(time.monotonic()-start), 2))
        finally:
            if p.poll() is None:
                p.kill()
                p.wait(timeout=5)


def sample(procs):
    def stats(p):
        assert p.poll() is None
        root = Path("/proc") / str(p.pid)
        d = dict(line.split(":", 1) for line in (root/"status").read_text().splitlines())
        ticks = sum(map(int, (root/"stat").read_text().split()[13:15]))
        return ticks, int(d["VmRSS"].split()[0]), int(d["Threads"]), len(list((root/"fd").iterdir()))
    start = time.monotonic()
    rows = [[stats(p)] for p in procs.values()]
    for _ in range(5):
        time.sleep(1)
        for row, p in zip(rows, procs.values()):
            row.append(stats(p))
    elapsed = time.monotonic() - start
    for name, row in zip(procs, rows):
        print(name, "seconds", round(elapsed, 2), "peak KiB", max(x[1] for x in row),
              "CPU %", round(100*(row[-1][0]-row[0][0])/elapsed/os.sysconf("SC_CLK_TCK"), 3),
              "threads/FD", row[-1][2:])


def run(root):
    central, node = root/"central", root/"agent"
    for d in (central, node):
        d.mkdir(mode=0o700)
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        port = sock.getsockname()[1]
    (central/"listen").write_text(f"127.0.0.1:{port}")
    (node/"agent.toml").write_text(f"""node="iran1"
ip="127.0.0.1"
port={port}
allow_private=true
max_batches=3
max_bytes=524288
retention_secs=600
""")
    (node/"config.toml").write_text("")
    call(central, monitor, "central-init")
    call(node, agent, "keygen")
    shutil.copy(central/"ca.pem", node)
    enroll = (monitor, "enroll", "iran1", node/"agent.pub")
    invite = (monitor, "invite", "iran1", "iran")
    reg = central/"nodes.json"
    token = call(central, *invite)
    call(central, *enroll, data=b"bad", success=False)
    state = json.loads(reg.read_text())
    state["iran1"]["grant"][1] = 0
    reg.write_text(json.dumps(state))
    call(central, *enroll, data=token, success=False)
    token = call(central, *invite)
    (node/"agent.pem").write_bytes(call(central, *enroll, data=token))
    call(central, *enroll, data=token, success=False)
    with process(node, "offline", agent, "run") as p:
        time.sleep(0.6)
        sample({"offline": p})
    pending = json.loads((node/"spool.json").read_text())["pending"]
    assert len(pending) == 1
    with ExitStack() as stack:
        procs = {name: stack.enter_context(process(d, name, *args)) for name, d, args in [
            ("receiver", central, (monitor, "receiver")),
            ("standalone", central, (monitor, "run")),
            ("connected", node, (agent, "run"))]}
        time.sleep(1)
        sample(procs)
        record = json.loads(reg.read_text())["iran1"]
        assert record["previous"] == pending[0], record["last"]
        batch = record["current"]
        assert batch["epoch"] != pending[0]["epoch"]
        assert b"pending=0" in call(node, agent, "status")
        assert b"link=recent" in call(central, monitor, "nodes")

        def send(obj, size=None, hostname="receiver.inm.invalid"):
            ctx = ssl.create_default_context(cafile=str(node/"ca.pem"))
            ctx.load_cert_chain(node/"agent.pem", node/"agent.key")
            body = json.dumps(obj).encode()
            with socket.create_connection(("127.0.0.1", port), timeout=2) as raw:
                with ctx.wrap_socket(raw, server_hostname=hostname) as s:
                    s.sendall((size or len(body)).to_bytes(4, "big")+body)
                    try:
                        return s.recv(8)
                    except (ConnectionResetError, BrokenPipeError):
                        return b""
        try:
            send(batch, hostname="wrong.invalid")
            raise AssertionError("unverified server")
        except ssl.SSLCertVerificationError:
            pass
        assert send(batch) == batch["seq"].to_bytes(8, "big")
        assert not send(pending[0])
        assert not send(batch, 65537)
        assert not send(dict(batch, seq=3, observations=[]))
        assert not send(dict(batch, seq=3, source="unexpected"))
        assert not send(dict(batch, seq=3, node="other"))
        assert not send(dict(batch, seq=3, at=1))
        assert json.loads(reg.read_text())["iran1"] == record
        call(central, monitor, "revoke", "iran1")
        assert not send(batch)
    print("distributed fixtures passed")


with tempfile.TemporaryDirectory() as folder:
    run(Path(folder))
