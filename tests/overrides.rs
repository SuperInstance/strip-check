use std::collections::BTreeMap;
use strip_check::overrides::{check, Entry, Instance};

fn m(kv: &[(&str, &str)]) -> BTreeMap<String, String> {
    kv.iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

type Defaults = BTreeMap<String, BTreeMap<String, String>>;

fn setup() -> (Vec<Instance>, Defaults, Vec<Entry>) {
    let units = vec![
        Instance {
            id: "u1".into(),
            class: "inf".into(),
            params: m(&[("speed", "85500"), ("morale", "7")]),
        },
        Instance {
            id: "u2".into(),
            class: "inf".into(),
            params: m(&[("speed", "85500")]),
        },
    ];
    let defaults: BTreeMap<_, _> = [("inf".to_string(), m(&[("speed", "85500"), ("morale", "5")]))]
        .into_iter()
        .collect();
    let log = vec![Entry {
        id: "u1".into(),
        param: "morale".into(),
        value: "7".into(),
        class_default: "5".into(),
        source: "OR vol. 27".into(),
        author_role: "referee".into(),
    }];
    (units, defaults, log)
}

#[test]
fn passes_and_counts() {
    let (u, d, l) = setup();
    let r = check(&u, &d, &l);
    assert!(r.pass(), "{:?}", r.problems);
    assert_eq!(r.override_count, 1);
}

#[test]
fn each_refusal() {
    let (u, d, l) = setup();
    assert!(!check(&u, &d, &[]).pass(), "unlogged override");
    let mut x = l.clone();
    x[0].author_role = "narrator".into();
    assert!(!check(&u, &d, &x).pass(), "only the referee writes");
    let mut x = l.clone();
    x[0].value = "8".into();
    assert!(!check(&u, &d, &x).pass(), "entry must match");
    let mut x = l.clone();
    x[0].source.clear();
    assert!(!check(&u, &d, &x).pass(), "needs a source");
    let mut x = l.clone();
    x.push(Entry {
        param: "speed".into(),
        value: "85500".into(),
        class_default: "85500".into(),
        ..l[0].clone()
    });
    assert!(!check(&u, &d, &x).pass(), "entry for a default value");
    let mut x = l.clone();
    x.push(Entry {
        param: "nerve".into(),
        ..l[0].clone()
    });
    assert!(!check(&u, &d, &x).pass(), "names no parameter");
    let mut u2 = u.clone();
    u2[1].params.insert("luck".into(), "1".into());
    assert!(
        !check(&u2, &d, &l).pass(),
        "parameter without a class default"
    );
}
