import ctypes as c
import hashlib
import io
from pathlib import Path
from tempfile import TemporaryDirectory
import types
import unittest
from unittest.mock import patch

import local_ai
import speech_engine
from core import parse, destination, validate


class TestShortcuts(unittest.TestCase):
    def test_path_and_marks(self):
        path = parse("Move five two NINE!")["cells"]
        self.assertEqual(destination((0,0,810,810),path),(435,345))
        self.assertEqual(parse("mark three"),{"action":"mark","slot":3})
        self.assertEqual(parse("return 3"),{"action":"return","slot":3})
        self.assertEqual(parse("clear marks"),{"action":"clear marks"})
        for invalid in ("mark zero","move 1 0","click one two","move one two three four five"):
            with self.assertRaises(ValueError):
                parse(invalid)
        with self.assertRaises(ValueError):
            validate(parse("return five"))


class TestDownload(unittest.TestCase):
    def fetch(self,partial,status,body,headers,expected=b"abcd"):
        with TemporaryDirectory() as root:
            target = Path(root)/"test.gguf"
            part = Path(root)/"test.gguf.part"
            part.write_bytes(partial)
            response = io.BytesIO(body)
            response.status = status
            response.headers = headers
            with patch("urllib.request.urlopen",return_value=response) as fetch:
                local_ai.download("https://example.org",target,hashlib.sha256(expected).hexdigest(),lambda _:None)
                self.assertEqual(fetch.call_args.args[0].get_header("Range"),"bytes=2-")
            self.assertEqual(target.read_bytes(),expected)
            self.assertFalse(part.exists())

    def test_resume_or_restart(self):
        self.fetch(b"ab",206,b"cd",{"Content-Range":"bytes 2-3/4"})
        self.fetch(b"ab",200,b"abcd",{})
        with self.assertRaises(ValueError):
            self.fetch(b"ab",206,b"cd",{"Content-Range":"bytes 0-1/4"})
        with self.assertRaises(ValueError):
            self.fetch(b"ab",200,b"wrong",{})


class TestStream(unittest.TestCase):
    def test_native_capture_drains_queued_audio(self):
        import sounddevice as sd
        import vosk
        lib = speech_engine.load()
        rec = speech_engine.Recording(lib,True)
        stream = types.SimpleNamespace(_ptr=sd._ffi.cast("void *",1))
        recognizer = types.SimpleNamespace(_handle=vosk._ffi.cast("void *",1),
            Result=lambda:'{"text":"move"}',FinalResult=lambda:'{"text":"five two"}')
        calls = []

        @c.CFUNCTYPE(c.c_int,c.c_void_p,c.POINTER(c.c_int16),c.c_ulong)
        def read(_,buf,n):
            buf[0] = 1100
            calls.append(n)
            if len(calls)==4:
                rec.stop()
            return 0

        received = []
        @c.CFUNCTYPE(c.c_int,c.c_void_p,c.POINTER(c.c_int16),c.c_int)
        def accept(_,buf,n):
            received.append(n)
            return int(len(received)==2)

        lib.read,lib.accept = read,accept
        self.assertEqual(rec.decode(stream,recognizer,16000),"move five two")
        self.assertEqual(calls,[320]*4)
        self.assertEqual(received,calls)
        self.assertEqual(rec.level(),10)
