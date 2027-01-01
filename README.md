# strip-check

Scripts whose expected outcomes can never drive the engine.

A script for a simulation or a test rig mixes two kinds of line: what to do
("open the valve to 40% at tick 10") and what should happen ("the valve reads 40%
by tick 20"). If the engine can read the second kind, it can make its own exam
come out right. strip-check types every line, refuses scripts that blur the two,
and runs the engine with and without every expectation to show that the
expectations changed nothing.

![The strip test on the valve example: the checkpoint hashes of the run with every OUTCOME and the run without are identical, so the verdict is ACCEPT](docs/figures/strip.svg)

**What it is for.** You have an engine (a simulator, a game, a controller under
test) driven by a script, and the same script carries the expected results. You
want a mechanical check that the results are judged by the script and never fed to
the engine: that no field forces a result, no arrival is written as an order, and
removing every expectation leaves every checkpoint of the run untouched.

**What it is not.** It is not a proof that the engine ignores its expectations.
The strip test compares one pair of runs (all OUTCOMEs against none), and an engine
whose reads of OUTCOME lines cancel out passes it. That is measured below, with
the subset tests that catch it; see
[What this version does and does not do](#what-this-version-does-and-does-not-do).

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
  checkpoint logs (the same ticks and the same hashes, with at least one
  checkpoint after the tick-0 start) and the same OUTCOMEs holding. An engine
  whose reading of its own expectations changes any checkpoint fails.
- `overrides::check`: every per-instance parameter off its class default
  is in the log, written by the referee, with a source; the override count
  is reported each version. No hidden tuning.

The same check guards a controller under test: write the commands as
ORDERs and the expected sensor readings as OUTCOMEs, and the strip test
shows, for that script, that removing the answers changed nothing the
controller did (one witness of non-interference; see Proposition 8 below).

`no_std` + `alloc`, MSRV 1.70, depends on `honest-core` and `tick-tape`.

## Example

```toml
[dependencies]
strip-check = "0.1"
tick-tape = "0.1"
honest-core = "0.1"
```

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
assert_eq!(report.comparison.uncompared, 0); // both logs cover the same ticks
assert_eq!(report.compared_after_start, 6); // ticks 5 to 30; tick 0 is the shared start
```

The proving ground runs the same valve (its world also carries a second field) and
prints both checkpoint logs: seven checkpoints, ticks 0 to 30, identical hash for
hash (the figure above).

The Python wheel (`pip install strip-check`) takes scripts as lists of dicts and
returns the same report, including `"uncompared"` and `"compared_after_start"`; see
`python/README.md`.

## The idea, from intuition to equations

### The intuition

To find out whether a student copied from the answer key, give the exam twice:
once with the key stapled to the back, once without. If every answer is the same,
the key made no difference to this exam. That is the strip test. If one copy
comes back with pages the other lacks, the two are not the same exam, and the
test says so rather than comparing only the pages both have. It has one blind
spot: a student who looked at two answers in the key and wrote their average,
where the two errors happen to cancel, gives the same answers both times.

### Definitions

- **Script.** A list of lines S, each ORDER (an input at a tick), OUTCOME (an
  assertion, optionally with a window and a machine check) or GLOSS (a note).
  strip(S) is S with every OUTCOME removed (`strip_outcomes`).
- **Run.** run(S) builds and runs the engine on a `tick_tape::Tape` and returns it.
  Its **checkpoint log** C(S) maps each checkpoint tick to the SHA-256 of the
  world's canonical bytes (`World::encode`). An honest engine reads `inputs(S)`
  only: the ORDER lines.
- **Holds.** H(S) is the list of OUTCOME lines that `holds(world, line)` judges true
  on the final world.
- **Strip test.** `strip_test(S, run, holds)` computes C(S), C(strip(S)) and both
  hit lists. Its verdict is `REFUSE-UNCERTIFIED-CLAIM` if a checkpoint tick present
  in both logs has two hashes, if either log has a tick the other lacks
  (`comparison.uncompared > 0`), or if the hit lists differ; else `COULD-NOT-LOOK`
  if no checkpoint after tick 0 was compared (`compared_after_start = 0`: tick 0 is
  the starting world both runs share, so it shows nothing the lines did); else
  `ACCEPT`. `pass()` is `verdict() = ACCEPT`.
- **Non-interference** (Goguen and Meseguer): OUTCOME lines are high inputs and the
  checkpoint log is a low output. The engine is non-interfering on S if
  C(S′) = C(S″) for every pair of scripts S′, S″ that agree on everything but
  which of S's OUTCOME lines they keep. It is a 2-safety hyperproperty: each
  violation is witnessed by one pair of runs.

### The precise statements

**What a pass establishes.** If `strip_test` passes, then C(S) = C(strip(S)) as
maps (the same checkpoint ticks, each with the same hash), at least one of those
ticks is after the start, and the same OUTCOMEs hold on both final worlds.
*Status: read from the code (`StripReport::verdict`, `tick_tape::compare`);
`tests/strip.rs` checks a run cut short by stripping (refused) and a run with
nothing compared after the start (`COULD-NOT-LOOK`).*

**Proposition 8 (the strip test is one witness of non-interference; math doc).**
If the engine is non-interfering on S and its log has a checkpoint after tick 0,
the strip test passes. The converse fails: the strip test checks one pair,
(S, strip(S)), while non-interference is about every pair of OUTCOME subsets, and
an engine whose reads of two OUTCOME lines cancel passes the one pair while
OUTCOMEs drive its state. *Status: proven; the counterexample is run below.*

Proof. Non-interference gives C(S) = C(strip(S)) as maps, so no tick is
uncompared, no common tick differs, and the checkpoint after tick 0 is compared; equal logs
give equal final checkpoints; if the last tick is a checkpoint and `holds`
reads only encoded state, the hit lists agree too. For the converse, take the **cancelling puppet** in
`examples/proving_ground.rs`: it sets the valve to 40 + Σ(e − 40) over the
expected values e of the OUTCOME lines it can see. With OUTCOMEs expecting 40, 30,
50, 35 and 45 the sum is 0 with all of them and 0 with none, so the all-or-none test
passes; keep only the OUTCOME expecting 30 and the valve opens to 30 instead. ∎

![Eight runs under the strip test, checkpoint by checkpoint: the cancelling puppet gets ACCEPT, a run length taken from OUTCOME windows is refused for the honest valve and the alarm puppet alike, and a fixed run length accepts the valve and catches the puppet at tick 110](docs/figures/engines.svg)

**Proposition 8a (subsets: what suffices and what cannot).** For a script with k
OUTCOME lines:

1. Running `strip_test` on every one of the 2ᵏ − 1 scripts that keep a non-empty
   subset of the OUTCOMEs (each is compared with the same stripped run) is exactly
   non-interference over deletions of S's own OUTCOME lines, at the checkpoint ticks.
2. Any family of tests that leaves out one non-empty subset T can be passed by an
   engine that interferes: the engine that acts only when the OUTCOME lines it sees
   are exactly T.
3. If a fraction p of the non-empty subsets reveal a given engine, m subsets drawn
   uniformly at random catch it with probability 1 − (1 − p)ᵐ.

*Status: proven (1 by transitivity of equality: every subset's log equals the
stripped log, so all are equal to each other; 2 by construction; 3 by independence
of the draws). For the cancelling puppet the proving ground measures p = 24/31.*

So the math doc's suggested fix, "strip random subsets of outcome lines, not only
all of them", catches engines that are wrong by accident with a stated
probability, but no family short of all subsets is sound against an engine built
to pass the test; and even all subsets say nothing about OUTCOME lines the script
does not contain.

![The cancelling puppet under a strip test for each of the 31 non-empty subsets of its five OUTCOMEs: 24 caught, and the whole script, which is all the all-or-none test sees, passes](docs/figures/subsets.svg)

**Runs of different lengths are refused, so the harness must not read OUTCOMEs
either.** The `run` closure is part of what is tested. A harness that runs each
script "until the last tick any line names" runs the full script to the end of
its last OUTCOME window and the stripped script only to its last ORDER: the
harness itself reads the OUTCOME lines. The two logs then have different ticks,
and the strip test refuses the run with 19 checkpoints in one log only, for the
honest valve and for the **alarm puppet** (which raises an alarm when an OUTCOME
window opens) alike. With a fixed run length (both scripts to tick 201), the
honest valve gets `ACCEPT` and the alarm puppet is refused at tick 110, its first
checkpoint after the alarm. *Status: measured below; read from the code.* An
earlier draft of 0.1.0 compared only the ticks both logs had, which let both
runs under that harness pass; the 0.1.0 release refuses them (CHANGELOG).

### A worked example

Follow the README's valve through the definitions. The script has one ORDER (set
40 at tick 10), one OUTCOME (expect 40 in [10, 20]) and one GLOSS. `inputs` yields
[(10, 40)] for both the full and the stripped script, because OUTCOME and GLOSS
lines never produce inputs, so the honest engine receives the same inputs both
times and, being deterministic, produces the same states: hash `374708…` at ticks
0, 5 and 10 (the valve is still shut when tick 10's checkpoint is taken, since that
checkpoint is the state *before* tick 10 runs) and `16329b…` from tick 15 on (the
proving ground's world, which also carries an alarm field, so the hashes are its
own). The final world has the valve at 40, so OUTCOME 2 holds in both runs:
hits [2] and [2], 7 common checkpoints, 0 uncompared, `ACCEPT`.

Now the cancelling puppet, by hand. Kept OUTCOMEs {40, 30, 50, 35, 45}: bias =
0 − 10 + 10 − 5 + 5 = 0, valve at 40, same as stripped: pass. Kept {30}: bias −10,
valve at 30 from tick 10, so the checkpoint at tick 20 differs (the first one
after the ORDER runs): refused, first mismatch at tick 20, as the table shows.

## Measured, not claimed

Every number in this section is printed by
`cargo run --release --example proving_ground` (deterministic; under a second).
The road scripts are the crate's own test scripts (`tests/strip.rs`); the valve
puppets are written in the example and marked WRONG ON PURPOSE.

**The README's valve**, checkpoint by checkpoint (strip test: ACCEPT; common
checkpoints 7; OUTCOMEs holding, full and stripped: [2] and [2]):

| Tick | Checkpoint, full script | Checkpoint, OUTCOMEs stripped |
|---|---|---|
| 0 | `374708…` | `374708…` |
| 5 | `374708…` | `374708…` |
| 10 | `374708…` | `374708…` |
| 15 | `16329b…` | `16329b…` |
| 20 | `16329b…` | `16329b…` |
| 25 | `16329b…` | `16329b…` |
| 30 | `16329b…` | `16329b…` |

**Engines under the strip test.** OUTCOMEs are listed by line number:

| Engine | Common checkpoints | First mismatch | Uncompared | OUTCOMEs holding, full | OUTCOMEs holding, stripped | Verdict |
|---|---|---|---|---|---|---|
| honest engine (road) | 13 | none | 0 | [4] | [4] | `ACCEPT` |
| forcing puppet (road) | 13 | tick 450 | 0 | [] | [4] | `REFUSE-UNCERTIFIED-CLAIM` |
| cancelling puppet, all OUTCOMEs | 21 | none | 0 | [2] | [2] | `ACCEPT` |
| cancelling puppet, one OUTCOME kept | 21 | tick 20 | 0 | [3] | [] | `REFUSE-UNCERTIFIED-CLAIM` |
| honest valve, run to last window | 2 | none | 19 | [2] | [2] | `REFUSE-UNCERTIFIED-CLAIM` |
| alarm puppet, run to last window | 2 | none | 19 | [2] | [2] | `REFUSE-UNCERTIFIED-CLAIM` |
| honest valve, both run to tick 201 | 21 | none | 0 | [2] | [2] | `ACCEPT` |
| alarm puppet, both run to tick 201 | 21 | tick 110 | 0 | [2] | [2] | `REFUSE-UNCERTIFIED-CLAIM` |

The two harnesses differ only in run length. Taken from OUTCOME windows, it makes
the runs reach different ticks, and both engines are refused; fixed, the verdict
tells the honest valve from the alarm puppet.

**Strip tests over the cancelling puppet's OUTCOMEs** (five OUTCOMEs, expecting
40, 30, 50, 35 and 45; each test is `strip_test` on a script that keeps some of
them):

| Test | Scripts tried | Puppet caught by |
|---|---|---|
| all-or-none (strip_test on the whole script) | 1 | 0 |
| one OUTCOME kept at a time | 5 | 4 |
| one OUTCOME left out at a time | 5 | 4 |
| every non-empty subset of the 5 OUTCOMEs | 31 | 24 |

The 7 subsets the puppet survives are exactly those whose biases sum to 0 ({40},
{30, 50}, {35, 45} and their unions). A non-empty subset drawn uniformly at random
catches the puppet with probability 24/31 = 0.77.

**`validate` is lexical.** Arrival wording in an ORDER is caught by the word list,
not by meaning (default `Policy::new` arrival words):

| ORDER text (verb move) | Rules broken |
|---|---|
| The brigade moves to the ridge | none |
| The brigade arrives at the ridge | R5 |
| The brigade reaches the ridge | R5 |
| The brigade makes it to the ridge | none |
| The brigade is on the ridge by noon | none |

## Proven against

- Gettysburg Stage 5 item 16 (`gettys5/script.py`, `strip_test.py`): with
  the Gettysburg policy the Python wheel validates Scene I.1 with Stage 4's
  counts (8 ORDER, 7 OUTCOME, 3 GLOSS) and reproduces the reference's
  verdict on every edit of the locked acceptance suite.
- Rust tests: each rule fires alone on its own violation; the strip test
  passes an engine that reads ORDERs only, catches a puppet that forces its
  OUTCOMEs, and a failed OUTCOME or a cast swap (all text changed) changes
  no checkpoint; every override-log refusal of the reference.

## When to reach for it

- **A scripted simulation or game** whose scenario files carry expected results
  ("the brigade is on the ridge by 15:00"), and you need to know the engine plays
  the orders and is only judged by the expectations.
- **Hardware-in-the-loop and controller tests**: commands as ORDERs, expected
  readings as OUTCOMEs, so a controller that "knows the answer" shows up as a
  checkpoint mismatch.
- **Authoring rules for many writers**: `validate` gives every script the same
  declared vocabulary (verbs, forcing fields, arrival words, scope), with a named
  rule for each refusal, before anything runs.
- **Tuning audits**: `overrides::check` keeps every per-instance departure from a
  class default in a referee-written log with a source.

**Look elsewhere** if you need a proof of non-interference for all inputs (a type
system for information flow, such as the SLam calculus or Jif-style labels, or a
relational verifier for 2-safety properties), property-based search over scripts
(`proptest` or `quickcheck` driving `strip_test` over generated OUTCOME subsets),
or semantic checks of script text (`validate` matches words, not meaning).

**Cost.** `validate` is one pass over the lines, with a word scan per line for
arrival words and banned phrases. `strip_test` runs the engine twice and hashes
the world once per checkpoint (SHA-256 of `World::encode`'s bytes); the logs are
`BTreeMap`s of 32-byte digests. Testing every subset of k OUTCOMEs costs 2ᵏ runs.
`no_std` with `alloc`.

## How it fits the fleet

The math doc's never-rule "outcomes must not drive state" is a rule in the
**influence order**: information may flow from ORDER lines to world state, never
from OUTCOME lines. strip-check is its test, and the same law covers the judge
that has no port on any gating path and the runtime that never samples.

Runs on `tick-tape` (the `World`, the tape and its checkpoint log); verdicts are
`honest-core` (`REFUSE-MALFORMED` for a script, `REFUSE-UNCERTIFIED-CLAIM` for an
engine that failed the strip test). ORDER times can come from `actor-clocks`
samples. A tape's checkpoint log can be put on an `honest-core` chain
(`Tape::log_chain`), so a passing run is vouched for by one anchor.

## What this version does and does not do

Checked against 0.1.1 (commit `a3056ef`, the default branch on 2027-01-01, with
honest-core 0.1.1 and tick-tape 0.1.1 from crates.io as `Cargo.lock` pins them),
with the proving-ground example and the test suite:

1. **One pair, not every pair.** `strip_test` compares all OUTCOMEs against none.
   An engine whose reads cancel passes (measured: the cancelling puppet). To test
   subsets, call `strip_test` on scripts that keep each subset, as the example
   does; even then only an exhaustive family is sound (Proposition 8a). The earlier
   README said "an engine that peeks at its own expectations fails" and that the
   strip test "proves the controller never read the answers"; both now say what a
   pass shows. The crate-level docs in `src/lib.rs` still call the strip test
   "proof that the engine is driven by inputs alone".
2. **Checkpoints are samples.** State is compared only at checkpoint ticks (every
   `every` ticks of the tape) and, through `holds`, on the final world. A change
   that is undone before the next checkpoint, or a field that no OUTCOME checks
   after the last checkpoint, is not seen.
3. **Determinism is the caller's.** The test assumes `run` is a function of its
   script. A nondeterministic engine fails spuriously, or passes by luck.
4. **A script with no OUTCOMEs** passes trivially (when a checkpoint after the
   start is compared): both runs are of the same script.
5. **`validate` is lexical.** Arrival words, banned phrases and forcing fields are
   matched as words and names from the policy's lists; "makes it to the ridge"
   passes R5 under the default list (measured above).
6. **Docs.** The README's images are relative paths: they render on GitHub, and on
   crates.io through the `repository` field. `docs/` is not in `Cargo.toml`'s
   `include`, so the published crate carries neither the SVGs nor the figure
   script.

## Reproduce the numbers and figures

```sh
cargo test                                        # 11 tests and 2 doctests
cargo run --release --example proving_ground      # every number in this README
python3 docs/figures/make_figures.py              # redraw every figure from the same run
```

The figure script needs only the Python standard library; `docs/figures/svgkit.py`
draws the SVGs.

## References

Cited from memory, not re-read for this README.

- J. A. Goguen and J. Meseguer, "Security policies and security models", IEEE
  Symposium on Security and Privacy, 1982: non-interference.
- T. Terauchi and A. Aiken, "Secure information flow as a safety problem", SAS
  2005: 2-safety and self-composition.
- M. R. Clarkson and F. B. Schneider, "Hyperproperties", *Journal of Computer
  Security* 18 (2010).
- N. Heintze and J. G. Riecke, "The SLam calculus", POPL 1998; A. C. Myers, "JFlow",
  POPL 1999: information-flow types.
- The fleet's own: "The mathematics under the fleet" (2026-12-29), Proposition 8,
  structure 11 and the never-rule table; Gettysburg Stage 4 authoring rules
  R1–R10 and Stage 5 item 16; `SPEC.md` in this crate.

## Licence

MIT.
