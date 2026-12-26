# Canopy Desk

[Website and command guide](https://gabecodez.github.io/canopy-desk/) · [Release files](https://github.com/gabecodez/canopy-desk/releases/latest)

Open-source voice control for your desktop. Every desktop package includes offline US English speech recognition. Desktop shortcuts, the companion and pointer controls run locally. Optional local questions and vision need a one-time model download. Online searches require internet.

| Platform | Download | Start |
| --- | --- | --- |
| Windows x64 | [Canopy.exe](https://github.com/gabecodez/canopy-desk/releases/latest/download/Canopy.exe) | Double-click the file. |
| Mac with Apple Silicon | [Canopy-Mac-ARM64.zip](https://github.com/gabecodez/canopy-desk/releases/latest/download/Canopy-Mac-ARM64.zip) | Open the ZIP and move Canopy to Applications. |
| Linux x64 X11 | [Canopy-Linux-x64.tar.gz](https://github.com/gabecodez/canopy-desk/releases/latest/download/Canopy-Linux-x64.tar.gz) | Extract the archive and run Canopy inside its folder. Keep the folder together. Run add-to-menu.sh for an optional launcher icon. |

Preview builds. Windows is unsigned. macOS is ad-hoc signed and unnotarized. System security settings may prevent launch. Grant microphone access when prompted. On Mac also allow Accessibility and Input Monitoring, and Screen Recording for vision. Restart after permission changes. Use Fn with the shortcuts if your keyboard defaults to media controls. Wayland is unsupported.

## First minute

The floating sprout appears near the top right. Drag the text handle to move it. Click **Listen** for one command or **Open** for the panel. Use **Float** to return. Pet the floating sprout, rub back and forth to tickle it, or right-click for **Catch a firefly**. Playing never starts the microphone.

1. Focus a blank document. Hold F8, wait for **Listening**, say **type hello world**, then release.
2. Hold F8 again and say **select all**. Direct commands execute immediately. F10 stops listening and cancels pending work.
3. Say **show grid**, **zoom five**, then **move two**. To skip the overlay, say **move five two** in one breath. Use two to four numbers to point at nested cells without clicking.
4. Say **mark one** to remember the current pointer position. **Return one** points there again. Use slots one through nine. These are fixed positions, even when a window moves. **Clear marks** or quit to forget them.

Open **Settings → Talk button** to choose a function key, right modifier or supported mouse button. The setting is saved on this device. F9 and F10 remain reserved. The button still performs its normal function in other apps, so choose an unused one. Settings offers tap-to-talk, continuous listening and Pointer focus. Continuous listening has no wake word, so nearby speech can trigger actions. Pointer focus narrows speech to the grid, marks, clicks and scrolling. Turn it off for dictation and questions. Held commands time out after 30 seconds. Disable motion to hide the animated pointer guide.

## Local requests

- **What time is it**, **what day is it** and **what can you do** work offline out of the box. The sprout speaks replies with a local voice. Turn off **Read replies aloud** for private or quiet use. F10 interrupts playback.
- **Please open the calculator**, **open the text editor** and **open the downloads folder** show a preview. F9 approves. Exact app availability depends on your system.
- **Select everything then copy it** proposes a sequence. Review all steps and the target before F9. Chains support up to four editing, navigation or scrolling actions. A phrase beginning with **type** stays literal.
- **Scroll down three times** accepts counts from one to nine.
- Canopy retries missed short commands in memory with a smaller vocabulary and asks for confirmation before acting on a recovered instruction. Check uncertain dictation before approving it.

## Questions and searches

- **Search YouTube for cooking lessons**, **find libraries on maps** and **search Wikipedia for oak trees** open the selected site after approval. **Search for** uses Google.
- **Find an umbrella on Amazon that is blue** previews a search for “blue umbrella”. F9 opens Amazon.com in your browser. It does not purchase anything. This search needs no model.
- **Ask why does it rain** sends only the question to the selected model after F9 approval. The reply is text only and cannot run commands. Use the **ask** prefix for arbitrary questions.
- Type a request in the panel and press Enter to run it after two seconds. Switch focus to the target window for direct desktop actions.

## Visual assistance

- **On-device vision** runs Qwen3-VL 2B Q8 via llama.cpp on your computer. Select it and click **Download local vision** once. Leave the app open for the roughly 2.3 GB transfer from GitHub and Hugging Face. Files are checked against pinned SHA-256 hashes. Retry interrupted downloads to resume where supported. After setup, inference works offline. Use Warm up vision before your first request or Unload vision to release memory. The local server runs on loopback and exits when the app closes. Older CPUs, low memory and older Linux distributions may prevent model startup.
- **Local server** connects to your own loopback Chat Completions endpoint, including Ollama. Ensure your server processes requests locally.
- **BYOK** uses an HTTPS vision provider and a session-only key. Only this mode requires a provider account. Check the endpoint and costs.

Say **assist find the search box**. F9 approves sharing the desktop, goal and action history with your selected model for up to 12 rounds. Each proposed step requires separate approval. Check focus and pointer location before approving. Models can misread screens. Avoid terminals, password prompts and private notifications. F10 cannot undo past actions or recall requests. Use a single display.

The optional model files live in the .canopy-desk/vision-b13638 folder inside your home folder. Close the app before deleting that folder to reclaim space.

## Development

[Build instructions](portable/README.md) · [Packaging workflow](.github/workflows/bundle.yml)

Rust handles audio capture, buffering, metering, recognition replay, local command routing, voice resampling and playback. Python handles the desktop UI, shortcuts, model requests and packaging. The original Windows C# edition remains available in the repository and v0.2.0 release.

Canopy is independent MIT-licensed software. Bundled components retain their licenses. See [notices](portable/NOTICE.txt), [Vosk models](https://alphacephei.com/vosk/models), [llama.cpp](https://github.com/ggml-org/llama.cpp) and [Qwen model](https://huggingface.co/ggml-org/Qwen3-VL-2B-Instruct-GGUF).
