# strip-check

Scripts whose expected outcomes can never drive the engine.

Every script line is one of three kinds:

| Kind | What it is | Reaches the engine? |
|---|---|---|
| **ORDER** | an input: a declared verb, a time, a source | yes, and nothing else does |
| **OUTCOME** | an assertion ("expect"), with a window when it is about a time | never |
| **GLOSS** | a note with an owner and a return point | never |

- `validate` checks a script against a declared `Policy`: ORDER verbs from
  a list and never a result verb (`arrive`, `capture`…); no field that
  forces a result; arrivals only in OUTCOME windows, and a window is never
  a point; every GLOSS owned; no line that knows the future; required
  fields per verb; a scope on which actors a script may move. Each problem
  names its rule (`R1`–`R10`, `DUP`, `TIME`, `REQ`, `VERB`, `WINDOW`).
- `strip_test` runs the engine on the whole script and on the script with
  every OUTCOME removed (with `tick-tape`), and requires identical
  checkpoint logs and the same OUTCOMEs holding. An engine that peeks at
  its own expectations fails.
- `overrides::check`: every per-instance parameter off its class default
  is in the log, written by the referee, with a source; the override count
  is reported each version. No hidden tuning.

The same check guards a controller under test: write the commands as
ORDERs and the expected sensor readings as OUTCOMEs, and the strip test
proves the controller never read the answers.

`no_std` + `alloc`, MSRV 1.70, depends on `honest-core` and `tick-tape`.

## Example

```rust
use honest_core::Sink;
use strip_check::{inputs, strip_test, validate, Body, Line, Policy};
use tick_tape::{Tape, World};

#[derive(Clone, Default)]
struct Valve { open: i64 }
impl World for Valve {
    type Input = i64;
    type Snapshot = i64;
    fn step(&mut self, _t: u64, ins: &[i64]) { if let Some(v) = ins.last() { self.open = *v; } }
    fn encode<S: Sink>(&self, out: &mut S) { out.put(&self.open.to_le_bytes()); }
    fn snapshot(&self) -> i64 { self.open }
    fn restore(&mut self, s: &i64) { self.open = *s; }
}

type L = Line<i64, i64>;
let script = vec![
    L::order(1, "set", "Open the valve to 40%", "runbook 7", 10, 40),
    L::outcome(2, "expect", "Valve at 40% by tick 20", Some((10, 20)), 40),
    L::gloss(3, "Why 40%: the pump's rated flow", "line 1", "ops"),
];
let policy = Policy::new(&["set"], &["force", "arrive"], &["expect"]);
assert!(validate(&script, &policy).pass());

let run = |lines: &[L]| {
    let mut tape = Tape::new(Valve::default(), 5).unwrap();
    for (tick, v) in inputs(lines) { tape.schedule(tick, v).unwrap(); } // ORDERs only
    tape.run_to(30);
    tape
};
let holds = |w: &Valve, l: &L| matches!(&l.body, Body::Outcome { check: Some(v), .. } if w.open == *v);
let report = strip_test(&script, run, holds);
assert!(report.pass());
assert_eq!(report.hits_full, vec![2]);
```

## Proven against

- Gettysburg Stage 5 item 16 (`gettys5/script.py`, `strip_test.py`): with
  the Gettysburg policy the Python wheel validates Scene I.1 with Stage 4's
  counts (8 ORDER, 7 OUTCOME, 3 GLOSS) and reproduces the reference's
  verdict on every edit of the locked acceptance suite.
- Rust tests: each rule fires alone on its own violation; the strip test
  passes an engine that reads ORDERs only, catches a puppet that forces its
  OUTCOMEs, and a failed OUTCOME or a cast swap (all text changed) changes
  no checkpoint; every override-log refusal of the reference.

## How it meshes

Runs on `tick-tape`; verdicts are `honest-core` (`REFUSE-MALFORMED` for a
script, `REFUSE-UNCERTIFIED-CLAIM` for an engine that failed the strip
test). ORDER times can come from `actor-clocks` samples.

## Licence

MIT.
