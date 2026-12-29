//! # strip-check
//!
//! Scripts whose expected outcomes can never drive the engine.
//!
//! A script line is one of three kinds:
//!
//! - **ORDER**: an input. It has a verb from a declared list, a time and a
//!   source. Only ORDER lines ever reach the engine.
//! - **OUTCOME**: an assertion about the run ("expect"), checked after the
//!   run. About a time it carries a window, never a point.
//! - **GLOSS**: a note for the reader with an owner and a return point. It
//!   performs nothing.
//!
//! [`validate`] checks a script against a declared [`Policy`] (result verbs
//! an ORDER may not use, fields that would force a result, arrival words that
//! belong to OUTCOMEs, phrases that know the future, required fields per verb,
//! a scope on which actors a script may move). [`strip_test`] runs the engine
//! twice, on the whole script and on the script with every OUTCOME removed,
//! and requires identical checkpoint logs (`tick-tape`): proof that the
//! engine is driven by inputs alone. [`overrides`] checks that every
//! per-instance parameter off its class default is logged, with a source, by
//! the referee role.
//!
//! The rules are Gettysburg Stage 4's authoring rules (R1–R10) and Stage 5
//! item 16, generalised: the same check proves that a controller under test
//! never peeks at the expected sensor readings written beside its commands.
//!
//! ```
//! use strip_check::{validate, Body, Line, Policy};
//!
//! let policy = Policy::new(&["move", "halt"], &["arrive", "capture"], &["expect"]);
//! let script = vec![
//!     Line::order(1, "move", "Move the brigade to the ridge", "orders book p.3", 600, ()),
//!     Line::outcome(2, "expect", "The brigade is on the ridge", Some((1500, 2400)), ()),
//!     Line::gloss(3, "Why the ridge matters", "line 1", "narrator"),
//! ];
//! let report = validate(&script, &policy);
//! assert!(report.pass(), "{:?}", report.problems);
//! assert_eq!(report.counts, [1, 1, 1]);
//!
//! let forced = vec![Line::<(), ()>::order(1, "arrive", "They arrive", "x", 600, ())];
//! assert_eq!(validate(&forced, &policy).problems[0].rule, "R2");
//! # let _: &Body<(), ()> = &script[0].body;
//! ```
#![no_std]
#![forbid(unsafe_code)]
#![warn(missing_docs)]

extern crate alloc;
#[cfg(feature = "std")]
extern crate std;

use alloc::collections::BTreeSet;
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use honest_core::{Refusal, Verdict};
use tick_tape::{compare, Comparison, Tape, World};

pub mod overrides;

/// What a line is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Body<I, A> {
    /// An input to the engine at `at` (a tick or a time on the script's
    /// clock; `None` if the line gave none, which validation refuses).
    Order {
        /// When it takes effect.
        at: Option<i64>,
        /// Where it comes from.
        source: String,
        /// The engine input.
        input: I,
    },
    /// An assertion checked after the run.
    Outcome {
        /// The window it expects, if it is about a time.
        window: Option<(i64, i64)>,
        /// What to check, if machine-checkable.
        check: Option<A>,
    },
    /// A note for the reader.
    Gloss {
        /// Where the reader returns to.
        returns: String,
        /// Who owns the note.
        owner: String,
    },
    /// A line with no type (refused by R1).
    Untyped,
}

/// One script line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line<I, A> {
    /// The line number (unique).
    pub n: u64,
    /// The verb (`""` for none).
    pub verb: String,
    /// The text shown to people (never read by the engine).
    pub text: String,
    /// Names of every field the line carries, including nested check fields:
    /// used to refuse forcing fields and arrival fields.
    pub fields: Vec<String>,
    /// The actor an ORDER moves, if any (for the scope rule).
    pub actor: Option<String>,
    /// The kind of line, with its payload.
    pub body: Body<I, A>,
}

impl<I, A> Line<I, A> {
    /// An ORDER line.
    pub fn order(n: u64, verb: &str, text: &str, source: &str, at: i64, input: I) -> Self {
        Self {
            n,
            verb: verb.into(),
            text: text.into(),
            fields: Vec::new(),
            actor: None,
            body: Body::Order {
                at: Some(at),
                source: source.into(),
                input,
            },
        }
    }

    /// An OUTCOME line.
    pub fn outcome(n: u64, verb: &str, text: &str, window: Option<(i64, i64)>, check: A) -> Self {
        Self {
            n,
            verb: verb.into(),
            text: text.into(),
            fields: Vec::new(),
            actor: None,
            body: Body::Outcome {
                window,
                check: Some(check),
            },
        }
    }

    /// A GLOSS line.
    pub fn gloss(n: u64, text: &str, returns: &str, owner: &str) -> Self {
        Self {
            n,
            verb: String::new(),
            text: text.into(),
            fields: Vec::new(),
            actor: None,
            body: Body::Gloss {
                returns: returns.into(),
                owner: owner.into(),
            },
        }
    }

    /// Whether this is an OUTCOME line.
    pub fn is_outcome(&self) -> bool {
        matches!(self.body, Body::Outcome { .. })
    }
}

/// The declared authoring rules.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Policy {
    /// Verbs an ORDER may use (R2).
    pub order_verbs: BTreeSet<String>,
    /// Verbs that name a result; an ORDER using one is refused (R2).
    pub result_verbs: BTreeSet<String>,
    /// Verbs an OUTCOME may use.
    pub outcome_verbs: BTreeSet<String>,
    /// Field names that would force a result, on any line (R3).
    pub forcing_fields: BTreeSet<String>,
    /// Arrival wording an ORDER may not use (R5). A trailing `*` matches a
    /// word prefix; a phrase matches consecutive words. Case-insensitive.
    pub arrival_words: Vec<String>,
    /// Field-name prefix that marks an arrival field in an ORDER (R5).
    pub arrival_field_prefix: Option<String>,
    /// Field names that mark an OUTCOME as being about an arrival, so it
    /// needs a window (R5), besides arrival wording in its text.
    pub arrival_markers: BTreeSet<String>,
    /// Phrases no line may contain (R10: a line that knows the future).
    pub banned_phrases: Vec<String>,
    /// Fields an ORDER verb requires (for example a move needs a destination).
    pub required: Vec<(String, Vec<String>)>,
    /// Verbs whose actor must be in `scope_actors` when a scope is set (R4).
    pub scope_verbs: BTreeSet<String>,
    /// The actors this script may move; `None` means any.
    pub scope_actors: Option<BTreeSet<String>>,
}

fn set(xs: &[&str]) -> BTreeSet<String> {
    xs.iter().map(|s| s.to_string()).collect()
}

impl Policy {
    /// A policy with order, result and outcome verbs, and the default forcing
    /// fields and arrival words (Stage 4's).
    pub fn new(order_verbs: &[&str], result_verbs: &[&str], outcome_verbs: &[&str]) -> Self {
        Self {
            order_verbs: set(order_verbs),
            result_verbs: set(result_verbs),
            outcome_verbs: set(outcome_verbs),
            forcing_fields: set(&[
                "force",
                "forced",
                "set",
                "effect",
                "teleport",
                "result",
                "override",
                "outcome_value",
            ]),
            arrival_words: [
                "arriv*", "reach", "reaches", "reached", "get to", "gets to", "come up", "comes up",
            ]
            .iter()
            .map(|s| s.to_string())
            .collect(),
            arrival_field_prefix: Some("arriv".into()),
            ..Default::default()
        }
    }
}

/// One problem found, with the rule it breaks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    /// The line number (0 for the script as a whole).
    pub n: u64,
    /// The rule: `R1`–`R10`, `DUP` (a number used twice), `TIME` (an ORDER
    /// without its time), `REQ` (a required field missing), `VERB` (an
    /// OUTCOME verb not declared), `WINDOW` (a window that is a point).
    pub rule: &'static str,
    /// What is wrong.
    pub message: String,
}

/// The result of [`validate`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    /// Every problem, in line order.
    pub problems: Vec<Problem>,
    /// Lines by kind: `[ORDER, OUTCOME, GLOSS]`.
    pub counts: [u64; 3],
}

impl Report {
    /// No problems.
    pub fn pass(&self) -> bool {
        self.problems.is_empty()
    }

    /// `ACCEPT`, or `REFUSE-MALFORMED`.
    pub fn verdict(&self) -> Verdict {
        if self.pass() {
            Verdict::Accept
        } else {
            Verdict::refuse(Refusal::Malformed)
        }
    }

    /// The set of rules broken.
    pub fn rules(&self) -> BTreeSet<&'static str> {
        self.problems.iter().map(|p| p.rule).collect()
    }
}

fn words(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric() && c != '\'')
        .filter(|w| !w.is_empty())
        .map(|w| w.to_lowercase())
        .collect()
}

/// Whether `text` uses one of the arrival words (see [`Policy::arrival_words`]).
pub fn mentions(text: &str, patterns: &[String]) -> bool {
    let ws = words(text);
    patterns.iter().any(|p| {
        let pw = words(p.trim_end_matches('*'));
        let prefix = p.ends_with('*');
        if pw.is_empty() {
            return false;
        }
        ws.windows(pw.len()).any(|win| {
            win.iter().zip(&pw).enumerate().all(|(i, (w, q))| {
                if prefix && i + 1 == pw.len() {
                    w.starts_with(q.as_str())
                } else {
                    w == q
                }
            })
        })
    })
}

/// Check a script against a policy. Never runs anything.
pub fn validate<I, A>(lines: &[Line<I, A>], policy: &Policy) -> Report {
    let mut problems = Vec::new();
    let mut counts = [0u64; 3];
    let mut seen = BTreeSet::new();
    let mut p =
        |n: u64, rule: &'static str, message: String| problems.push(Problem { n, rule, message });
    for ln in lines {
        let n = ln.n;
        if !seen.insert(n) {
            p(n, "DUP", format!("line {n}: number used twice"));
        }
        if matches!(ln.body, Body::Untyped) {
            p(n, "R1", format!("line {n}: untyped"));
            continue;
        }
        let forcing: Vec<&String> = ln
            .fields
            .iter()
            .filter(|f| policy.forcing_fields.contains(*f))
            .collect();
        if !forcing.is_empty() {
            p(n, "R3", format!("line {n}: a forced result ({forcing:?})"));
        }
        let low = ln.text.to_lowercase();
        for ph in &policy.banned_phrases {
            if low.contains(&ph.to_lowercase()) {
                p(n, "R10", format!("line {n}: knows the future ({ph:?})"));
            }
        }
        match &ln.body {
            Body::Order { at, source, .. } => {
                counts[0] += 1;
                if policy.result_verbs.contains(&ln.verb) {
                    p(
                        n,
                        "R2",
                        format!("line {n}: ORDER verb {:?} names a result", ln.verb),
                    );
                } else if !policy.order_verbs.contains(&ln.verb) {
                    p(
                        n,
                        "R2",
                        format!("line {n}: ORDER verb {:?} is not on the verb list", ln.verb),
                    );
                }
                if source.is_empty() {
                    p(n, "R2", format!("line {n}: ORDER without a source"));
                }
                if at.is_none() {
                    p(n, "TIME", format!("line {n}: ORDER without its time"));
                }
                let arrival_field = policy
                    .arrival_field_prefix
                    .as_ref()
                    .is_some_and(|pre| ln.fields.iter().any(|f| f.starts_with(pre.as_str())));
                if mentions(&ln.text, &policy.arrival_words) || arrival_field {
                    p(n, "R5", format!("line {n}: an arrival written in an ORDER; arrivals are OUTCOME windows"));
                }
                for (verb, req) in &policy.required {
                    if *verb == ln.verb {
                        for f in req {
                            if !ln.fields.iter().any(|x| x == f) {
                                p(n, "REQ", format!("line {n}: {} needs {f}", ln.verb));
                            }
                        }
                    }
                }
                if let Some(scope) = &policy.scope_actors {
                    if policy.scope_verbs.contains(&ln.verb)
                        && !ln.actor.as_ref().is_some_and(|a| scope.contains(a))
                    {
                        p(
                            n,
                            "R4",
                            format!("line {n}: may move only its own party, not {:?}", ln.actor),
                        );
                    }
                }
            }
            Body::Outcome { window, .. } => {
                counts[1] += 1;
                if !policy.outcome_verbs.contains(&ln.verb) {
                    p(
                        n,
                        "VERB",
                        format!("line {n}: OUTCOME verb {:?} is not declared", ln.verb),
                    );
                }
                match window {
                    Some((a, b)) if b <= a => p(
                        n,
                        "WINDOW",
                        format!("line {n}: the window is a point, not a window"),
                    ),
                    None if mentions(&ln.text, &policy.arrival_words)
                        || ln.fields.iter().any(|f| policy.arrival_markers.contains(f)) =>
                    {
                        p(n, "R5", format!("line {n}: an arrival without a window"))
                    }
                    _ => {}
                }
            }
            Body::Gloss { returns, owner } => {
                counts[2] += 1;
                if returns.is_empty() || owner.is_empty() {
                    p(
                        n,
                        "R9",
                        format!("line {n}: a GLOSS needs a return and an owner"),
                    );
                }
                if !ln.verb.is_empty() {
                    p(
                        n,
                        "R9",
                        format!("line {n}: a GLOSS has no verb; it performs nothing"),
                    );
                }
            }
            Body::Untyped => {}
        }
    }
    Report { problems, counts }
}

/// The script with every OUTCOME removed.
pub fn strip_outcomes<I: Clone, A: Clone>(lines: &[Line<I, A>]) -> Vec<Line<I, A>> {
    lines.iter().filter(|l| !l.is_outcome()).cloned().collect()
}

/// The `(tick, input)` pairs an honest engine reads: ORDER lines only, in
/// script order, with `at` already a tick.
pub fn inputs<I: Clone, A>(lines: &[Line<I, A>]) -> Vec<(u64, I)> {
    lines
        .iter()
        .filter_map(|l| match &l.body {
            Body::Order {
                at: Some(t), input, ..
            } if *t >= 0 => Some((*t as u64, input.clone())),
            _ => None,
        })
        .collect()
}

/// The result of a [`strip_test`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StripReport {
    /// The two checkpoint logs compared.
    pub comparison: Comparison,
    /// Checkpoints present in both logs at a tick after 0. The tick-0
    /// checkpoint is the starting world, which both runs share before any
    /// line acts, so it shows nothing about what the lines did.
    pub compared_after_start: u64,
    /// OUTCOMEs that hold after the full run (line numbers).
    pub hits_full: Vec<u64>,
    /// OUTCOMEs that hold after the stripped run.
    pub hits_stripped: Vec<u64>,
}

/// Checkpoints present in both logs at a tick after 0.
pub fn compared_after_start(
    a: &alloc::collections::BTreeMap<u64, honest_core::Digest>,
    b: &alloc::collections::BTreeMap<u64, honest_core::Digest>,
) -> u64 {
    a.keys().filter(|t| **t > 0 && b.contains_key(t)).count() as u64
}

impl StripReport {
    /// Identical runs over the same ticks, at least one checkpoint compared
    /// after the start, and the same OUTCOMEs hold.
    pub fn pass(&self) -> bool {
        self.verdict().accepted()
    }

    /// `ACCEPT`; `REFUSE-UNCERTIFIED-CLAIM` when the runs differ (a
    /// mismatched checkpoint, checkpoints at ticks only one run reached, or
    /// different OUTCOMEs holding: the run depended on what it was supposed
    /// to be judged by); or `COULD-NOT-LOOK` when no checkpoint after the
    /// start was compared, so nothing about the lines was checked.
    pub fn verdict(&self) -> Verdict {
        let c = &self.comparison;
        if c.first_mismatch.is_some() || c.uncompared > 0 || self.hits_full != self.hits_stripped {
            Verdict::refuse(Refusal::UncertifiedClaim)
        } else if self.compared_after_start == 0 {
            Verdict::CouldNotLook
        } else {
            Verdict::Accept
        }
    }
}

/// R3's strip test. `run` builds and runs the engine from a script (it may
/// read whatever it likes; an honest one reads ORDER lines only) and returns
/// the tape; `holds` judges an OUTCOME against the finished world. The test
/// runs the whole script and the stripped one and compares.
pub fn strip_test<I, A, W, R, H>(lines: &[Line<I, A>], mut run: R, mut holds: H) -> StripReport
where
    I: Clone,
    A: Clone,
    W: World,
    R: FnMut(&[Line<I, A>]) -> Tape<W>,
    H: FnMut(&W, &Line<I, A>) -> bool,
{
    let full = run(lines);
    let bare = run(&strip_outcomes(lines));
    let hits = |t: &Tape<W>, holds: &mut H| -> Vec<u64> {
        lines
            .iter()
            .filter(|l| l.is_outcome() && holds(t.world(), l))
            .map(|l| l.n)
            .collect()
    };
    StripReport {
        comparison: compare(full.checkpoints(), bare.checkpoints()),
        compared_after_start: compared_after_start(full.checkpoints(), bare.checkpoints()),
        hits_full: hits(&full, &mut holds),
        hits_stripped: hits(&bare, &mut holds),
    }
}

#[cfg(doctest)]
#[doc = include_str!("../README.md")]
pub struct ReadmeDoctests;
