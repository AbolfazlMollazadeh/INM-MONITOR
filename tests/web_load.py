"""One real collector, SQLite writes and a bounded authenticated HTTPS reader."""
import http.client
import json
import os
from pathlib import Path
import secrets
import statistics
import ssl
import time

def exercise(port, process, password, duration=65):
    ctx=ssl.create_default_context(cafile="dashboard.crt")
    def request(method,path,headers,body=None):
        with_connection=http.client.HTTPSConnection("127.0.0.1",port,timeout=4,context=ctx)
        try:
            with_connection.request(method,path,body,headers)
            response=with_connection.getresponse()
            assert response.status==200,response.status
            return response,json.loads(response.read(8388609))
        finally:
            with_connection.close()
    r,_=request("POST","/login",{"Origin":f"https://127.0.0.1:{port}","Content-Type":"application/json"},json.dumps(dict(role="viewer",password=password)))
    cookie=r.getheader("Set-Cookie").split(";")[0]
    def resources():
        path=Path(f"/proc/{process.pid}")
        ticks=sum(map(int,(path/"stat").read_text().split()[13:15]))
        fields=dict(line.split(":",1) for line in (path/"status").read_text().splitlines())
        return (ticks,int(fields["VmRSS"].split()[0]),int(fields["Threads"]),len(list((path/"fd").iterdir())),Path("monitor.sqlite").stat().st_size)
    begin=resources()
    samples=[]
    started=time.monotonic()
    stamps=set()
    peak=0
    while time.monotonic()-started<duration:
        start=time.monotonic()
        _,payload=request("GET","/api",{"Cookie":cookie})
        samples.append((time.monotonic()-start)*1000)
        stamps.add(payload["at"])
        peak=max(peak,resources()[1])
        time.sleep(.25)
    end=resources()
    elapsed=time.monotonic()-started
    print(dict(seconds=elapsed,reads=len(samples),mean_ms=statistics.mean(samples),
               p95_ms=sorted(samples)[int(len(samples)*.95)],start=begin,end=end,
               peak_rss_kib=peak,cpu_percent=100*(end[0]-begin[0])/os.sysconf("SC_CLK_TCK")/elapsed,
               collector_samples=len(stamps)),flush=True)
    assert len(stamps)>=2
