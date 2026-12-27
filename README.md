# Canopy Desk

[Website and command guide](https://getcanopydesk.app/) · [Release files](https://github.com/gabecodez/canopy-desk/releases/latest)

A floating voice and text control for your desktop, written in Rust. Every desktop package includes offline US English speech recognition. Desktop shortcuts, the companion and pointer controls run locally. Optional local questions and vision need a one-time model download. Online searches require internet.

| Platform | Download | Start |
| --- | --- | --- |
| Windows x64 | [Canopy-Windows-x64.zip](https://github.com/gabecodez/canopy-desk/releases/latest/download/Canopy-Windows-x64.zip) | Extract the ZIP, then open Canopy.exe. Keep the folder together. |
| Mac with Apple Silicon | [Canopy-Mac-ARM64.zip](https://github.com/gabecodez/canopy-desk/releases/latest/download/Canopy-Mac-ARM64.zip) | Open the ZIP and move Canopy to Applications. |
| Linux x64 X11 | [Canopy-Linux-x64.tar.gz](https://github.com/gabecodez/canopy-desk/releases/latest/download/Canopy-Linux-x64.tar.gz) | Extract the archive and run Canopy inside its folder. Keep the folder together. Run add-to-menu.sh for an optional launcher icon. |

Preview builds. Windows is unsigned. macOS is ad-hoc signed and unnotarized. System security settings may prevent launch. Grant microphone access when prompted. On Mac also allow Accessibility and Input Monitoring, and Screen Recording for vision. Restart after permission changes. Use Fn with the shortcuts if your keyboard defaults to media controls. Linux requires X11 and libxkbcommon-x11. Wayland is unsupported.

## First minute

Click the character in the floating panel to **keep listening**. An unknown command or a pause leaves the session on. Listening pauses during approval and while Canopy speaks or acts. Click again, say **stop** between commands or press **F10** to stop. There is no wake word. Nearby speech can trigger actions. A microphone failure ends the session.

**Want to check what Canopy heard?** The floating panel previews speech as you talk. Open the full panel to see longer phrases. In Settings, turn on **Review spoken actions before running** to confirm commands like clicks, keystrokes and dictation. Stop and cancel still work immediately. Use **Edit** to fix a misheard request before sending it again. The keyboard button also opens a missed command for editing when there is no unsent draft.

**Prefer to type?** Click the keyboard beside the character. Choose **Command** and type a request such as “open LibreOffice” or “find a blue umbrella on Amazon”. Press Enter or click **Send**. Typing stops listening. An unrecognized command stays in the field so you can edit it. For shortcuts or dictation, switch to the target app within 1.8 seconds. You can type “show grid”, then “zoom 5”, then “move 2” as separate commands.

Choose **Ask** for a question or **Screen task** for a direction such as “find the search box”. Both use your selected model and require approval. Screen tasks also require approval for every proposed action.

Drag the text area to move the panel. Use **…** to expand and **×** to return to the floating view. To speak one command at a time, hold F8.

1. Focus a blank document. Hold F8, wait for **Listening**, say **type hello world**, then release.
2. Hold F8 again and say **select all**. Direct commands execute immediately. F10 stops listening and cancels pending work.
3. Say **show grid**, **zoom five**, then **move two**. Thin lines and numbered badges leave your desktop visible and clickable. A mint ring follows the pointer as it glides. To skip the overlay, say **move five two** in one breath. Use two to four numbers to point at nested cells without clicking.
4. Say **mark one** to remember the current pointer position. **Return one** points there again. Use slots one through nine. These are fixed positions, even when a window moves. **Clear marks** or quit to forget them.

Open **Settings → Talk button** to choose a function key, right modifier or supported mouse button. The setting is saved on this device. F9 and F10 remain reserved. The button still performs its normal function in other apps, so choose an unused one. Settings offers **Hold**, **Tap once** and **Continuous** modes. **Pointer commands only** narrows speech to the grid, marks, clicks and scrolling. Turn it off for dictation and questions. Held commands time out after 30 seconds. Disable motion to hide the animated pointer guide.

## Local requests

- **What time is it**, **what day is it** and **what can you do** work offline out of the box. The pointer character speaks replies with a local voice. Turn off **Read replies aloud** for private or quiet use. F10 interrupts playback.
- **Open LibreOffice**, **launch Firefox** or say **open** followed by another installed app’s name. Canopy matches shortcuts in the Windows Start menu, macOS applications and Linux desktop entries. Linux uses the system gio command. The first result is selected. Check its name and path, choose another if needed and press **F9**. Canopy never treats an app name as a shell command.
- **Select everything then copy it** proposes a sequence. Review all steps and the target before F9. Chains support up to four editing, navigation or scrolling actions. A phrase beginning with **type** stays literal.
- **Scroll down three times** accepts counts from one to nine.
- Canopy retries missed short commands in memory with a smaller vocabulary and asks for confirmation before acting on a recovered instruction. Check uncertain dictation before approving it.

## Questions and searches

- **Search YouTube for cooking lessons**, **find libraries on maps** and **search Wikipedia for oak trees** open the selected site after approval. **Search for** uses Google.
- **Find an umbrella on Amazon that is blue** previews a search for “blue umbrella”. F9 opens Amazon.com in your browser. It does not purchase anything. This search needs no model.
- **Ask why does it rain** sends only the question to the selected model after F9 approval. The reply is text only and cannot run commands. Use the **ask** prefix for arbitrary questions.

## Visual assistance

- **On this device** runs Qwen3-VL 2B Q8 via llama.cpp on your computer. Select it and click **Download Qwen** once. Leave the app open for the roughly 2.3 GB transfer from GitHub and Hugging Face. Files are checked against pinned SHA-256 hashes. Retry interrupted downloads to resume where supported. After setup, inference works offline. Use Warm up Qwen before your first request or Unload model to release memory. The local server runs on loopback and exits when the app closes. For on-device vision, large screenshots are reduced to 768 pixels on the long side. Zoom in on small text. Older CPUs, low memory and older Linux distributions may prevent model startup.
- **Local server** connects to your own loopback Chat Completions endpoint, including Ollama. Ensure your server processes requests locally.
- **Hosted API** uses an HTTPS vision provider and a session-only key. Only this mode requires a provider account. Check the endpoint and costs.

Say **assist find the search box**. F9 approves sharing the desktop, goal and action history with your selected model for up to 12 rounds. Each proposed step requires separate approval. A ring marks the proposed pointer target before the cursor moves. Use **Edit** to revise the goal and request fresh screen access, or press your talk button during a proposal to cancel it and start a new request. Check focus and pointer location before approving. Models can misread screens. Avoid terminals, password prompts and private notifications. F10 cannot undo past actions or recall requests. Use a single display. On X11, capture can include all monitors in the same desktop.

The optional model files live in the .canopy-desk/vision-b13638 folder inside your home folder. Close the app before deleting that folder to reclaim space.

## Development

[Build instructions](desktop/README.md) · [Packaging workflow](.github/workflows/bundle.yml)

The desktop UI, hotkeys, audio pipeline, command parser, application catalog, pointer, approvals, model management and network requests use Rust. Native libraries provide voice recognition and audio I/O. Linux includes Flite for spoken replies. Windows and macOS use system voices. Optional on-device questions and vision use llama.cpp. The earlier Python and C# implementations remain available in [the 0.5 source tree](https://github.com/gabecodez/canopy-desk/tree/945ad39426dd3339836a52836ac8f4a3ba954c1e).

Canopy is independent MIT-licensed software. Bundled components retain their licenses. See [notices](desktop/NOTICE.txt), [Vosk models](https://alphacephei.com/vosk/models), [llama.cpp](https://github.com/ggml-org/llama.cpp) and [Qwen model](https://huggingface.co/ggml-org/Qwen3-VL-2B-Instruct-GGUF).
