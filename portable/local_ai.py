"""Optional local vision. Model files are fetched only on explicit request."""
import hashlib
import os
from pathlib import Path
import secrets
import ssl
import certifi
import socket
import subprocess
import sys
import tarfile
import tempfile
import time
import urllib.request
import zipfile

ROOT = Path.home()/".canopy-desk"/"vision-b13638"
MODEL = "Qwen3-VL-2B-Instruct-Q8_0.gguf"
PROJECTOR = "mmproj-"+MODEL
BASE = "https://huggingface.co/ggml-org/Qwen3-VL-2B-Instruct-GGUF/resolve/main/"
PACKS = {
    "win32":("win-cpu-x64.zip","a95433848762a7c73f20f34df741c4b537e4b4b64b7807c09fd927f0ff731079"),
    "darwin":("macos-arm64.tar.gz","39eb218b6bc096a6697427407d19c45969eb9e2f7eb4e1d1bb767f7807746c0a"),
    "linux":("ubuntu-x64.tar.gz","62c807f09f4450e346cbd288115e13950ff49f4ff8ad6bf86650ed4eb7aa09e4")
}
EXE = "llama-server.exe" if os.name=="nt" else "llama-server"


def download(url, path, expected, report):
    if path.exists() and checksum(path)==expected:
        return
    with tempfile.TemporaryDirectory(dir=ROOT) as tmp:
        part = Path(tmp)/"download"
        with urllib.request.urlopen(url,timeout=90,context=ssl.create_default_context(cafile=certifi.where())) as response, part.open("wb") as f:
            size = 0
            while block:=response.read(1024*1024):
                f.write(block)
                size += len(block)
                report(f"{path.name[:12]} · {size//1000000} MB")
        if checksum(part)!=expected:
            raise ValueError("Download verification failed. Please retry.")
        part.replace(path)


def checksum(path):
    digest = hashlib.sha256()
    with path.open("rb") as source:
        while data:=source.read(2**20):
            digest.update(data)
    return digest.hexdigest()


def executable():
    return next((ROOT/"runtime").rglob(EXE),None)


def installed():
    return executable() is not None and all((ROOT/name).is_file() for name in (MODEL,PROJECTOR))


def install(report):
    ROOT.mkdir(parents=True,exist_ok=True)
    suffix,digest = PACKS[sys.platform]
    archive = ROOT/suffix
    download("https://github.com/ggml-org/llama.cpp/releases/download/b13638/llama-b13638-bin-"+suffix,archive,digest,report)
    if not executable():
        with tempfile.TemporaryDirectory(dir=ROOT) as tmp:
            folder = Path(tmp)/"runtime"
            if suffix.endswith(".zip"):
                with zipfile.ZipFile(archive) as z:
                    z.extractall(folder)
            else:
                with tarfile.open(archive) as t:
                    t.extractall(folder,filter="data")
            next(folder.rglob(EXE)).chmod(0o755)
            folder.rename(ROOT/"runtime")
    download(BASE+MODEL,ROOT/MODEL,"b7802e29f71a9e5b5e3f83f613df898a2204342dcea71a231ea501d481813c39",report)
    download(BASE+PROJECTOR,ROOT/PROJECTOR,"69066c8f279ec85ff48ab4059f6ebba0d2932ca57667f2bbdac7d9805bca9e7b",report)


class Engine:
    def __init__(self):
        self.process = None

    def close(self):
        if self.process and self.process.poll() is None:
            self.process.terminate()
            try:
                self.process.wait(3)
            except subprocess.TimeoutExpired:
                self.process.kill()
        self.process = None

    def start(self):
        if self.process and self.process.poll() is None:
            return self.api
        with socket.socket() as sock:
            sock.bind(("127.0.0.1",0))
            port = sock.getsockname()[1]
        token = secrets.token_hex(32)
        base = f"http://127.0.0.1:{port}"
        self.api = (base+"/v1/chat/completions","canopy",token)
        env = os.environ.copy()
        if "LD_LIBRARY_PATH_ORIG" in env:
            env["LD_LIBRARY_PATH"] = env["LD_LIBRARY_PATH_ORIG"]
        else:
            env.pop("LD_LIBRARY_PATH",None)
        server = executable()
        with (ROOT/"startup.log").open("wb") as stream:
            self.process = subprocess.Popen([str(server),"-m",str(ROOT/MODEL),"--mmproj",str(ROOT/PROJECTOR),
                "--host","127.0.0.1","--port",str(port),"--api-key",token,"-c","8192","-np","1",
                "--alias","canopy","--log-disable"],cwd=server.parent,env=env,
                creationflags=getattr(subprocess,"CREATE_NO_WINDOW",0),stdout=stream,stderr=stream)
        opener = urllib.request.build_opener(urllib.request.ProxyHandler({}))
        for _ in range(180):
            if not self.process or self.process.poll() is not None:
                break
            try:
                with opener.open(urllib.request.Request(base+"/health",headers={"Authorization":"Bearer "+token}),timeout=1):
                    return self.api
            except OSError:
                time.sleep(.5)
        self.close()
        raise RuntimeError("Vision could not start. Check available memory or use Local vision with your own server.")


