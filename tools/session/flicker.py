"""Looks at every picture of a film from tools/session/film.sh: flicker.py FILM [LEFT TOP WIDTH HEIGHT]
Flicker: the area gets brighter or darker and is back within three pictures. Step: how far the upper edge of the
subtitles moves from one picture to the next."""
import subprocess
import sys

x, y, w, h = map(int, sys.argv[2:6]) if len(sys.argv) > 5 else (320, 300, 960, 600)
cut = f"crop={w}:{h}:{x}:{y},format=gray"
raw = subprocess.run(["ffmpeg", "-v", "error", "-i", sys.argv[1], "-vf", cut + f",scale=16:{h}:flags=area", "-fps_mode", "passthrough", "-f", "rawvideo", "-"],
                     capture_output=True, check=True).stdout
times = subprocess.run(["ffprobe", "-v", "error", "-show_entries", "frame=pts_time", "-of", "csv=p=0", sys.argv[1]], capture_output=True, text=True, check=True).stdout
times = [float(t.strip(",")) for t in times.split()]
size = 16 * h
frames = [raw[i:i + size] for i in range(0, len(raw), size)]
light = [sum(f) / size for f in frames]
empty = frames[0]


def edge(f):
    """First row that is not the wallpaper."""
    for r in range(h):
        if sum(abs(a - b) for a, b in zip(f[r * 16:r * 16 + 16], empty[r * 16:r * 16 + 16])) > 16 * 4:
            return r
    return h


edges = [edge(f) for f in frames]
flicker = []
for i in range(1, len(light) - 3):
    for k in 1, 2, 3:
        away = min(abs(light[j] - light[i - 1]) for j in range(i, i + k))
        if away > 1.5 and abs(light[i + k] - light[i - 1]) < away / 3:
            flicker.append((round(times[i], 2), round(light[i] - light[i - 1], 1)))
            break
steps = [(abs(b - a), round(t, 2)) for a, b, t in zip(edges, edges[1:], times[1:])]
# Only between pictures that both move: in between nothing is filmed, because nothing changes.
gaps = [b - a for a, b, i in zip(times, times[1:], range(len(times))) if 0 < i < len(edges) - 1 and edges[i - 1] != edges[i] != edges[i + 1]]
print(f"pictures: {len(frames)} in {times[-1]:.1f} s; while moving {sorted(gaps)[len(gaps) // 2] * 1000:.0f} ms apart, at most {max(gaps) * 1000:.0f} ms" if gaps else "nothing moves")
print(f"flickers: {len(flicker)}", flicker[:12])
print("largest steps in pixels (when):", sorted(steps, reverse=True)[:10])
