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


    def test_natural_requests(self):
        from core import amazon_url
        self.assertEqual(parse("Find an umbrella on Amazon that is blue"),
                         {"action":"search","value":"blue umbrella"})
        self.assertEqual(amazon_url("tea & milk"),"https://www.amazon.com/s?k=tea+%26+milk")
        self.assertEqual(parse("How does a compass work?")["action"],"ask")
        self.assertEqual(parse("type find a book on amazon")["action"],"type")
        for step in (parse("ask what time is it"),parse("find a book on amazon")):
            with self.assertRaises(ValueError):
                validate(step)

    def test_questions_are_text_only(self):
        from unittest.mock import patch
        from core import answer
        with patch("core.completion",return_value='{"action":"click"}') as request:
            self.assertEqual(answer("url","model","key","how?"),'{"action":"click"}')
            messages = request.call_args.args[-1]["messages"]
            self.assertEqual(messages[-1],{"role":"user","content":"how?"})
            self.assertTrue(all(isinstance(m["content"],str) for m in messages))
