# Canopy Desk

[Website and command guide](https://getcanopydesk.app/) · [Release files](https://github.com/gabecodez/canopy-desk/releases/latest)

A floating voice and text control for your desktop, written in Rust. Every desktop package includes offline US English speech recognition. Desktop shortcuts, the companion and pointer controls run locally. Optional local questions and vision need a one-time model download. Online searches require internet.

| Platform | Download | Start |
| --- | --- | --- |
| Windows x64 | [Canopy-Windows-x64.zip](https://github.com/gabecodez/canopy-desk/releases/latest/download/Canopy-Windows-x64.zip) | Extract the ZIP, then open Canopy.exe. Keep the folder together. |
| Mac with Apple Silicon | [Canopy-Mac-ARM64.zip](https://github.com/gabecodez/canopy-desk/releases/latest/download/Canopy-Mac-ARM64.zip) | Open the ZIP and move Canopy to Applications. |
| Linux x64 X11 | [Canopy-Linux-x64.tar.gz](https://github.com/gabecodez/canopy-desk/releases/latest/download/Canopy-Linux-x64.tar.gz) | Extract the archive and run Canopy inside its folder. Keep the folder together. Run add-to-menu.sh for an optional launcher icon. |

Preview builds. Windows is unsigned. macOS is ad-hoc signed and unnotarized. System security settings may prevent launch. Grant microphone access when prompted. On Mac also allow Accessibility and Input Monitoring, and Screen Recording for vision. Restart after permission changes. If the Mac app cannot start, grant Accessibility and Input Monitoring in System Settings and reopen it. Linux requires X11 and libxkbcommon-x11. Wayland is unsupported.

## First launch

On first launch, including after an upgrade to 0.8, select your shortcuts, appearance, audio and approval preferences. The microphone stays off during setup and grid practice. **Listen when Canopy opens** is selected by default. Choose **Start listening** to begin, or clear that setting and choose **Open Canopy**. Your choices are saved on this device.

**There is no wake word.** Nearby speech can trigger actions and approve a pending request. Click the pointer button to toggle continuous listening. Say **stop** or press **Esc** to stop listening and cancel remaining work. In continuous mode, **stop talking** interrupts a spoken reply while leaving listening on. Use **Esc** during a short action or if the microphone is unavailable. Stopping cannot undo a click or recall sent data.

| Action | Default |
| --- | --- |
| Talk once after stopping continuous listening | Hold **Right Ctrl** on Linux or Windows, **Right Option** on Mac. Wait for Listening, speak and release. |
| Approve the current prompt | Say **approve** while the review microphone is on, click **Approve** or press **Left Ctrl+Space**. |
| Skip a request | Say **skip** during review, or click **Skip**. Skipping a model step ends that task. |
| Stop | **Esc** or **stop** while listening. |

Use **… → Settings** to change the talk button, select Hold, Tap once or Continuous, or switch approval and stop to **F9 / F10**. Esc remains available. Other apps or the operating system can use the same shortcuts. On X11, Canopy reserves the approval shortcut only during review when available. If a shortcut conflicts, use the on-screen button or voice. Held commands time out after 30 seconds. **Pointer commands only** limits speech to pointing, scrolling, marks and stopping.

## Point with the grid

Choose **Settings → Practice the grid** to repeat the lesson without controlling other apps. In continuous mode, say each command separately. Wait for the lines to change before saying the next number.

1. **Show grid** divides your screen into three rows numbered 1–3, 4–6 and 7–9 from left to right.
2. **Zoom five** puts a new grid inside the middle box. Zoom again for a smaller target.
3. **Click two** clicks the center of the new top-middle box. **Move two** points there without clicking. Either command closes the grid.
4. **Hide grid** cancels. **Show grid** resets to the whole screen.

Say **move five two** to point directly using two to four numbers. **Mark one** remembers the current position and **return one** moves there. Slots 1–9 store fixed positions until **clear marks** or quit.

The pointer travels from the panel to the target. A click triggers a bounce and a brief ripple. The effect samples up to 172 × 172 screen points locally around the target, holds pixels in memory and never sends them to a model. On Mac it uses existing screen permission. Turn off **Smooth pointer and animations** for instant movement without sampling. Some programs can display their own cursor. Use the primary display.

## Requests and approvals

- **Ask before routine actions** starts off. Enable it to review direct clicks, typing, shortcuts, searches, app launches, local model questions and model movements. Uncertain instructions that would act without review are skipped. Grid display and zoom can still work after a recognition retry.
- **Ask before sensitive actions** starts on. This covers sharing the desktop, questions sent to a separate server and model clicks, typing and keystrokes. Turning this off allows those actions without a Canopy prompt, including screen sharing with the selected hosted provider.
- In continuous mode, Canopy listens for a response for up to 15 seconds per prompt. Say **approve** alone. If the microphone is off, press the talk button to start voice review. Unclear approvals leave the request pending. Choose **Edit** to correct a request.
- Click the keyboard button to type. Choose **Command**, **Ask** or **Screen task**, then press Enter or click **Send**. Typing stops listening. For a direct typed shortcut or dictation, switch to the target app within 1.8 seconds. Drag the panel text to move it. Click **…** to expand and **×** to collapse.

## Local requests

- **What time is it**, **what day is it** and **what can you do** work offline. Turn off **Read replies aloud** for silent replies.
- Say **open** followed by the installed app’s name. One exact match opens directly by default. For partial or multiple matches use the full name, or turn on routine approval to pick an app.
- **Select everything then copy it** runs in the focused app. You can chain up to four editing, navigation or scrolling actions. A phrase beginning with **type** stays literal.
- **Scroll down three times** accepts counts from one to nine.

## Questions and searches

- **Search YouTube for cooking lessons**, **find libraries on maps** and **search Wikipedia for oak trees** open the selected site. Both typed and spoken searches open directly unless routine approval is on. **Search for** uses Google.
- **Find an umbrella on Amazon that is blue** searches for “blue umbrella” on Amazon.com. It does not purchase anything. This search needs no model.
- **Ask why does it rain** sends only the question to the selected model. Separate servers ask for approval by default. The reply is text only and cannot run commands. Use the **ask** prefix for arbitrary questions.

## Visual assistance

- **On this device** runs Qwen3-VL 2B Q8 via llama.cpp on your computer. Select it and click **Download Qwen** once. Leave the app open for the roughly 2.3 GB transfer from GitHub and Hugging Face. Files are checked against pinned SHA-256 hashes. Retry interrupted downloads to resume where supported. After setup, inference works offline. Use Warm up Qwen before your first request or Unload model to release memory. The local server runs on loopback and exits when the app closes. For on-device vision, large screenshots are reduced to 768 pixels on the long side. Zoom in on small text. Older CPUs, low memory and older Linux distributions may prevent model startup.
- **Local server** connects to your own loopback Chat Completions endpoint, including Ollama. Ensure your server processes requests locally.
- **Hosted API** uses an HTTPS vision provider and a session-only key. Only this mode requires a provider account. Check the endpoint and costs.

Say **assist find the search box**. A task shares the desktop, goal and action history with the selected model for up to 12 rounds. The panel briefly hides during captures. By default, movement, scrolling and waiting can proceed after sharing is approved. Clicks, typing and keystrokes prompt separately. A ring marks proposed pointer targets before review. Enable both approval switches to check every step. Check focus and pointer location before approving. Models can misread screens. Avoid terminals, password prompts and private notifications. On X11, a screen task can capture all monitors on the same desktop.

The optional model files live in the .canopy-desk/vision-b13638 folder inside your home folder. Close the app before deleting that folder to reclaim space.

## Development

[Build instructions](desktop/README.md) · [Packaging workflow](.github/workflows/bundle.yml)

The desktop UI, hotkeys, audio pipeline, command parser, application catalog, pointer, approvals, model management and network requests use Rust. Native libraries provide voice recognition and audio I/O. Linux includes Flite for spoken replies. Windows and macOS use system voices. Optional on-device questions and vision use llama.cpp. The earlier Python and C# implementations remain available in [the 0.5 source tree](https://github.com/gabecodez/canopy-desk/tree/945ad39426dd3339836a52836ac8f4a3ba954c1e).

Canopy is independent MIT-licensed software. Bundled components retain their licenses. See [notices](desktop/NOTICE.txt), [Vosk models](https://alphacephei.com/vosk/models), [llama.cpp](https://github.com/ggml-org/llama.cpp) and [Qwen model](https://huggingface.co/ggml-org/Qwen3-VL-2B-Instruct-GGUF).
