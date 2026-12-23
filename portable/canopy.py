import json
import local_ai
import os
import queue
import sys
import threading
import time
import tkinter as tk
from tkinter import filedialog, ttk
from pathlib import Path

from core import parse, cell, address, plan, SHORTCUTS, POINTER, SCROLL, WINDOWS

BUNDLED = Path(__file__).resolve().parent / "speech"
CONFIG = Path.home()/".canopy-desk.json"


def dependencies():
    global kb, mouse, sd, vosk, ImageGrab
    from pynput import keyboard as kb, mouse
    import ctypes.util
    original = ctypes.util.find_library
    if sys.platform.startswith("linux") and getattr(sys,"frozen",False):
        path = str(Path(sys._MEIPASS)/"libportaudio.so.2")
        ctypes.util.find_library = lambda name: path if name=="portaudio" else original(name)
    try:
        import sounddevice as sd
    finally:
        ctypes.util.find_library = original
    import vosk
    from PIL import ImageGrab


class Desk:
    def __init__(self, root):
        self.local = local_ai.Engine()
        self.root = root
        root.title("Canopy Desk")
        root.configure(bg="#10212a", padx=20, pady=18)
        self.events = queue.Queue()
        self.serial = 0
        self.stage = "idle"
        self.pending = self.grid = self.engine = None
        self.repeat = tk.BooleanVar()
        self.screen = (0,0,root.winfo_screenwidth(),root.winfo_screenheight())
        self.pointer = mouse.Controller()
        self.keys = kb.Controller()
        self.mic_lock = threading.Lock()
        self.settings = {}
        try:
            self.settings = json.loads(CONFIG.read_text())
        except (OSError,ValueError):
            pass
        self.path = str(BUNDLED) if BUNDLED.is_dir() else self.settings.get("speech","")
        tk.Label(root,text="C A N O P Y    /    DESKTOP",fg="#82f5c9",bg="#10212a").pack(anchor="w")
        self.status = tk.Label(root,text="Ready",fg="white",bg="#10212a",font=("Helvetica",17))
        self.status.pack(anchor="w",pady=10)
        bar = ttk.Frame(root)
        bar.pack(fill="x")
        for label,fn in [("F8 Listen",self.listen),("F9 Approve",self.approve),("F10 Stop",self.stop)]:
            ttk.Button(bar,text=label,command=fn).pack(side="left",expand=True,fill="x")
        ttk.Checkbutton(root,text="Keep listening between commands",variable=self.repeat).pack(fill="x",pady=6)
        if BUNDLED.is_dir():
            ttk.Label(root,text="Offline speech ready  ·  English (US)").pack(fill="x")
        else:
            ttk.Button(root,text="Choose unpacked Vosk speech model…",command=self.choose).pack(fill="x")
        self.entry = self.field("Command · Enter to run after 2 seconds")
        self.entry.bind("<Return>",self.typed)
        self.mode = ttk.Combobox(root,state="readonly",values=["Offline","Local server","BYOK","On-device vision"])
        self.mode.pack(fill="x",pady=6)
        self.mode.bind("<<ComboboxSelected>>",self.defaults)
        self.local_button = ttk.Button(root,text="On-device vision ready" if local_ai.installed() else "Download local vision (2.3 GB)",command=self.setup_local)
        self.advanced = tk.Frame(root,bg="#10212a")
        self.advanced.pack(fill="x")
        self.url = self.field("API base URL")
        self.model = self.field("Vision model")
        self.token = self.field("API key · memory only",show="*")
        self.url.bind("<KeyRelease>",lambda e:self.token.delete(0,"end"))
        self.mode.current(0)
        self.defaults()
        self.log = tk.Text(root,width=47,height=8,wrap="word",bg="#193541",fg="white")
        self.log.pack(fill="both",expand=True,pady=8)
        self.note("Try your first command\n\n1. Open a blank document.\n2. Tap F8 and say “type hello”.\n3. Tap F8 again and say “select all”.\n\nPress F10 to stop.")
        self.listener = kb.GlobalHotKeys({"<f8>":lambda:self.events.put(self.listen),
            "<f9>":lambda:self.events.put(self.approve),"<f10>":lambda:self.events.put(self.stop)})
        self.listener.start()
        root.protocol("WM_DELETE_WINDOW",self.close)
        self.poll()

    def field(self,title,**kwargs):
        parent = getattr(self,"advanced",self.root)
        tk.Label(parent,text=title,bg="#10212a",fg="#a9cccf").pack(anchor="w",pady=(6,0))
        widget = ttk.Entry(parent,**kwargs)
        widget.pack(fill="x")
        return widget

    def defaults(self,event=None):
        i = self.mode.current()
        self.local_button.pack_forget()
        if i==3:
            self.advanced.pack_forget()
            self.token.delete(0,"end")
            self.local_button.pack(fill="x",before=self.log)
            return
        if i:
            self.advanced.pack(fill="x",before=self.log)
        else:
            self.advanced.pack_forget()
        for box,value in [(self.url,["","http://127.0.0.1:11434/v1","https://api.openai.com/v1"][i]),
                          (self.model,["","gemma3:4b","gpt-4.1-mini"][i]),(self.token,"")]:
            box.delete(0,"end")
            box.insert(0,value)

    def setup_local(self):
        if self.stage!="idle":
            return
        if local_ai.installed():
            self.note("On-device vision installed. Say assist followed by a goal.")
            return
        self.state("downloading")
        serial = self.serial
        def progress(msg):
            if serial!=self.serial:
                raise InterruptedError()
            self.events.put(lambda:self.state(msg) if serial==self.serial else None)
        def ready(_):
            self.local_button.config(text="On-device vision ready")
            self.note("Ready. Focus another app, tap F8 and say assist followed by a goal.")
            self.finish()
        self.worker(lambda:local_ai.install(progress),ready)

    def local_task(self,goal):
        if not local_ai.installed():
            raise ValueError("Click Download local vision first.")
        self.state("starting local vision")
        def ready(api):
            self.history=[]
            self.api=(*api,goal)
            self.review("Process your screen on this computer for up to 12 rounds?",self.capture)
        self.worker(self.local.start,ready)

    def choose(self):
        path = filedialog.askdirectory()
        if path:
            self.path = path
            CONFIG.write_text(json.dumps({"speech":path}))
            self.note(path)

    def note(self,text):
        self.log.insert("end",str(text)+"\n")
        self.log.see("end")

    def poll(self):
        try:
            while not self.events.empty():
                self.events.get_nowait()()
        except Exception as error:
            self.fail(str(error))
        self.root.after(35,self.poll)

    def state(self,name):
        self.stage = name
        self.status.config(text=name.capitalize())

    def guarded(self,fn):
        serial = self.serial
        def run():
            if serial == self.serial:
                try:
                    fn()
                except Exception as error:
                    self.fail(str(error))
        return run

    def worker(self,work,then):
        serial = self.serial
        def run():
            try:
                result = work()
                callback = lambda:then(result)
            except Exception as error:
                callback = lambda msg=str(error):self.fail(msg)
            self.events.put(lambda:callback() if serial==self.serial else None)
        threading.Thread(target=run,daemon=True).start()

    def close(self):
        self.stop()
        self.local.close()
        self.listener.stop()
        self.root.destroy()

    def ungrid(self):
        if self.grid:
            self.grid.destroy()
            self.grid = None

    def stop(self):
        self.serial += 1
        self.root.attributes("-topmost",False)
        self.pending = None
        self.repeat.set(False)
        self.ungrid()
        self.root.deiconify()
        self.state("idle")

    def fail(self,msg):
        self.stop()
        self.note(msg)

    def listen(self):
        if self.stage != "idle":
            self.stop()
            return
        if not self.path:
            self.note("Choose an unpacked Vosk model first.")
            return
        serial,path = self.serial,self.path
        def hear():
            with self.mic_lock:
                if serial != self.serial:
                    return ""
                if not self.engine or self.engine[0]!=path:
                    self.engine = path,vosk.Model(path)
                rate = int(sd.query_devices(kind="input")["default_samplerate"])
                recognizer = vosk.KaldiRecognizer(self.engine[1],rate)
                with sd.RawInputStream(samplerate=rate,channels=1,dtype="int16") as stream:
                    until = time.monotonic()+12
                    while serial==self.serial and time.monotonic()<until:
                        chunk,_ = stream.read(rate//10)
                        if recognizer.AcceptWaveform(bytes(chunk)):
                            text = json.loads(recognizer.Result())["text"]
                            if text:
                                return text
                    return json.loads(recognizer.FinalResult())["text"]
        self.state("listening")
        self.worker(hear,self.submit)

    def typed(self,event):
        if self.stage=="idle":
            text = self.entry.get()
            self.entry.delete(0,"end")
            self.state("focus target now")
            self.root.after(2000,self.guarded(lambda:self.submit(text)))

    def finish(self):
        self.state("idle")
        if self.repeat.get():
            self.root.after(300,self.guarded(lambda:self.listen() if self.stage=="idle" and self.repeat.get() else None))

    def submit(self,text):
        if not text:
            return self.finish()
        self.note("› "+text)
        step = parse(text)
        a = step["action"]
        if a in ("stop","cancel"):
            return self.stop()
        if a=="assist":
            i = self.mode.current()
            if not i:
                raise ValueError("Choose On-device vision, Local server or BYOK first")
            self.repeat.set(False)
            self.ungrid()
            if i==3:
                return self.local_task(step["value"])
            self.api = (address(self.url.get(),i==1),self.model.get(),self.token.get() if i==2 else "",step["value"])
            self.history = []
            return self.review("Share screen and goal for up to 12 rounds with "+self.api[0]+"?",self.capture)
        if a=="show grid":
            self.draw(self.screen)
        elif a=="hide grid":
            self.ungrid()
        elif "cell" in step:
            if not self.grid:
                raise ValueError("Say show grid first")
            rect = cell(self.rect,step["cell"])
            if a=="zoom" and min(rect[2:])>20:
                self.draw(rect)
            else:
                self.ungrid()
                self.pointer.position = (rect[0]+rect[2]//2,rect[1]+rect[3]//2)
                if a=="click":
                    self.root.after(120,self.guarded(lambda:(self.execute({"action":"click"}),self.finish())))
                    return
        else:
            self.ungrid()
            self.execute(step)
        self.finish()

    def draw(self,rect):
        self.ungrid()
        self.rect = rect
        x,y,w,h = rect
        panel = self.grid = tk.Toplevel(self.root)
        panel.overrideredirect(True)
        panel.geometry(f"{w}x{h}+{x}+{y}")
        panel.attributes("-topmost",True,"-alpha",0.57)
        canvas = tk.Canvas(panel,bg="#092038",highlightthickness=0)
        canvas.pack(fill="both",expand=True)
        for n in range(1,10):
            u,v,a,b = cell((0,0,w,h),n)
            canvas.create_rectangle(u,v,u+a,v+b,outline="#86ffda")
            canvas.create_text(u+a//2,v+b//2,text=str(n),fill="white",font=("Helvetica",max(10,min(34,b//3))))

    def execute(self,step):
        a,v = step["action"],step.get("value")
        if "x" in step:
            self.pointer.position = tuple(round(step[k]*(size-1)/1000) for k,size in zip(("x","y"),self.screen[2:]))
        if a in POINTER and a!="move":
            self.pointer.click(mouse.Button.right if a=="right click" else mouse.Button.left,2 if a=="double click" else 1)
        elif a in SCROLL:
            self.pointer.scroll(0,4 if a=="scroll up" else -4)
        elif a=="type":
            self.keys.type(v)
        elif a=="key":
            if v in WINDOWS:
                modifier,key = WINDOWS[v]
                with self.keys.pressed(getattr(kb.Key,modifier)):
                    self.keys.tap(getattr(kb.Key,key,key))
            elif v in SHORTCUTS:
                with self.keys.pressed(kb.Key.cmd if sys.platform=="darwin" else kb.Key.ctrl):
                    self.keys.tap(SHORTCUTS[v])
            else:
                self.keys.tap(getattr(kb.Key,"esc" if v=="escape" else v))

    def review(self,text,fn):
        self.root.deiconify()
        self.root.attributes("-topmost",True)
        self.state("F9 approve · F10 cancel")
        self.note(text)
        self.pending = fn

    def approve(self):
        if self.pending:
            fn,self.pending = self.pending,None
            self.root.attributes("-topmost",False)
            self.root.withdraw()
            self.state("working")
            self.root.after(550,self.guarded(fn))

    def capture(self):
        if len(self.history)>=12:
            return self.fail("Step limit reached")
        args = (*self.api,self.history.copy(),ImageGrab.grab())
        self.worker(lambda:plan(*args),self.propose)

    def propose(self,step):
        if step["action"]=="done":
            return self.fail(step["value"])
        def apply():
            self.execute(step)
            self.history.append(step)
            self.root.after(950,self.guarded(self.capture))
        self.review(json.dumps(step,ensure_ascii=False),apply)


if __name__=="__main__":
    if sys.platform.startswith("linux") and os.getenv("XDG_SESSION_TYPE")=="wayland":
        sys.exit("Choose an X11 desktop session to use Canopy.")
    if sys.platform=="win32":
        import ctypes
        ctypes.windll.user32.SetProcessDPIAware()
    dependencies()
    if "--verify" in sys.argv:
        vosk.Model(str(BUNDLED))
        Path("verified.txt").write_text("Speech model loaded")
        sys.exit(0)
    window = tk.Tk()
    app = Desk(window)
    if "--smoke" in sys.argv:
        for i in (1,2,3,0):
            app.mode.current(i)
            app.defaults()
        app.submit("show grid")
        app.submit("zoom five")
        assert app.rect == cell(app.screen,5)
        app.submit("move two")
        assert app.grid is None
        app.stop()
        window.after(500,app.close)
    window.mainloop()








