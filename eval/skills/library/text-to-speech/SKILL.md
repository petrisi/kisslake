---
name: text-to-speech
description: "Turn text into spoken audio with a local TTS engine (Piper); choose voices, format and speed."
metadata:
  tags: tts, speech, audio, voice
---

# Text to speech

## Speak
`echo "Build finished" | piper --model en_US-lessac-medium.onnx --output-raw | aplay -r 22050 -f S16_LE`
## Save
`piper --model en_US-lessac-medium.onnx --output_file notes.wav < notes.txt`, then `ffmpeg -i notes.wav notes.mp3`
## Options
Voices are model files; `--length_scale` changes speed.
