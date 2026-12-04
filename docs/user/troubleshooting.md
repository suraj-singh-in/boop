# Troubleshooting

## Microphone not working
1. Go to Windows Settings › Privacy & security › Microphone.
2. Turn on "Let desktop apps access your microphone".
3. In SayAI Settings › Audio, select your microphone.
4. Click "Test for 3 seconds" to verify.

## Hotkey does nothing
1. Check if another application is using the same key.
2. Pick a different key in Settings › General.
3. Ensure SayAI is running (check the system tray icon).

## Text not typed into an administrator app
Windows blocks apps from typing into windows run as administrator.
1. SayAI will put the text on your clipboard instead.
2. Look for the "Couldn't paste here" message.
3. Press Ctrl+V to paste the text.

## Text not typed because SayAI was in front
If SayAI was the active window during recording, the text is saved in your History. You can open it from there.

## Slow transcription or GPU errors
1. Update your graphics drivers.
2. Check the "Runs on" column on the Models page to see if it is using Vulkan or CPU.
3. Try a smaller model (Tiny or Base).
4. Use "Test speed" on the Models page to check performance.

## AI actions fail
1. Go to Settings › AI › "Check Ollama".
2. If Ollama is not running, start the application.
3. Ensure the model is pulled by running `ollama pull gemma2:2b`.
4. Verify Ollama is listening on http://127.0.0.1:11434.

## API key rejected
1. Go to Settings › AI.
2. Paste a new, valid Anthropic API key.

## Hindi comes out as English words
1. Switch to a Multilingual model.
2. Set the Spoken language in Settings › General to "Hindi" or "Hinglish".

## Log files
Log files are located at:
`%LOCALAPPDATA%\app.sayai.desktop\logs`
These logs never contain the content of your speech.
