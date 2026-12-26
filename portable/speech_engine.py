"""Keep native handles alive while Rust reads PortAudio and feeds Vosk."""
import ctypes as c
import json
import sys
from pathlib import Path
import weakref

LIBRARY = {"win32":"canopy_voice.dll", "darwin":"libcanopy_voice.dylib",
           "linux":"libcanopy_voice.so"}[sys.platform]
BUILD = Path(__file__).parent / "voice" / "target" / "release" / LIBRARY
Endpoint = c.CFUNCTYPE(c.c_int)


def load():
    import sounddevice as sd
    import vosk
    lib = c.CDLL(str(Path(sys._MEIPASS)/LIBRARY if getattr(sys,"frozen",False) else BUILD))
    ptr = c.c_void_p
    lib.voice_new.argtypes = []
    lib.voice_new.restype = ptr
    for func in (lib.voice_free, lib.voice_stop, lib.voice_level):
        func.argtypes = [ptr]
        func.restype = None
    lib.voice_level.restype = c.c_ubyte
    lib.voice_capture.argtypes = [ptr,ptr,ptr,c.c_uint,c.c_int,ptr,ptr,Endpoint]
    lib.voice_capture.restype = c.c_int
    # Use the exact shared libraries loaded by these wrappers on each OS.
    lib.read = int(sd._ffi.cast("uintptr_t",sd._lib.Pa_ReadStream))
    lib.accept = int(vosk._ffi.cast("uintptr_t",vosk._c.vosk_recognizer_accept_waveform_s))
    return lib


# Keep an explicit unknown token so unrelated speech need not become a command.
POINTER_GRAMMAR = json.dumps([
    "show grid","hide grid","move","zoom","mark","return","clear marks",
    "one two three four five six seven eight nine","click","scroll up","scroll down",
    "stop","cancel","[unk]"
])


class Recording:
    def __init__(self, lib, hold):
        self.lib = lib
        self.handle = lib.voice_new()
        weakref.finalize(self, lib.voice_free, self.handle).atexit = False
        self.hold = hold
        self.stopped = False

    def stop(self):
        self.stopped = True
        self.lib.voice_stop(self.handle)

    def level(self):
        return self.lib.voice_level(self.handle)

    def capture(self, model, started, pointer_only=False):
        import sounddevice as sd
        import vosk
        if self.stopped:
            return ""
        rate = int(sd.query_devices(kind="input")["default_samplerate"])
        recognizer = (vosk.KaldiRecognizer(model,rate,POINTER_GRAMMAR) if pointer_only
                      else vosk.KaldiRecognizer(model,rate))
        if self.stopped:
            return ""
        with sd.RawInputStream(samplerate=rate,channels=1,dtype="int16",latency="low") as stream:
            started()
            return self.decode(stream,recognizer,rate)

    def decode(self, stream, recognizer, rate):
        import sounddevice as sd
        import vosk
        parts = []

        @Endpoint
        def endpoint():
            try:
                text = json.loads(recognizer.Result())["text"]
                if text:
                    parts.append(text)
                return int(bool(text))
            except Exception:
                return -1

        status = self.lib.voice_capture(self.handle,
            int(sd._ffi.cast("uintptr_t",stream._ptr)),
            int(vosk._ffi.cast("uintptr_t",recognizer._handle)),
            rate,self.hold,self.lib.read,self.lib.accept,endpoint)
        if status < 0:
            raise RuntimeError({-2:"Audio dropped. Check the microphone and try again.",
                                -4:"30 second limit reached. Command discarded."}.get(
                                    status,"Speech recognition failed. Try again."))
        if status == 0:
            parts.append(json.loads(recognizer.FinalResult())["text"])
        return " ".join(parts).strip()
