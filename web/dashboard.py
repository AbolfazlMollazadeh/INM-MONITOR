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
    return dict(role=role, csrf=csrf, now=now(), at=history[-1][0] if history else None,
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
        self.send_header("Content-Security-Policy", "default-src 'self'; frame-ancestors 'none'; base-uri 'none'; object-src 'none'; form-action 'self'")
        if cookie is not None:
            self.send_header("Set-Cookie", f"__Host-inm={cookie}; Path=/; Max-Age={3600 if cookie else 0}; HttpOnly; Secure; SameSite=Strict")
        self.end_headers()
        self.wfile.write(data)

    def serve(self, post):
        host = f"127.0.0.1:{PORT}"
        if self.headers.get_all("Host") != [host]:
            return self.respond(403, {})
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
        if role != "admin":
            return self.respond(403, {})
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
