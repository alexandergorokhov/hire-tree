//! The packs in this repository load, pass their worked cases, and never
//! serve a rule without a source quote.

use ht_skills::bank::Bank;
use ht_skills::engine::{bench, brief};
use std::path::Path;

/// Pinned so the test does not start failing the day a rule goes stale;
/// `make skills` checks the packs against today's date.
const DAY: &str = "2026-11-28";

fn bank(dir: &str) -> Bank {
    Bank::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join(dir), DAY)
        .unwrap_or_else(|e| panic!("{e}"))
}

#[test]
fn published_and_draft_packs_load_and_pass_their_cases() {
    for dir in ["packs", "drafts"] {
        let b = bank(dir);
        assert!(!b.packs.is_empty(), "{dir} is empty");
        for p in &b.packs {
            assert!(p.cases.len() >= 2, "{} needs worked cases", p.id);
            for r in bench(p, DAY) {
                assert!(r.pass, "{} {:?}", p.id, r);
            }
        }
    }
}

#[test]
fn argentina_ships_first_and_mexico_stays_a_draft() {
    let published: Vec<String> = bank("packs")
        .packs
        .iter()
        .map(|p| p.country.clone())
        .collect();
    assert!(published.iter().all(|c| c == "AR"), "{published:?}");
    assert!(bank("drafts").packs.iter().any(|p| p.country == "MX"));
}

#[test]
fn every_point_in_every_brief_carries_its_source_words() {
    for p in &bank("packs").packs {
        for c in &p.cases {
            for pt in brief(p, &c.profile, DAY).points {
                assert!(
                    pt.source_url.starts_with("https://")
                        && pt.quote.split_whitespace().count() >= 4,
                    "{}",
                    pt.rule
                );
            }
        }
    }
}

#[test]
fn unsigned_packs_say_so() {
    for p in &bank("packs").packs {
        let b = brief(p, &Default::default(), DAY);
        assert_eq!(b.signed, p.status == ht_skills::pack::Status::Signed);
        if !b.signed {
            assert!(b.notice.starts_with("Draft skill"));
        }
        // Every pack hands the personal decision to a licensed professional.
        assert!(
            b.handoffs
                .iter()
                .any(|h| h.kind == ht_skills::pack::HandoffKind::Signed),
            "{}",
            p.id
        );
    }
}
