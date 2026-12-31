#!/usr/bin/env python3
"""Which words got lost? lost.py REFERENCE.txt < output of the test `hears` in src/engine.rs

Prints every sentence of the transcript, then the part of the reference that is missing in it, the part that was on the
screen for a moment and is missing in the transcript, and sentences without a translation."""
import difflib, re, sys, unicodedata

def letters(text):
    return [c for c in unicodedata.normalize("NFKC", text).lower() if unicodedata.category(c)[0] in "LN"]

def missing(whole, part, least):
    """Letters of `whole` in runs of at least `least` that `part` does not have."""
    ops = difflib.SequenceMatcher(None, whole, part, autojunk=False).get_opcodes()
    # A replaced run counts as far as it got shorter: other letters for the same sound are a mistake, not a loss.
    runs = [(whole[a:b], (b - a) - (d - c)) for op, a, b, c, d in ops if op in ("delete", "replace")]
    return ["".join(r) for r, lost in runs if lost >= least], sum(max(lost, 0) for _, lost in runs)

original, vietnamese, drafts, done = {}, {}, {}, set()
for line in sys.stdin:
    parts = line.rstrip("\n").split("\t")
    if len(parts) != 4:
        continue
    i, kind, text = int(parts[1]), parts[2], parts[3]
    if kind == "original":
        original[i] = text
        drafts.setdefault(i, []).append(text)
    else:
        vietnamese[i] = text
        if kind == "done":
            done.add(i)
for i in sorted(original):
    print(f"{i:3} {original[i]}\n    {vietnamese.get(i, '-- NO TRANSLATION --')}{'' if i in done else '  -- NOT FINISHED --'}")
got = letters("".join(original[i] for i in sorted(original)))
ref = letters(open(sys.argv[1], encoding="utf8").read())
runs, n = missing(ref, got, 4)
print(f"\nsaid {len(ref)} letters, transcript {len(got)}, lost {n} ({100 * n / len(ref):.1f} %) in {len(runs)} places: {runs}")
# A sentence that was on the screen counts as kept when most of its letters are in the transcript, in the same order.
whole = "".join(got)
seen = []
for i in sorted(drafts):
    for d in drafts[i]:
        for part in re.split("(?<=[。！？.!?])", d)[:-1]:
            part = "".join(letters(part))
            same = sum(b.size for b in difflib.SequenceMatcher(None, part, whole, autojunk=False).get_matching_blocks() if b.size > 1)
            if len(part) >= 8 and same < 0.6 * len(part):
                seen.append((i, part))
print(f"on the screen but not in the transcript: {seen}")
print(f"without a finished translation: {[i for i in original if i not in done]}; sentences {len(original)}, longest {max(map(len, original.values()), default=0)} letters")
