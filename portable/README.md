# Developer setup

For normal use get a [prebuilt app](https://github.com/gabecodez/canopy-desk/releases/latest). These instructions are only for development.

Use Python 3.11 with Tk. Linux also requires X11 and PortAudio. Run from the portable directory in a virtual environment.

```sh
python -m pip install -r requirements.txt
python -m unittest
python canopy.py
```

When running from source, select an extracted [Vosk US English model](https://alphacephei.com/vosk/models/vosk-model-small-en-us-0.15.zip) on first launch. Bundled builds locate the model automatically.

To reproduce packages see [Bundle](../.github/workflows/bundle.yml). Use a clean checkout. The build script downloads the verified speech model, generates the PyInstaller application and writes to dist. The --verify flag loads the bundled model and writes verified.txt in the current working directory. Run --smoke only in a disposable desktop session because it moves the pointer.
