# Getting started with Boop

## Install

Run the Boop installer to install the application on your Windows 10 or 11 (64-bit) computer. You do not need to create an account or provide an email address.

## First-run setup

When you open Boop for the first time, you will see a short setup:

1. Welcome screen.
2. Microphone check.
3. Hardware detection.
4. Choose a speech model (the download size is shown; a recommended model is marked).
5. Try it.

## Dictate anywhere

To type using your voice:

1. Hold the **Caps Lock** key.
2. Speak clearly.
3. Release the key.

The text will be typed into the application where your cursor is currently located. You can change the hotkey or switch to "Press to start" mode in Settings › General › Dictation hotkey. A small waveform overlay will appear at the bottom of the screen while you are recording.

## Command mode

Hold **Ctrl** on its own for half a second and speak; let go when you are done. What happens depends on whether text is selected.

**With text selected: edit it.** This needs an AI provider (Ollama on your computer, or an API key) set up in Settings › AI.

- "make this shorter"
- "translate to Hindi"
- "turn into bullet points"
- "reply politely saying yes"

Boop copies your selection, sends it with your instruction to your AI provider, and pastes the result over it. Your clipboard is restored afterwards.

**With nothing selected: control the computer.** This works without AI, for people who can't use a keyboard (or don't want to):

| Say | Does |
|---|---|
| "open Chrome", "open Notepad" | Starts an app from your Start menu (Windows) or Applications folder (Mac) |
| "press Enter", "press control shift T", "press tab three times" | Presses keys |
| "type hello world" | Types the words |
| "scroll down", "scroll up a lot", "page down" | Scrolls |
| "click", "double click", "right click" | Clicks where the mouse pointer is |
| "copy", "paste", "undo", "select all", "save" | Common shortcuts (Ctrl on Windows, Cmd on Mac) |
| "new tab", "close tab", "go back", "refresh" | Browser shortcuts |
| "switch window", "minimize", "maximize", "close window", "show desktop" | Windows |

If you say something else and an AI provider is set up, Boop asks it to pick one of the actions above; anything outside this list is refused. Boop never runs programs or scripts other than opening an installed app.

**Ctrl shortcuts still work.** Pressing any other key while holding Ctrl (Ctrl+C, Ctrl+V, even slowly) cancels Command mode. Holding Ctrl for a mouse action (Ctrl+scroll) records nothing and stays silent.

On a Mac, allow Boop under System Settings › Privacy & Security › **Accessibility**. Change the key or turn Command mode off in Settings › General › Command hotkey.

## Notes

For longer recordings, you can create notes:

1. Click **New note** in the sidebar or use a custom hotkey (e.g., Ctrl+Alt+N) set in Settings › General.
2. Edit your notes as needed.
3. Export your notes as Markdown or plain text.

## History

Every dictation is saved in your History page. You can:

1. Search and filter your history.
2. Copy, open, or delete specific entries.
3. Manage how long history is kept in Settings › Privacy › Keep dictations.
4. Use "Delete all history..." to clear everything.

## Speech models

You can manage models on the Models page:

1. Download new models.
2. Use "Test speed" to see performance.
3. Switch between models using the "Use" radio button.
4. Delete models you no longer need.

Models run on your graphics card (Vulkan) if available, otherwise they run on your processor (CPU).

## Languages (English, Hindi, Hinglish)

- For English: Use an English-only model for the fastest results.
- For Hindi or Hinglish: Choose a Multilingual model (Whisper Small (Multilingual) is recommended).
- Set the Spoken language in Settings › General to "Hindi" or "Hinglish (Hindi + English, Roman script)".
- Note: English-only models ignore the language setting.

## AI actions

You can perform AI actions like Clean up, Summarize, Action items, Rewrite, Outline, or Custom on any dictation or note.

- By default, these use Ollama running locally on your computer.
- To use Ollama, install it from ollama.com and run `ollama pull gemma2:2b`.
- You can also add Claude (online) in Settings › AI by pasting your Anthropic API key. Boop stores it in Windows Credential Manager.
- **Auto-polish** (Settings › AI) cleans filler words and punctuation before the text is typed. If it takes longer than 8 seconds, the original text is used.

## Tray and start-up

- Boop can start automatically when you sign in to Windows (Settings › General › Launch at login).
- Closing the window keeps Boop in the system tray so your hotkeys still work (Settings › General › Close to tray).
- To fully quit, use the tray icon menu.

## Post-processing program

Advanced, off by default. In Settings › General › Post-processing program you can choose an `.exe` that Boop runs after every dictation or note. Boop sends your finished text to the program on standard input (stdin, UTF-8) and uses what the program prints on standard output (stdout) instead.

- The program has 10 seconds. If it fails, takes longer, or prints nothing, Boop uses your original text and tells you.
- It runs on your computer, even in Local-only mode, so make sure the program itself does not send your text anywhere you do not want.
- Only choose programs you trust: it sees everything you dictate. Scripts such as `.bat` files do not work directly, because Boop starts the program without a shell.
- Boop logs only whether the program worked and how long it took, never your text.

## Custom words and filler words
- Settings › Speech › **Custom words**: add names and terms (product names, colleagues) so Boop
  spells them right. Paste many at once, separated by commas or new lines.
- "Um", "uh" and similar fillers are removed automatically.

## Sounds and the overlay
- A soft chime plays when recording starts and stops. Turn it off or change the volume in
  Settings › Audio › Sounds.
- Settings › General › Overlay: move the recording pill to another corner, or hide it.

## Import audio files
On the Notes page, click **Import audio…** and choose a WAV, MP3, M4A, OGG or FLAC file. Boop
transcribes it on your computer and opens it as a new note. Long recordings work too (up to 2 hours).

## Keep recordings
Settings › Privacy › **Keep audio recordings** saves the audio with each dictation and note so you
can play it back on its History page. Recordings stay on this computer and are deleted with their
history item.

## Pasting options
Settings › General › Pasting: choose Ctrl+V (default), Shift+Insert (terminals, older apps) or
typing the text, and add a short wait before pasting for apps that need it.

## Quick switches in the tray
Right-click the tray icon to change the spoken language or the speech model without opening Boop.

## Command line
`sayai-desktop.exe --toggle` starts or stops dictation in the running Boop (also `--start`,
`--stop`, `--cancel`, `--note`). Use it from shortcuts, AutoHotkey or a Stream Deck.
`--start-hidden` starts Boop in the tray.

## Graphics card
Settings › Speech › Processor: Automatic (recommended), CPU only, or a specific graphics card.

## Interface language
Settings › General › App language: English or हिन्दी (Hindi).

## Updates
Settings › General › Updates › Check for updates. Boop also tells you when a new version is
available. Updates are signed and verified before installing.

## Diagnostics
Press Ctrl+Shift+D for versions, folders and recent timing logs. "Copy diagnostics" copies a
report you can send when asking for help — it never contains what you said.
