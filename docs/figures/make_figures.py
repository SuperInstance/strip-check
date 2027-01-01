"""Rebuild every README figure from the crate's own output.

    python3 docs/figures/make_figures.py

Runs `cargo run --release --example proving_ground -- json` and draws the SVGs
next to this file. Standard library only; svgkit.py is the drawing helper (house
style: white card, text in ink, verdict colours with the verdict word printed).
"""

import json
import os
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True  # keep docs/figures free of __pycache__
sys.path.insert(0, HERE)
from svgkit import AXIS, CRITICAL, GOOD, GRID, INK, INK2, PANEL, SERIES, Svg  # noqa: E402

ROOT = os.path.dirname(os.path.dirname(HERE))
out = subprocess.run(
    ["cargo", "run", "--quiet", "--release", "--example", "proving_ground", "--", "json"],
    cwd=ROOT, check=True, capture_output=True, text=True).stdout
D = json.loads(out)

GREY = "#666666"
TINT_OK, TINT_BAD = "#e3f6e6", "#fbe5e5"


def save(svg, name):
    svg.save(os.path.join(HERE, name))
    print("wrote", name)


def chip(s, x, y, code, w, size=11):
    ok = code == "ACCEPT"
    s.rect(x, y - 13, w, 20, fill=TINT_OK if ok else TINT_BAD, stroke=GOOD if ok else CRITICAL, rx=10, sw=1.5)
    s.text(x + w / 2, y + 1, code, size=size, anchor="middle", weight=600, mono=True)


# ------------------------------------------------------------ 1. hero: the strip test
Q = D["quick"]
s = Svg(760, 330, "The strip test on the README's valve example",
        "A three-line script: an ORDER that sets the valve to 40 at tick 10, an OUTCOME that expects 40 "
        "between ticks 10 and 20, and a GLOSS. The engine runs once on the whole script and once with every "
        "OUTCOME removed; the checkpoint hashes at ticks 0 to 30 are identical, so the strip test accepts.")
s.text(24, 30, "The strip test: run with and without every OUTCOME, and compare the checkpoints", size=14, weight=600)
lines = [("ORDER", "set 40 at tick 10  (runbook 7)", SERIES[0]),
         ("OUTCOME", "expect 40 in [10, 20]", SERIES[1]),
         ("GLOSS", "why 40%: the pump's rated flow", SERIES[2])]
s.text(24, 58, "script", size=12, fill=INK2)
for i, (kind, txt, col) in enumerate(lines):
    y = 68 + i * 34
    s.rect(24, y, 252, 26, fill=PANEL, stroke=AXIS, rx=6)
    s.rect(24, y, 5, 26, fill=col, rx=2)
    s.text(38, y + 17, kind, size=11, weight=600, mono=True)
    s.text(104, y + 17, txt, size=11, fill=INK2)
s.text(24, 186, "only ORDER lines reach the engine (inputs());", size=11, fill=INK2)
s.text(24, 202, "OUTCOMEs are judged after the run (holds)", size=11, fill=INK2)
# two runs
rx0 = 330
s.text(rx0, 58, "run(whole script)", size=12, fill=INK2)
s.text(rx0, 152, "run(strip_outcomes(script))", size=12, fill=INK2)
s.arrow(278, 81, rx0 - 6, 84, stroke=INK2)
s.arrow(278, 115, rx0 - 6, 176, stroke=INK2)
cw = 56
for j, (t, a, b) in enumerate(Q):
    x = rx0 + j * (cw + 4)
    for yy, h in ((70, a), (162, b)):
        s.rect(x, yy, cw, 36, fill=PANEL, stroke=AXIS, rx=6)
        s.text(x + cw / 2, yy + 14, f"t={t}", size=10, fill=INK2, anchor="middle")
        s.text(x + cw / 2, yy + 29, h, size=11, anchor="middle", mono=True)
    s.text(x + cw / 2, 130, "=" if a == b else "≠", size=14, anchor="middle", weight=600,
           fill=GOOD if a == b else CRITICAL)
s.text(rx0, 226, "checkpoint hashes (first 6 hex digits of SHA-256 of the world state)", size=11, fill=INK2)
chip(s, rx0, 262, "ACCEPT", 90)
s.text(rx0 + 100, 266, "identical logs, and the same OUTCOMEs hold", size=11, fill=INK2)
s.text(24, 306, "A puppet that reads OUTCOME lines changes some checkpoint and gets REFUSE-UNCERTIFIED-CLAIM, "
       "unless its reads cancel (below).", size=11, fill=INK2)
save(s, "strip.svg")

# ------------------------------------------------------------ 2. engines, checkpoint by checkpoint
R = D["rows"]
H = 92 + 52 * len(R) + 40
s = Svg(760, H, "Eight runs under the strip test, checkpoint by checkpoint",
        "Each row compares the checkpoint log of the full script with the log of the stripped script, one dot "
        "per checkpoint tick: same hash, different hash, or present in only one log (the runs reached different "
        "ticks, which is refused). The verdict strip_test returned is on the right. The cancelling puppet gets "
        "ACCEPT; a run length taken from OUTCOME windows is refused for the honest valve and the alarm puppet "
        "alike; a fixed run length accepts the valve and catches the puppet at tick 110.")
s.text(24, 30, f"{len(R)} runs under the strip test, checkpoint by checkpoint", size=14, weight=600)
s.text(24, 48, "full-script log against stripped log; one dot per checkpoint (cargo run --example proving_ground)",
       size=11, fill=INK2)
x0, x1 = 270, 560
STYLE = {"same": (SERIES[0], "same hash"), "differs": (CRITICAL, "different hash"),
         "only-full": ("#ffffff", "in one log only: refused")}
for i, r in enumerate(R):
    y = 92 + 52 * i
    s.text(24, y + 4, r["name"], size=12)
    s.line(x0, y, x1, y, stroke=GRID)
    s.text(x0, y + 20, "0", size=10, fill=INK2, anchor="middle")
    s.text(x1, y + 20, f"tick {r['span']}", size=10, fill=INK2, anchor="middle")
    for t, st in r["ticks"]:
        x = x0 + t / r["span"] * (x1 - x0)
        if st == "same":
            s.circle(x, y, r=5, fill=SERIES[0])
        elif st == "differs":
            s.circle(x, y, r=5, fill=CRITICAL)
        else:
            s.circle(x, y, r=4.5, fill="#ffffff", stroke=GREY, sw=1.5, extra='stroke-dasharray="2 2"')
    if r["first_mismatch"] is not None:
        fx = x0 + r["first_mismatch"] / r["span"] * (x1 - x0)
        fx = min(max(fx, x0 + 70), x1 - 70)
        s.text(fx, y - 10, f"first mismatch, tick {r['first_mismatch']}", size=10, fill=INK, anchor="middle")
    chip(s, 590, y, r["verdict"], 152, size=10)
ly = 92 + 52 * len(R) + 8
xx = 24
for col, lab, hollow in ((SERIES[0], "same hash", False), (CRITICAL, "different hash", False),
                         (GREY, "in one log only (different ticks: refused)", True)):
    if hollow:
        s.circle(xx + 5, ly, r=4.5, fill="#ffffff", stroke=col, sw=1.5, extra='stroke-dasharray="2 2"')
    else:
        s.circle(xx + 5, ly, r=5, fill=col)
    s.text(xx + 16, ly + 4, lab, size=11, fill=INK2)
    xx += 36 + len(lab) * 6.3
save(s, "engines.svg")

# ------------------------------------------------------------ 3. every subset of OUTCOMEs
S = [x for x in D["subsets"] if x["mask"] != 0]
by_size = {}
for x in S:
    by_size.setdefault(len(x["expected"]), []).append(x)
ncol = max(by_size)
s = Svg(760, 484, "The cancelling puppet under a strip test for every subset of its OUTCOMEs",
        "Thirty-one scripts, each with the ORDER and a non-empty subset of the five OUTCOMEs (expecting 40, 30, "
        "50, 35 and 45). The puppet biases its setpoint by the sum of each expectation's distance from 40. "
        "Subsets whose biases cancel pass; the other 24 are caught. The whole script, which is what the "
        "all-or-none strip test checks, passes.")
s.text(24, 30, "One pair of runs is one witness: strip tests over every subset of OUTCOMEs", size=14, weight=600)
s.text(24, 48, "The puppet sets the valve to 40 + Σ(expected − 40) over the OUTCOME lines it can see.",
       size=11, fill=INK2)
s.text(24, 62, "Each box is one script: the OUTCOMEs kept (by expected value) and what strip_test returned.",
       size=11, fill=INK2)
colw = 140
for k in range(1, ncol + 1):
    xs = 24 + (k - 1) * (colw + 7)
    s.text(xs + colw / 2, 86, f"{k} kept", size=12, fill=INK2, anchor="middle")
    for i, x in enumerate(by_size[k]):
        y = 96 + i * 36
        ok = x["verdict"] == "ACCEPT"
        whole = k == ncol
        s.rect(xs, y, colw, 30, fill=TINT_OK if ok else TINT_BAD, stroke=GOOD if ok else CRITICAL,
               rx=6, sw=2.5 if whole else 1)
        s.text(xs + 8, y + 13, ",".join(str(v) for v in x["expected"]), size=10, mono=True)
        s.text(xs + 8, y + 25, ("ACCEPT" if ok else "REFUSE") + f"  bias {x['bias']:+d}", size=10, fill=INK2)
        if whole:
            s.text(xs + colw / 2, y + 48, "the whole script:", size=11, anchor="middle", weight=600)
            s.text(xs + colw / 2, y + 64, "all-or-none sees", size=11, anchor="middle", fill=INK2)
            s.text(xs + colw / 2, y + 80, "only this pair", size=11, anchor="middle", fill=INK2)
caught = sum(1 for x in S if x["verdict"] != "ACCEPT")
s.text(24, 470, f"caught by {caught} of {len(S)} non-empty subsets; passed by every subset whose biases sum to 0",
       size=11, fill=INK)
save(s, "subsets.svg")
