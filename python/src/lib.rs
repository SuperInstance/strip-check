//! Python bindings for strip-check.
//!
//! A script line is a dict:
//! `{"n": int, "type": "ORDER"|"OUTCOME"|"GLOSS", "verb": str, "line": str,
//!   "source": str, "at": int, "window": [int, int], "check": dict,
//!   "returns": str, "owner": str, "unit": str, ...}`.
//! Times (`at`, `window`) are integers on the script's own clock: convert
//! them before calling. Every key of the line, and every key of `check`,
//! counts as a field (for forcing and arrival fields); `check["kind"]` also
//! adds the field `kind:<value>`, so a policy can mark `kind:arrives` as an
//! arrival.
use ::strip_check as sc;
use ::tick_tape as tt;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList};
use std::collections::{BTreeMap, BTreeSet};

type L = sc::Line<usize, usize>;

fn get_str(d: &Bound<'_, PyDict>, k: &str) -> PyResult<String> {
    match d.get_item(k)? {
        Some(v) if !v.is_none() => v.extract::<String>(),
        _ => Ok(String::new()),
    }
}

fn get_i64(d: &Bound<'_, PyDict>, k: &str) -> PyResult<Option<i64>> {
    match d.get_item(k)? {
        Some(v) if !v.is_none() => Ok(Some(v.extract::<i64>()?)),
        _ => Ok(None),
    }
}

fn to_line(i: usize, d: &Bound<'_, PyDict>) -> PyResult<L> {
    let n = get_i64(d, "n")?.unwrap_or(i as i64 + 1);
    let n = u64::try_from(n).map_err(|_| PyValueError::new_err("a line number is >= 0"))?;
    let mut fields: Vec<String> = Vec::new();
    for (k, v) in d.iter() {
        if v.is_none() {
            continue;
        }
        fields.push(k.extract::<String>()?);
    }
    let mut has_check = false;
    if let Some(c) = d.get_item("check")? {
        if let Ok(c) = c.cast::<PyDict>() {
            has_check = true;
            for (k, v) in c.iter() {
                let k: String = k.extract()?;
                if k == "kind" {
                    if let Ok(s) = v.extract::<String>() {
                        fields.push(format!("kind:{s}"));
                    }
                }
                fields.push(k);
            }
        }
    }
    let ty = get_str(d, "type")?;
    let body = match ty.as_str() {
        "ORDER" => sc::Body::Order {
            at: get_i64(d, "at")?,
            source: get_str(d, "source")?,
            input: i,
        },
        "OUTCOME" => {
            let window = match d.get_item("window")? {
                Some(w) if !w.is_none() => {
                    let v: Vec<i64> = w.extract()?;
                    if v.len() != 2 {
                        return Err(PyValueError::new_err(format!(
                            "line {n}: a window is [from, to]"
                        )));
                    }
                    Some((v[0], v[1]))
                }
                _ => None,
            };
            sc::Body::Outcome {
                window,
                check: has_check.then_some(i),
            }
        }
        "GLOSS" => sc::Body::Gloss {
            returns: get_str(d, "returns")?,
            owner: get_str(d, "owner")?,
        },
        _ => sc::Body::Untyped,
    };
    let text = match d.get_item("line")? {
        Some(v) if !v.is_none() => v.extract::<String>()?,
        _ => get_str(d, "text")?,
    };
    let actor = match d.get_item("unit")? {
        Some(v) if !v.is_none() => Some(v.extract::<String>()?),
        _ => None,
    };
    Ok(sc::Line {
        n,
        verb: get_str(d, "verb")?,
        text,
        fields,
        actor,
        body,
    })
}

fn to_lines(lines: &Bound<'_, PyList>) -> PyResult<Vec<L>> {
    lines
        .iter()
        .enumerate()
        .map(|(i, x)| to_line(i, x.cast::<PyDict>()?))
        .collect()
}

/// The declared authoring rules. Every argument after the three verb lists
/// is optional; `forcing_fields` and `arrival_words` default to Stage 4's.
#[pyclass(module = "strip_check")]
#[derive(Clone)]
struct Policy(sc::Policy);

fn strings(v: Option<Vec<String>>) -> Option<BTreeSet<String>> {
    v.map(|v| v.into_iter().collect())
}

#[pymethods]
impl Policy {
    #[new]
    #[pyo3(signature = (order_verbs, result_verbs, outcome_verbs, *, forcing_fields=None,
        arrival_words=None, arrival_field_prefix=Some("arriv".to_string()), arrival_markers=None,
        banned_phrases=None, required=None, scope_verbs=None, scope_actors=None))]
    #[allow(clippy::too_many_arguments)]
    fn new(
        order_verbs: Vec<String>,
        result_verbs: Vec<String>,
        outcome_verbs: Vec<String>,
        forcing_fields: Option<Vec<String>>,
        arrival_words: Option<Vec<String>>,
        arrival_field_prefix: Option<String>,
        arrival_markers: Option<Vec<String>>,
        banned_phrases: Option<Vec<String>>,
        required: Option<BTreeMap<String, Vec<String>>>,
        scope_verbs: Option<Vec<String>>,
        scope_actors: Option<Vec<String>>,
    ) -> Self {
        fn r(v: &[String]) -> Vec<&str> {
            v.iter().map(String::as_str).collect()
        }
        let mut p = sc::Policy::new(&r(&order_verbs), &r(&result_verbs), &r(&outcome_verbs));
        if let Some(f) = strings(forcing_fields) {
            p.forcing_fields = f;
        }
        if let Some(w) = arrival_words {
            p.arrival_words = w;
        }
        p.arrival_field_prefix = arrival_field_prefix;
        p.arrival_markers = strings(arrival_markers).unwrap_or_default();
        p.banned_phrases = banned_phrases.unwrap_or_default();
        p.required = required.unwrap_or_default().into_iter().collect();
        p.scope_verbs = strings(scope_verbs).unwrap_or_default();
        p.scope_actors = strings(scope_actors);
        Policy(p)
    }

    /// The forcing fields in force.
    #[getter]
    fn forcing_fields(&self) -> Vec<String> {
        self.0.forcing_fields.iter().cloned().collect()
    }

    /// The arrival words in force.
    #[getter]
    fn arrival_words(&self) -> Vec<String> {
        self.0.arrival_words.clone()
    }
}

/// Check a script against a policy. Never runs anything.
/// Returns {"pass", "verdict", "problems": [{"n", "rule", "message"}],
/// "rules", "counts": {"ORDER", "OUTCOME", "GLOSS"}}.
#[pyfunction]
fn validate<'py>(
    py: Python<'py>,
    lines: &Bound<'py, PyList>,
    policy: &Policy,
) -> PyResult<Bound<'py, PyDict>> {
    let r = sc::validate(&to_lines(lines)?, &policy.0);
    let d = PyDict::new(py);
    d.set_item("pass", r.pass())?;
    d.set_item("verdict", r.verdict().code())?;
    let ps = PyList::empty(py);
    for p in &r.problems {
        let e = PyDict::new(py);
        e.set_item("n", p.n)?;
        e.set_item("rule", p.rule)?;
        e.set_item("message", &p.message)?;
        ps.append(e)?;
    }
    d.set_item("problems", ps)?;
    d.set_item("rules", r.rules().into_iter().collect::<Vec<_>>())?;
    let c = PyDict::new(py);
    c.set_item("ORDER", r.counts[0])?;
    c.set_item("OUTCOME", r.counts[1])?;
    c.set_item("GLOSS", r.counts[2])?;
    d.set_item("counts", c)?;
    Ok(d)
}

/// Whether `text` uses one of the arrival words (a trailing `*` matches a
/// word prefix; a phrase matches consecutive words).
#[pyfunction]
fn mentions(text: &str, patterns: Vec<String>) -> bool {
    sc::mentions(text, &patterns)
}

/// The script with every OUTCOME removed (the same dicts, in order).
#[pyfunction]
fn strip_outcomes<'py>(
    py: Python<'py>,
    lines: &Bound<'py, PyList>,
) -> PyResult<Bound<'py, PyList>> {
    let ls = to_lines(lines)?;
    let out = PyList::empty(py);
    for (i, l) in ls.iter().enumerate() {
        if !l.is_outcome() {
            out.append(lines.get_item(i)?)?;
        }
    }
    Ok(out)
}

fn to_log(d: BTreeMap<u64, Vec<u8>>) -> PyResult<BTreeMap<u64, honest_core::Digest>> {
    d.into_iter()
        .map(|(t, h)| {
            let h: honest_core::Digest = h
                .try_into()
                .map_err(|_| PyValueError::new_err("a hash is 32 bytes"))?;
            Ok((t, h))
        })
        .collect()
}

/// R3's strip test. `run(lines)` builds and runs the engine from a script
/// and returns `(checkpoints, world)`, where checkpoints is `{tick: hash}`
/// (for example `tape.checkpoints()` from tick_tape); `holds(world, line)`
/// judges an OUTCOME. Runs the whole script and the stripped one.
/// Returns {"pass", "verdict", "identical", "common", "first_mismatch",
/// "uncompared", "hits_full", "hits_stripped"}.
#[pyfunction]
fn strip_test<'py>(
    py: Python<'py>,
    lines: &Bound<'py, PyList>,
    run: &Bound<'py, PyAny>,
    holds: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyDict>> {
    let ls = to_lines(lines)?;
    let bare = strip_outcomes(py, lines)?;
    let go = |script: &Bound<'py, PyList>| -> PyResult<(BTreeMap<u64, honest_core::Digest>, Bound<'py, PyAny>)> {
        let r = run.call1((script.clone(),))?;
        let (cps, world): (BTreeMap<u64, Vec<u8>>, Bound<'py, PyAny>) = r.extract()?;
        Ok((to_log(cps)?, world))
    };
    let (full_log, full_world) = go(lines)?;
    let (bare_log, bare_world) = go(&bare)?;
    let hits = |w: &Bound<'py, PyAny>| -> PyResult<Vec<u64>> {
        let mut out = Vec::new();
        for (i, l) in ls.iter().enumerate() {
            if l.is_outcome() && holds.call1((w.clone(), lines.get_item(i)?))?.is_truthy()? {
                out.push(l.n);
            }
        }
        Ok(out)
    };
    let rep = sc::StripReport {
        comparison: tt::compare(&full_log, &bare_log),
        compared_after_start: sc::compared_after_start(&full_log, &bare_log),
        hits_full: hits(&full_world)?,
        hits_stripped: hits(&bare_world)?,
    };
    let d = PyDict::new(py);
    d.set_item("pass", rep.pass())?;
    d.set_item("verdict", rep.verdict().code())?;
    d.set_item("identical", rep.comparison.identical)?;
    d.set_item("common", rep.comparison.common)?;
    d.set_item("first_mismatch", rep.comparison.first_mismatch)?;
    d.set_item("uncompared", rep.comparison.uncompared)?;
    d.set_item("compared_after_start", rep.compared_after_start)?;
    d.set_item("hits_full", rep.hits_full)?;
    d.set_item("hits_stripped", rep.hits_stripped)?;
    Ok(d)
}

/// The override log. `instances` is `[{"id", "class", "params": {name: value}}]`,
/// `defaults` is `{class: {name: value}}`, `log` is `[{"id", "param", "value",
/// "class_default", "source", "author_role"}]` (values as canonical text).
/// Returns {"pass", "problems", "override_count"}.
#[pyfunction]
fn check_overrides<'py>(
    py: Python<'py>,
    instances: Vec<BTreeMap<String, Bound<'py, PyAny>>>,
    defaults: BTreeMap<String, BTreeMap<String, String>>,
    log: Vec<BTreeMap<String, String>>,
) -> PyResult<Bound<'py, PyDict>> {
    let need = |m: &BTreeMap<String, Bound<'py, PyAny>>, k: &str| -> PyResult<Bound<'py, PyAny>> {
        m.get(k)
            .cloned()
            .ok_or_else(|| PyValueError::new_err(format!("an instance needs {k:?}")))
    };
    let inst = instances
        .iter()
        .map(|m| {
            Ok(sc::overrides::Instance {
                id: need(m, "id")?.extract()?,
                class: need(m, "class")?.extract()?,
                params: need(m, "params")?.extract()?,
            })
        })
        .collect::<PyResult<Vec<_>>>()?;
    let field = |m: &BTreeMap<String, String>, k: &str| m.get(k).cloned().unwrap_or_default();
    let entries: Vec<_> = log
        .iter()
        .map(|m| sc::overrides::Entry {
            id: field(m, "id"),
            param: field(m, "param"),
            value: field(m, "value"),
            class_default: field(m, "class_default"),
            source: field(m, "source"),
            author_role: field(m, "author_role"),
        })
        .collect();
    let r = sc::overrides::check(&inst, &defaults, &entries);
    let d = PyDict::new(py);
    d.set_item("pass", r.pass())?;
    d.set_item("problems", r.problems)?;
    d.set_item("override_count", r.override_count)?;
    Ok(d)
}

#[pymodule]
fn strip_check(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<Policy>()?;
    m.add_function(wrap_pyfunction!(validate, m)?)?;
    m.add_function(wrap_pyfunction!(mentions, m)?)?;
    m.add_function(wrap_pyfunction!(strip_outcomes, m)?)?;
    m.add_function(wrap_pyfunction!(strip_test, m)?)?;
    m.add_function(wrap_pyfunction!(check_overrides, m)?)?;
    m.add("__version__", env!("CARGO_PKG_VERSION"))?;
    Ok(())
}
