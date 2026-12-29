//! The override log: no hidden tuning.
//!
//! Every per-instance parameter that differs from its class default must
//! appear in the log, written by the referee role, with a source; an entry
//! must match the instance; an entry for a value equal to the default, or for
//! a parameter that does not exist, is refused. The count of overrides is
//! reported each version. (Gettysburg Stage 5 item 16, gate line C14.)

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

/// An instance (a unit, a sensor) with its class and parameters.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Instance {
    /// Its id.
    pub id: String,
    /// Its class.
    pub class: String,
    /// Parameter name → value (canonical text).
    pub params: BTreeMap<String, String>,
}

/// One log entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// The instance id.
    pub id: String,
    /// The parameter.
    pub param: String,
    /// The overriding value.
    pub value: String,
    /// The class default it departs from.
    pub class_default: String,
    /// Where the value comes from.
    pub source: String,
    /// Who wrote the entry.
    pub author_role: String,
}

/// The result of [`check`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OverrideReport {
    /// Every problem.
    pub problems: Vec<String>,
    /// Parameters off their class default.
    pub override_count: u64,
}

impl OverrideReport {
    /// No problems.
    pub fn pass(&self) -> bool {
        self.problems.is_empty()
    }
}

/// Check instances against class defaults and the log. Only `referee` may
/// write entries.
pub fn check(
    instances: &[Instance],
    defaults: &BTreeMap<String, BTreeMap<String, String>>,
    log: &[Entry],
) -> OverrideReport {
    let mut problems = Vec::new();
    let mut entries: BTreeMap<(String, String), &Entry> = BTreeMap::new();
    for (i, e) in log.iter().enumerate() {
        if e.author_role != "referee" {
            problems.push(format!(
                "log entry {i}: written by {:?}; only the referee role writes the log",
                e.author_role
            ));
        }
        if e.source.is_empty() {
            problems.push(format!("log entry {i}: no source"));
        }
        if entries.insert((e.id.clone(), e.param.clone()), e).is_some() {
            problems.push(format!("log entry {i}: {}.{} logged twice", e.id, e.param));
        }
    }
    let mut off = 0;
    let mut sorted: Vec<&Instance> = instances.iter().collect();
    sorted.sort_by(|a, b| a.id.cmp(&b.id));
    for u in sorted {
        let Some(d) = defaults.get(&u.class) else {
            problems.push(format!(
                "instance {}: class {:?} has no defaults",
                u.id, u.class
            ));
            continue;
        };
        for (p, v) in &u.params {
            let Some(dv) = d.get(p) else {
                problems.push(format!(
                    "instance {}: parameter {p:?} has no class default",
                    u.id
                ));
                continue;
            };
            let e = entries.remove(&(u.id.clone(), p.clone()));
            if v != dv {
                off += 1;
                match e {
                    None => problems.push(format!(
                        "instance {}: {p} = {v:?} is off its class default {dv:?} and not in the log",
                        u.id
                    )),
                    Some(e) if e.value != *v || e.class_default != *dv => {
                        problems.push(format!("instance {}: the log's entry for {p} does not match", u.id))
                    }
                    _ => {}
                }
            } else if e.is_some() {
                problems.push(format!(
                    "instance {}: {p} is logged as an override but equals its class default",
                    u.id
                ));
            }
        }
    }
    for (id, p) in entries.keys() {
        problems.push(format!(
            "log entry for {id}.{p} names no instance parameter"
        ));
    }
    OverrideReport {
        problems,
        override_count: off,
    }
}
