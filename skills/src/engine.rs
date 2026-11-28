//! The brief: what applies to this person, each point with its source and
//! the source's own words, from loaded rules only. Nothing here calls a
//! model, so a brief is the same every time for the same profile and pack.

use crate::pack::{Handoff, HandoffKind, Pack, Question, Rule, Status};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

pub type Profile = BTreeMap<String, String>;

/// The notice every brief from an unsigned pack carries.
pub const DRAFT_NOTICE: &str = "Draft skill: written from public sources and not yet reviewed by a licensed professional. General information for education only, not tax, legal or investment advice for your case. Check each point at its source, and book a licensed professional before you act.";

/// The notice every brief from a signed pack carries.
pub const SIGNED_NOTICE: &str = "General information from rules a licensed professional reviewed, each with its official source. It is not a filing, a signature or advice on your full situation: anything marked as needing a professional must be done by one.";

/// How a profile meets a set of conditions.
#[derive(Debug, PartialEq, Eq)]
pub enum Fit {
    Yes,
    No,
    /// Some condition's key is not in the profile yet.
    Unknown(Vec<String>),
}

pub fn fit(when: &BTreeMap<String, Vec<String>>, p: &Profile) -> Fit {
    let mut unknown = Vec::new();
    for (k, vals) in when {
        match p.get(k) {
            None => unknown.push(k.clone()),
            Some(v) if vals.iter().any(|x| x == v) => {}
            Some(_) => return Fit::No,
        }
    }
    if unknown.is_empty() {
        Fit::Yes
    } else {
        Fit::Unknown(unknown)
    }
}

#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct Point {
    pub rule: String,
    pub statement: String,
    pub source_url: String,
    pub source_title: String,
    pub source_date: String,
    pub quote: String,
    pub as_of: String,
    pub secondary_source: bool,
    pub volatile: bool,
}

impl From<&Rule> for Point {
    fn from(r: &Rule) -> Point {
        Point {
            rule: r.id.clone(),
            statement: r.statement.clone(),
            source_url: r.source.url.clone(),
            source_title: r.source.title.clone(),
            source_date: r.source.date.clone(),
            quote: r.source.quote.clone(),
            as_of: r.as_of.clone(),
            secondary_source: r.source.secondary,
            volatile: r.volatile,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct Brief {
    pub pack: String,
    pub version: String,
    pub signed: bool,
    pub notice: &'static str,
    pub points: Vec<Point>,
    /// What only a person can do here, and why.
    pub handoffs: Vec<Handoff>,
    /// Questions whose answers would unlock more points, in intake order.
    pub ask_next: Vec<Question>,
    /// Rules that would apply but are past their review date, so are withheld.
    pub withheld_stale: Vec<String>,
    pub refers_to: Vec<String>,
}

pub fn brief(pack: &Pack, p: &Profile, today: &str) -> Brief {
    let stale = pack.stale(today);
    let mut missing = BTreeSet::new();
    let mut points = Vec::new();
    let mut withheld = Vec::new();
    for r in &pack.rules {
        match fit(&r.when, p) {
            Fit::Yes if stale.contains(&r.id) => withheld.push(r.id.clone()),
            Fit::Yes => points.push(Point::from(r)),
            Fit::Unknown(keys) => missing.extend(keys),
            Fit::No => {}
        }
    }
    let mut handoffs: Vec<Handoff> = Vec::new();
    for h in &pack.handoffs {
        match fit(&h.when, p) {
            Fit::Yes => handoffs.push(h.clone()),
            Fit::Unknown(keys) => missing.extend(keys),
            Fit::No => {}
        }
    }
    // Signed work first: it is the part the user must not do alone.
    handoffs.sort_by_key(|h| h.kind != HandoffKind::Signed);
    Brief {
        pack: pack.id.clone(),
        version: pack.version.clone(),
        signed: pack.status == Status::Signed,
        notice: if pack.status == Status::Signed {
            SIGNED_NOTICE
        } else {
            DRAFT_NOTICE
        },
        points,
        handoffs,
        ask_next: pack
            .intake
            .iter()
            .filter(|q| missing.contains(&q.key))
            .cloned()
            .collect(),
        withheld_stale: withheld,
        refers_to: pack.refers_to.clone(),
    }
}

/// One worked case's result.
#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct CaseResult {
    pub case: String,
    pub pass: bool,
    pub missing: Vec<String>,
    pub wrongly_included: Vec<String>,
}

/// Run the pack's worked cases: the benchmark a version must pass before it
/// is published. Stale rules count as missing.
pub fn bench(pack: &Pack, today: &str) -> Vec<CaseResult> {
    pack.cases
        .iter()
        .map(|c| {
            let b = brief(pack, &c.profile, today);
            let got: BTreeSet<&str> = b.points.iter().map(|x| x.rule.as_str()).collect();
            let missing: Vec<String> = c
                .expect
                .iter()
                .filter(|e| !got.contains(e.as_str()))
                .cloned()
                .collect();
            let wrong: Vec<String> = c
                .reject
                .iter()
                .filter(|e| got.contains(e.as_str()))
                .cloned()
                .collect();
            CaseResult {
                case: c.id.clone(),
                pass: missing.is_empty() && wrong.is_empty(),
                missing,
                wrongly_included: wrong,
            }
        })
        .collect()
}
