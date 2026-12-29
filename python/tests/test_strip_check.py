"""strip-check from Python, checked against the Gettysburg Stage 5 scene
(scene I1, Stage 4's counts 8/7/3) and the same edits its acceptance suite
makes. If the Gettysburg reference module is importable (GETTYSBURG_ROOT),
every edit is also run through it and the two must agree."""
import copy
import json
import os
import re
import sys
from pathlib import Path

import pytest

import strip_check as sc

HERE = Path(__file__).resolve().parent
SCENE = HERE / "vectors" / "scene-I1.jsonl"
_TIME = re.compile(r"^Jul(\d) (\d{2}):(\d{2})(?::(\d{2}))?$")

ORDER_VERBS = ["enter", "say", "move", "depart", "halt", "hold"]
RESULT_VERBS = ["arrive", "reach", "break", "rout", "capture", "take", "kill", "die", "wound", "repulse",
                "win", "lose", "destroy", "overrun", "seize", "rout_enemy", "retreat_enemy", "surrender",
                "fall", "succeed", "fail", "speak"]
FUTURE = ["high water mark", "high-water mark", "turning point", "would later", "would never",
          "the rest is history", "doomed", "fateful", "last chance", "decisive"]
SEAT_VERBS = ["enter", "move", "depart", "halt", "hold"]


def t(s):
    m = _TIME.match(s.strip())
    if not m:
        raise ValueError(s)
    d, h, mi, se = (int(g or 0) for g in m.groups())
    return (d - 1) * 86400 + h * 3600 + mi * 60 + se


def load():
    rows = [json.loads(l) for l in SCENE.read_text(encoding="utf-8").splitlines() if l.strip()]
    return rows[0], rows[1:]


def policy(header):
    scene = header.get("kind") == "scene"
    return sc.Policy(
        ORDER_VERBS, RESULT_VERBS, ["expect"],
        arrival_markers=["kind:arrives"],
        banned_phrases=FUTURE,
        required={"move": ["to_yd"], "depart": ["to_yd"], "say": ["seat"]},
        scope_verbs=SEAT_VERBS,
        scope_actors=header.get("seat_party", []) if scene else None,
    )


def to_generic(lines):
    """Times on the army clock become integers; everything else stays."""
    out = []
    for l in lines:
        g = dict(l)
        if isinstance(g.get("at"), str):
            g["at"] = t(g["at"])
        if isinstance(g.get("window"), list) and all(isinstance(x, str) for x in g["window"]):
            g["window"] = [t(x) for x in g["window"]]
        out.append(g)
    return out


def edited(n, **kw):
    h, ls = load()
    ls = copy.deepcopy(ls)
    for l in ls:
        if l["n"] == n:
            for k, v in kw.items():
                if v is None:
                    l.pop(k, None)
                else:
                    l[k] = v
    return h, ls


def rules(h, ls):
    return set(sc.validate(to_generic(ls), policy(h))["rules"])


def test_scene_I1_valid_with_stage_4_counts():
    h, ls = load()
    r = sc.validate(to_generic(ls), policy(h))
    assert r["pass"], r["problems"]
    assert r["verdict"] == "ACCEPT"
    assert r["counts"] == {"ORDER": 8, "OUTCOME": 7, "GLOSS": 3}


EDITS = [
    ("untyped", (2,), {"type": None}, "R1"),
    ("result verb", (11,), {"verb": "capture"}, "R2"),
    ("speak", (11,), {"verb": "speak"}, "R2"),
    ("unknown verb", (11,), {"verb": "teleport_to"}, "R2"),
    ("no source", (11,), {"source": None}, "R2"),
    ("no time", (11,), {"at": None}, "TIME"),
    ("arrival words", (11,), {"line": "(Replay) Lee arrives on the ridge at 13:52"}, "R5"),
    ("arrival field", (11,), {"arrive_at": "Jul1 13:52"}, "R5"),
    ("forced", (17,), {"force": True}, "R3"),
    ("forced in check", (17,), {"check": {"kind": "arrives", "unit": "lee_party", "at_yd": 7000, "set": True}}, "R3"),
    ("point window", (8,), {"window": ["Jul1 10:30", "Jul1 10:30"]}, "WINDOW"),
    ("outcome verb", (17,), {"verb": "move"}, "VERB"),
    ("gloss owner", (5,), {"owner": None}, "R9"),
    ("gloss return", (6,), {"returns": None}, "R9"),
    ("gloss verb", (18,), {"verb": "say"}, "R9"),
    ("future", (18,), {"line": "The staff officer senses the high water mark ahead"}, "R10"),
    ("say needs seat", (2,), {"seat": None}, "REQ"),
]


@pytest.mark.parametrize("name,n,kw,rule", EDITS, ids=[e[0] for e in EDITS])
def test_acceptance_edits_refused(name, n, kw, rule):
    h, ls = edited(n[0], **kw)
    r = sc.validate(to_generic(ls), policy(h))
    assert not r["pass"]
    assert r["verdict"] == "REFUSE-MALFORMED"
    assert rule in r["rules"], r["problems"]


def test_arrival_outcome_needs_a_window():
    h, ls = edited(17, window=None)
    assert "R5" in rules(h, ls)


def test_scene_touches_only_its_seat():
    h, ls = load()
    ls = copy.deepcopy(ls) + [{"n": 19, "type": "ORDER", "verb": "move", "unit": "heth_division", "to_yd": 9000,
                               "at": "Jul1 11:00", "line": "(Replay) Heth forward", "source": "[A]"}]
    assert "R4" in rules(h, ls)
    assert "R4" not in rules(dict(h, kind="army"), ls)


def test_mentions_matches_words_not_substrings():
    w = sc.Policy(["go"], [], ["expect"]).arrival_words
    assert sc.mentions("Lee arrives", w)
    assert sc.mentions("they get to the ridge", w)
    assert not sc.mentions("a preacher", w)
    assert not sc.mentions("overreach", w)


def test_strip_outcomes_keeps_the_rest_in_order():
    h, ls = load()
    bare = sc.strip_outcomes(to_generic(ls))
    assert [l["n"] for l in bare] == [l["n"] for l in ls if l["type"] != "OUTCOME"]


def test_override_log():
    inst = [{"id": "u1", "class": "brigade", "params": {"pace": "quick", "men": "1800"}}]
    defaults = {"brigade": {"pace": "quick", "men": "1500"}}
    good = [{"id": "u1", "param": "men", "value": "1800", "class_default": "1500",
             "source": "[B] OR vol 27", "author_role": "referee"}]
    r = sc.check_overrides(inst, defaults, good)
    assert r["pass"], r["problems"]
    assert r["override_count"] == 1
    assert not sc.check_overrides(inst, defaults, [])["pass"]
    bad = [dict(good[0], author_role="author")]
    assert not sc.check_overrides(inst, defaults, bad)["pass"]


# ---------------------------------------------------------------- parity
def _reference():
    root = os.environ.get("GETTYSBURG_ROOT")
    if not root:
        return None
    sys.path.insert(0, root)
    try:
        from gettys5 import script as S  # noqa: PLC0415
    except ImportError:
        return None
    return S


@pytest.mark.parametrize("name,n,kw,rule", EDITS, ids=[e[0] for e in EDITS])
def test_parity_with_gettysburg_reference(name, n, kw, rule):
    S = _reference()
    if S is None:
        pytest.skip("GETTYSBURG_ROOT not set")
    h, ls = edited(n[0], **kw)
    assert bool(S.validate(h, ls)["problems"]) == (not sc.validate(to_generic(ls), policy(h))["pass"])
