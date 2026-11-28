//! A skill pack: the rules a licensed professional stands behind, the
//! questions the skill asks first, the cases it must get right, and what it
//! hands off to a person. Packs are plain JSON so an author can review them
//! line by line.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Shortest and longest source quote, in words. Short enough to be fair use
/// and to check word for word, long enough to mean something.
pub const QUOTE_MIN_WORDS: usize = 4;
pub const QUOTE_MAX_WORDS: usize = 60;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    /// Drafted from public sources; no licensed author has signed it.
    /// Served only as an education-only brief.
    Draft,
    /// A licensed author reviewed and signed this version.
    Signed,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Author {
    pub name: Option<String>,
    /// Profession as the law names it: "contador público", "escribano", "notario", "contador público (MX)".
    pub profession: String,
    /// Licence (matrícula) and the body that issued it, e.g. "T° 123 F° 45 CPCECABA".
    pub licence: Option<String>,
    /// ISO date the author signed this version.
    pub signed_on: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Question {
    /// Profile key the answer is stored under.
    pub key: String,
    pub ask: String,
    /// Allowed answers. Rules match on these values.
    pub options: Vec<String>,
    /// Option -> how to show it to a person. Options without a label show as is.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub labels: BTreeMap<String, String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Source {
    pub url: String,
    pub title: String,
    /// Date of the source (publication or last update), ISO.
    pub date: String,
    /// Verbatim words from the source that support the rule.
    pub quote: String,
    /// True when the source is press or a firm's guide, not the law or the tax agency.
    #[serde(default)]
    pub secondary: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rule {
    pub id: String,
    /// The rule in plain words, as the skill states it to the user.
    pub statement: String,
    /// Profile key -> the values this rule applies to. Empty: applies to everyone the skill serves.
    #[serde(default)]
    pub when: BTreeMap<String, Vec<String>>,
    pub source: Source,
    /// ISO date the rule was last checked against its source.
    pub as_of: String,
    /// ISO date after which the rule is stale and is not served.
    pub review_by: String,
    /// True for rules that move often (amounts, caps, rates): shown with their as-of date.
    #[serde(default)]
    pub volatile: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HandoffKind {
    /// Talk it through with the author.
    Consult,
    /// The law reserves this to a licensed professional: a signature, a return, a deed.
    Signed,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Handoff {
    pub id: String,
    #[serde(default)]
    pub when: BTreeMap<String, Vec<String>>,
    pub kind: HandoffKind,
    pub reason: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Case {
    pub id: String,
    pub profile: BTreeMap<String, String>,
    pub question: String,
    /// Rules the brief for this profile must include.
    pub expect: Vec<String>,
    /// Rules it must not include.
    #[serde(default)]
    pub reject: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Offer {
    /// Booking link on the author's own calendar (Cal.com, Calendly, Google).
    pub calendar: Option<String>,
    /// Consult price the author sets, in US cents.
    pub consult_usd_cents: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pack {
    pub id: String,
    pub version: String,
    /// ISO 3166 alpha-2.
    pub country: String,
    pub title: String,
    /// Who it is for and what it answers, one paragraph.
    pub scope: String,
    pub status: Status,
    pub author: Author,
    pub intake: Vec<Question>,
    pub rules: Vec<Rule>,
    #[serde(default)]
    pub handoffs: Vec<Handoff>,
    #[serde(default)]
    pub cases: Vec<Case>,
    #[serde(default)]
    pub offer: Offer,
    /// Other packs this one may hand a user to (sub-hiring), by pack id.
    #[serde(default)]
    pub refers_to: Vec<String>,
}

/// One thing wrong with a pack. `stale` problems only stop the stale rules
/// from being served; every other kind stops the pack from loading.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Problem {
    pub at: String,
    pub what: String,
    pub stale: bool,
}

fn iso_date(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 10
        && b[4] == b'-'
        && b[7] == b'-'
        && b.iter()
            .enumerate()
            .all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit())
        && (1..=12).contains(&s[5..7].parse::<u8>().unwrap_or(0))
        && (1..=31).contains(&s[8..10].parse::<u8>().unwrap_or(0))
}

impl Pack {
    pub fn from_json(text: &str) -> Result<Pack, String> {
        serde_json::from_str(text).map_err(|e| format!("not a skill pack: {e}"))
    }

    pub fn rule(&self, id: &str) -> Option<&Rule> {
        self.rules.iter().find(|r| r.id == id)
    }

    /// Every problem with the pack on `today` (ISO date).
    pub fn problems(&self, today: &str) -> Vec<Problem> {
        let mut out = Vec::new();
        let mut bad = |at: &str, what: String| {
            out.push(Problem {
                at: at.into(),
                what,
                stale: false,
            })
        };
        if self.id.is_empty()
            || !self
                .id
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        {
            bad(
                "id",
                format!(
                    "pack id {:?} must be lowercase letters, digits and dashes",
                    self.id
                ),
            );
        }
        if self.country.len() != 2 || !self.country.chars().all(|c| c.is_ascii_uppercase()) {
            bad(
                "country",
                format!("{:?} is not an ISO alpha-2 code", self.country),
            );
        }
        if self.status == Status::Signed {
            if self
                .author
                .licence
                .as_deref()
                .unwrap_or("")
                .trim()
                .is_empty()
            {
                bad("author", "a signed pack needs the author's licence".into());
            }
            match self.author.signed_on.as_deref() {
                Some(d) if iso_date(d) => {}
                _ => bad(
                    "author",
                    "a signed pack needs signed_on as an ISO date".into(),
                ),
            }
        }
        let keys: BTreeMap<&str, BTreeSet<&str>> = self
            .intake
            .iter()
            .map(|q| {
                (
                    q.key.as_str(),
                    q.options.iter().map(String::as_str).collect(),
                )
            })
            .collect();
        for q in &self.intake {
            for l in q.labels.keys() {
                if !q.options.contains(l) {
                    bad(
                        &format!("intake {}", q.key),
                        format!("label for {l:?}, which is not an option"),
                    );
                }
            }
        }
        if keys.len() != self.intake.len() {
            bad("intake", "two questions share a key".into());
        }
        let check_when =
            |at: &str, when: &BTreeMap<String, Vec<String>>, out: &mut Vec<Problem>| {
                for (k, vals) in when {
                    match keys.get(k.as_str()) {
                        None => out.push(Problem {
                            at: at.into(),
                            what: format!("condition on {k:?}, which intake never asks"),
                            stale: false,
                        }),
                        Some(opts) => {
                            for v in vals {
                                if !opts.contains(v.as_str()) {
                                    out.push(Problem {
                                        at: at.into(),
                                        what: format!("{k}={v:?} is not an intake option"),
                                        stale: false,
                                    });
                                }
                            }
                        }
                    }
                }
            };
        let mut seen = BTreeSet::new();
        let mut more = Vec::new();
        for r in &self.rules {
            let at = format!("rule {}", r.id);
            if !seen.insert(r.id.as_str()) {
                more.push(Problem {
                    at: at.clone(),
                    what: "duplicate rule id".into(),
                    stale: false,
                });
            }
            if r.statement.trim().is_empty() {
                more.push(Problem {
                    at: at.clone(),
                    what: "empty statement".into(),
                    stale: false,
                });
            }
            if !r.source.url.starts_with("https://") {
                more.push(Problem {
                    at: at.clone(),
                    what: "source url must be https".into(),
                    stale: false,
                });
            }
            let words = ht_core::check::normalize(&r.source.quote)
                .split(' ')
                .filter(|w| !w.is_empty())
                .count();
            if !(QUOTE_MIN_WORDS..=QUOTE_MAX_WORDS).contains(&words) {
                more.push(Problem { at: at.clone(), what: format!("source quote has {words} words, needs {QUOTE_MIN_WORDS} to {QUOTE_MAX_WORDS}"), stale: false });
            }
            for (name, d) in [
                ("as_of", &r.as_of),
                ("review_by", &r.review_by),
                ("source.date", &r.source.date),
            ] {
                if !iso_date(d) {
                    more.push(Problem {
                        at: at.clone(),
                        what: format!("{name} {d:?} is not an ISO date"),
                        stale: false,
                    });
                }
            }
            if iso_date(&r.as_of) && iso_date(&r.review_by) && r.review_by < r.as_of {
                more.push(Problem {
                    at: at.clone(),
                    what: "review_by is before as_of".into(),
                    stale: false,
                });
            }
            if iso_date(&r.review_by) && r.review_by.as_str() < today {
                more.push(Problem {
                    at: at.clone(),
                    what: format!(
                        "stale since {}: re-check the source before serving",
                        r.review_by
                    ),
                    stale: true,
                });
            }
            check_when(&at, &r.when, &mut more);
        }
        for h in &self.handoffs {
            check_when(&format!("handoff {}", h.id), &h.when, &mut more);
        }
        for c in &self.cases {
            let at = format!("case {}", c.id);
            for id in c.expect.iter().chain(&c.reject) {
                if self.rule(id).is_none() {
                    more.push(Problem {
                        at: at.clone(),
                        what: format!("names unknown rule {id}"),
                        stale: false,
                    });
                }
            }
            for (k, v) in &c.profile {
                if !keys.get(k.as_str()).is_some_and(|o| o.contains(v.as_str())) {
                    more.push(Problem {
                        at: at.clone(),
                        what: format!("profile {k}={v:?} is not an intake option"),
                        stale: false,
                    });
                }
            }
        }
        out.extend(more);
        out
    }

    /// Problems that stop the pack from loading at all.
    pub fn fatal(&self, today: &str) -> Vec<Problem> {
        self.problems(today)
            .into_iter()
            .filter(|p| !p.stale)
            .collect()
    }

    /// Ids of rules past their review date on `today`: never served.
    pub fn stale(&self, today: &str) -> BTreeSet<String> {
        self.rules
            .iter()
            .filter(|r| r.review_by.as_str() < today)
            .map(|r| r.id.clone())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::iso_date;

    #[test]
    fn iso_dates_are_strict() {
        assert!(iso_date("2026-11-28"));
        assert!(!iso_date("2026-13-01"));
        assert!(!iso_date("2026-1-01"));
        assert!(!iso_date("28/11/2026"));
        assert!(!iso_date("2026-11-00"));
    }
}
