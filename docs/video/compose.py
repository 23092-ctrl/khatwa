#!/usr/bin/env python3
"""Assembles the KHATWA demo video: cards (PNG) and screen recordings (MP4), one narration
clip per scene (n01..n11.wav, Piper with the public-domain LJ Speech voice).

    python3 compose.py WORK_DIR OUT.mp4
WORK_DIR holds c01.png …, rec/s03.mp4 …, n01.wav …
"""
import subprocess
import sys

work, out = sys.argv[1], sys.argv[2]
PLAN = ["c01", "c02", "s03", "s04", "s05", "s06", "s07", "s08", "c09", "c10", "c11"]
LEAD, TAIL, FADE = 0.3, 0.7, 0.3


def dur(f):
    return float(subprocess.check_output(["ffprobe", "-v", "error", "-show_entries", "format=duration", "-of", "csv=p=0", f]))


parts = []
for i, scene in enumerate(PLAN, 1):
    voice = f"{work}/n{i:02d}.wav"
    length = LEAD + dur(voice) + TAIL
    if scene.startswith("s"):
        clip = f"{work}/rec/{scene}.mp4"
        length = max(length, dur(clip))
        video = ["-i", clip]
        vf = f"tpad=stop_mode=clone:stop_duration={length:.2f},trim=0:{length:.2f}"
    else:
        video = ["-loop", "1", "-framerate", "30", "-t", f"{length:.2f}", "-i", f"{work}/{scene}.png"]
        vf = "null"
    vf += f",fps=30,format=yuv420p,fade=in:0:{int(FADE * 30)},fade=out:st={length - FADE:.2f}:d={FADE}"
    seg = f"{work}/seg{i:02d}.mp4"
    ms = int(LEAD * 1000)
    subprocess.run(["ffmpeg", "-nostdin", "-v", "error", "-y", *video, "-i", voice,
                    "-filter_complex", f"[0:v]{vf}[v];[1:a]adelay={ms}|{ms},apad,atrim=0:{length:.2f},aresample=48000[a]",
                    "-map", "[v]", "-map", "[a]", "-c:v", "libx264", "-crf", "18", "-preset", "medium",
                    "-c:a", "aac", "-b:a", "192k", "-ac", "1", "-t", f"{length:.2f}", seg], check=True)
    parts.append(seg)
    print(f"{scene}: {length:.1f} s")

with open(f"{work}/list.txt", "w") as f:
    f.writelines(f"file '{p}'\n" for p in parts)
subprocess.run(["ffmpeg", "-nostdin", "-v", "error", "-y", "-f", "concat", "-safe", "0", "-i", f"{work}/list.txt",
                "-af", "loudnorm=I=-16:TP=-1.5", "-c:v", "copy", "-c:a", "aac", "-b:a", "192k", out], check=True)
print(f"{out}: {dur(out):.1f} s")
