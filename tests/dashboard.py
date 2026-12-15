"""Private temporary dashboard, actual Rust collector and a local browser."""
import importlib.util
import os
from pathlib import Path
import shutil
import signal
import socket
import subprocess
import sys
import tempfile
import time
from playwright.sync_api import sync_playwright

root = Path(__file__).resolve().parents[1]
with tempfile.TemporaryDirectory() as work:
    home = Path(work)
    for name in ("app.js","index.html","style.css","dashboard.py"):
        shutil.copy(root/"web"/name, home)
    shutil.copy(root/"configs/alerts.toml",home)
    (home/"engine").symlink_to(Path(sys.argv[1]).resolve(strict=True))
    os.chdir(work)
    Path("mode").write_text("standalone")
    with socket.socket() as sock:
        sock.bind(("127.0.0.1",0))
        port = sock.getsockname()[1]
    Path("dashboard.port").write_text(str(port))
    subprocess.run(["openssl","req","-newkey","ec","-pkeyopt","ec_paramgen_curve:prime256v1",
                    "-nodes","-x509","-days","1","-keyout","dashboard.key","-out","dashboard.crt",
                    "-subj","/CN=localhost","-addext","subjectAltName=IP:127.0.0.1"],check=True,timeout=10)
    spec = importlib.util.spec_from_file_location("service","dashboard.py")
    app = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(app)
    app.init()
    password = os.urandom(24).hex()
    with app.database() as db:
        for role in ("admin","viewer"):
            salt=os.urandom(32)
            db.execute("INSERT INTO users VALUES(?,?,?)",(role,salt,app.digest(password,salt)))
    cert = subprocess.check_output(["openssl","x509","-in","dashboard.crt","-pubkey","-noout"],timeout=3)
    der = subprocess.check_output(["openssl","pkey","-pubin","-outform","der"],input=cert,timeout=3)
    import base64,hashlib
    pin=base64.b64encode(hashlib.sha256(der).digest()).decode()
    server = subprocess.Popen([sys.executable,"-I","dashboard.py","serve"], start_new_session=True)
    try:
        until=time.monotonic()+10
        while not Path("incidents.json").exists() and time.monotonic()<until:
            time.sleep(.1)
        assert Path("incidents.json").exists()
        if os.environ.get("INM_LOAD"):
            from web_load import exercise
            exercise(port,server,password)
        with sync_playwright() as pw:
            browser=pw.chromium.launch(executable_path=None if os.environ.get("GITHUB_ACTIONS") else shutil.which("chromium"),args=["--ignore-certificate-errors-spki-list="+pin])
            page=browser.new_page()
            page.set_default_timeout(6000)
            page.on("pageerror", lambda exc: print(exc))
            url=f"https://127.0.0.1:{port}"
            page.goto(url)
            page.wait_for_selector("#login")
            assert page.evaluate("async()=> (await fetch('/api')).status")==401
            screenshots = os.environ.get("INM_SCREENSHOTS")
            if screenshots:
                time.sleep(123)
            for role in ["admin","viewer"]:
                page.select_option("#role",role)
                page.fill("#password",password)
                page.click("#submit")
                page.wait_for_selector("canvas")
                assert "%" in page.locator("article").first.inner_text()
                assert page.evaluate("async()=> (await fetch('/ack',{method:'POST',headers:{'Content-Type':'application/json'},body:'{}'})).status")==403
                if role=="viewer":
                    assert page.evaluate("""async()=> (await fetch('/silence',{method:'POST',headers:{'Content-Type':'application/json','X-CSRF':data.csrf},body:JSON.stringify({id:'cpu'})})).status""")==403
                if screenshots and role=="admin":
                    page.wait_for_timeout(400)
                    page.screenshot(path=screenshots+"/overview.png",full_page=True)
                if role=="admin":
                    page.locator("nav button").nth(12).click()
                    page.locator("#view .editor").first.locator('input[name=enabled]').check()
                    page.locator("#view .editor").first.locator("button").click()
                    page.wait_for_selector("text=YOUR BRAND HERE")
                    assert page.evaluate("data.campaigns.enabled === true")
                    page.locator("nav button").nth(13).click()
                    page.locator("#view summary").first.click()
                    for name,v in {"id":"trial","title":"Test","component":"Gateway","rule":"cpu"}.items():
                        page.fill(f'input[name={name}]',v)
                    page.check('input[name=enabled]')
                    page.click("#view .editor button")
                    page.wait_for_selector("#view summary:text-is('Test')")
                    assert page.evaluate("async()=> (await (await fetch('/status/trial')).text()).includes('Gateway')")
                    print("Authenticated sponsorship and publication actions passed")
                page.click("#theme")
                page.click("#lang")
                if screenshots and role=="admin":
                    page.wait_for_timeout(350)
                    page.screenshot(path=screenshots+"/overview-fa.png",full_page=True)
                page.set_viewport_size({"width":390,"height":820})
                assert page.evaluate("document.documentElement.scrollWidth <= innerWidth")
                for i in range(page.locator("nav button").count()):
                    page.locator("nav button").nth(i).click()
                    assert page.locator("#view").inner_text()
                page.click("#logout")
                page.wait_for_selector("#login")
            browser.close()
        print("Dashboard authentication, CSRF, roles, data, navigation and responsive layout passed")
    finally:
        if server.poll() is None:
            server.terminate()
        try:
            server.wait(timeout=8)
        except subprocess.TimeoutExpired:
            os.killpg(server.pid,signal.SIGKILL)
            server.wait(timeout=5)
            raise
        assert server.returncode==0
