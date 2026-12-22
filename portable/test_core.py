import unittest
from core import parse, validate, address, cell

class TestControls(unittest.TestCase):
    def test_commands(self):
        self.assertEqual(parse("Type Hello!")["value"], "Hello!")
        self.assertEqual(parse("zoom five")["cell"],5)
        self.assertEqual(cell((0,0,900,600),5),(300,200,300,200))
        self.assertEqual(parse("press enter")["value"],"enter")

    def test_boundary(self):
        for step in [dict(action="click",x=True,y=0), dict(action="move",x=1001,y=3),
                     dict(action="key",value="shell"), dict(action="type",value="a\nb")]:
            with self.assertRaises(ValueError):
                validate(step)
        for url in ["https://external.example","http://localhost@external.example"]:
            with self.assertRaises(ValueError):
                address(url,True)
        self.assertEqual(address("http://localhost:11434/v1",True),"http://localhost:11434/v1/chat/completions")

