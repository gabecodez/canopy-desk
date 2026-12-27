# Building Canopy Desk

Use a current stable Rust toolchain with Cargo. The desktop client uses eframe with OpenGL, Enigo for input, PortAudio for sound, Vosk for US English speech recognition, and a native voice on each platform. Linux requires X11, libX11 development files, libxkbcommon, libxkbcommon-x11-0, libportaudio2 and libflite1. Use the MSVC toolchain on Windows or Xcode Command Line Tools on macOS.

Run these commands in the desktop folder.

```sh
cargo fmt --check
cargo test --locked
cargo build --release --locked
```

[Bundle](../.github/workflows/bundle.yml) builds and tests native packages for Linux x64, Windows x64 and Apple Silicon. The Bash packaging script fetches checksum-pinned native libraries and the speech model, and adds the icons, launcher and notices. On Linux run `RUNNER_OS=Linux bash package.sh` with curl, unzip, Xvfb and xauth installed. Keep the resources in the extracted folder next to the binary. On macOS they live in Contents/Resources.

* `--verify` loads the bundled speech backend without recording. On Windows and Linux it also synthesizes a short sample without playing it.
* `--check-app "LibreOffice"` prints matching desktop entries on a console build without launching them.
* `--smoke` exercises missed commands, grid, pointer motion, speech previews, panel, settings, review, cancellation and editing a proposed screen task. Use only in a disposable display because it moves the pointer. Linux CI uses Xvfb.
* `--test-model` asks a sample text question using the optional local Qwen installation.

Setup starts with the microphone closed. After setup, launch listening follows the saved preference. The verification, lookup, model test and smoke modes never open a microphone stream. The renderer owns command scheduling and approvals. The microphone reader sends 20 ms blocks through a bounded channel to a decoder. The reader reuses returned blocks without waiting for the decoder. Only complete results enter the router. Optional Vosk partial results refresh the panel at most five times a second. The UI ignores stale audio events and cancelled model or catalog jobs. Short unknown phrases can be decoded again from memory with a restricted vocabulary. Uncertain actionable requests are skipped unless the relevant review switch is enabled. Review uses a fresh unrestricted final transcript and a second check for negation. Continuous speech playback listens only for interruption commands. The model worker uses the endpoint approved for the task and a separate action validator. Esc invalidates outstanding work and stops further input.
