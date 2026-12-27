# Building Canopy Desk

Use a current stable Rust toolchain with Cargo. The desktop client uses eframe with OpenGL, Enigo for input, PortAudio for sound, Vosk with a Parakeet CTC second pass for recognition, and the Piper Jenny (Dioco) voice. The neural models use the pinned [sherpa-onnx 1.12.23 C API](https://github.com/k2-fsa/sherpa-onnx/releases/tag/v1.12.23). Its ABI layouts in src/audio/neural/config.rs must match the packaged library. Linux requires X11, libX11 development files, libxkbcommon, libxkbcommon-x11-0, libportaudio2 and libflite1. Use the MSVC toolchain on Windows or Xcode Command Line Tools on macOS.

Run these commands in the desktop folder.

```sh
cargo fmt --check
cargo test --locked
cargo build --release --locked
```

[Bundle](../.github/workflows/bundle.yml) builds and tests native packages for Linux x64, Windows x64 and Apple Silicon. The Bash packaging script fetches checksum-pinned native libraries and the speech model, and adds the icons, launcher and notices. On Linux run `RUNNER_OS=Linux bash package.sh` with curl, unzip, bzip2, Xvfb and xauth installed. Keep the resources in the extracted folder next to the binary. On macOS they live in Contents/Resources.

* `--verify` loads the bundled speech backend without recording. On Windows and Linux it also synthesizes a short sample without playing it.
* `--verify-voice` synthesizes and transcribes a test phrase in memory, without opening a sound device. This tests both runtimes, not word accuracy.
* `--prepare-lesson` writes the eight fixed English guidance and greeting clips to the package’s voice folder. Run at package time before signing. User audio is never used to generate these clips.
* `--test-suggestion` exercises the installed on-device model on a fixed browser phrase without running a shortcut.
* `--check-app "LibreOffice"` prints matching desktop entries on a console build without launching them.
* `--smoke` exercises missed commands, grid, pointer motion, speech previews, panel, settings, review, cancellation and editing a proposed screen task. Use only in a disposable display because it moves the pointer. Linux CI uses Xvfb.
* `--test-model` asks a sample text question using the optional local Qwen installation.

Setup starts with the microphone closed. Only the voice lesson and explicit listening choices activate it during onboarding. The lesson uses a restricted vocabulary and a separate event handler with no path to native input. After setup, launch listening follows the saved preference. The verification, lookup, model test and smoke modes never open a microphone stream. The renderer owns command scheduling and approvals. The microphone reader sends 20 ms blocks through a bounded channel to a decoder. The reader reuses returned blocks without waiting for the decoder. Only complete results enter the router. Optional Vosk partial results refresh the panel at most five times a second. The UI ignores stale audio events and cancelled model or catalog jobs. The normal Vosk decoder resets between utterances and is replaced on a sample rate change. Approvals and controls use fresh decoders. Unclear or open-ended phrases can receive a second local decoding pass from [NVIDIA Parakeet](https://huggingface.co/nvidia/parakeet-tdt_ctc-110m). Both neural models use one CPU thread each. The second decoder loads during ordinary listening and [Jenny (Dioco)](https://github.com/dioco-group/jenny-tts-dataset) warms in the background when spoken replies and the natural voice are enabled. Short unknown phrases can also be decoded again from memory with a restricted vocabulary. Uncertain launches, web addresses, new tabs or windows, moves and numbered clicks require review. Other uncertain actions are skipped unless the relevant review switch is enabled. Review uses a fresh unrestricted final transcript and a second check for negation. The voice worker renders replies in phrases, up to 700 characters per reply. Only fixed prompts are cached. Continuous speech playback listens only for interruption commands. The model worker uses the endpoint approved for the task and a separate action validator. Esc invalidates outstanding work and stops further input.
