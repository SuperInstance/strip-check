//! The strip test passes for an engine that reads ORDERs only and catches a
//! puppet that reads OUTCOMEs; a failed OUTCOME changes nothing.
use honest_core::Sink;
use strip_check::{inputs, strip_test, Body, Line};
use tick_tape::{Tape, World};

/// A body moving along a road, metres; inputs are destinations.
#[derive(Clone, Default)]
struct Road {
    pos: i64,
    dest: i64,
}

impl World for Road {
    type Input = i64;
    type Snapshot = Road;
    fn step(&mut self, _t: u64, ins: &[i64]) {
        if let Some(d) = ins.last() {
            self.dest = *d;
        }
        self.pos += (self.dest - self.pos).signum() * 2;
    }
    fn encode<S: Sink>(&self, out: &mut S) {
        out.put(&self.pos.to_le_bytes());
        out.put(&self.dest.to_le_bytes());
    }
    fn snapshot(&self) -> Road {
        self.clone()
    }
    fn restore(&mut self, s: &Road) {
        *self = s.clone();
    }
}

/// OUTCOME check: the body is at `m` metres by the end.
type L = Line<i64, i64>;

fn script() -> Vec<L> {
    vec![
        L::order(1, "move", "Go to 300", "plan", 10, 300),
        L::outcome(2, "expect", "At 300 by the end", Some((150, 400)), 300),
        L::order(3, "move", "Back to 100", "plan", 400, 100),
        L::outcome(4, "expect", "At 100 by the end", Some((400, 600)), 100),
        L::outcome(
            5,
            "expect",
            "At 999 (wrong on purpose)",
            Some((400, 600)),
            999,
        ),
    ]
}

fn honest(lines: &[L]) -> Tape<Road> {
    let mut t = Tape::new(Road::default(), 50).unwrap();
    for (tick, i) in inputs(lines) {
        t.schedule(tick, i).unwrap();
    }
    t.run_to(600);
    t
}

/// WRONG ON PURPOSE: forces each OUTCOME's value at its window's start.
fn puppet(lines: &[L]) -> Tape<Road> {
    let mut t = Tape::new(Road::default(), 50).unwrap();
    for (tick, i) in inputs(lines) {
        t.schedule(tick, i).unwrap();
    }
    for l in lines {
        if let Body::Outcome {
            window: Some((a, _)),
            check: Some(v),
        } = &l.body
        {
            t.schedule(*a as u64, *v).unwrap();
        }
    }
    t.run_to(600);
    t
}

fn holds(w: &Road, l: &L) -> bool {
    matches!(&l.body, Body::Outcome { check: Some(v), .. } if w.pos == *v)
}

#[test]
fn honest_engine_passes() {
    let r = strip_test(&script(), honest, holds);
    assert!(r.pass(), "{r:?}");
    assert_eq!(
        r.hits_full,
        vec![4],
        "only the last position holds at the end"
    );
    assert!(r.comparison.common >= 13);
    assert!(r.verdict().accepted());
}

#[test]
fn puppet_is_caught() {
    let r = strip_test(&script(), puppet, holds);
    assert!(!r.pass());
    assert_eq!(r.verdict().code(), "REFUSE-UNCERTIFIED-CLAIM");
    assert!(r.comparison.first_mismatch.is_some());
}

#[test]
fn a_failed_outcome_changes_nothing() {
    let mut s = script();
    s.retain(|l| l.n != 5);
    let a = honest(&s);
    let b = honest(&script());
    assert_eq!(a.checkpoints(), b.checkpoints());
}

#[test]
fn text_is_never_state() {
    // a cast swap: change every line's text, keep ids, verbs and numbers
    let mut swapped = script();
    for l in &mut swapped {
        l.text = l.text.replace("Go", "Proceed");
    }
    assert_eq!(
        honest(&script()).checkpoints(),
        honest(&swapped).checkpoints()
    );
}

/// An engine that stops early when the script has no OUTCOMEs: the stripped
/// run is shorter. Before 2026-12-29 the comparison looked only at the ticks
/// both runs reached, so this passed.
fn quitter(lines: &[L]) -> Tape<Road> {
    let mut t = Tape::new(Road::default(), 50).unwrap();
    for (tick, i) in inputs(lines) {
        t.schedule(tick, i).unwrap();
    }
    let has_outcomes = lines.iter().any(|l| l.is_outcome());
    t.run_to(if has_outcomes { 600 } else { 200 });
    t
}

#[test]
fn a_run_cut_short_by_stripping_is_refused() {
    let r = strip_test(&script(), quitter, |_: &Road, _: &L| false);
    assert!(r.comparison.uncompared > 0);
    assert_eq!(r.verdict().code(), "REFUSE-UNCERTIFIED-CLAIM");
    assert!(!r.pass());
}

/// Checkpoints every 10,000 ticks on a 600-tick run: only the starting world
/// (tick 0) is in both logs, so the lines' effect was never compared.
fn sparse(lines: &[L]) -> Tape<Road> {
    let mut t = Tape::new(Road::default(), 10_000).unwrap();
    for (tick, i) in inputs(lines) {
        t.schedule(tick, i).unwrap();
    }
    t.run_to(600);
    t
}

#[test]
fn a_run_with_nothing_compared_after_the_start_could_not_look() {
    let r = strip_test(&script(), sparse, |_: &Road, _: &L| false);
    assert!(r.comparison.identical, "tick 0 alone matches");
    assert_eq!(r.compared_after_start, 0);
    assert_eq!(r.verdict().code(), "COULD-NOT-LOOK");
    assert!(!r.pass());
}
