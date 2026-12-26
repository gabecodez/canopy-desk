"""Optional local vision. Model files are fetched only on explicit request."""
import hashlib
import threading
import urllib.error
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
    report("Checking "+path.name)
    if path.exists() and checksum(path)==expected:
        return
    part = path.with_suffix(path.suffix+".part")
    offset = part.stat().st_size if part.exists() else 0
    if offset and checksum(part)==expected:
        part.replace(path)
        return
    context = ssl.create_default_context(cafile=certifi.where())
    request = urllib.request.Request(url)
    if offset:
        request.add_header("Range",f"bytes={offset}-")
    try:
        response = urllib.request.urlopen(request,timeout=90,context=context)
    except urllib.error.HTTPError as exc:
        if exc.code!=416 or not offset:
            raise
        response = urllib.request.urlopen(url,timeout=90,context=context)
    with response:
        if response.status==206:
            if not response.headers.get("Content-Range","").startswith(f"bytes {offset}-"):
                raise ValueError("Unexpected resume position. Retry the download.")
        elif response.status==200:
            offset = 0
        else:
            raise ValueError("Unexpected download response")
        total = int(response.headers.get("Content-Length",0))
        size = 0
        with part.open("ab" if offset else "wb") as f:
            while block:=response.read(1024*1024):
                f.write(block)
                size += len(block)
                progress = f"{(size+offset)//1000000} MB"
                if total:
                    progress += f" · {100*(size+offset)//(total+offset)}%"
                report(f"{path.name[:12]} · {progress}")
        if total and size!=total:
            raise ValueError("Download interrupted. Retry to resume.")
    if checksum(part)!=expected:
        part.unlink()
        raise ValueError("Download verification failed. Please retry.")
    report("Verified "+path.name)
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


_install_lock = threading.Lock()


def install(report):
    if not _install_lock.acquire(blocking=False):
        raise RuntimeError("Previous download still stopping. Try again in a moment.")
    try:
        _install(report)
    finally:
        _install_lock.release()


def _install(report):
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
        self.lock = threading.Lock()
        self.ready = False

    def running(self):
        with self.lock:
            return self.ready and self.process is not None and self.process.poll() is None

    def close(self, expected=None):
        with self.lock:
            process = self.process
            if expected is not None and expected is not process:
                return
            self.process = None
            self.ready = False
        if process and process.poll() is None:
            process.terminate()
            try:
                process.wait(3)
            except subprocess.TimeoutExpired:
                process.kill()
                process.wait()

    def start(self, cancelled=lambda:False):
        with self.lock:
            if cancelled():
                raise InterruptedError()
            if self.process and self.process.poll() is None:
                if self.ready:
                    return self.api
                raise RuntimeError("Vision is still starting.")
            self.ready = False
            self._launch()
            process = self.process
            endpoint, _, token = self.api
        opener = urllib.request.build_opener(urllib.request.ProxyHandler({}))
        try:
            for _ in range(180):
                if cancelled() or process.poll() is not None:
                    break
                try:
                    req = urllib.request.Request(endpoint.split("/v1/")[0]+"/health",
                                                 headers={"Authorization":"Bearer "+token})
                    with opener.open(req,timeout=1):
                        with self.lock:
                            if self.process is not process or cancelled():
                                break
                            self.ready = True
                            return self.api
                except OSError:
                    time.sleep(.5)
            raise RuntimeError("Vision could not start. Check available memory or use Local server.")
        except Exception:
            self.close(process)
            raise

    def _launch(self):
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
