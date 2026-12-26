"""Offline voices only. Generate short mono WAV files in a private temp folder."""
import ctypes as c
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import threading
import wave

from speech_engine import Recording

_voice_lock = threading.Lock()


def linux_voice(text,path):
    lib = c.CDLL(str(Path(sys._MEIPASS)/"libflite_cmu_us_slt.so.1")
                 if getattr(sys,"frozen",False) else "libflite_cmu_us_slt.so.1")
    lib.flite_init()
    lib.register_cmu_us_slt.argtypes = [c.c_char_p]
    lib.register_cmu_us_slt.restype = c.c_void_p
    lib.flite_text_to_wave.argtypes = [c.c_char_p,c.c_void_p]
    lib.flite_text_to_wave.restype = c.c_void_p
    lib.cst_wave_save_riff.argtypes = [c.c_void_p,c.c_char_p]
    lib.delete_wave.argtypes = [c.c_void_p]
    lib.delete_wave.restype = None
    voice = lib.register_cmu_us_slt(None)
    if not voice:
        raise RuntimeError("Could not load the bundled voice.")
    data = lib.flite_text_to_wave(text.encode("utf-8"),voice)
    if not data:
        raise RuntimeError("The local voice could not read this response.")
    try:
        lib.cst_wave_save_riff(data,os.fsencode(path))
    finally:
        lib.delete_wave(data)


def synthesize(text):
    # Treat text as data even if it begins with a flag or contains markup.
    text = " ".join(text.split()).replace("[[","").replace("]]","")[:700]
    with _voice_lock, tempfile.TemporaryDirectory() as folder:
        path = Path(folder)/"reply.wav"
        if sys.platform.startswith("linux"):
            linux_voice(text,path)
        else:
            if sys.platform=="darwin":
                (Path(folder)/"reply.txt").write_text(text,encoding="utf-8")
                args = ["/usr/bin/say","--file-format=WAVE","--data-format=LEI16@22050",
                        "-o",str(path),"-f","reply.txt"]
            else:
                # Only the constant script is evaluated. Never interpolate a reply.
                script = """$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Speech
[Console]::InputEncoding = [Text.Encoding]::UTF8
$s = New-Object System.Speech.Synthesis.SpeechSynthesizer
try {
    $s.SetOutputToWaveFile((Join-Path $pwd 'reply.wav'))
    $s.Speak([Console]::In.ReadToEnd())
} finally { $s.Dispose() }"""
                args = ["powershell.exe","-NonInteractive","-NoProfile","-Command",script]
            subprocess.run(args,input=text.encode(),cwd=folder,check=True,timeout=20,
                           creationflags=getattr(subprocess,"CREATE_NO_WINDOW",0))
        with wave.open(str(path),"rb") as wav:
            if wav.getsampwidth()!=2 or wav.getnchannels()!=1:
                raise RuntimeError("Voice output needs 16-bit mono audio.")
            return wav.getframerate(),wav.readframes(wav.getnframes())


class Speaker(Recording):
    def __init__(self,lib):
        super().__init__(lib,False)
        self.playing = False

    def speak(self,text):
        import sounddevice as sd
        source,pcm = synthesize(text)
        if self.stopped:
            return
        rate = int(sd.query_devices(kind="output")["default_samplerate"])
        with sd.RawOutputStream(samplerate=rate,dtype="int16",channels=1,latency="low") as stream:
            self.playing = True
            try:
                ptr = int(sd._ffi.cast("uintptr_t",stream._ptr))
                if self.lib.voice_play(self.handle,ptr,self.lib.write,pcm,len(pcm)//2,source,rate):
                    raise RuntimeError("Audio output failed.")
            finally:
                self.playing = False
