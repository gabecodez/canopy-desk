# Developer setup

For normal use get a [prebuilt app](https://github.com/gabecodez/canopy-desk/releases/latest). For development use Python 3.11 with Tk and stable Rust with Cargo. Linux also requires X11 and PortAudio. Install libflite1 on Linux for voice output. The Linux distribution includes the Flite voice. macOS and Windows use system voices. Run from the portable directory in a virtual environment.

```sh
python -m pip install -r requirements.txt
cargo test --locked --manifest-path voice/Cargo.toml
cargo build --release --locked --manifest-path voice/Cargo.toml
python -m unittest
python canopy.py
```

Select an extracted [Vosk US English model](https://alphacephei.com/vosk/models/vosk-model-small-en-us-0.15.zip) in Settings on first launch. Bundled builds locate it automatically.

The Python shell owns the desktop, hotkeys, model and sound device. The release Rust library reads 20 ms blocks directly from PortAudio, meters input and feeds Vosk from a bounded queue. The speech worker keeps the handles alive through the native call. Release drains queued audio. Rust retains up to six seconds of samples for a single in-memory recognition retry and parses commands through a JSON boundary. The reply voice sends 16-bit PCM to Rust for resampling and playback. The floating sprout uses the playback meter for mouth movement. F10 invalidates pending results. Test the native bridge whenever upgrading sounddevice or Vosk because it uses their CFFI handles. Pointer focus uses the bundled small model's dynamic vocabulary support.

See [Bundle](../.github/workflows/bundle.yml) for packaging. Use a clean checkout. The build script downloads the verified speech model and writes the PyInstaller app to dist. Run python art.py to regenerate icon files. The --verify flag loads the native library and speech model and writes verified.txt. Run --smoke only in a disposable desktop session because it moves the pointer.
