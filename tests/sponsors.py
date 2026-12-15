import os,runpy,tempfile,json
from pathlib import Path
m=runpy.run_path("web/dashboard.py")
with tempfile.TemporaryDirectory() as work:
    os.chdir(work)
    item=dict(id="demo",name="Demo",url="https://example.org",enabled=True,placements=["dashboard"],start=2,end=90)
    def write():
        Path("sponsors.json").write_text(json.dumps(dict(enabled=True,items=[item])))
    write()
    assert m["campaigns"]("dashboard",2)["name"]=="Demo"
    assert m["campaigns"]("dashboard",90)["name"]=="YOUR BRAND HERE"
    assert m["campaigns"]("login",10)["name"]=="YOUR BRAND HERE"
    for value in ["javascript:alert(1)","https://evil.org@localhost"]:
        item["url"]=value
        write()
        try:m["campaigns"]("dashboard",5)
        except ValueError:pass
        else:raise AssertionError()
    Path("media").mkdir()
    Path("media/a.png").write_text("<svg/>")
    try:m["png"]("a.png")
    except ValueError:pass
    else:raise AssertionError()
print("campaign boundaries and media rejection passed")
with tempfile.TemporaryDirectory() as work:
    os.chdir(work)
    m["change_ad"](dict(enabled=True,interval=30,statistics=True))
    m["change_ad"](dict(id="dash",enabled=True,priority=1,start=1,end=100,name="Brand",url="https://example.org",description="",logo="",banner="",placements="dashboard"))
    assert m["campaigns"]("dashboard",10)["id"]=="dash"
    m["change_ad"](dict(id="dash",remove=True))
    assert m["campaigns"]("dashboard",10)["name"]=="YOUR BRAND HERE"
