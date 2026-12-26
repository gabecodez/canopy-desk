"""Compact desktop panel. All Tk work stays on the main thread."""
import math
from pathlib import Path
import tkinter as tk
from tkinter import ttk

INK = "#103c35"
MINT = "#bdf6ad"
SUB = "#bcdbcf"
FIELD = "#204f46"
WHITE = "#f7fff5"
FONT = "Helvetica"


def button(parent, text, command, accent=False):
    if parent.tk.call("tk","windowingsystem")=="aqua":
        return ttk.Button(parent,text=text,command=command)
    return tk.Button(parent,text=text,command=command,bd=0,relief="flat",
                     bg=MINT if accent else FIELD,fg=INK if accent else WHITE,
                     activebackground="#8cdcb2",activeforeground=INK,
                     highlightbackground=INK,highlightcolor=MINT,highlightthickness=1,
                     font=(FONT,10,"bold"),padx=10,pady=7,cursor="hand2")


def label(parent, text, size=10, color=SUB, weight="normal"):
    return tk.Label(parent,text=text,bg=INK,fg=color,font=(FONT,size,weight),
                    anchor="w",justify="left",wraplength=370)


def field(parent, title="", **kwargs):
    if title:
        label(parent,title).pack(anchor="w",pady=(4,0))
    return tk.Entry(parent,bg=FIELD,fg=WHITE,insertbackground=MINT,
                    relief="flat",font=(FONT,11),highlightthickness=1,
                    highlightbackground=FIELD,highlightcolor=MINT,**kwargs)


class Panel:
    def layout(self, bundled):
        root = self.root
        root.title("Canopy Desk")
        root.configure(bg=INK,padx=18,pady=16)
        root.minsize(410,200)
        self.icon = tk.PhotoImage(file=str(Path(__file__).parent/"assets"/"canopy.png"))
        root.iconphoto(True,self.icon)
        head = tk.Frame(root,bg=INK)
        head.pack(fill="x")
        self.face = tk.Canvas(head,width=76,height=76,bg=INK,highlightbackground=INK,
                              highlightcolor=MINT,highlightthickness=1,takefocus=True,cursor="hand2")
        self.face.pack(side="right")
        for trigger in ("<Button-1>","<Return>","<space>"):
            self.face.bind(trigger,lambda e:self.listen())
        self.hover = False
        self.face.bind("<Enter>",lambda e:setattr(self,"hover",True))
        self.face.bind("<Leave>",lambda e:setattr(self,"hover",False))
        label(head,"CANOPY   /   DESK",9,MINT,"bold").pack(anchor="w")
        self.status = label(head,"",18,WHITE,"bold")
        self.status.config(wraplength=295)
        self.status.pack(anchor="w",pady=(3,0))
        self.hint = label(head,"")
        self.hint.config(wraplength=300)
        self.hint.pack(anchor="w")
        self.message = label(root,"Try “show grid” or “move five two”.",11,WHITE)
        self.message.pack(fill="x",pady=(10,12))
        self.review_box = tk.Frame(root,bg=INK)
        self.transcript = tk.Text(self.review_box,wrap="word",height=7,width=40,bg=FIELD,
            font=(FONT,11),fg=WHITE,relief="flat",padx=8,pady=6)
        scroll = ttk.Scrollbar(self.review_box,command=self.transcript.yview)
        scroll.pack(side="right",fill="y")
        self.transcript.config(yscrollcommand=scroll.set)
        self.transcript.pack(fill="x")
        self.entry = field(root)
        self.entry.pack(fill="x",ipady=7)
        self.entry.bind("<Return>",self.typed)
        label(root,"Type a command above · Enter gives you 2s to switch apps",9).pack(anchor="w",pady=(4,12))
        controls = tk.Frame(root,bg=INK)
        controls.pack(fill="x")
        self.more = button(controls,"Settings",self.toggle_settings)
        self.more.pack(side="left")
        self.approval = button(controls,"F9  Approve",self.approve,True)
        button(controls,"F10  Stop",self.stop).pack(side="right")
        self.details = tk.Frame(root,bg=INK)
        self.activation = ttk.Combobox(self.details,state="readonly",values=[
            "Hold F8 to speak","Tap F8 for one command","Keep listening · no wake word"])
        self.activation.current(0)
        self.activation.pack(fill="x",pady=(14,5))
        self.activation.bind("<<ComboboxSelected>>",self.change_activation)
        self.pointer_only = tk.BooleanVar()
        tk.Checkbutton(self.details,text="Pointer focus · grid, marks, clicks and scrolling",
                       variable=self.pointer_only,command=self.change_activation,bg=INK,fg=WHITE,
                       selectcolor=FIELD,activebackground=INK,activeforeground=MINT).pack(anchor="w")
        self.motion = tk.BooleanVar(value=self.settings.get("motion",True))
        tk.Checkbutton(self.details,text="Animate the mic and show a pointer guide",
                       variable=self.motion,command=self.save,bg=INK,fg=WHITE,
                       selectcolor=FIELD,activebackground=INK,activeforeground=MINT).pack(anchor="w")
        if not bundled:
            button(self.details,"Choose Vosk speech folder",self.choose).pack(fill="x")
        label(self.details,"Screen assistance").pack(anchor="w",pady=(6,0))
        self.mode = ttk.Combobox(self.details,state="readonly",values=[
            "Off · speech only","Local server","BYOK","On-device vision"])
        self.mode.pack(fill="x",pady=4)
        self.mode.bind("<<ComboboxSelected>>",self.defaults)
        self.local_button = button(self.details,"",self.setup_local)
        self.advanced = tk.Frame(self.details,bg=INK)
        self.url = field(self.advanced,"API base URL")
        self.url.pack(fill="x",ipady=3)
        self.model = field(self.advanced,"Vision model")
        self.model.pack(fill="x",ipady=3)
        self.key_row = tk.Frame(self.advanced,bg=INK)
        self.token = field(self.key_row,"API key · memory only",show="*")
        self.url.bind("<KeyRelease>",lambda e:self.token.delete(0,"end"))
        self.token.pack(fill="x",ipady=3)
        self.mode.current(0)
        self.defaults()
        self.frame = 0
        self.animate()

    def toggle_settings(self):
        if self.details.winfo_manager():
            self.details.pack_forget()
            self.more.config(text="Settings")
        else:
            self.details.pack(fill="x")
            self.more.config(text="Done")
        self.root.geometry("")

    def animate(self):
        c = self.face
        active = self.stage=="listening"
        motion = self.motion.get()
        self.frame += 1
        t = self.frame
        level = self.recording.level()/100 if active and self.recording and motion else 0
        bob = round(3*math.sin(t*.45)) if motion and (active or self.hover) else 0
        if active or self.hover or t%70 in (0,1) or self.last_face != (motion,active,self.hover):
            c.delete("all")
            color = "#ffce83" if active else MINT
            c.create_oval(2,2,74,74,fill=FIELD,outline=color if active or self.hover else FIELD,width=2)
            c.create_arc(13,16+bob,63,66+bob,start=0,extent=180,fill=color,outline="")
            c.create_line(38,39+bob,38,56+bob,width=6,fill=color,capstyle="round")
            for x in (30,46):
                blink = motion and (t%70==0 or (self.hover and x==46))
                c.create_line(x,29+bob,x,30+bob if blink else 33+bob,fill=INK,width=3,capstyle="round")
            c.create_arc(34,30+bob,42,37+bob,start=190,extent=160,style="arc",width=2,outline=INK)
            if active:
                for i in range(5):
                    h = 2 + level*(7-abs(i-2)*2)
                    c.create_line(26+6*i,62-h,26+6*i,62+h,fill=color,width=3)
            self.last_face = (motion,active,self.hover)
        self.root.after(50 if active or self.hover else 110,self.animate)

    last_face = None

    def dismiss_guide(self):
        if self.guide:
            self.guide.destroy()
            self.guide = None

    def point(self, pos):
        self.pointer.position = pos
        self.dismiss_guide()
        if not self.motion.get():
            return
        # Keep the real cursor and its click target clear on every platform.
        x,y = pos
        dx = 12 if x+62 < self.screen[2] else -56
        dy = 12 if y+68 < self.screen[3] else -60
        panel = self.guide = tk.Toplevel(self.root)
        panel.overrideredirect(True)
        panel.attributes("-topmost",True)
        c = tk.Canvas(panel,width=42,height=42,highlightthickness=0,bg=INK)
        c.pack()
        c.create_polygon(8,7,35,18,25,22,31,32,24,36,18,25,12,33,fill=MINT,outline=WHITE,width=2)
        for u,v in ((15,15),(20,17)):
            c.create_oval(u,v,u+2,v+3,fill=INK,outline="")
        def bounce(frame):
            if self.guide != panel:
                return
            if frame >= 15:
                self.dismiss_guide()
                return
            offset = round(abs(math.sin(frame*.55))*8*(1-frame/15))
            panel.geometry(f"42x42+{x+dx}+{y+dy-offset}")
            panel.after(32,lambda:bounce(frame+1))
        bounce(0)
