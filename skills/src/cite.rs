//! The citation check: an answer written by any model passes only if every
//! point it makes cites a rule that applies to this person and quotes that
//! rule's source word for word. It is the same quote matching as judge
//! rubric 2 (`ht_core::check`), pointed at the pack instead of a delivery.

use crate::engine::{fit, Fit, Profile};
use crate::pack::Pack;
use serde::{Deserialize, Serialize};

/// A point in an answer, with what it rests on.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Cited {
    pub rule: String,
    /// Words the answer says came from the rule's source.
    pub quote: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Answer {
    pub text: String,
    pub citations: Vec<Cited>,
    /// Ids of the pack's hand-offs the answer shows to the person.
    #[serde(default)]
    pub handoffs: Vec<String>,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct Verdict {
    pub pass: bool,
    /// Citations that held: rule exists, applies, is fresh, quote found.
    pub held: usize,
    pub problems: Vec<String>,
}

/// Fewest words a cited quote may have: shorter ones match by chance.
pub const MIN_WORDS: usize = 4;

pub fn check(pack: &Pack, p: &Profile, a: &Answer, today: &str) -> Verdict {
    let stale = pack.stale(today);
    let mut problems = Vec::new();
    let mut held = 0;
    if a.citations.is_empty() {
        problems.push("the answer cites no rule: an answer must rest on loaded rules only".into());
    }
    for (i, c) in a.citations.iter().enumerate() {
        let n = i + 1;
        let Some(r) = pack.rule(&c.rule) else {
            problems.push(format!(
                "citation {n}: rule {} is not in pack {}",
                c.rule, pack.id
            ));
            continue;
        };
        if stale.contains(&r.id) {
            problems.push(format!(
                "citation {n}: rule {} is past its review date",
                r.id
            ));
            continue;
        }
        if fit(&r.when, p) != Fit::Yes {
            problems.push(format!(
                "citation {n}: rule {} does not apply to this profile",
                r.id
            ));
            continue;
        }
        let q = ht_core::check::normalize(&c.quote);
        if q.split(' ').filter(|w| !w.is_empty()).count() < MIN_WORDS {
            problems.push(format!(
                "citation {n}: quote is shorter than {MIN_WORDS} words"
            ));
            continue;
        }
        let src = format!(" {} ", ht_core::check::normalize(&r.source.quote));
        if !src.contains(&format!(" {q} ")) {
            problems.push(format!(
                "citation {n}: quote is not in the source of rule {}",
                r.id
            ));
            continue;
        }
        held += 1;
    }
    Verdict {
        pass: problems.is_empty() && held > 0,
        held,
        problems,
    }
}
