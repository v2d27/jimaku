"""An even tone as a voice for tools/session/meeting.sh, and whether a recording of it is without a gap."""
import array
import math
import sys
import wave

RATE, TURN = 48000, 2 * math.pi * 300 / 48000
if sys.argv[1] == "make":
    w = wave.open(sys.argv[2], "wb")
    w.setparams((1, 2, RATE, 0, "NONE", ""))
    w.writeframes(array.array("h", (round(12000 * math.sin(TURN * i)) for i in range(RATE * 60))).tobytes())
    w.close()
else:
    w = wave.open(sys.argv[2])
    s = array.array("h", w.readframes(10**9))
    s = s[RATE // 2:-RATE // 4]
    # In an even tone, every value follows from the two before it.
    k = 2 * math.cos(TURN)
    bad = [i for i in range(2, len(s)) if abs(s[i] - (k * s[i - 1] - s[i - 2])) > 8]
    print(f"microphone in the meeting: {len(s) / RATE:.1f} s, loudness {max(s)}, gaps or changes: {len(bad)}", [round(i / RATE, 2) for i in bad[:5]])
