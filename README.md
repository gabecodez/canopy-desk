# Canopy Desk

Control Windows, macOS and Linux X11 by voice. Point at anything with a numbered grid, dictate into an app, or ask a vision model to work through a task with you. Independent MIT-licensed project inspired by [Skydive](https://openai.com/index/meet-skydive/). Unaffiliated with OpenAI.

[Download Canopy.exe](https://github.com/gabecodez/canopy-desk/releases/latest/download/Canopy.exe) · [Source](https://github.com/gabecodez/canopy-desk)

[Try the interactive demo](https://gabecodez.github.io/canopy-desk/) · [macOS and Linux setup](portable/README.md) · [Portable preview source](https://github.com/gabecodez/canopy-desk/releases/latest/download/Canopy-portable.zip)

The following instructions cover Windows. The portable preview uses Vosk and a separate Python interface. See its guide for supported commands and permissions.

## First minute

1. Run the portable executable on Windows 10 or 11 x64 with .NET Framework 4.8 and the US English desktop speech recognizer. The binary is unsigned. Windows may display a warning. You can also build from source below.
2. Open a blank Notepad document. With the document focused, tap **F8**, say **type hello world**, and pause. Recognition runs on the computer. Allow desktop microphone access in Windows settings if needed.
3. Press **F8** again and say **select all**. Try **undo** or **press end**. To skip pressing F8 between commands, enable **Keep listening** before starting. Say **stop** between commands or press **F10** to disarm.
4. Try **show grid**. Say **zoom five** to subdivide the center rectangle. **Click two** clicks the upper middle cell. **Move two** only positions the pointer. **Hide grid** dismisses it.

You can also type commands and click Run. Focus the target before switching to Canopy. If Windows reserves a shortcut, use the buttons. Keep listening has no wake word. Nearby voices and computer audio can trigger actions. Use it in a quiet room and turn it off when finished.

## Offline vocabulary

| Task | Say |
| --- | --- |
| Mouse | click, double click, right click, scroll up, scroll down |
| Edit | type followed by text, select all, copy, paste, cut, undo, redo, save, find, bold, italic, underline, print, new window |
| Navigate | left, right, up, down, home, end, tab, backspace, space, enter, escape |
| Browser and windows | address bar, new tab, next tab, back, forward, refresh, switch window |

Direct commands run immediately. Scrolling uses the pointer location. Grid and vision use the primary screen. Speech can mishear you. Avoid sensitive fields, terminals and destructive actions. Elevated windows, games, remote desktops and some custom input controls may ignore simulated input.

## Visual assistance

Choose a backend. Speech stays on the computer in both modes.

- **Local vision** defaults to Ollama. With Ollama running, install the example model with `ollama pull gemma3:4b`. Use `http://127.0.0.1:11434/v1` and `gemma3:4b`, or enter a loopback URL and model name for another local server. Use a server you trust to process requests locally.
- **BYOK** defaults to `https://api.openai.com/v1` and `gpt-4.1-mini`. Enter your API key, or set a compatible HTTPS base URL and vision model before entering its key. Check the host before approving. Provider charges may apply.

Focus an app and say **assist find the search box and type forest trails**. F9 first approves sharing your goal and primary screen for this task. Canopy hides its panel during capture. The model sees a fresh JPEG and action history each round. Review the proposal, including the pointer location for clicks. F9 approves one action. F10 cancels remaining work. The task ends after 12 rounds or when the model reports completion. Start a new task to change direction.

Only use this with non-sensitive screens. Notifications and newly opened windows can appear in subsequent captures. Screen text can mislead a model, and controls can move after capture. Approval cannot undo completed input. Check the actual outcome.

The endpoint must accept Chat Completions with image_url data URLs and return a single JSON action in message content. Small models may struggle with coordinates or output formatting. Unsupported actions stop the task. See Planner.cs for the protocol. The app saves the mode, base URL and model under %LOCALAPPDATA%\CanopyDesk on visual requests. Keys and activity logs stay in memory. No built-in telemetry or microphone recordings.

## Build and test

From a PowerShell prompt in the checkout run `.\build.ps1 -Test`. The script uses the Windows .NET Framework C# compiler and writes `bin\Canopy.exe`. No NuGet packages required. Tests cover command parsing, grid geometry, action validation, a simulated vision request, UI construction and synthesized English speech. Speech tests need the Windows English speech components. To check the binary against the release checksum, run `Get-FileHash .\Canopy.exe`.

Canopy.cs owns the window, recording and approval loop. Desktop.cs handles the grid, capture and input. Planner.cs parses commands and talks to models. Tests.cs runs with `--test`.

