# Canopy Desk

[Website and command guide](https://gabecodez.github.io/canopy-desk/) · [Release files](https://github.com/gabecodez/canopy-desk/releases/latest)

Open-source voice control for your desktop. Every desktop package includes offline US English speech recognition. You can use every feature locally, including screen analysis. The optional vision model needs a one-time download.

| Platform | Download | Start |
| --- | --- | --- |
| Windows x64 | [Canopy.exe](https://github.com/gabecodez/canopy-desk/releases/latest/download/Canopy.exe) | Double-click the file. |
| Mac with Apple Silicon | [Canopy-Mac-ARM64.zip](https://github.com/gabecodez/canopy-desk/releases/latest/download/Canopy-Mac-ARM64.zip) | Open the ZIP and move Canopy to Applications. |
| Linux x64 X11 | [Canopy-Linux-x64.tar.gz](https://github.com/gabecodez/canopy-desk/releases/latest/download/Canopy-Linux-x64.tar.gz) | Extract the archive and open Canopy. |

Preview builds. Windows is unsigned. macOS is ad-hoc signed and unnotarized. System security settings may prevent launch. Grant microphone access when prompted. On Mac also allow Accessibility and Input Monitoring, and Screen Recording for vision. Restart after permission changes. Use Fn with the shortcuts if your keyboard defaults to media controls. Wayland is unsupported.

## First minute

1. Focus a blank document. Tap F8 and say **type hello world**.
2. Tap F8 again and say **select all**.
3. Try **show grid**, **zoom five**, then **move two**. Say **click two** instead to click the center of the top middle region.
4. F10 stops listening and cancels pending work. Direct commands execute immediately. Keep listening has no wake word, so nearby speech can trigger actions.

## Visual assistance

- **On-device vision** runs Qwen3-VL 2B Q8 via llama.cpp on your computer. Select it and click **Download local vision** once. Leave the app open for the roughly 2.3 GB transfer from GitHub and Hugging Face. Files are checked against pinned SHA-256 hashes. After setup, inference works offline. The local server runs on loopback and exits when the app closes. Older CPUs, low memory and older Linux distributions may prevent model startup.
- **Local server** connects to your own loopback Chat Completions endpoint, including Ollama. Ensure your server processes requests locally.
- **BYOK** uses an HTTPS vision provider and a session-only key. Only this mode requires a provider account. Check the endpoint and costs.

Say **assist find the search box**. F9 approves sharing the desktop, goal and action history with your selected model for up to 12 rounds. Each proposed step requires separate approval. Check focus and pointer location before approving. Models can misread screens. Avoid terminals, password prompts and private notifications. F10 cannot undo past actions or recall requests. Use a single display.

The optional model files live in the .canopy-desk/vision-b13638 folder inside your home folder. Close the app before deleting that folder to reclaim space.

## Development

[Build instructions](portable/README.md) · [Packaging workflow](.github/workflows/bundle.yml)

The portable Python code powers all three downloads starting in v0.3.0. The original Windows C# edition remains available in the repository and v0.2.0 release.

Canopy is independent MIT-licensed software. Bundled components retain their licenses. See [notices](portable/NOTICE.txt), [Vosk models](https://alphacephei.com/vosk/models), [llama.cpp](https://github.com/ggml-org/llama.cpp) and [Qwen model](https://huggingface.co/ggml-org/Qwen3-VL-2B-Instruct-GGUF).
