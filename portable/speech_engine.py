"""Keep native handles alive while Rust reads PortAudio and feeds Vosk."""
import ctypes as c
import json
import sys
from pathlib import Path
import weakref
from functools import lru_cache

LIBRARY = {"win32":"canopy_voice.dll", "darwin":"libcanopy_voice.dylib",
           "linux":"libcanopy_voice.so"}[sys.platform]
BUILD = Path(__file__).parent / "voice" / "target" / "release" / LIBRARY
Endpoint = c.CFUNCTYPE(c.c_int)


@lru_cache(maxsize=1)
def native():
    lib = c.CDLL(str(Path(sys._MEIPASS)/LIBRARY if getattr(sys,"frozen",False) else BUILD))
    ptr = c.c_void_p
    lib.command_parse.argtypes = [c.c_char_p]
    lib.command_parse.restype = ptr
    lib.command_free.argtypes = [ptr]
    lib.command_free.restype = None
    return lib


def parse_command(text):
    if "\x00" in text:
        return None
    lib = native()
    result = lib.command_parse(text.encode("utf-8"))
    if result:
        try:
            return json.loads(c.string_at(result))
        finally:
            lib.command_free(result)
    return None


def load():
    import sounddevice as sd
    import vosk
    # Separate handles keep audio test doubles isolated from command routing.
    lib = c.CDLL(native()._name)
    ptr = c.c_void_p
    lib.voice_retry.argtypes = [ptr,ptr,ptr]
    lib.voice_retry.restype = c.c_int
    lib.voice_play.argtypes = [ptr,ptr,ptr,c.c_char_p,c.c_size_t,c.c_uint,c.c_uint]
    lib.voice_play.restype = c.c_int
    lib.write = int(sd._ffi.cast("uintptr_t",sd._lib.Pa_WriteStream))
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


COMMAND_GRAMMAR = json.dumps(json.loads(POINTER_GRAMMAR)+[
    "double click","right click","select all","copy","cut","paste","undo","save",
    "open a new tab","new window","address bar","refresh","bold","italic","underline",
    "please","then","and then","press enter","tab","escape","backspace","switch window",
    "what time is it","what can you do","what day is it","open calculator","text editor","file manager","downloads folder","browser"
])


def pointer_command(text):
    step = parse_command(text)
    return bool(step and step["action"] in {
        "click","right click","double click","move","zoom","path","show grid","hide grid",
        "scroll up","scroll down","stop","cancel","mark","return","clear marks"
    })


class Recording:
    def __init__(self, lib, hold):
        self.lib = lib
        self.handle = lib.voice_new()
        weakref.finalize(self, lib.voice_free, self.handle).atexit = False
        self.hold = hold
        self.stopped = False
        self.review_reason = None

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
        recognizer.SetWords(True)
        with sd.RawInputStream(samplerate=rate,channels=1,dtype="int16",latency="low") as stream:
            started()
            text = self.decode(stream,recognizer,rate)
        if not pointer_only and text and not parse_command(text):
            return self.recover(model,rate,text)
        return text

    def recover(self,model,rate,original):
        import vosk
        # Rerun only missed short commands. Never silently replace a transcript.
        retry = vosk.KaldiRecognizer(model,rate,COMMAND_GRAMMAR)
        ptr = int(vosk._ffi.cast("uintptr_t",retry._handle))
        if self.lib.voice_retry(self.handle,ptr,self.lib.accept)==1:
            candidate = json.loads(retry.FinalResult())["text"]
            if "[unk]" not in candidate and parse_command(candidate):
                self.review_reason = "I heard “"+original+"”. Did you mean this command?"
                return candidate
        return original

    def decode(self, stream, recognizer, rate):
        import sounddevice as sd
        import vosk
        parts = []

        def extract(raw):
            result = json.loads(raw)
            if any(word.get("conf",1)<0.62 for word in result.get("result",[])):
                self.review_reason = "I’m unsure about part of this command. Check it before running."
            return result["text"]

        @Endpoint
        def endpoint():
            try:
                text = extract(recognizer.Result())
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
            parts.append(extract(recognizer.FinalResult()))
        return " ".join(parts).strip()
