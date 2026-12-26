"""A small, movable companion. Only the explicit mic control can start capture."""
import math
import tkinter as tk

INK = "#103c35"
MINT = "#bdf6ad"
SUB = "#bcdbcf"
FIELD = "#204f46"
WHITE = "#f7fff5"
FONT = "Helvetica"


class Companion:
    def setup_companion(self):
        self.floating = bool(self.settings.get("floating",True))
        self.reaction = ""
        self.reaction_end = self.frame = 0
        self.playing = False
        self.last_face = None
        self.hover = False
        self.speaker = None
        self.buddy = tk.Toplevel(self.root,bg=INK,padx=4,pady=4)
        self.buddy.withdraw()
        self.buddy.overrideredirect(True)
        self.buddy.attributes("-topmost",True)
        self.sprite = tk.Canvas(self.buddy,width=76,height=76,bg=INK,highlightthickness=0,cursor="hand2")
        self.sprite.pack(side="right")
        self.sprite.bind("<ButtonPress-1>",self.pet_start)
        self.sprite.bind("<B1-Motion>",self.pet)
        self.sprite.bind("<ButtonRelease-1>",self.pet_finish)
        for face in (self.face,self.sprite):
            face.bind("<Enter>",lambda e:setattr(self,"hover",True))
            face.bind("<Leave>",lambda e:setattr(self,"hover",False))
        left = tk.Frame(self.buddy,bg=INK)
        left.pack(side="left",padx=(6,0))
        self.grip = tk.Label(left,bg=INK,fg=MINT,font=(FONT,10,"bold"),cursor="fleur",
                             anchor="w",width=21,text="⠿   Canopy Desk")
        self.grip.pack(fill="x")
        self.grip.bind("<Button-1>",self.drag_start)
        self.grip.bind("<B1-Motion>",self.drag)
        self.grip.bind("<ButtonRelease-1>",lambda e:self.save())
        controls = tk.Frame(left,bg=INK)
        controls.pack(fill="x",pady=(5,0))
        self.mic = tk.Label(controls,text="Listen",cursor="hand2",font=(FONT,10,"bold"),
                            bg=FIELD,fg=WHITE,padx=8,pady=5)
        self.mic.pack(side="left",fill="x",expand=True)
        self.mic.bind("<Button-1>",lambda e:self.mic_click())
        expand = tk.Label(controls,text="Open",cursor="hand2",fg=SUB,bg=INK,font=(FONT,10),padx=7,pady=5)
        expand.pack(side="left")
        expand.bind("<Button-1>",lambda e:self.open_panel())
        self.menu = tk.Menu(self.buddy,tearoff=False)
        for title,callback in [("Open Canopy",self.open_panel),("Catch a firefly",self.play),
                               ("Stop",self.stop),("Quit Canopy",self.close)]:
            self.menu.add_command(label=title,command=callback)
        for widget in (self.sprite,self.grip,self.buddy):
            widget.bind("<Button-3>",self.popup)
            if self.root.tk.call("tk","windowingsystem")=="aqua":
                widget.bind("<Button-2>",self.popup)
        self.buddy.update_idletasks()
        coords = self.settings.get("position")
        if not isinstance(coords,list) or len(coords)!=2 or not all(type(n)==int for n in coords):
            coords = [self.screen[2],48]
        self.place_buddy(*coords)
        if self.floating:
            self.root.withdraw()
            self.buddy.deiconify()
        self.animate()

    def popup(self,event):
        self.menu.tk_popup(event.x_root,event.y_root)
        return "break"

    def drag_start(self,event):
        self.offset = event.x_root-self.buddy.winfo_x(),event.y_root-self.buddy.winfo_y()

    def drag(self,event):
        self.place_buddy(event.x_root-self.offset[0],event.y_root-self.offset[1])

    def place_buddy(self,x,y):
        x=max(0,min(x,self.screen[2]-self.buddy.winfo_reqwidth()-12))
        y=max(0,min(y,self.screen[3]-self.buddy.winfo_reqheight()-12))
        self.settings["position"]=[x,y]
        self.buddy.geometry(f"+{x}+{y}")

    def open_panel(self):
        self.floating = False
        self.expand()
        self.save()

    def expand(self):
        self.playing = False
        self.buddy.withdraw()
        self.root.deiconify()
        self.root.lift()

    def float_panel(self):
        if self.stage!="idle":
            return
        self.floating = True
        self.root.withdraw()
        self.buddy.deiconify()
        self.save()

    def restore(self):
        if self.floating:
            self.root.withdraw()
            self.buddy.deiconify()
        else:
            self.expand()

    def mic_click(self):
        if self.stage=="idle":
            self.listen()
        else:
            self.stop()

    def react(self,kind):
        self.reaction = kind
        self.reaction_end = self.frame+19

    def play(self):
        if self.stage=="idle":
            self.playing = True
            self.play_end = self.frame+180
            self.grip.config(text="Catch the firefly")

    def fly(self):
        t=self.frame*.065 if self.motion.get() else 0.
        return 38+27*math.cos(t),38+27*math.sin(1.5*t)

    def pet_start(self,event):
        self.pet_distance = 0
        self.last_pet = (event.x,event.y)
        if self.playing and math.dist(self.fly(),self.last_pet)<14:
            self.playing = False
            self.react("caught")
            self.sync_buddy()
        else:
            self.react("pet")

    def pet(self,event):
        if not hasattr(self,"last_pet"):
            return
        self.pet_distance += math.dist(self.last_pet,(event.x,event.y))
        self.last_pet = event.x,event.y
        self.react("tickle" if self.pet_distance>100 else "pet")

    def pet_finish(self,event):
        if hasattr(self,"last_pet"):
            del self.last_pet

    def sync_buddy(self):
        if self.stage!="idle":
            self.playing = False
        if not self.playing:
            text=self.status.cget("text")
            self.grip.config(text="⠿  "+text)
        self.mic.config(text="Listen" if self.stage=="idle" else "Stop")

    def animate(self):
        self.frame+=1
        t=self.frame
        active = self.stage=="listening" and self.recording is not None
        speaking = self.speaker is not None and self.speaker.playing
        motion = self.motion.get()
        if self.playing and t>=self.play_end:
            self.playing=False
            self.sync_buddy()
        mood = self.reaction if t<self.reaction_end and not (active or speaking) else ""
        changing = active or speaking or self.hover or mood or self.playing
        state = (active,speaking,motion,self.hover,mood,self.playing)
        if changing or state!=self.last_face or t%70 in (0,1):
            level = self.speaker.level() if speaking else self.recording.level() if active else 0
            for c in (self.face,self.sprite):
                self.draw_face(c,t,mood,active,speaking,motion,level)
            self.last_face=state
        self.root.after(42 if changing and motion else 110,self.animate)

    def draw_face(self,c,t,mood,active,speaking,motion,level):
        c.delete("all")
        color = "#ffce83" if active else MINT
        c.create_oval(2,2,74,74,fill=FIELD,outline=color if active or speaking or self.hover else FIELD,width=2)
        bob = round(3*math.sin(t*(1.1 if mood=="tickle" else .35))) if motion and (active or speaking or self.hover or mood) else 0
        c.create_line(38,39+bob,38,58+bob,width=6,fill=color,capstyle="round")
        c.create_arc(10,12+bob,66,72+bob,start=0,extent=180,fill=color,outline="")
        c.create_arc(10,12+bob,66,72+bob,start=119,extent=61,fill="#80dbac" if not active else "#edaf65",outline="")
        for x in (28,48):
            if mood:
                c.create_arc(x-4,25+bob,x+4,32+bob,start=5,extent=170,style="arc",width=2,outline=INK)
            else:
                blink = motion and (t%70==0 or (self.hover and x==48 and not speaking))
                c.create_line(x,25+bob,x,26+bob if blink else 29+bob,fill=INK,width=3,capstyle="round")
            if mood or speaking:
                c.create_oval(x-4,32+bob,x+3,35+bob,fill="#ff9e88",outline="")
        if speaking or mood=="tickle":
            size=2+round(6*min(1,level/65)) if motion and speaking else 5
            c.create_oval(34,31+bob,42,31+bob+size,fill=INK,outline="")
            if size>=5:
                c.create_line(37,29+bob+size,39,29+bob+size,fill="#ff9e88",width=2)
        else:
            c.create_arc(33,28+bob,43,36+bob,start=190,extent=160,style="arc",width=2,outline=INK)
        if active:
            for i in range(5):
                h = 2 + (level/100 if motion else .3)*(7-abs(i-2)*2)
                c.create_line(26+6*i,62-h,26+6*i,62+h,fill=color,width=3)
        if mood:
            c.create_text(55,13+bob,text="★" if mood=="caught" else "♥",font=(FONT,15),fill="#ffb89d")
        if self.playing and c==self.sprite:
            x,y=self.fly()
            c.create_oval(x-8,y-8,x+8,y+8,fill="#fff494",outline="#c69132",width=2)
            c.create_oval(x-4,y-4,x,y,fill="white",outline="")
