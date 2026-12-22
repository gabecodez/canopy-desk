# Canopy Desk for macOS and Linux

Source preview. Use a single display, a US English speech model and Python 3.11 with Tk. No account required. You can try typed commands before installing a speech model.

## macOS

Install Python 3.11 from [Python.org](https://www.python.org/downloads/macos/) with its bundled Tk. Run the commands below from Terminal. Allow the running terminal or Python app access to Microphone, Accessibility and Input Monitoring in Privacy & Security. Vision also requires Screen Recording. Restart the app after changing permissions. Depending on your keyboard, hold Fn to use F8–F10.

## Linux

Use a desktop session running X11. On Debian 12 install dependencies with `sudo apt install python3 python3-venv python3-tk libportaudio2 unzip`. Wayland is unsupported. Use the normal desktop account.

## Launch

Download the [portable source archive](https://github.com/gabecodez/canopy-desk/releases/latest/download/Canopy-portable.zip) and extract it. From the folder containing canopy.py run the following commands. Use python3.11 in place of python3 if necessary.

```sh
python3 -m venv .venv
.venv/bin/python -m pip install -r requirements.txt
.venv/bin/python canopy.py
```

On subsequent launches only the last line is needed. Download and extract [Vosk small US English](https://alphacephei.com/vosk/models/vosk-model-small-en-us-0.15.zip). Use **Choose unpacked Vosk speech model** and select the folder containing am and conf. The folder path is saved in ~/.canopy-desk.json. Audio stays local.

## Try it

Focus a blank text document and press F8. Say **type hello world** and pause. For typed commands, press Return and switch to your target within two seconds. Try **show grid**, **zoom five**, **move two**. Use **click two** instead to click. With Keep listening enabled you can issue commands in succession without a wake word. Background speech may trigger real actions. F10 disarms listening and discards pending proposals. It cannot undo input or recall requests already sent.

- Editing supports copy, cut, paste, undo, save, find, select all, bold, italic, underline and print.
- Navigation supports new window, new tab, address bar, refresh, enter, tab, space, escape, backspace, left, right, up, down, home and end.
- Pointer controls include click, double click, right click, scroll up and scroll down.
- Vision uses **assist** followed by a goal. Select Local vision for a loopback server or BYOK for HTTPS. See the [model guide](https://github.com/gabecodez/canopy-desk#visual-assistance) on GitHub. F9 approves sharing the desktop for up to 12 rounds, then approves one action at a time. Check the active window and pointer before approving. The panel hides before input and capture. Avoid private content, password prompts and terminals. Only use trusted servers. Credentials are held in memory.

Run `.venv/bin/python -m unittest` for parser tests. The X11 smoke test moves the mouse in a disposable virtual display. Run it with `xvfb-run -a .venv/bin/python canopy.py --smoke`.

