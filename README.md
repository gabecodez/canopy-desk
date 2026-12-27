# Canopy Desk

[Website and command guide](https://getcanopydesk.app/) · [Release files](https://github.com/gabecodez/canopy-desk/releases/latest)

A floating voice and text control for your desktop, written in Rust. Every desktop package includes offline US English speech recognition. Desktop shortcuts, the companion and pointer controls run locally. Optional local questions and vision need a one-time model download. Online searches require internet.

| Platform | Download | Start |
| --- | --- | --- |
| Windows x64 | [Canopy-Windows-x64.zip](https://github.com/gabecodez/canopy-desk/releases/latest/download/Canopy-Windows-x64.zip) | Extract the ZIP, then open Canopy.exe. Keep the folder together. |
| Mac with Apple Silicon | [Canopy-Mac-ARM64.zip](https://github.com/gabecodez/canopy-desk/releases/latest/download/Canopy-Mac-ARM64.zip) | Open the ZIP and move Canopy to Applications. |
| Linux x64 X11 | [Canopy-Linux-x64.tar.gz](https://github.com/gabecodez/canopy-desk/releases/latest/download/Canopy-Linux-x64.tar.gz) | Extract the archive and run Canopy inside its folder. Keep the folder together. Run add-to-menu.sh for an optional launcher icon. |

Preview builds. Windows is unsigned and requires the Microsoft Visual C++ x64 runtime. macOS is ad-hoc signed and unnotarized. System security settings may prevent launch. Grant microphone access when prompted. On Mac also allow Accessibility and Input Monitoring, and Screen Recording for vision. Restart after permission changes. If the Mac app cannot start, grant Accessibility and Input Monitoring in System Settings and reopen it. Linux requires X11 and libxkbcommon-x11. Wayland is unsupported.

## First launch

Canopy runs one desktop instance per user. Opening it again brings back the existing panel without starting a second microphone listener. The operating system releases the lock on exit, including after a crash.

On first launch of 0.9, choose dark mode, launch listening and spoken replies. **Listen when Canopy opens** is selected by default on a new installation. The mic stays closed until you choose the voice lesson or start listening. To keep it off, clear launch listening and choose **Skip · Open Canopy**. Preferences are saved on this device.

**Start voice lesson** dims the desktop. The pointer explains each step. Wait for **Listening**, then speak or press the matching button. Lesson input can only advance the practice grid or leave the lesson. It cannot click anything in your apps. The mic closes at the end of practice. Choose **Start listening** or **Open Canopy** to finish.

**There is no wake word.** Nearby speech can trigger actions and approve a pending request. Click the pointer button to toggle continuous listening. Say **stop** or press **Esc** to stop listening and cancel remaining work. In continuous mode, **stop talking** interrupts a spoken reply while leaving listening on. Use **Esc** during a short action or if the microphone is unavailable. Stopping cannot undo a click or recall sent data.

| Action | Default |
| --- | --- |
| Talk once after stopping continuous listening | Hold **Right Ctrl** on Linux or Windows, **Right Option** on Mac. Wait for Listening, speak and release. |
| Approve the current prompt | Say **approve** while the review microphone is on, click **Approve** or press **Left Ctrl+Space**. |
| Skip a request | Say **no**, **not approved**, **disapprove**, **cancel** or **skip** during review, or click **Skip**. Skipping a model step ends that task. |
| Stop | **Esc** or **stop** while listening. |

Use **… → Settings → Controls** to change the talk button, select Hold, Tap once or Continuous, or switch approval and stop to **F9 / F10**. Esc remains available. Other apps or the operating system can use the same shortcuts. On X11, Canopy reserves the approval shortcut only during review when available. If a shortcut conflicts, use the on-screen button or voice. Held commands time out after 30 seconds. **Pointer commands only** limits speech to pointing, scrolling, marks and stopping.

## Point with the grid

Choose **Settings → General → Practice with mic** to repeat the lesson without controlling other apps. In continuous mode, say each command separately. Wait for the lines to change before saying the next number.

1. **Show grid** divides your screen into three rows numbered 1–3, 4–6 and 7–9 from left to right.
2. **Zoom five** puts a new grid inside the middle box. Zoom again for a smaller target.
3. **Click two** clicks the center of the new top-middle box. Try **right click two** or **double click on two** for other mouse buttons and actions. **Move two** points there without clicking. Each command closes the grid.
4. **Hide grid** cancels. **Show grid** resets to the whole screen.

Say **move five two** to point directly using two to four numbers. **Mark one** remembers the current position and **return one** moves there. Slots 1–9 store fixed positions until **clear marks** or quit.

The active cursor stays yellow and full-size from the button to the target and back. At the click, the cursor hops twice with a heart and sparkles. One glossy ripple expands from the click to the farthest corner of the primary display. Only the animated cursor returns. The system pointer stays at the target unless you move it. For refraction near the click, Canopy temporarily samples up to 172 × 172 screen points in memory. On macOS this uses existing screen permission. As the ripple expands, translucent highlights and shadows continue over the live desktop. Canopy never enlarges the sample or sends it to a model. Disable **Smooth pointer and click ripple** for instant movement without sampling and a static thinking indicator.

While Canopy works, its cursor tilts and the audio bars turn into a thought bubble. Watch the microphone status before answering a prompt.

## Requests and approvals

- **Ask before routine actions** starts off. Enable it to review direct clicks, typing, shortcuts, searches, local model questions and model movements. Uncertain web addresses, new tabs or windows, moves and numbered clicks require review. Other uncertain instructions that would act without review are skipped. Grid display and zoom can still work after a recognition retry.
- **Ask before sensitive actions** starts on. This covers sharing the desktop, questions sent to a separate server and model clicks, typing and keystrokes. Turning this off allows those actions without a Canopy prompt, including screen sharing with the selected hosted provider.
- Canopy speaks a short prompt without reading out your request. In continuous mode, wait for the microphone to reopen after the prompt. Canopy listens for a response for up to 15 seconds. Say **approve** alone. If the microphone is off, press the talk button to start voice review. Unclear approvals leave the request pending. Choose **Edit** to correct a request.
- Click the keyboard button to type. Choose **Command**, **Ask** or **Screen task**, then press Enter or click **Send**. Typing stops listening. For a direct typed shortcut or dictation, switch to the target app within 1.8 seconds. Drag the panel text to move it. Click **…** to expand and **×** to collapse.

## Open or read a visible article

With Qwen installed, bring the news page into view on the primary display. In voice or Command mode, try these requests.

- **Open the article about the new train** locates a visible headline by topic.
- **Click on New Rail Line Links Coastal Towns** selects a specific title.
- **Read the story about the new train** opens one matching link and reads the visible text aloud.
- **Read this article** reads what's already visible without clicking.

These requests stay on the device even if you use another provider for general questions. Following the link still loads the page in your browser. With sensitive approvals on, review screen access and check the highlighted click point. Leave the page still until the click lands. Say **no** to cancel a wrong match.

On Linux, Canopy first looks for visible browser links and paragraphs using the optional system Python 3, PyGObject and AT-SPI bindings. When those are unavailable, bundled Tesseract reads English text from a screenshot in memory. Canopy matches exact titles directly or asks local Qwen to choose a headline by description. Text recognition can also pick up browser controls and other windows, so keep the article in view.

On macOS, Windows and when neither Linux method works, Qwen examines a screenshot. This can take a minute or longer on CPU. Canopy always asks you to check a click location estimated this way. Zoom in if text is small. Reading is limited to a visible passage of up to 700 characters. Scroll and say **read this article** again to continue.

## Local requests

- Try **hello Canopy**, **what time is it**, **what day is it**, **how do I use the grid** or **what can you do**. These work without an AI download. Choose **Settings → General → Preview voice** to hear the bundled English voice. Turn off **Jenny (Dioco) · Natural voice** for the simpler offline voice, or **Read replies and prompts aloud** for silence. Generating a new spoken answer can take several seconds on a CPU.
- Say **New York Times dot com** to open nytimes.com, **open a new tab** in the focused browser, or **open a new tab in Firefox** or **in Chrome** to choose the browser. Try **reopen closed tab**, **next tab**, **previous tab**, **go back**, **go forward**, **show downloads**, **zoom in** or **reset zoom**. Shortcuts act on the focused app.
- For tabs and browser navigation, try **close this tab**, **switch to tab three**, **bookmark this page**, **hard refresh**, **find next** or **find previous**. Tab numbers 1–8 select a tab by position. In most browsers **tab nine** selects the last tab.
- For editing, try **new document**, **save as**, **paste without formatting**, **previous word**, **next word**, **select previous word**, **select next word**, **start of line**, **end of line**, **select to start of line**, **select to end of line**, **start of document** or **end of document**. Use **next field**, **previous field** and **switch window** to navigate. The focused app determines what each shortcut does.
- With Qwen installed, Canopy can infer a command from an unfamiliar phrase or a low-confidence shortcut. Try **bring back the browser tab I just closed**. You always review model suggestions before they run. The local model gets the phrase, an alternate transcription when available, and command choices based on whether the grid is open. It receives no audio or screenshot. Use **Warm up Qwen** to prepare the command list before speaking. Disable **Suggest commands with local AI** in **Settings → Models** to turn this off.
- Say **open** followed by the installed app’s name. If the full name or a shorter version matches one app, Canopy opens it immediately even with routine approvals on. If several apps match, choose a name from the list. **Close app** and **close tab** always require confirmation. Focus the intended app before approving. **Close app** sends Alt+F4 on Linux and Windows or Command+Q on Mac. The app may ask you to save your work.
- **Select everything then copy it** runs in the focused app. You can chain up to four editing, navigation or scrolling actions. A phrase beginning with **type** stays literal.
- **Scroll down three times** accepts counts from one to nine.

## Questions and searches

- **Search YouTube for cooking lessons**, **find libraries on maps** and **search Wikipedia for oak trees** open the selected site. Both typed and spoken searches open directly unless routine approval is on. **Search for** uses Google.
- **Find an umbrella on Amazon that is blue** searches for “blue umbrella” on Amazon.com. It does not purchase anything. This search needs no model.
- **Ask why does it rain** sends only the question to the selected model. Separate servers ask for approval by default. The reply is text only and cannot run commands. Use the **ask** prefix for arbitrary questions.

## Visual assistance

**Settings → Models → Local-only AI** is on by default. This keeps model processing on your computer. Model downloads and websites that you ask to open still use the internet. To configure another endpoint, first turn off Local-only AI.

- **On this device** runs Qwen3-VL 2B Q8 via llama.cpp on your computer. Select it and click **Download Qwen** once. Leave the app open for the roughly 2.3 GB transfer from GitHub and Hugging Face. Files are checked against pinned SHA-256 hashes. Retry interrupted downloads to resume where supported. After setup, inference works offline. Use Warm up Qwen before your first request or Unload model to release memory. The local server runs on loopback and exits when the app closes. For on-device vision, large screenshots are reduced to 768 pixels on the long side (672 for article requests). Zoom in on small text. Older CPUs, low memory and older Linux distributions may prevent model startup.
- **Local server** connects to your own loopback Chat Completions endpoint, including Ollama. Ensure your server processes requests locally.
- **Hosted API** uses an HTTPS vision provider and a session-only key. Only this mode requires a provider account. Check the endpoint and costs.

Say **assist find the search box**. A task shares the desktop, goal and action history with the selected model for up to 12 rounds. The panel briefly hides during captures. Long tasks pass a compact action record to a fresh request on the same model. Earlier typing is summarized by character count. The goal and current screenshot can still contain private information. A context-limit retry uses the same screenshot and keeps the same 12-step limit. By default, movement, scrolling and waiting can proceed after sharing is approved. Clicks, typing and keystrokes prompt separately. A ring marks proposed pointer targets before review. Enable both approval switches to check every step. Check focus and pointer location before approving. Models can misread screens. Avoid terminals, password prompts and private notifications. On X11, a screen task can capture all monitors on the same desktop.

The optional model files live in the .canopy-desk/vision-b13638 folder inside your home folder. Close the app before deleting that folder to reclaim space.

## Development

[Build instructions](desktop/README.md) · [Packaging workflow](.github/workflows/bundle.yml)

The desktop UI, hotkeys, audio pipeline, command parser, application catalog, pointer, approvals, model management and network requests use Rust. Native libraries provide voice recognition and audio I/O. All three packages use Piper for speech and Vosk with a Parakeet CTC second pass for recognition. The fallback is Flite on Linux and the system voice on Windows and macOS. Optional on-device questions and vision use llama.cpp. The earlier Python and C# implementations remain available in [the 0.5 source tree](https://github.com/gabecodez/canopy-desk/tree/945ad39426dd3339836a52836ac8f4a3ba954c1e).

Canopy is independent MIT-licensed software. Bundled components retain their licenses. See [notices](desktop/NOTICE.txt), [Vosk models](https://alphacephei.com/vosk/models), [llama.cpp](https://github.com/ggml-org/llama.cpp) and [Qwen model](https://huggingface.co/ggml-org/Qwen3-VL-2B-Instruct-GGUF).
