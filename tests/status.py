import os,runpy,tempfile
m=runpy.run_path("web/dashboard.py")
with tempfile.TemporaryDirectory() as work:
    os.chdir(work)
    m["init"]()
    page=dict(id="edge",rule="hidden-internal",title="Service",description="Test",contact="",component="Gateway",notice="",logo="",theme="dark",language="en",state="auto",sponsors=False,enabled=False,timeline=True)
    m["change_page"](page)
    assert m["public_page"]("edge") is None
    page["enabled"]=True
    m["change_page"](page)
    assert b"Unknown" in m["public_page"]("edge")
    t=m["now"]()
    with m["database"]() as db:
        m["status_sample"](db,dict(at=t,tracks={"hidden-internal":dict(level=2,last=t,count=2,candidate=2)}))
    out=m["public_page"]("edge")
    assert b"Major outage" in out and b"hidden-internal" not in out
    assert b"100.00%" not in out
    for label in ["127.0.0.1","<script>","کصکش"]:
        try:m["change_page"](dict(page,title=label))
        except ValueError:pass
        else:raise AssertionError()
    m["change_page"](dict(page,remove=True))
    assert m["public_page"]("edge") is None
print("Public projection, consent, missing coverage and removal passed")
