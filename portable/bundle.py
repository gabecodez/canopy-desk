"""Build an offline desktop distribution on the target OS."""
import hashlib
import pathlib
import sys
import subprocess
import zipfile
import PyInstaller.__main__
from speech_engine import BUILD
import shutil

subprocess.run(["cargo","build","--release","--locked","--manifest-path","voice/Cargo.toml"],check=True)


name = "vosk-model-small-en-us-0.15"
archive = pathlib.Path("speech.zip")
for url in ("https://alphacephei.com/vosk/models/"+name+".zip",
            "https://huggingface.co/ambind/"+name+"/resolve/main/"+name+"_c_.zip"):
    result = subprocess.run(["curl","-fsSL","--max-time","90",url,"-o",str(archive)])
    if not result.returncode and hashlib.sha256(archive.read_bytes()).hexdigest()=="30f26242c4eb449f948e42cb302dd7a686cb29a3423a8367f99ff41780942498":
        break
else:
    raise RuntimeError("Could not verify speech download")
with zipfile.ZipFile(archive) as z:
    z.extractall()
assert pathlib.Path(name,"am","final.mdl").exists()

args = ["--name","Canopy","--windowed","--noconfirm","--collect-all","vosk",
        "--collect-submodules","pynput","--add-data",name+":speech",
        "--add-data","../LICENSE:.", "--add-data","NOTICE.txt:.",
        "--add-data","assets/canopy.png:assets", "--add-binary",str(BUILD)+":."]
if sys.platform == "darwin":
    args += ["--icon","assets/canopy.icns","--osx-bundle-identifier","com.gabecodez.canopy"]
    subprocess.run([shutil.which("pyi-makespec"),*args[:3],*args[4:],"canopy.py"],check=True)
    path = pathlib.Path("Canopy.spec")
    path.write_text(path.read_text().replace("bundle_identifier=", "info_plist={'NSMicrophoneUsageDescription':'Canopy uses your microphone for offline voice commands.','CFBundleDisplayName':'Canopy Desk'}, bundle_identifier="))
    PyInstaller.__main__.run(["--noconfirm",str(path)])
else:
    if sys.platform.startswith("linux"):
        args += ["--hidden-import","pynput.keyboard._xorg","--hidden-import","pynput.mouse._xorg","--hidden-import","pynput._util.xorg","--add-binary","/usr/lib/x86_64-linux-gnu/libportaudio.so.2:."]
        for lib in ("flite","flite_cmulex","flite_usenglish","flite_cmu_us_slt"):
            args += ["--add-binary",f"/usr/lib/x86_64-linux-gnu/lib{lib}.so.1:."]
        args += ["--add-data","/usr/share/doc/libflite1/copyright:licenses/flite"]
        PyInstaller.__main__.run(args+["--onedir","canopy.py"])
        for file in ("assets/canopy.png","add-to-menu.sh"):
            shutil.copy(file,"dist/Canopy")
    else:
        PyInstaller.__main__.run(args+["--icon","assets/canopy.ico","--onefile","canopy.py"])

