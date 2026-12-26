import ctypes as c
import unittest
from unittest.mock import patch

from actions import launch, search_url
from core import parse,validate
import speech_engine


class TestDesktop(unittest.TestCase):
    def test_words_and_boundaries(self):
        self.assertEqual(parse("Please select everything then copy it")["steps"],
                         [{"action":"key","value":"select all"},{"action":"key","value":"copy"}])
        self.assertEqual(parse("Can you open the calculator?"),{"action":"launch","value":"calculator"})
        self.assertEqual(parse("scroll down three times")["count"],3)
        self.assertEqual(parse("what time is it")["action"],"local")
        self.assertEqual(parse("Dictate Then type Hello! 😀")["value"],"Then type Hello! 😀")
        for invalid in ("copy then click","open calculator && exit","press enter then paste","copy\x00paste"):
            with self.assertRaises(ValueError):
                parse(invalid)
        for action in ("launch","sequence","local","search"):
            with self.assertRaises(ValueError):
                validate({"action":action,"value":"calculator"})

    def test_pointer_mode(self):
        for word in ("up","down","[unk] click","press enter","type this"):
            self.assertFalse(speech_engine.pointer_command(word))
        for word in ("move five two","mark three","scroll up"):
            self.assertTrue(speech_engine.pointer_command(word))

    def test_search(self):
        self.assertEqual(parse("search youtube for blue skies")["site"],"youtube")
        self.assertEqual(parse("find blue skies on Wikipedia")["site"],"wikipedia")
        self.assertEqual(search_url("maps","trees & lakes"),"https://www.google.com/maps/search/?api=1&query=trees+%26+lakes")
        with self.assertRaises(KeyError):
            search_url("unknown","query")

    def test_launch(self):
        with patch("actions.sys.platform","linux"),patch("actions.shutil.which",return_value="/bin/gedit"),patch("actions.subprocess.Popen") as start:
            launch("text editor")
            self.assertEqual(start.call_args.args[0],["/bin/gedit"])
            with self.assertRaises(KeyError):
                launch("other app")


class TestPlayback(unittest.TestCase):
    def test_resampling_level_and_stop(self):
        lib = speech_engine.load()
        session = speech_engine.Recording(lib,False)
        blocks = []

        @c.CFUNCTYPE(c.c_int,c.c_void_p,c.POINTER(c.c_int16),c.c_ulong)
        def write(_,buf,n):
            blocks.append((n,buf[0],session.level()))
            if len(blocks)==2:
                session.stop()
            return 0
        data = b"\x4c\x04"*1600
        self.assertEqual(lib.voice_play(session.handle,1,write,data,1600,16000,48000),0)
        self.assertEqual(blocks,[(960,1100,10)]*2)
        self.assertEqual(session.level(),0)
