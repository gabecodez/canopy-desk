import json
import local_ai
import os
import queue
import sys
import threading
import speech_engine
import webbrowser
from panel import Panel
import tkinter as tk
from tkinter import filedialog, ttk
from pathlib import Path

from core import answer, amazon_url, parse, destination, cell, address, plan, SHORTCUTS, POINTER, SCROLL, WINDOWS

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


class Desk(Panel):
    def __init__(self, root):
        self.local = local_ai.Engine()
        self.root = root
        self.events = queue.Queue()
        self.serial = 0
        self.stage = "idle"
        self.reply_id = 0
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
        self.voice = speech_engine.load()
        self.recording = self.guide = None
        self.releases = {}
        self.marks = {}
        self.held = set()
        self.layout(BUNDLED.is_dir())
        self.state("idle")
        self.listener = kb.Listener(on_press=lambda k:self.hotkey(k,True),
                                    on_release=lambda k:self.hotkey(k,False))
        self.listener.start()
        root.protocol("WM_DELETE_WINDOW",self.close)
        self.poll()
        if self.path:
            self.warm_speech()

    def hotkey(self,key,pressed):
        if key in (kb.Key.f8,kb.Key.f9,kb.Key.f10):
            self.events.put(lambda:self.key_event(key,pressed))

    def key_event(self,key,pressed):
        if key in self.releases:
            self.root.after_cancel(self.releases.pop(key))
        if not pressed:
            # X11 repeats can arrive as a release followed by a press.
            self.releases[key] = self.root.after(35,lambda:self.release(key))
        elif key not in self.held:
            self.held.add(key)
            if key==kb.Key.f10:
                self.stop()
            elif key==kb.Key.f9:
                self.approve()
            elif self.stage=="idle":
                self.listen(hold=self.activation.current()==0)
            elif self.stage=="listening" and not self.recording.hold:
                self.stop()

    def release(self,key):
        self.releases.pop(key,None)
        self.held.discard(key)
        if key==kb.Key.f8 and self.recording and self.recording.hold:
            self.recording.stop()
            self.state("processing")

    def save(self):
        self.settings["motion"] = self.motion.get()
        CONFIG.write_text(json.dumps(self.settings))

    def change_activation(self,event=None):
        self.stop()
        if self.activation.current()==2:
            self.note("Nearby speech can trigger actions. F10 stops listening.")

    def warm_speech(self):
        path = self.path
        def warm():
            with self.mic_lock:
                self.load_model(path)
        self.worker(warm,lambda _:None,daemon=False)

    def load_model(self,path):
        if not self.engine or self.engine[0]!=path:
            self.engine = path,vosk.Model(path)
        return self.engine[1]

    def defaults(self,event=None):
        i = self.mode.current()
        self.local_button.pack_forget()
        self.advanced.pack_forget()
        self.token.delete(0,"end")
        if i==3:
            self.local_button.config(text=("Unload vision" if self.local.running() else
                "Warm up vision" if local_ai.installed() else "Download local vision (2.3 GB)"))
            self.local_button.pack(fill="x")
            return
        if i:
            self.advanced.pack(fill="x")
        if i==1:
            self.key_row.pack_forget()
        elif i==2:
            self.key_row.pack(fill="x")
        for box,value in [(self.url,["","http://127.0.0.1:11434/v1","https://api.openai.com/v1"][i]),
                          (self.model,["","gemma3:4b","gpt-4.1-mini"][i]),(self.token,"")]:
            box.delete(0,"end")
            box.insert(0,value)

    def start_vision(self,ready):
        serial = self.serial
        self.worker(lambda:self.local.start(lambda:serial!=self.serial),ready)

    def setup_local(self):
        if self.stage!="idle":
            return
        if self.local.running():
            self.state("unloading")
            self.worker(self.local.close,lambda _:(self.finish(),self.defaults(),self.note("Vision unloaded.")))
            return
        if local_ai.installed():
            self.state("warming up")
            self.start_vision(lambda _:(self.finish(),self.defaults(),self.note("Vision ready. Say “assist” followed by a goal.")))
            return
        self.state("downloading")
        serial = self.serial
        def progress(msg):
            if serial!=self.serial:
                raise InterruptedError()
            self.events.put(lambda:self.note(msg) if serial==self.serial else None)
        def ready(_):
            self.defaults()
            self.note("Installed. Say “assist” followed by a goal.")
            self.finish()
        self.worker(lambda:local_ai.install(progress),ready)

    def model_task(self,goal,chat):
        i = self.mode.current()
        if not i:
            if not self.details.winfo_manager():
                self.toggle_settings()
            self.note("Choose a model in Settings, then ask again. On-device vision also answers questions.")
            return
        def ready(api):
            if i==3:
                self.defaults()
            self.api = (*api,goal)
            self.history = []
            target = "the on-device model" if i==3 else api[0]
            if chat:
                self.review(f"Send only this question to {target}? No screenshot.",self.ask)
            else:
                self.review(f"Share screen, goal and action history with {target} for up to 12 rounds?",self.capture)
        if i==3:
            if not local_ai.installed():
                raise ValueError("Click Download local vision in Settings first.")
            self.state("starting local vision")
            self.start_vision(ready)
        else:
            ready((address(self.url.get(),i==1),self.model.get(),self.token.get() if i==2 else ""))

    def ask(self):
        api = self.api
        self.root.deiconify()
        self.state("thinking")
        self.note("Answering your question without a screenshot…")
        self.worker(lambda:answer(*api),self.reply)

    def reply(self,text):
        self.root.deiconify()
        self.finish()
        self.note("Model reply · no action taken")
        self.review_box.pack(fill="x",before=self.entry,pady=(0,8))
        self.transcript.config(state="normal")
        self.transcript.delete("1.0","end")
        self.transcript.config(state="disabled")
        animation = self.reply_id
        colors = ("#749b92","#a3c8b9","#d1edda","#f7fff5")
        def fade(tag,idx):
            if animation!=self.reply_id:
                return
            self.transcript.tag_configure(tag,foreground=colors[idx])
            if idx+1<len(colors):
                self.root.after(48,lambda:fade(tag,idx+1))
        stride = max(3,len(text)//60) if self.motion.get() else len(text)
        def reveal(start):
            if animation!=self.reply_id or not self.review_box.winfo_manager():
                return
            self.transcript.config(state="normal")
            tag = f"word{start//stride}"
            self.transcript.insert("end",text[start:start+stride],(tag,))
            fade(tag,0 if self.motion.get() else len(colors)-1)
            self.transcript.config(state="disabled")
            if start+stride<len(text):
                self.root.after(24,lambda:reveal(start+stride))
        reveal(0)

    def search(self,query):
        def complete(opened):
            self.root.deiconify()
            self.finish()
            self.note("Opened Amazon results for “"+query+"”." if opened else "Could not open your default browser.")
        self.worker(lambda:webbrowser.open_new_tab(amazon_url(query)),complete)

    def choose(self):
        path = filedialog.askdirectory()
        if path:
            self.path = path
            self.settings["speech"] = path
            self.save()
            self.warm_speech()
            self.note("Speech model selected.")

    def note(self,text):
        msg = str(text)
        self.message.config(text=msg if len(msg)<155 else msg[:150]+"…")

    def poll(self):
        try:
            while not self.events.empty():
                self.events.get_nowait()()
        except Exception as error:
            self.fail(str(error))
        self.root.after(15,self.poll)

    def state(self,name):
        self.reply_id += 1
        self.stage = name
        title = name.capitalize()
        hint = "F10 cancels pending work"
        if name=="idle":
            title = ["Hold F8 to talk","Tap F8 to talk","Tap F8 to start"][self.activation.current()]
            hint = "Pointer focus · no dictation" if self.pointer_only.get() else "Or click the sprout to listen"
            if not self.path:
                hint = "Choose a speech model in Settings"
        elif name=="listening":
            hint = "Release to run · F10 cancels" if self.recording.hold else "Pause to run · F10 cancels"
        elif name=="review":
            title,hint = "Review this step","F9 approves · F10 cancels"
        self.status.config(text=title)
        self.hint.config(text=hint)
        for widget in (self.activation,self.mode):
            widget.config(state="readonly" if name=="idle" else "disabled")
        if name!="review":
            self.approval.pack_forget()
            self.review_box.pack_forget()

    def guarded(self,fn):
        serial = self.serial
        def run():
            if serial == self.serial:
                try:
                    fn()
                except Exception as error:
                    self.fail(str(error))
        return run

    def worker(self,work,then,daemon=True):
        serial = self.serial
        def run():
            try:
                result = work()
                callback = lambda:then(result)
            except Exception as error:
                callback = lambda msg=str(error):self.fail(msg)
            self.events.put(lambda:callback() if serial==self.serial else None)
        threading.Thread(target=run,daemon=daemon).start()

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
        if self.recording:
            self.recording.stop()
            self.recording = None
        if self.stage in ("warming up","starting local vision"):
            self.local.close()
        self.dismiss_guide()
        self.note("Stopped · pending actions cleared")
        self.root.attributes("-topmost",False)
        self.pending = None
        self.repeat.set(False)
        self.ungrid()
        self.root.deiconify()
        self.state("idle")
        if self.mode.current()==3:
            self.defaults()

    def fail(self,msg):
        self.stop()
        self.note(msg)

    def listen(self,hold=False):
        if self.stage!="idle":
            if self.stage in ("listening","opening mic"):
                self.stop()
            return
        if not self.path:
            self.note("Choose a speech model in Settings first.")
            return
        self.repeat.set(self.activation.current()==2)
        serial,path = self.serial,self.path
        pointer_only = self.pointer_only.get()
        recording = self.recording = speech_engine.Recording(self.voice,hold)
        def started():
            self.events.put(lambda:self.state("listening") if serial==self.serial and not recording.stopped else None)
        def hear():
            with self.mic_lock:
                if serial!=self.serial or recording.stopped:
                    return ""
                return recording.capture(self.load_model(path),started,pointer_only)
        def heard(text):
            self.state("processing")
            self.recording = None
            if pointer_only and "[unk]" in text:
                return self.fail("Unclear pointer command. Try “show grid” or “mark one”.")
            if not text:
                self.note("No words heard. Wait for Listening before you speak.")
            self.submit(text)
        self.state("opening mic")
        self.worker(hear,heard,daemon=False)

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
        if a in ("search","ask","assist"):
            self.repeat.set(False)
            self.ungrid()
            if a=="search":
                query = step["value"]
                return self.review("Open Amazon.com in your browser? No purchase will be made.",
                                   lambda:self.search(query),detail="Search · "+query)
            return self.model_task(step["value"],a=="ask")
        if a in ("path","mark","return","clear marks"):
            self.ungrid()
            if a=="path":
                self.point(destination(self.screen,step["cells"]))
            elif a=="clear marks":
                self.marks.clear()
                self.note("All pointer marks cleared.")
            else:
                slot = step["slot"]
                if a=="mark":
                    self.marks[slot] = self.pointer.position
                    self.note(f"Saved spot {slot}. Say “return {slot}” to point here.")
                elif slot in self.marks:
                    self.point(self.marks[slot])
                else:
                    raise ValueError(f"Say “mark {slot}” at a spot first.")
        elif a=="show grid":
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
                self.point(destination(rect,[]))
                if a=="click":
                    self.root.after(120,self.guarded(lambda:(self.execute({"action":"click"}),self.finish())))
                    return
        else:
            self.ungrid()
            if a=="type":
                return self.type_text(step["value"],self.finish)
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

    def type_text(self,text,done):
        self.state("typing")
        def send():
            nonlocal text
            self.keys.type(text[:12])
            text = text[12:]
            if text:
                self.root.after(12,self.guarded(send))
            else:
                done()
        send()

    def execute(self,step):
        a,v = step["action"],step.get("value")
        if "x" in step:
            self.pointer.position = tuple(round(step[k]*(size-1)/1000) for k,size in zip(("x","y"),self.screen[2:]))
        if a in POINTER and a!="move":
            self.pointer.click(mouse.Button.right if a=="right click" else mouse.Button.left,2 if a=="double click" else 1)
        elif a in SCROLL:
            self.pointer.scroll(0,4 if a=="scroll up" else -4)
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

    def review(self,text,fn,detail=None):
        self.root.deiconify()
        self.root.attributes("-topmost",True)
        if self.details.winfo_manager():
            self.toggle_settings()
        self.state("review")
        self.approval.pack(side="left",padx=8)
        self.note("Check the target and active window before approving.")
        self.review_box.pack(fill="x",before=self.entry,pady=(0,8))
        self.transcript.config(state="normal")
        self.transcript.delete("1.0","end")
        if detail is None:
            detail = "Goal · "+self.api[3]+"\nModel · "+self.api[1]
        self.transcript.insert("end",text+"\n\n"+detail)
        self.transcript.config(state="disabled")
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
        def complete():
            self.history.append(step)
            self.root.after(950,self.guarded(self.capture))
        def apply():
            if step["action"]=="type":
                return self.type_text(step["value"],complete)
            self.execute(step)
            complete()
        action = step["action"]
        if "x" in step:
            proposal = f'{action.capitalize()} at {step["x"]/10}% across, {step["y"]/10}% down'
        elif "value" in step:
            proposal = f'{action.capitalize()} “{step["value"]}”'
        else:
            proposal = action.capitalize()
        self.review(proposal,apply)


if __name__=="__main__":
    if sys.platform.startswith("linux") and os.getenv("XDG_SESSION_TYPE")=="wayland":
        sys.exit("Choose an X11 desktop session to use Canopy.")
    if sys.platform=="win32":
        import ctypes
        ctypes.windll.user32.SetProcessDPIAware()
    dependencies()
    if "--verify" in sys.argv:
        speech_engine.load()
        vosk.Model(str(BUNDLED))
        Path("verified.txt").write_text("Speech model loaded")
        sys.exit(0)
    if sys.platform=="win32":
        ctypes.windll.shell32.SetCurrentProcessExplicitAppUserModelID("com.gabecodez.canopy")
    window = tk.Tk(className="Canopy")
    app = Desk(window)
    if "--smoke" in sys.argv:
        for i in (1,2,3,0):
            app.mode.current(i)
            app.defaults()
        app.toggle_settings()
        app.toggle_settings()
        # A held F9 must never approve a second step on an X11 repeat.
        app.api = ("localhost","canopy","","test goal")
        app.review("Test prompt",lambda:None)
        app.key_event(kb.Key.f9,True)
        assert app.pending is None
        app.propose({"action":"type","value":"a"*1000})
        app.key_event(kb.Key.f9,False)
        app.key_event(kb.Key.f9,True)
        assert app.pending is not None
        app.stop()
        app.reply("Example text")
        assert app.transcript.get("1.0","end").startswith("Exa")
        app.stop()
        app.submit("find an umbrella on amazon that is blue")
        assert app.pending and "blue umbrella" in app.transcript.get("1.0","end")
        app.stop()
        app.submit("move five two")
        app.submit("mark one")
        app.submit("move two nine")
        app.submit("return one")
        assert app.pointer.position == app.marks[1]
        app.submit("clear marks")
        assert not app.marks
        app.submit("show grid")
        app.submit("zoom five")
        assert app.rect == cell(app.screen,5)
        app.submit("move two")
        assert app.grid is None
        app.stop()
        window.after(500,app.close)
    window.mainloop()
