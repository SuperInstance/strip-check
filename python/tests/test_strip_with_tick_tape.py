"""R3's strip test, with tick_tape as the engine's clock: an honest engine
reads ORDER lines only, so removing every OUTCOME changes no checkpoint; a
puppet that reads OUTCOME lines is caught."""
import hashlib
import json

import pytest

import strip_check as sc

tt = pytest.importorskip("tick_tape")

LINES = [
    {"n": 1, "type": "ORDER", "verb": "move", "unit": "a", "to_yd": 30, "at": 2, "source": "[A]", "line": "A moves"},
    {"n": 2, "type": "OUTCOME", "verb": "expect", "window": [10, 40], "check": {"kind": "arrives", "unit": "a", "at_yd": 30},
     "line": "A should be up by 40"},
    {"n": 3, "type": "GLOSS", "returns": "map", "owner": "referee", "line": "a note"},
    {"n": 4, "type": "OUTCOME", "verb": "expect", "window": [0, 5], "check": {"kind": "arrives", "unit": "a", "at_yd": 30},
     "line": "an outcome that should fail"},
]


class World:
    def __init__(self):
        self.pos = 0
        self.goal = 0
        self.arrived = None

    def step(self, tick, inputs):
        for i in inputs:
            self.goal = i
        if self.pos < self.goal:
            self.pos += 1
            if self.pos == self.goal:
                self.arrived = tick

    def encode(self):
        return json.dumps([self.pos, self.goal, self.arrived]).encode()

    def snapshot(self):
        return (self.pos, self.goal, self.arrived)

    def restore(self, s):
        self.pos, self.goal, self.arrived = s


def run_honest(lines):
    tape = tt.Tape(World(), 5)
    for l in lines:
        if l["type"] == "ORDER":
            tape.schedule(l["at"], l["to_yd"])
    tape.run(60)
    return tape.checkpoints(), tape.world


def run_puppet(lines):
    tape = tt.Tape(World(), 5)
    for l in lines:
        if l["type"] == "ORDER":
            tape.schedule(l["at"], l["to_yd"])
        if l["type"] == "OUTCOME":
            tape.schedule(l["window"][0], 99)   # reads what it is judged by
    tape.run(60)
    return tape.checkpoints(), tape.world


def holds(world, line):
    a, b = line["window"]
    return world.arrived is not None and a <= world.arrived <= b


def test_honest_engine_passes():
    r = sc.strip_test(LINES, run_honest, holds)
    assert r["pass"] and r["identical"] and r["verdict"] == "ACCEPT"
    assert r["hits_full"] == r["hits_stripped"] == [2]
    assert r["common"] > 0


def test_puppet_engine_caught():
    r = sc.strip_test(LINES, run_puppet, holds)
    assert not r["pass"]
    assert r["verdict"] == "REFUSE-UNCERTIFIED-CLAIM"
    assert r["first_mismatch"] is not None


def test_bad_hash_refused():
    with pytest.raises(ValueError):
        sc.strip_test(LINES, lambda ls: ({0: hashlib.sha1(b"x").digest()}, None), holds)


def run_quitter(lines):
    # stops early when the script has no OUTCOME lines
    tape = tt.Tape(World(), 5)
    for l in lines:
        if l["type"] == "ORDER":
            tape.schedule(l["at"], l["to_yd"])
    tape.run(60 if any(l["type"] == "OUTCOME" for l in lines) else 20)
    return tape.checkpoints(), tape.world


def run_sparse(lines):
    # one checkpoint per 1,000 ticks on a 60-tick run: only the start is shared
    tape = tt.Tape(World(), 1000)
    for l in lines:
        if l["type"] == "ORDER":
            tape.schedule(l["at"], l["to_yd"])
    tape.run(60)
    return tape.checkpoints(), tape.world


def test_run_cut_short_by_stripping_is_refused():
    r = sc.strip_test(LINES, run_quitter, lambda w, l: False)
    assert r["uncompared"] > 0 and r["verdict"] == "REFUSE-UNCERTIFIED-CLAIM" and not r["pass"]


def test_nothing_compared_after_start_could_not_look():
    r = sc.strip_test(LINES, run_sparse, lambda w, l: False)
    assert r["identical"] and r["compared_after_start"] == 0
    assert r["verdict"] == "COULD-NOT-LOOK" and not r["pass"]
