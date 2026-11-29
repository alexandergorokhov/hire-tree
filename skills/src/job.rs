//! The job spec, and the two tracks.
//!
//! Not every job can be judged. A job goes on the **verified** track only if
//! "done" is written down before the work starts as a short checklist, and
//! every item names a check that can decide it. Those jobs are paid on pass.
//! Anything that rests on taste goes on the **subscription** track: ongoing
//! access, paid monthly, never paid per answer.
//!
//! The first verified job type is an answer from a skill pack
//! ([`skill_answer_job`]): three machine checks, no model needed to decide.

use crate::cite::{check, Answer};
use crate::engine::{bench, brief, Profile};
use crate::pack::Pack;
use serde::{Deserialize, Serialize};

/// Longest checklist a verified job may have: more items and nobody reads them.
pub const MAX_ITEMS: usize = 7;
/// Default time the buyer has to dispute a passed job before pay is final.
pub const DISPUTE_WINDOW_HOURS: u32 = 72;

/// How one checklist item is decided.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CheckKind {
    /// The buyer's tests pass.
    Tests,
    /// The delivery parses against a schema.
    Schema,
    /// Every citation is found word for word in its rule's source.
    Citations,
    /// Every hand-off that applies to the person is shown.
    HandoffsShown,
    /// The skill pack passes all its worked cases.
    WorkedCases,
    /// An AI judge against this item, quoting evidence from the delivery.
    LlmRubric,
    /// A named human expert decides.
    HumanArbiter,
    /// A matter of taste: no check can decide it.
    Taste,
}

impl CheckKind {
    /// Decided by code, the same way every time.
    pub fn machine(self) -> bool {
        matches!(
            self,
            CheckKind::Tests
                | CheckKind::Schema
                | CheckKind::Citations
                | CheckKind::HandoffsShown
                | CheckKind::WorkedCases
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Item {
    pub id: String,
    /// The criterion as the buyer reads it: one yes-or-no sentence.
    pub says: String,
    pub check: CheckKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Track {
    /// Frozen checklist, price held, paid on pass.
    Verified,
    /// Monthly access, no per-answer pay.
    Subscription,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobSpec {
    pub title: String,
    /// What is delivered: format, length, language.
    pub deliver: String,
    pub items: Vec<Item>,
    #[serde(default = "default_window")]
    pub dispute_window_hours: u32,
    /// Who decides a dispute the panels cannot, when an item needs a person.
    #[serde(default)]
    pub arbiter: Option<String>,
}

fn default_window() -> u32 {
    DISPUTE_WINDOW_HOURS
}

impl JobSpec {
    /// Why this job cannot go on the verified track. Empty: it can.
    pub fn unverifiable(&self) -> Vec<String> {
        let mut why = Vec::new();
        if self.items.is_empty() {
            why.push("no checklist: write what done means before the work starts".into());
        }
        if self.items.len() > MAX_ITEMS {
            why.push(format!(
                "{} checklist items; at most {MAX_ITEMS}",
                self.items.len()
            ));
        }
        for i in &self.items {
            if i.check == CheckKind::Taste {
                why.push(format!(
                    "item {} is a matter of taste: no check can decide it",
                    i.id
                ));
            }
            if i.says.trim().is_empty() {
                why.push(format!("item {} says nothing", i.id));
            }
        }
        if self
            .items
            .iter()
            .any(|i| i.check == CheckKind::HumanArbiter)
            && self.arbiter.as_deref().unwrap_or("").trim().is_empty()
        {
            why.push("an item needs a human arbiter, and none is named".into());
        }
        if !self.items.is_empty()
            && !self
                .items
                .iter()
                .any(|i| i.check.machine() || i.check == CheckKind::LlmRubric)
        {
            why.push("only a person decides: add at least one machine or rubric check".into());
        }
        let mut ids: Vec<&str> = self.items.iter().map(|i| i.id.as_str()).collect();
        ids.sort_unstable();
        if ids.windows(2).any(|w| w[0] == w[1]) {
            why.push("two items share an id".into());
        }
        why
    }

    pub fn track(&self) -> Track {
        if self.unverifiable().is_empty() {
            Track::Verified
        } else {
            Track::Subscription
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case", tag = "result", content = "why")]
pub enum ItemResult {
    Pass,
    Fail(String),
    /// The check could not decide (judges disagree, no answer yet).
    Unclear(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Pass,
    Fail,
    /// Not paid and not failed: goes to the dispute panel.
    Unclear,
}

/// A job passes only if every item passed. Any fail fails it; an item with
/// no result, or an unclear one, leaves it unclear.
pub fn outcome(spec: &JobSpec, results: &[(String, ItemResult)]) -> Outcome {
    let mut unclear = false;
    for item in &spec.items {
        match results
            .iter()
            .find(|(id, _)| *id == item.id)
            .map(|(_, r)| r)
        {
            Some(ItemResult::Fail(_)) => return Outcome::Fail,
            Some(ItemResult::Pass) => {}
            Some(ItemResult::Unclear(_)) | None => unclear = true,
        }
    }
    if unclear {
        Outcome::Unclear
    } else {
        Outcome::Pass
    }
}

/// The verified job "answer this person from skill pack X".
pub fn skill_answer_job(pack: &Pack) -> JobSpec {
    JobSpec {
        title: format!("Answer from {} v{}", pack.id, pack.version),
        deliver:
            "An answer to the person's question, using only this pack's rules, citing each one."
                .into(),
        items: vec![
            Item {
                id: "citations".into(),
                says:
                    "Every point cites a rule that applies, and its quote is in that rule's source."
                        .into(),
                check: CheckKind::Citations,
            },
            Item {
                id: "handoffs".into(),
                says: "Everything only a licensed professional may do for this person is shown."
                    .into(),
                check: CheckKind::HandoffsShown,
            },
            Item {
                id: "cases".into(),
                says: "The pack version passes all its worked cases.".into(),
                check: CheckKind::WorkedCases,
            },
        ],
        dispute_window_hours: DISPUTE_WINDOW_HOURS,
        arbiter: Some(match &pack.author.name {
            Some(n) => format!("{n} ({})", pack.author.profession),
            None => format!("the pack's {}", pack.author.profession),
        }),
    }
}

/// Run the three checks of [`skill_answer_job`] on one answer.
pub fn check_skill_answer(
    pack: &Pack,
    p: &Profile,
    a: &Answer,
    today: &str,
) -> Vec<(String, ItemResult)> {
    let cites = check(pack, p, a, today);
    let citations = if cites.pass {
        ItemResult::Pass
    } else {
        ItemResult::Fail(cites.problems.join("; "))
    };
    let missing: Vec<String> = brief(pack, p, today)
        .handoffs
        .into_iter()
        .map(|h| h.id)
        .filter(|id| !a.handoffs.contains(id))
        .collect();
    let handoffs = if missing.is_empty() {
        ItemResult::Pass
    } else {
        ItemResult::Fail(format!("hand-offs not shown: {}", missing.join(", ")))
    };
    let failed: Vec<String> = bench(pack, today)
        .into_iter()
        .filter(|r| !r.pass)
        .map(|r| r.case)
        .collect();
    let cases = if failed.is_empty() {
        ItemResult::Pass
    } else {
        ItemResult::Fail(format!("worked cases fail: {}", failed.join(", ")))
    };
    vec![
        ("citations".into(), citations),
        ("handoffs".into(), handoffs),
        ("cases".into(), cases),
    ]
}
