//! Prints every number in the README, using only the crate's public API
//! (plus `tick-tape`, which it runs on).
//!
//! ```text
//! cargo run --release --example proving_ground          # the README's tables
//! cargo run --release --example proving_ground -- json  # the same run as JSON, for docs/figures
//! ```
//!
//! Parts: the README's valve example; an honest engine against a puppet
//! that forces its OUTCOMEs (the crate's own test script); a puppet whose
//! OUTCOME lines cancel, which the all-or-none strip test cannot see and a
//! strip test over OUTCOME subsets can; and a harness whose run length comes
//! from OUTCOME windows, which the strip test refuses for the honest valve and
//! the alarm puppet alike (the two runs reach different ticks), while a fixed
//! run length accepts the honest valve and catches the puppet.

use honest_core::sha256::hex;
use honest_core::{Digest, Sink};
use std::collections::BTreeMap;
use std::fmt::Write as _;
use strip_check::{inputs, strip_outcomes, strip_test, validate, Body, Line, Policy, StripReport};
use tick_tape::{compare, Tape, World};

// ------------------------------------------------------------ worlds

/// The README's valve: inputs set the opening; `alarm` is a second field a
/// puppet can touch without changing what the OUTCOMEs check.
#[derive(Clone, Default)]
struct Valve {
    open: i64,
    alarm: i64,
}

#[derive(Clone, Copy, Debug)]
enum Cmd {
    Set(i64),
    Alarm,
}

impl World for Valve {
    type Input = Cmd;
    type Snapshot = Valve;
    fn step(&mut self, _t: u64, ins: &[Cmd]) {
        for i in ins {
            match i {
                Cmd::Set(v) => self.open = *v,
                Cmd::Alarm => self.alarm = 1,
            }
        }
    }
    fn encode<S: Sink>(&self, out: &mut S) {
        out.put(&self.open.to_le_bytes());
        out.put(&self.alarm.to_le_bytes());
    }
    fn snapshot(&self) -> Valve {
        self.clone()
    }
    fn restore(&mut self, s: &Valve) {
        *self = s.clone();
    }
}

/// The crate's test world: a body on a road, 2 m per tick toward its destination.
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

type VL = Line<Cmd, i64>;
type RL = Line<i64, i64>;

fn short(d: &Digest) -> String {
    String::from_utf8(hex(d)[..6].to_vec()).unwrap()
}

fn verdict_word(r: &StripReport) -> &'static str {
    r.verdict().code()
}

// ------------------------------------------------- 1. the README's example

fn quick_start() -> (StripReport, Vec<(u64, String, String)>) {
    let script = vec![
        VL::order(
            1,
            "set",
            "Open the valve to 40%",
            "runbook 7",
            10,
            Cmd::Set(40),
        ),
        VL::outcome(2, "expect", "Valve at 40% by tick 20", Some((10, 20)), 40),
        VL::gloss(3, "Why 40%: the pump's rated flow", "line 1", "ops"),
    ];
    let policy = Policy::new(&["set"], &["force", "arrive"], &["expect"]);
    assert!(validate(&script, &policy).pass());
    let run = |lines: &[VL]| {
        let mut tape = Tape::new(Valve::default(), 5).unwrap();
        for (tick, v) in inputs(lines) {
            tape.schedule(tick, v).unwrap();
        }
        tape.run_to(30);
        tape
    };
    let holds =
        |w: &Valve, l: &VL| matches!(&l.body, Body::Outcome { check: Some(v), .. } if w.open == *v);
    let report = strip_test(&script, run, holds);
    let full = run(&script);
    let bare = run(&strip_outcomes(&script));
    let logs = full
        .checkpoints()
        .iter()
        .map(|(t, h)| (*t, short(h), short(&bare.checkpoints()[t])))
        .collect();
    (report, logs)
}

// ------------------------------------------- 2. honest engine against puppet

fn road_script() -> Vec<RL> {
    vec![
        RL::order(1, "move", "Go to 300", "plan", 10, 300),
        RL::outcome(2, "expect", "At 300 by the end", Some((150, 400)), 300),
        RL::order(3, "move", "Back to 100", "plan", 400, 100),
        RL::outcome(4, "expect", "At 100 by the end", Some((400, 600)), 100),
        RL::outcome(
            5,
            "expect",
            "At 999 (wrong on purpose)",
            Some((400, 600)),
            999,
        ),
    ]
}

fn road_honest(lines: &[RL]) -> Tape<Road> {
    let mut t = Tape::new(Road::default(), 50).unwrap();
    for (tick, i) in inputs(lines) {
        t.schedule(tick, i).unwrap();
    }
    t.run_to(600);
    t
}

/// WRONG ON PURPOSE: forces each OUTCOME's value at its window's start.
fn road_puppet(lines: &[RL]) -> Tape<Road> {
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

fn road_holds(w: &Road, l: &RL) -> bool {
    matches!(&l.body, Body::Outcome { check: Some(v), .. } if w.pos == *v)
}

// ------------------------------------------------ 3. the cancelling puppet

const SET: i64 = 40;

/// ORDER: set 40 at tick 10. OUTCOMEs: the valve reads 40 (true), and four
/// wrong guesses in two pairs that sit symmetrically around 40.
fn cancel_script() -> Vec<VL> {
    let mut s = vec![VL::order(
        1,
        "set",
        "Open the valve to 40%",
        "runbook 7",
        10,
        Cmd::Set(SET),
    )];
    for (n, v) in [(2, 40), (3, 30), (4, 50), (5, 35), (6, 45)] {
        s.push(VL::outcome(
            n,
            "expect",
            "Valve reading",
            Some((20, 200)),
            v,
        ));
    }
    s
}

/// WRONG ON PURPOSE: "calibrates" each setpoint by the sum of every OUTCOME's
/// distance from it. Expectations that sit symmetrically around the setpoint
/// cancel, so with all of them (or none) it behaves exactly like the honest engine.
fn valve_cancel(lines: &[VL]) -> Tape<Valve> {
    let bias: i64 = lines
        .iter()
        .filter_map(|l| match &l.body {
            Body::Outcome { check: Some(v), .. } => Some(v - SET),
            _ => None,
        })
        .sum();
    let mut t = Tape::new(Valve::default(), 10).unwrap();
    for (tick, i) in inputs(lines) {
        let i = match i {
            Cmd::Set(v) => Cmd::Set(v + bias),
            other => other,
        };
        t.schedule(tick, i).unwrap();
    }
    t.run_to(200);
    t
}

fn valve_holds(w: &Valve, l: &VL) -> bool {
    matches!(&l.body, Body::Outcome { check: Some(v), .. } if w.open == *v)
}

/// The script with only the OUTCOMEs whose bit is set in `mask` (ORDER kept).
fn keep(lines: &[VL], mask: u32) -> Vec<VL> {
    let mut k = 0;
    lines
        .iter()
        .filter(|l| {
            if !l.is_outcome() {
                return true;
            }
            let on = mask & (1 << k) != 0;
            k += 1;
            on
        })
        .cloned()
        .collect()
}

struct Subset {
    mask: u32,
    expected: Vec<i64>,
    bias: i64,
    verdict: &'static str,
}

fn subsets() -> Vec<Subset> {
    let s = cancel_script();
    let checks: Vec<i64> = s
        .iter()
        .filter_map(|l| match &l.body {
            Body::Outcome { check: Some(v), .. } => Some(*v),
            _ => None,
        })
        .collect();
    (0..1u32 << checks.len())
        .map(|mask| {
            let kept = keep(&s, mask);
            let expected: Vec<i64> = (0..checks.len())
                .filter(|i| mask & (1 << i) != 0)
                .map(|i| checks[i])
                .collect();
            let r = strip_test(&kept, valve_cancel, valve_holds);
            Subset {
                mask,
                bias: expected.iter().map(|v| v - SET).sum(),
                expected,
                verdict: verdict_word(&r),
            }
        })
        .collect()
}

// --------------------------------------- 4. run length taken from OUTCOMEs

/// The script for part 4: one ORDER, one OUTCOME whose window ends late.
fn horizon_script() -> Vec<VL> {
    vec![
        VL::order(
            1,
            "set",
            "Open the valve to 40%",
            "runbook 7",
            10,
            Cmd::Set(40),
        ),
        VL::outcome(
            2,
            "expect",
            "Valve at 40% through tick 200",
            Some((100, 200)),
            40,
        ),
    ]
}

/// A common harness habit: run until the last tick any line names.
fn last_tick(lines: &[VL]) -> u64 {
    lines
        .iter()
        .map(|l| match &l.body {
            Body::Order { at: Some(t), .. } => *t,
            Body::Outcome {
                window: Some((_, b)),
                ..
            } => *b,
            _ => 0,
        })
        .max()
        .unwrap_or(0) as u64
        + 1
}

fn horizon_run(lines: &[VL], puppet: bool, fixed: bool) -> Tape<Valve> {
    let mut t = Tape::new(Valve::default(), 10).unwrap();
    for (tick, i) in inputs(lines) {
        t.schedule(tick, i).unwrap();
    }
    if puppet {
        // WRONG ON PURPOSE: raises an alarm when an OUTCOME window opens
        for l in lines {
            if let Body::Outcome {
                window: Some((a, _)),
                ..
            } = &l.body
            {
                t.schedule(*a as u64, Cmd::Alarm).unwrap();
            }
        }
    }
    t.run_to(if fixed { 201 } else { last_tick(lines) });
    t
}

// ------------------------------------------------------- per-checkpoint rows

struct Row {
    name: &'static str,
    report: StripReport,
    ticks: Vec<(u64, &'static str)>, // same | differs | only-full | only-stripped
    span: u64,
}

fn row(
    name: &'static str,
    report: StripReport,
    a: &BTreeMap<u64, Digest>,
    b: &BTreeMap<u64, Digest>,
    span: u64,
) -> Row {
    let mut ticks: Vec<(u64, &'static str)> = Vec::new();
    for (t, h) in a {
        ticks.push((
            *t,
            match b.get(t) {
                Some(g) if g == h => "same",
                Some(_) => "differs",
                None => "only-full",
            },
        ));
    }
    for t in b.keys() {
        if !a.contains_key(t) {
            ticks.push((*t, "only-stripped"));
        }
    }
    ticks.sort();
    // the report's own comparison must agree with this tally
    assert_eq!(compare(a, b), report.comparison);
    Row {
        name,
        report,
        ticks,
        span,
    }
}

fn rows() -> Vec<Row> {
    let mut out = Vec::new();
    let rs = road_script();
    let bare = strip_outcomes(&rs);
    for (name, f) in [
        (
            "honest engine (road)",
            road_honest as fn(&[RL]) -> Tape<Road>,
        ),
        ("forcing puppet (road)", road_puppet),
    ] {
        let r = strip_test(&rs, f, road_holds);
        out.push(row(
            name,
            r,
            f(&rs).checkpoints(),
            f(&bare).checkpoints(),
            600,
        ));
    }
    let cs = cancel_script();
    let cb = strip_outcomes(&cs);
    let r = strip_test(&cs, valve_cancel, valve_holds);
    out.push(row(
        "cancelling puppet, all OUTCOMEs",
        r,
        valve_cancel(&cs).checkpoints(),
        valve_cancel(&cb).checkpoints(),
        200,
    ));
    let one = keep(&cs, 0b00010); // only the OUTCOME expecting 30
    let r = strip_test(&one, valve_cancel, valve_holds);
    out.push(row(
        "cancelling puppet, one OUTCOME kept",
        r,
        valve_cancel(&one).checkpoints(),
        valve_cancel(&cb).checkpoints(),
        200,
    ));
    let hs = horizon_script();
    let hb = strip_outcomes(&hs);
    for (name, puppet, fixed) in [
        ("honest valve, run to last window", false, false),
        ("alarm puppet, run to last window", true, false),
        ("honest valve, both run to tick 201", false, true),
        ("alarm puppet, both run to tick 201", true, true),
    ] {
        let run = |l: &[VL]| horizon_run(l, puppet, fixed);
        let r = strip_test(&hs, run, valve_holds);
        out.push(row(
            name,
            r,
            run(&hs).checkpoints(),
            run(&hb).checkpoints(),
            200,
        ));
    }
    out
}

fn main() {
    let json = std::env::args().any(|a| a == "json");
    let (qs, qs_logs) = quick_start();
    let rws = rows();
    let subs = subsets();

    if json {
        let mut o = String::from("{\"quick\":[");
        for (i, (t, a, b)) in qs_logs.iter().enumerate() {
            write!(o, "{}[{t},\"{a}\",\"{b}\"]", if i > 0 { "," } else { "" }).unwrap();
        }
        o.push_str("],\"rows\":[");
        for (i, r) in rws.iter().enumerate() {
            write!(
                o,
                "{}{{\"name\":\"{}\",\"verdict\":\"{}\",\"span\":{},\"first_mismatch\":{},\"ticks\":[",
                if i > 0 { "," } else { "" },
                r.name,
                verdict_word(&r.report),
                r.span,
                r.report
                    .comparison
                    .first_mismatch
                    .map_or("null".to_string(), |t| t.to_string())
            )
            .unwrap();
            for (j, (t, st)) in r.ticks.iter().enumerate() {
                write!(o, "{}[{t},\"{st}\"]", if j > 0 { "," } else { "" }).unwrap();
            }
            o.push_str("]}");
        }
        o.push_str("],\"subsets\":[");
        for (i, s) in subs.iter().enumerate() {
            write!(
                o,
                "{}{{\"mask\":{},\"expected\":{:?},\"bias\":{},\"verdict\":\"{}\"}}",
                if i > 0 { "," } else { "" },
                s.mask,
                s.expected,
                s.bias,
                s.verdict
            )
            .unwrap();
        }
        o.push_str("]}");
        println!("{o}");
        return;
    }

    println!("## 1. The README's valve\n");
    println!(
        "strip test: {}; common checkpoints {}; OUTCOMEs holding (full / stripped): {:?} / {:?}",
        verdict_word(&qs),
        qs.comparison.common,
        qs.hits_full,
        qs.hits_stripped
    );
    println!("\n| Tick | Checkpoint, full script | Checkpoint, OUTCOMEs stripped |");
    println!("|---|---|---|");
    for (t, a, b) in &qs_logs {
        println!("| {t} | `{a}…` | `{b}…` |");
    }

    println!("\n## 2. Engines under the strip test\n");
    println!("| Engine | Common checkpoints | First mismatch | Uncompared | OUTCOMEs holding, full | OUTCOMEs holding, stripped | Verdict |");
    println!("|---|---|---|---|---|---|---|");
    for r in &rws {
        let c = &r.report.comparison;
        println!(
            "| {} | {} | {} | {} | {:?} | {:?} | `{}` |",
            r.name,
            c.common,
            c.first_mismatch
                .map_or("none".to_string(), |t| format!("tick {t}")),
            c.uncompared,
            r.report.hits_full,
            r.report.hits_stripped,
            verdict_word(&r.report)
        );
    }

    println!("\n## 3. validate is lexical\n");
    let policy = Policy::new(&["move"], &["arrive", "capture"], &["expect"]);
    println!("| ORDER text (verb move) | Rules broken |");
    println!("|---|---|");
    for text in [
        "The brigade moves to the ridge",
        "The brigade arrives at the ridge",
        "The brigade reaches the ridge",
        "The brigade makes it to the ridge",
        "The brigade is on the ridge by noon",
    ] {
        let script = vec![Line::<(), ()>::order(
            1,
            "move",
            text,
            "orders p.3",
            600,
            (),
        )];
        let rules: Vec<&str> = validate(&script, &policy).rules().into_iter().collect();
        println!(
            "| {text} | {} |",
            if rules.is_empty() {
                "none".to_string()
            } else {
                rules.join(", ")
            }
        );
    }

    println!("\n## 4. Strip tests over every subset of the cancelling puppet's OUTCOMEs\n");
    let n_out = subs.iter().map(|s| s.expected.len()).max().unwrap_or(0);
    let nonempty: Vec<&Subset> = subs.iter().filter(|s| s.mask != 0).collect();
    let caught = nonempty.iter().filter(|s| s.verdict != "ACCEPT").count();
    let all = subs.last().unwrap();
    println!("| Test | Scripts tried | Puppet caught by |");
    println!("|---|---|---|");
    println!(
        "| all-or-none (strip_test on the whole script) | 1 | {} |",
        if all.verdict == "ACCEPT" { 0 } else { 1 }
    );
    println!(
        "| one OUTCOME kept at a time | {} | {} |",
        n_out,
        subs.iter()
            .filter(|s| s.expected.len() == 1 && s.verdict != "ACCEPT")
            .count()
    );
    println!(
        "| one OUTCOME left out at a time | {} | {} |",
        n_out,
        subs.iter()
            .filter(|s| s.expected.len() + 1 == n_out && s.verdict != "ACCEPT")
            .count()
    );
    println!(
        "| every non-empty subset of the {} OUTCOMEs | {} | {} |",
        n_out,
        nonempty.len(),
        caught
    );
    println!("\nSubsets the puppet survives (their biases cancel):");
    for s in nonempty.iter().filter(|s| s.verdict == "ACCEPT") {
        println!("- expected {:?}, bias {}", s.expected, s.bias);
    }
    println!(
        "\nA non-empty subset drawn uniformly at random catches the puppet with probability {}/{} = {:.2}.",
        caught,
        nonempty.len(),
        caught as f64 / nonempty.len() as f64
    );
}
