"""Loopback-only experimental presentation service for the Rust collector."""
import collections
import contextlib
import fcntl
import getpass
import hashlib
import hmac
import http.cookies
import http.server
import json
import os
from pathlib import Path
import re
import secrets
import signal
import sqlite3
import ssl
import subprocess
import sys
import threading
import time
import zlib

ASSETS = Path(__file__).resolve().parent
ENGINE = ASSETS / "engine"
DB = "monitor.sqlite"
PORT = 8443
STOP = threading.Event()
SESSIONS = {}
FAILURES = collections.deque(maxlen=10)
SLOTS = threading.BoundedSemaphore(6)
GUARD = threading.Lock()
LOG = collections.deque(maxlen=60)
FILES = {"/": ("index.html", "text/html"), "/app.js": ("app.js", "text/javascript"),
         "/style.css": ("style.css", "text/css")}


# Campaign files are installed by the local operator. Do not fetch any remote media.
def png(name):
    import base64
    import struct
    import zlib
    if not re.fullmatch(r"[a-z0-9-]{1,32}\.png", name):
        raise ValueError("filename")
    path = Path("media") / name
    if path.is_symlink() or not path.is_file():
        raise ValueError("image")
    with path.open("rb") as f:
        data = f.read(131073)
    if len(data)>131072 or not data.startswith(b"\x89PNG\r\n\x1a\n"):
        raise ValueError("png")
    pos = 8
    width = 0
    compressed = bytearray()
    for _ in range(64):
        size = int.from_bytes(data[pos:pos+4], "big")
        kind = data[pos+4:pos+8]
        end = pos+8+size
        buf = data[pos+8:end]
        if end+4>len(data) or zlib.crc32(kind+buf)!=int.from_bytes(data[end:end+4],"big"):
            raise ValueError("checksum")
        if pos==8 and kind==b"IHDR" and size==13:
            width,height,depth,color,comp,filt,interlace=struct.unpack(">IIBBBBB",buf)
            if not (32<=width<=1200 and 24<=height<=400 and depth==8 and color in (2,6) and comp==filt==interlace==0):
                raise ValueError("dimensions")
        elif width and kind==b"IDAT":
            compressed.extend(buf)
        elif width and kind==b"IEND" and size==0 and end+4==len(data):
            stride=1+width*(3 if color==2 else 4)
            decoder=zlib.decompressobj()
            raw=decoder.decompress(compressed,stride*height+1)
            if not decoder.eof or decoder.unused_data or len(raw)!=stride*height or any(n>4 for n in raw[::stride]):
                raise ValueError("data")
            return "data:image/png;base64,"+base64.b64encode(data).decode()
        else:
            raise ValueError("chunk")
        pos=end+4
    raise ValueError("image")

def campaigns(place, timestamp):
    if not Path("sponsors.json").exists():
        return None
    with open("sponsors.json","rb") as f:
        config=json.loads(f.read(32769))
    if config.get("enabled") is not True:
        return None
    interval=config.get("interval",60)
    if not isinstance(interval,int) or not 30<=interval<=86400 or len(config["items"])>32:
        raise ValueError("limits")
    pool=[]
    for item in config["items"]:
        if item.get("enabled") is not True or place not in item["placements"] or not item["start"]<=timestamp<item["end"]:
            continue
        if not re.fullmatch(r"https://(?:[a-zA-Z0-9-]{1,63}\.)+[a-zA-Z]{2,24}(?:/[a-zA-Z0-9_/-]{0,192})?",item["url"]):
            raise ValueError("destination")
        if not re.fullmatch("[a-z0-9-]{1,32}",item["id"]) or not 1<=len(item["name"])<=60 or len(item.get("description",""))>180:
            raise ValueError("campaign")
        pool.append(item)
    if not pool:
        return dict(name="YOUR BRAND HERE",url="https://t.me/aqabolbol",description="@aqabolbol")
    priority=max(i.get("priority",0) for i in pool)
    pool=[i for i in pool if i.get("priority",0)==priority]
    selected=pool[(timestamp//interval)%len(pool)]
    result={k:selected.get(k,"") for k in ("name","url","description")}
    for field in ("logo","banner"):
        if selected.get(field):
            result[field]=png(selected[field])
    if config.get("statistics") is True:
        result["id"]=selected["id"]
    return result

def sponsor(place):
    try:
        return campaigns(place,now())
    except (OSError,ValueError,TypeError,KeyError,AttributeError,RecursionError,zlib.error):
        return None


def atomic(path, content):
    import tempfile
    if len(content)>32768:
        raise ValueError("configuration too large")
    with tempfile.NamedTemporaryFile(dir=".",delete=False) as f:
        try:
            f.write(content)
            f.flush()
            os.fsync(f.fileno())
            os.replace(f.name,path)
        finally:
            Path(f.name).unlink(missing_ok=True)

def settings(name):
    if not Path(name).exists():
        return dict(enabled=False,statistics=False,interval=60,items=[])
    with open(name,"rb") as f:
        return json.loads(f.read(32769))

def change_ad(data):
    with GUARD:
        cfg=settings("sponsors.json")
        if "interval" in data:
            if not 30<=data["interval"]<=86400:
                raise ValueError()
            cfg.update(enabled=data["enabled"] is True,statistics=data["statistics"] is True,interval=int(data["interval"]))
        else:
            key=data["id"]
            items=[i for i in cfg["items"] if i["id"]!=key]
            if not data.get("remove"):
                if not re.fullmatch("[a-z0-9-]{1,32}",key) or len(items)>=32 or not 1<=len(data["name"])<=60 or len(data["description"])>180:
                    raise ValueError()
                if not re.fullmatch(r"https://(?:[a-zA-Z0-9-]{1,63}\.)+[a-zA-Z]{2,24}(?:/[a-zA-Z0-9_/-]{0,192})?",data["url"]):
                    raise ValueError()
                if not 0<=data["start"]<data["end"]<=9999999999 or not 0<=data["priority"]<=999:
                    raise ValueError()
                placements=data["placements"].split(",")
                if not set(placements)<={"login","sidebar","footer","dashboard","public"}:
                    raise ValueError()
                for kind in ("logo","banner"):
                    if data[kind]:
                        png(data[kind])
                item={k:data[k] for k in ("id","url","name","description","priority","start","end","enabled","logo","banner")}
                items.append(dict(item,placements=placements))
            cfg["items"]=items
        atomic("sponsors.json",json.dumps(cfg,ensure_ascii=False).encode())

def now():
    return int(time.time())


@contextlib.contextmanager
def database():
    with contextlib.closing(sqlite3.connect(DB, timeout=2)) as db:
        db.execute("PRAGMA max_page_count=16384")
        with db:
            yield db


def init():
    with database() as db:
        if db.execute("pragma user_version").fetchone()[0] > 1:
            raise ValueError("Newer schema")
        db.executescript("""
        CREATE TABLE IF NOT EXISTS stats(id TEXT PRIMARY KEY, shows INTEGER, clicks INTEGER);
        CREATE TABLE IF NOT EXISTS users(role TEXT PRIMARY KEY, salt BLOB, digest BLOB);
        CREATE TABLE IF NOT EXISTS history(at INTEGER PRIMARY KEY, data TEXT NOT NULL);
        PRAGMA user_version=1;
        """)


def digest(password, salt):
    return hashlib.pbkdf2_hmac("sha256", password.encode(), salt, 600000)


def account(role):
    if role not in ("admin", "viewer") or not sys.stdin.isatty():
        raise ValueError("Use a private terminal")
    password = getpass.getpass("New password (14–128 characters): ")
    if not 14 <= len(password) <= 128 or password != getpass.getpass("Repeat: "):
        raise ValueError("Invalid password or mismatch")
    salt = os.urandom(32)
    with database() as db:
        db.execute("INSERT OR REPLACE INTO users VALUES(?,?,?)", (role, salt, digest(password, salt)))
    print("Account saved. Start or restart the dashboard.")


def run(*args, timeout=50):
    # Only fixed, bounded Rust operations. Never invoke a shell or inherit stdin.
    return subprocess.run([ENGINE, *args], stdin=subprocess.DEVNULL, capture_output=True,
                          timeout=timeout, check=True).stdout


def record(state):
    data = json.dumps(dict(list(state["values"].items())[:512]), allow_nan=False)
    if len(data) > 65536:
        raise ValueError("Oversized history")
    with database() as db:
        db.execute("DELETE FROM history WHERE at < ?", (now()-86400,))
        db.execute("DELETE FROM history WHERE at IN (SELECT at FROM history ORDER BY at DESC LIMIT -1 OFFSET 2879)")
        db.execute("INSERT OR IGNORE INTO history VALUES(?,?)", (state["at"], data))


def worker():
    while not STOP.is_set():
        start = time.monotonic()
        try:
            state = json.loads(run("alerts", "check"))
            record(state)
            LOG.append([now(), "sample"])
        except (OSError, ValueError, KeyError, subprocess.SubprocessError, sqlite3.Error):
            LOG.append([now(), "collection_error"])
        work = [["alerts", "send"]] if Path("webhook.key").exists() else []
        if Path("telegram.toml").exists():
            work.extend([["telegram", "send"], ["telegram", "poll"]])
        for operation in work:
            if STOP.wait(2.1):
                return
            try:
                run(*operation, timeout=10)
            except (OSError, subprocess.SubprocessError):
                LOG.append([now(), "delivery_error"])
        STOP.wait(max(1, 30 - (time.monotonic()-start)))


def snapshot(role, csrf):
    with database() as db:
        rows = db.execute("SELECT at,data FROM history ORDER BY at DESC LIMIT 120").fetchall()
    history = [[at, json.loads(data)] for at, data in reversed(rows)]
    state = {}
    if Path("incidents.json").exists():
        with open("incidents.json", "rb") as f:
            state = json.loads(f.read(4194304))
    with database() as db:
        stats=db.execute("SELECT id,shows,clicks FROM stats LIMIT 32").fetchall() if role=="admin" else []
    return dict(campaigns=settings("sponsors.json") if role=="admin" else None,sponsors={k:sponsor(k) for k in ("dashboard","sidebar","footer")},stats=stats,role=role, csrf=csrf, now=now(), at=history[-1][0] if history else None,
                history=history, tracks=state.get("tracks", {}), events=state.get("history", [])[-50:],
                queued=len(state.get("pending", [])), lost=state.get("lost", 0),
                storage=os.stat(DB).st_size, logs=list(LOG),
                telegram=Path("telegram.toml").exists(), mode=Path("mode").read_text().strip())


class Dashboard(http.server.BaseHTTPRequestHandler):
    def log_message(self, *_):
        pass

    def respond(self, code, payload, mime="application/json", cookie=None):
        data = payload if isinstance(payload, bytes) else json.dumps(payload, allow_nan=False).encode()
        if len(data) > 8388608:
            code, data = 503, b'{}'
        self.send_response(code)
        self.send_header("Content-Type", mime+"; charset=utf-8")
        self.send_header("Content-Length", str(len(data)))
        self.send_header("Cache-Control", "no-store")
        self.send_header("X-Content-Type-Options", "nosniff")
        self.send_header("Referrer-Policy", "no-referrer")
        self.send_header("Content-Security-Policy", "default-src 'self'; img-src 'self' data:; frame-ancestors 'none'; base-uri 'none'; object-src 'none'; form-action 'self'")
        if cookie is not None:
            self.send_header("Set-Cookie", f"__Host-inm={cookie}; Path=/; Max-Age={3600 if cookie else 0}; HttpOnly; Secure; SameSite=Strict")
        self.end_headers()
        self.wfile.write(data)

    def serve(self, post):
        host = f"127.0.0.1:{PORT}"
        if self.headers.get_all("Host") != [host]:
            return self.respond(403, {})
        if not post and self.path == "/placement":
            return self.respond(200, sponsor("login"))
        if not post and self.path in FILES:
            file, mime = FILES[self.path]
            return self.respond(200, (ASSETS / file).read_bytes(), mime)
        data = {}
        if post:
            if self.headers.get_all("Origin") != ["https://"+host] or self.headers.get("Content-Type") != "application/json":
                return self.respond(403, {})
            size = int(self.headers.get("Content-Length", "-1"))
            if not 0 <= size <= 2048 or "Transfer-Encoding" in self.headers:
                return self.respond(413, {})
            data = json.loads(self.rfile.read(size))
            if not isinstance(data, dict):
                return self.respond(400, {})
        if post and self.path == "/login":
            with GUARD:
                if len(FAILURES) == 10 and time.monotonic()-FAILURES[0] < 60:
                    return self.respond(429, {})
                FAILURES.append(time.monotonic())
            role = data.get("role")
            password = data.get("password")
            if role not in ("admin", "viewer") or not isinstance(password, str) or len(password) > 128:
                return self.respond(401, {})
            with database() as db:
                row = db.execute("SELECT salt,digest FROM users WHERE role=?", (role,)).fetchone()
            if not row or not hmac.compare_digest(digest(password, row[0]), row[1]):
                return self.respond(401, {})
            key = secrets.token_hex(32)
            with GUARD:
                if len(SESSIONS) >= 32:
                    SESSIONS.pop(next(iter(SESSIONS)))
                SESSIONS[key] = (time.monotonic()+3600, role, secrets.token_hex(32))
            return self.respond(200, {}, cookie=key)
        jar = http.cookies.SimpleCookie(self.headers.get("Cookie", ""))
        key = jar["__Host-inm"].value if "__Host-inm" in jar else ""
        expiry, role, csrf = SESSIONS.get(key, (0, "", ""))
        if expiry <= time.monotonic():
            return self.respond(401, {})
        if not post and self.path == "/api":
            return self.respond(200, snapshot(role, csrf))
        if not post or self.headers.get("X-CSRF") != csrf:
            return self.respond(403, {})
        if self.path == "/logout":
            SESSIONS.pop(key, None)
            return self.respond(200, {}, cookie="")
        if self.path == "/count" and data.get("place") in ("dashboard","sidebar","footer"):
            ad=sponsor(data["place"])
            if ad and ad.get("id") and ad["id"]==data.get("id"):
                click=int(data.get("click") is True)
                with database() as db:
                    db.execute("INSERT INTO stats VALUES(?,?,?) ON CONFLICT(id) DO UPDATE SET shows=shows+excluded.shows,clicks=clicks+excluded.clicks",(ad["id"],1-click,click))
                return self.respond(200,{})
        if role != "admin":
            return self.respond(403, {})
        if self.path == "/campaign":
            try:
                change_ad(data)
            except (ValueError,TypeError,KeyError,OSError,zlib.error):
                return self.respond(400,{})
            return self.respond(200,{})
        if self.path in ("/ack", "/silence") and re.fullmatch("[a-z0-9-]{1,32}", str(data.get("id",""))):
            args = ["alerts", self.path[1:], str(data["id"])]
            if self.path == "/silence":
                args.append(str(now()+3600))
            run(*args, timeout=3)
            LOG.append([now(), self.path[1:]])
            return self.respond(200, {})
        return self.respond(404, {})

    def do_GET(self):
        self.serve(False)

    def do_POST(self):
        self.serve(True)


class Bounded(http.server.ThreadingHTTPServer):
    request_queue_size = 8

    def process_request(self, request, address):
        if not SLOTS.acquire(False):
            return self.shutdown_request(request)
        super().process_request(request, address)

    def process_request_thread(self, request, address):
        try:
            request.settimeout(4)
            with self.context.wrap_socket(request, server_side=True) as tls:
                self.finish_request(tls, address)
        except (OSError, ValueError, RecursionError, sqlite3.Error, subprocess.SubprocessError, http.cookies.CookieError):
            LOG.append([now(), "request_error"])
        finally:
            request.close()
            SLOTS.release()


def main():
    global PORT
    os.umask(0o077)
    if os.stat(".").st_mode & 0o077 or os.geteuid() == 0:
        sys.exit("Use a private directory and unprivileged user")
    if sys.argv[1:] == ["backup"]:
        with database() as db, contextlib.closing(sqlite3.connect("monitor.next")) as other:
            db.backup(other)
        os.replace("monitor.next", "monitor.backup")
        return
    lock = open("dashboard.lock", "a")
    fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
    if sys.argv[1:] == ["restore"]:
        if not sys.stdin.isatty() or input("Replace history and accounts? Type RESTORE: ") != "RESTORE":
            sys.exit("Cancelled")
        with contextlib.closing(sqlite3.connect("file:monitor.backup?mode=ro", uri=True)) as other:
            if other.execute("pragma integrity_check").fetchone() != ("ok",) or other.execute("pragma user_version").fetchone() != (1,):
                sys.exit("Invalid backup")
            other.execute("SELECT role, salt, digest FROM users LIMIT 1")
            with database() as db:
                other.backup(db)
        return
    init()
    if sys.argv[1:] in (["init"], ["info"]):
        ctx = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
        ctx.load_cert_chain("dashboard.crt", "dashboard.key")
        print("https://127.0.0.1:" + str(int(Path("dashboard.port").read_text())))
        print("inm-monitor dashboard admin | serve | start | stop")
        return
    if sys.argv[1:] in (["admin"], ["viewer"]):
        return account(sys.argv[1])
    if sys.argv[1:] != ["serve"]:
        sys.exit("Expected admin, viewer or serve")
    PORT = int(Path("dashboard.port").read_text().strip())
    if not 1024 <= PORT <= 65535:
        sys.exit("Invalid port")
    with database() as db:
        if not db.execute("SELECT 1 FROM users WHERE role='admin'").fetchone():
            sys.exit("Create the administrator first")
    tls = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    tls.minimum_version = ssl.TLSVersion.TLSv1_2
    tls.load_cert_chain("dashboard.crt", "dashboard.key")
    with Bounded(("127.0.0.1", PORT), Dashboard) as server:
        server.context = tls
        server.timeout = 0.25
        signal.signal(signal.SIGTERM, lambda *_: STOP.set())
        signal.signal(signal.SIGINT, lambda *_: STOP.set())
        collector = threading.Thread(target=worker)
        collector.start()
        print(f"https://127.0.0.1:{PORT}", flush=True)
        while not STOP.is_set():
            server.handle_request()
        collector.join()


if __name__ == "__main__":
    main()
