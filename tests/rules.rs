//! Each rule fires on its own violation and not on a clean script.
use strip_check::{validate, Body, Line, Policy};

type L = Line<u32, u32>;

fn policy() -> Policy {
    let mut p = Policy::new(
        &["enter", "move", "halt", "say"],
        &["arrive", "capture", "rout", "speak"],
        &["expect"],
    );
    p.banned_phrases = vec!["turning point".into(), "would later".into()];
    p.required = vec![
        ("move".into(), vec!["to_yd".into()]),
        ("say".into(), vec!["seat".into()]),
    ];
    p.scope_verbs = ["enter", "move", "halt"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    p.scope_actors = Some(["lee_party".to_string()].into_iter().collect());
    p.arrival_markers = ["check.kind=arrives".to_string()].into_iter().collect();
    p
}

fn clean() -> Vec<L> {
    let mut mv = L::order(2, "move", "Lee rides east", "OR p.3", 60, 2);
    mv.fields = vec!["to_yd".into()];
    mv.actor = Some("lee_party".into());
    let mut say = L::order(
        3,
        "say",
        "A courier's note goes on the map",
        "OR p.4",
        60,
        3,
    );
    say.fields = vec!["seat".into()];
    let mut out = L::outcome(4, "expect", "Lee reaches the ridge", Some((600, 1200)), 4);
    out.fields = vec!["check.kind=arrives".into()];
    vec![
        mv,
        say,
        out,
        L::gloss(5, "Why the pike matters", "line 2", "narrator"),
    ]
}

fn rules(ls: &[L]) -> Vec<&'static str> {
    validate(ls, &policy()).rules().into_iter().collect()
}

#[test]
fn clean_script_passes() {
    let r = validate(&clean(), &policy());
    assert!(r.pass(), "{:?}", r.problems);
    assert_eq!(r.counts, [2, 1, 1]);
    assert!(r.verdict().accepted());
}

#[test]
fn each_rule_fires() {
    let edit = |f: &dyn Fn(&mut Vec<L>)| {
        let mut s = clean();
        f(&mut s);
        rules(&s)
    };
    assert_eq!(edit(&|s| s[0].body = Body::Untyped), ["R1"]);
    assert_eq!(edit(&|s| s[0].verb = "capture".into()), ["R2"]);
    assert_eq!(edit(&|s| s[0].verb = "teleport".into()), ["R2"]);
    assert_eq!(
        edit(&|s| if let Body::Order { source, .. } = &mut s[0].body {
            source.clear()
        }),
        ["R2"]
    );
    assert_eq!(
        edit(&|s| if let Body::Order { at, .. } = &mut s[0].body {
            *at = None
        }),
        ["TIME"]
    );
    assert_eq!(edit(&|s| s[1].fields.push("forced".into())), ["R3"]);
    assert_eq!(edit(&|s| s[0].actor = Some("hill_corps".into())), ["R4"]);
    assert_eq!(
        edit(&|s| s[0].text = "Lee arrives at the ridge".into()),
        ["R5"]
    );
    assert_eq!(edit(&|s| s[0].text = "They get to the pike".into()), ["R5"]);
    assert_eq!(edit(&|s| s[0].fields.push("arrival_tick".into())), ["R5"]);
    assert_eq!(
        edit(&|s| if let Body::Outcome { window, .. } = &mut s[2].body {
            *window = None
        }),
        ["R5"]
    );
    assert_eq!(
        edit(&|s| if let Body::Outcome { window, .. } = &mut s[2].body {
            *window = Some((600, 600))
        }),
        ["WINDOW"]
    );
    assert_eq!(edit(&|s| s[2].verb = "force".into()), ["VERB"]);
    assert_eq!(
        edit(&|s| if let Body::Gloss { owner, .. } = &mut s[3].body {
            owner.clear()
        }),
        ["R9"]
    );
    assert_eq!(edit(&|s| s[3].verb = "move".into()), ["R9"]);
    assert_eq!(
        edit(&|s| s[3].text = "The turning point of the war".into()),
        ["R10"]
    );
    assert_eq!(edit(&|s| s[0].fields.clear()), ["REQ"]);
    assert_eq!(edit(&|s| s[1].n = 2), ["DUP"]);
}

#[test]
fn arrival_words_match_whole_words_and_prefixes() {
    let w: Vec<String> = ["arriv*", "reach", "get to"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    for yes in [
        "They ARRIVED late",
        "arrival",
        "we reach it",
        "they get to the pike",
    ] {
        assert!(strip_check::mentions(yes, &w), "{yes}");
    }
    for no in ["outreach", "reaching", "forget to", "derive"] {
        assert!(!strip_check::mentions(no, &w), "{no}");
    }
}
