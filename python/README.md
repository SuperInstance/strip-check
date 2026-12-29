# strip-check (Python)

Python wheel for the Rust crate [`strip-check`](https://crates.io/crates/strip-check).

A script is a list of dicts, each line typed `ORDER` (an input to the engine),
`OUTCOME` (an assertion with a window) or `GLOSS` (a note with a return and an
owner). `validate` checks a script against a declared `Policy` and never runs
anything. `strip_test` runs your engine twice, with and without every OUTCOME,
and requires the same checkpoints: an engine that reads what it is judged by
is caught. `check_overrides` keeps a referee-only log of every per-instance
parameter that departs from its class default.

```python
import strip_check as sc

policy = sc.Policy(["move", "halt"], ["arrive", "capture"], ["expect"],
                   arrival_markers=["kind:arrives"])
script = [
    {"n": 1, "type": "ORDER", "verb": "move", "unit": "a", "to_yd": 30,
     "at": 2, "source": "[A]", "line": "A moves"},
    {"n": 2, "type": "OUTCOME", "verb": "expect", "window": [10, 40],
     "check": {"kind": "arrives", "unit": "a"}, "line": "A up by 40"},
]
r = sc.validate(script, policy)
assert r["pass"] and r["counts"] == {"ORDER": 1, "OUTCOME": 1, "GLOSS": 0}
```

Times are integers on the script's own clock; convert them before calling.
`strip_test(lines, run, holds)` takes `run(lines) -> ({tick: hash}, world)`
(for example `tape.checkpoints()` and `tape.world()` from
[`tick-tape`](https://pypi.org/project/tick-tape/)) and
`holds(world, line) -> bool`.

The tests reproduce the Gettysburg Stage 5 scene I1 (Stage 4's counts 8/7/3)
and the same edits its acceptance suite makes. MIT licensed.
