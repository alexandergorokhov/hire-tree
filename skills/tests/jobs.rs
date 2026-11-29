//! The two tracks, and the skill-answer job on the real Argentina pack.

use ht_skills::bank::Bank;
use ht_skills::cite::{Answer, Cited};
use ht_skills::engine::Profile;
use ht_skills::job::{
    check_skill_answer, outcome, skill_answer_job, CheckKind, Item, ItemResult, JobSpec, Outcome,
    Track,
};
use std::path::Path;

const DAY: &str = "2026-11-28";

fn item(id: &str, check: CheckKind) -> Item {
    Item {
        id: id.into(),
        says: format!("{id} is done"),
        check,
    }
}

fn spec(items: Vec<Item>, arbiter: Option<&str>) -> JobSpec {
    JobSpec {
        title: "t".into(),
        deliver: "d".into(),
        items,
        dispute_window_hours: 72,
        arbiter: arbiter.map(String::from),
    }
}

#[test]
fn checkable_jobs_are_verified_and_taste_goes_to_subscription() {
    assert_eq!(
        spec(
            vec![
                item("tests", CheckKind::Tests),
                item("brief", CheckKind::LlmRubric)
            ],
            None
        )
        .track(),
        Track::Verified
    );
    let taste = spec(
        vec![
            item("tests", CheckKind::Tests),
            item("tasty", CheckKind::Taste),
        ],
        None,
    );
    assert_eq!(taste.track(), Track::Subscription);
    assert!(taste.unverifiable()[0].contains("taste"));
    assert_eq!(spec(vec![], None).track(), Track::Subscription);
    let eight = (0..8)
        .map(|i| item(&format!("i{i}"), CheckKind::Schema))
        .collect();
    assert_eq!(spec(eight, None).track(), Track::Subscription);
}

#[test]
fn a_person_alone_cannot_decide_and_must_be_named() {
    let only_person = spec(
        vec![item("sign", CheckKind::HumanArbiter)],
        Some("contador"),
    );
    assert!(only_person
        .unverifiable()
        .iter()
        .any(|w| w.contains("only a person")));
    let unnamed = spec(
        vec![
            item("cites", CheckKind::Citations),
            item("sign", CheckKind::HumanArbiter),
        ],
        None,
    );
    assert!(unnamed
        .unverifiable()
        .iter()
        .any(|w| w.contains("none is named")));
    let named = spec(
        vec![
            item("cites", CheckKind::Citations),
            item("sign", CheckKind::HumanArbiter),
        ],
        Some("contador"),
    );
    assert_eq!(named.track(), Track::Verified);
}

#[test]
fn outcome_needs_every_item_to_pass() {
    let s = spec(
        vec![item("a", CheckKind::Tests), item("b", CheckKind::LlmRubric)],
        None,
    );
    let r = |a: ItemResult, b: ItemResult| vec![("a".to_string(), a), ("b".to_string(), b)];
    assert_eq!(
        outcome(&s, &r(ItemResult::Pass, ItemResult::Pass)),
        Outcome::Pass
    );
    assert_eq!(
        outcome(
            &s,
            &r(ItemResult::Pass, ItemResult::Unclear("split".into()))
        ),
        Outcome::Unclear
    );
    assert_eq!(
        outcome(
            &s,
            &r(
                ItemResult::Unclear("split".into()),
                ItemResult::Fail("no".into())
            )
        ),
        Outcome::Fail
    );
    assert_eq!(
        outcome(&s, &[("a".to_string(), ItemResult::Pass)]),
        Outcome::Unclear,
        "a missing result is not a pass"
    );
}

fn contador() -> ht_skills::pack::Pack {
    let bank = Bank::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("packs"), DAY).unwrap();
    bank.get("ar-contador-exterior").unwrap().clone()
}

fn me() -> Profile {
    [
        ("regimen", "monotributo"),
        ("relacion", "independiente"),
        ("ingresos", "bajo_tope"),
        ("cobro", "plataforma_exterior"),
        ("ahorros_no_declarados", "no"),
        ("patrimonio", "no"),
    ]
    .iter()
    .map(|(k, v)| (k.to_string(), v.to_string()))
    .collect()
}

fn answer(handoffs: &[&str], quote: &str) -> Answer {
    Answer {
        text: "No tenés que liquidar los dólares.".into(),
        citations: vec![Cited {
            rule: "ar.cambios.sin_liquidacion".into(),
            quote: quote.into(),
        }],
        handoffs: handoffs.iter().map(|h| h.to_string()).collect(),
    }
}

#[test]
fn skill_answer_job_is_verified_and_passes_a_good_answer() {
    let pack = contador();
    let job = skill_answer_job(&pack);
    assert_eq!(job.track(), Track::Verified);
    assert!(job.items.iter().all(|i| i.check.machine()));
    let good = answer(
        &["decision_regimen"],
        "Dejar sin efecto el límite anual de USD 36.000",
    );
    let res = check_skill_answer(&pack, &me(), &good, DAY);
    assert_eq!(outcome(&job, &res), Outcome::Pass, "{res:?}");
}

#[test]
fn skill_answer_job_fails_on_a_hidden_handoff_or_an_invented_quote() {
    let pack = contador();
    let job = skill_answer_job(&pack);
    let hidden = check_skill_answer(
        &pack,
        &me(),
        &answer(&[], "Dejar sin efecto el límite anual de USD 36.000"),
        DAY,
    );
    assert_eq!(outcome(&job, &hidden), Outcome::Fail);
    assert!(matches!(&hidden[1].1, ItemResult::Fail(w) if w.contains("decision_regimen")));
    let invented = check_skill_answer(
        &pack,
        &me(),
        &answer(
            &["decision_regimen"],
            "Dejar sin efecto el límite anual de USD 50.000",
        ),
        DAY,
    );
    assert_eq!(outcome(&job, &invented), Outcome::Fail);
}
