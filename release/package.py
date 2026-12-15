"""Package an exact clean checkout. Build once per native architecture."""
import hashlib
import json
import os
from pathlib import Path
import platform
import shutil
import subprocess
import sys
import tempfile
try:
    import tomllib
except ModuleNotFoundError:
    import tomli as tomllib

def run(*cmd):
    return subprocess.check_output(cmd,text=True).strip()

def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()

if run("git","status","--porcelain","--untracked-files=no"):
    sys.exit("Tracked changes present")
rev=run("git","rev-parse","HEAD")
arch={"x86_64":"amd64","aarch64":"arm64"}[platform.machine()]
epoch=run("git","log","-1","--format=%ct")
version=tomllib.loads(Path("crates/inm-server/Cargo.toml").read_text())["package"]["version"]
out=Path(sys.argv[1]).resolve()
out.mkdir(parents=True,exist_ok=True)
metadata=json.loads(run("cargo","metadata","--locked","--format-version","1"))
subprocess.run(["cargo","build","--workspace","--locked","--release"],check=True)
target=Path(metadata["target_directory"])/"release"
name=f"inm-monitor-{version}-experimental-{rev[:12]}-{arch}"
with tempfile.TemporaryDirectory() as tmp:
    root=Path(tmp)/"bundle"
    root.mkdir()
    for path in ["install.sh","menu.sh","uninstall.sh","README.md","README.fa.md","LICENSE","CHANGELOG.md","release/inm-dashboard.service","release/setup.sh"]:
        shutil.copy(path,root)
    for folder in ["web","configs","docs"]:
        for rel in run("git","ls-files",folder).splitlines():
            dest=root/rel
            dest.parent.mkdir(parents=True,exist_ok=True)
            shutil.copy(rel,dest)
    for filename in ["inm-monitor","inm-agent"]:
        shutil.copy(target/filename,root)
    (root/"REVISION").write_text(rev+"\n")
    (root/"ARCH").write_text(platform.machine()+"\n")
    (root/"COMPILER").write_text(run("rustc","-vV")+"\n")
    subprocess.run(["git","archive","--format=tar.gz","-o",root/"source.tar.gz",rev],check=True)
    locked=tomllib.loads(Path("Cargo.lock").read_text())
    hashes={(p["name"],p["version"]):p.get("checksum") for p in locked["package"]}
    inventory=[]
    for p in metadata["packages"]:
        entry={k:p[k] for k in ("name","version","license","source")}
        entry["sha256"]=hashes[p["name"],p["version"]]
        inventory.append(entry)
        if p["source"]:
            directory=Path(p["manifest_path"]).parent
            notices=[f for f in directory.iterdir() if f.is_file() and f.name.lower().startswith(("license","copying","notice","licence"))]
            if not notices:
                sys.exit("Missing license: "+p["name"])
            for src in notices:
                dest=root/"notices"/(p["name"]+"-"+p["version"])/src.name
                dest.parent.mkdir(parents=True,exist_ok=True)
                shutil.copy(src,dest)
    (root/"sbom.json").write_text(json.dumps(dict(commit=rev,architecture=arch,packages=inventory),indent=2))
    (root/"SHA256SUMS").write_text("".join(f"{sha(p)}  {p.relative_to(root)}\n" for p in sorted(root.rglob("*")) if p.is_file()))
    package=out/(name+".tar.gz")
    subprocess.run(["tar","--sort=name","--mtime=@"+epoch,"--owner=0","--group=0","--numeric-owner","-C",tmp,"-czf",package,"bundle"],check=True)
    (out/(package.name+".sha256")).write_text(sha(package)+"  "+package.name+"\n")
    print(package)
