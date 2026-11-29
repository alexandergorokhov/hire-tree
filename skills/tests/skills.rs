use ht_skills::cite::{check, Answer, Cited};
use ht_skills::engine::{bench, brief, Profile};
use ht_skills::pack::{Pack, Status};
use serde_json::json;

const TODAY: &str = "2026-11-28";

fn pack() -> Pack {
    serde_json::from_value(json!({
        "id": "xx-test", "version": "0.1.0", "country": "AR", "title": "Test", "scope": "Test pack.",
        "status": "draft", "author": { "profession": "contador público" },
        "intake": [
            { "key": "regime", "ask": "Regime?", "options": ["monotributo", "ri", "none"] },
            { "key": "channel", "ask": "Paid how?", "options": ["wise", "bank"] }
        ],
        "rules": [
            { "id": "all", "statement": "Applies to everyone.", "when": {},
              "source": { "url": "https://example.gob.ar/a", "title": "A", "date": "2026-01-01",
                          "quote": "Los servicios prestados en el país cuya utilización efectiva se lleve a cabo en el exterior" },
              "as_of": "2026-11-01", "review_by": "2027-05-01" },
            { "id": "mono", "statement": "Monotributo only.", "when": { "regime": ["monotributo"] },
              "source": { "url": "https://example.gob.ar/b", "title": "B", "date": "2026-08-01",
                          "quote": "las categorías se recalculan cada seis meses según los ingresos brutos" },
              "as_of": "2026-11-01", "review_by": "2027-02-01", "volatile": true },
            { "id": "old", "statement": "Stale.", "when": { "channel": ["wise"] },
              "source": { "url": "https://example.gob.ar/c", "title": "C", "date": "2025-01-01",
                          "quote": "una regla que ya no se revisó a tiempo" },
              "as_of": "2025-01-01", "review_by": "2025-06-01" }
        ],
        "handoffs": [
            { "id": "consult", "kind": "consult", "reason": "Talk it through." },
            { "id": "sign", "kind": "signed", "when": { "regime": ["none"] }, "reason": "Registering needs a contador." }
        ],
        "cases": [
            { "id": "c1", "profile": { "regime": "monotributo", "channel": "bank" }, "question": "?", "expect": ["all", "mono"], "reject": ["old"] }
        ]
    }))
    .unwrap()
}

fn prof(kv: &[(&str, &str)]) -> Profile {
    kv.iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

#[test]
fn a_valid_pack_has_only_stale_problems() {
    let p = pack();
    assert!(p.fatal(TODAY).is_empty(), "{:?}", p.fatal(TODAY));
    let stale: Vec<_> = p.problems(TODAY).into_iter().filter(|x| x.stale).collect();
    assert_eq!(stale.len(), 1);
    assert_eq!(stale[0].at, "rule old");
}

#[test]
fn brief_has_only_rules_that_fit_and_asks_for_the_rest() {
    let b = brief(&pack(), &prof(&[]), TODAY);
    let ids: Vec<_> = b.points.iter().map(|x| x.rule.as_str()).collect();
    assert_eq!(ids, ["all"]);
    let ask: Vec<_> = b.ask_next.iter().map(|q| q.key.as_str()).collect();
    assert_eq!(ask, ["regime", "channel"]);
    assert!(!b.signed);
    assert!(b.notice.starts_with("Draft skill"));
}

#[test]
fn stale_rules_are_withheld_not_served() {
    let b = brief(
        &pack(),
        &prof(&[("regime", "ri"), ("channel", "wise")]),
        TODAY,
    );
    assert!(b.points.iter().all(|x| x.rule != "old"));
    assert_eq!(b.withheld_stale, ["old"]);
    // The same rule is served while it is fresh.
    let b = brief(
        &pack(),
        &prof(&[("regime", "ri"), ("channel", "wise")]),
        "2025-03-01",
    );
    assert!(b.points.iter().any(|x| x.rule == "old"));
}

#[test]
fn signed_handoffs_come_first() {
    let b = brief(
        &pack(),
        &prof(&[("regime", "none"), ("channel", "bank")]),
        TODAY,
    );
    let ids: Vec<_> = b.handoffs.iter().map(|h| h.id.as_str()).collect();
    assert_eq!(ids, ["sign", "consult"]);
}

#[test]
fn bench_passes_and_catches_a_missing_rule() {
    let mut p = pack();
    assert!(bench(&p, TODAY).iter().all(|r| r.pass));
    p.rules.retain(|r| r.id != "mono");
    p.cases[0].expect = vec!["all".into()];
    p.cases[0].reject = vec![];
    assert!(bench(&p, TODAY).iter().all(|r| r.pass));
    p.cases[0].profile.insert("regime".into(), "ri".into());
    p.cases[0].expect.push("all".into());
    assert!(bench(&p, TODAY)[0].pass);
}

#[test]
fn validator_rejects_broken_packs() {
    let mut p = pack();
    p.rules[0].source.url = "http://insecure".into();
    p.rules[1].source.quote = "too short".into();
    p.rules[1].when.insert("income".into(), vec!["high".into()]);
    p.cases[0].expect.push("ghost".into());
    p.status = Status::Signed;
    let what: Vec<String> = p.fatal(TODAY).into_iter().map(|x| x.what).collect();
    let has = |s: &str| what.iter().any(|w| w.contains(s));
    assert!(has("https"), "{what:?}");
    assert!(has("2 words"), "{what:?}");
    assert!(has("intake never asks"), "{what:?}");
    assert!(has("unknown rule ghost"), "{what:?}");
    assert!(has("licence"), "{what:?}");
}

fn answer(c: &[(&str, &str)]) -> Answer {
    Answer {
        text: "x".into(),
        citations: c
            .iter()
            .map(|(r, q)| Cited {
                rule: r.to_string(),
                quote: q.to_string(),
            })
            .collect(),
        handoffs: vec![],
    }
}

#[test]
fn citations_pass_only_with_real_quotes_from_rules_that_apply() {
    let p = pack();
    let me = prof(&[("regime", "monotributo"), ("channel", "wise")]);
    // Case, accents kept, punctuation and spacing do not matter.
    let ok = check(
        &p,
        &me,
        &answer(&[("mono", "Las categorías se RECALCULAN, cada seis meses")]),
        TODAY,
    );
    assert!(ok.pass, "{:?}", ok.problems);

    let cases = [
        (answer(&[]), "cites no rule"),
        (
            answer(&[("ghost", "las categorías se recalculan cada")]),
            "not in pack",
        ),
        (
            answer(&[("mono", "las categorías se recalculan cada año")]),
            "not in the source",
        ),
        (answer(&[("mono", "seis meses")]), "shorter than"),
        (
            answer(&[("old", "una regla que ya no se revisó")]),
            "past its review date",
        ),
    ];
    for (a, why) in cases {
        let v = check(&p, &me, &a, TODAY);
        assert!(
            !v.pass && v.problems.iter().any(|x| x.contains(why)),
            "{why}: {:?}",
            v.problems
        );
    }
    let ri = prof(&[("regime", "ri"), ("channel", "bank")]);
    let v = check(
        &p,
        &ri,
        &answer(&[("mono", "las categorías se recalculan cada seis meses")]),
        TODAY,
    );
    assert!(v.problems.iter().any(|x| x.contains("does not apply")));
}

#[test]
fn one_bad_citation_fails_the_whole_answer() {
    let p = pack();
    let me = prof(&[("regime", "monotributo"), ("channel", "bank")]);
    let v = check(
        &p,
        &me,
        &answer(&[
            ("mono", "las categorías se recalculan cada seis meses"),
            ("all", "servicios prestados en Uruguay"),
        ]),
        TODAY,
    );
    assert_eq!(v.held, 1);
    assert!(!v.pass);
}

#[test]
fn mcp_lists_briefs_and_refuses_booking_without_a_calendar() {
    let bank = ht_skills::bank::Bank {
        packs: vec![pack()],
    };
    let call = |name: &str, args: serde_json::Value| {
        ht_skills::mcp::handle(&bank, &json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": name, "arguments": args } }), TODAY).unwrap()
    };
    let r = call(
        "brief",
        json!({ "skill": "xx-test", "profile": { "regime": "monotributo" } }),
    );
    assert_eq!(r["result"]["isError"], false);
    assert!(r["result"]["content"][0]["text"]
        .as_str()
        .unwrap()
        .contains("\"mono\""));
    let r = call("book_consult", json!({ "skill": "xx-test" }));
    assert_eq!(r["result"]["isError"], true);
    assert!(r["result"]["content"][0]["text"]
        .as_str()
        .unwrap()
        .starts_with("not built yet"));
    let r = call("brief", json!({ "skill": "nope" }));
    assert_eq!(r["result"]["isError"], true);
    let list = ht_skills::mcp::handle(
        &bank,
        &json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" }),
        TODAY,
    )
    .unwrap();
    assert_eq!(list["result"]["tools"].as_array().unwrap().len(), 6);
}
