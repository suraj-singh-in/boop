# Getting started with SayAI

## Install

Run the SayAI installer to install the application on your Windows 10 or 11 (64-bit) computer. You do not need to create an account or provide an email address.

## First-run setup

When you open SayAI for the first time, you will see a short setup:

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
- You can also add Claude (online) in Settings › AI by pasting your Anthropic API key. SayAI stores it in Windows Credential Manager.
- **Auto-polish** (Settings › AI) cleans filler words and punctuation before the text is typed. If it takes longer than 8 seconds, the original text is used.

## Tray and start-up

- SayAI can start automatically when you sign in to Windows (Settings › General › Launch at login).
- Closing the window keeps SayAI in the system tray so your hotkeys still work (Settings › General › Close to tray).
- To fully quit, use the tray icon menu.

## Post-processing program

Advanced, off by default. In Settings › General › Post-processing program you can choose an `.exe` that SayAI runs after every dictation or note. SayAI sends your finished text to the program on standard input (stdin, UTF-8) and uses what the program prints on standard output (stdout) instead.

- The program has 10 seconds. If it fails, takes longer, or prints nothing, SayAI uses your original text and tells you.
- It runs on your computer, even in Local-only mode, so make sure the program itself does not send your text anywhere you do not want.
- Only choose programs you trust: it sees everything you dictate. Scripts such as `.bat` files do not work directly, because SayAI starts the program without a shell.
- SayAI logs only whether the program worked and how long it took, never your text.
