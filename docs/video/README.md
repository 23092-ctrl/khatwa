# Demo video

`khatwa-demo.mp4` is built from real recordings of the live site, with no editing of what the
app shows.

1. `node record.mjs OUT_DIR [URL]` records the screen scenes in Chromium through its screencast
   (needs `playwright-core` and `/usr/bin/chromium`).
2. `python3 clips.py OUT_DIR` turns each scene into a 30 fps clip.
3. The cards in `cards.html` are rendered to PNG at 1920×1080.
4. `narration.txt` is read by Piper TTS with the public-domain LJ Speech voice
   (`en_US-ljspeech-high`), one WAV per scene.
5. `python3 compose.py WORK_DIR OUT.mp4` assembles everything.

In the offline scene, the red "Network: OFF" banner is a caption added for viewers. The network
really is cut (Playwright `setOffline`) before the page reloads and checks a solution.
