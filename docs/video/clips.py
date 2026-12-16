#!/usr/bin/env python3
"""Turns each recorded scene (JPEG frames + durations in frames.txt) into a 30 fps MP4.

    python3 clips.py REC_DIR
"""
import os
import subprocess
import sys

FPS = 30
rec = sys.argv[1]
for scene in sorted(d for d in os.listdir(rec) if os.path.isdir(os.path.join(rec, d))):
    src = os.path.join(rec, scene)
    entries, cur = [], None
    for line in open(os.path.join(src, "frames.txt")):
        if line.startswith("file "):
            cur = line.split("'")[1]
        elif line.startswith("duration ") and cur:
            entries.append((cur, float(line.split()[1])))
            cur = None
    seq = os.path.join(src, "cfr")
    os.makedirs(seq, exist_ok=True)
    for f in os.listdir(seq):
        os.remove(os.path.join(seq, f))
    t, k = 0.0, 0
    for name, dur in entries:
        t += dur
        while k < round(t * FPS):
            os.symlink(os.path.join(src, name), os.path.join(seq, f"{k:06d}.jpg"))
            k += 1
    out = os.path.join(rec, f"{scene}.mp4")
    subprocess.run(["ffmpeg", "-nostdin", "-v", "error", "-y", "-framerate", str(FPS), "-i", os.path.join(seq, "%06d.jpg"),
                    "-vf", "format=yuv420p", "-c:v", "libx264", "-crf", "18", out], check=True)
    print(f"{scene}: {k / FPS:.1f} s")
