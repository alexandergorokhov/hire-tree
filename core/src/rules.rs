//! Rule-based work check: pass or fail by fixed rules anyone can re-run.
//!
//! The NEAR 2026 retro found that an AI score alone reads as weak, so a job
//! can pin this check instead (the `rules-checker` contract runs it on-chain;
//! the local demo runs the same code). The job's `spec_hash` is
//! `sha256(spec text)`, so the rules cannot be swapped after a job is posted.
//!
//! The first job kind is a CSV extraction, for example "read these invoices
//! and give me one row per invoice". Its spec is plain text, one item per
//! line:
//!
//! ```text
//! HTR1
//! columns: invoice_id,date,vendor,total
//! ids: INV-1001,INV-1002,INV-1003
//! total_column: total
//! control_total: 1234.50
//! canary: <64 hex chars>
//! ```
//!
//! The rules, in order:
//! 1. `format`: a CSV with exactly the header `columns`, every row the same
//!    width, no quotes, every value non-empty.
//! 2. `coverage`: one row per id in `ids` (first column), no extras, no repeats.
//! 3. `values`: a column named `date` holds real `YYYY-MM-DD` dates and the
//!    `total_column` holds amounts with exactly two decimals.
//! 4. `control_total`: the amounts add up to `control_total` (for example the
//!    deposit the buyer sees on the bank statement).
//! 5. `canaries`: every `canary` hash matches a delivered row. A canary is
//!    `sha256("HTR1-canary:" + row)` for a row the buyer already knows the
//!    answer to. The worker sees only hashes, so it cannot tell which rows
//!    are spot-checked.
//!
//! All five must pass. Limit: a canary on a row with few possible answers
//! can be guessed by trying them; see docs/THREATS.md.

use sha2::{Digest, Sha256};

/// First line of every spec.
pub const MAGIC: &str = "HTR1";
/// Domain tag for canary hashes.
pub const CANARY_TAG: &str = "HTR1-canary:";
/// Upper bounds keep the on-chain run inside its gas.
pub const MAX_ROWS: usize = 500;
pub const MAX_COLUMNS: usize = 16;
pub const MAX_CANARIES: usize = 32;

/// A parsed spec.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Spec {
    pub columns: Vec<String>,
    pub ids: Vec<String>,
    pub total_column: Option<String>,
    /// In cents.
    pub control_total: Option<i64>,
    pub canaries: Vec<[u8; 32]>,
}

/// One rule's result.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RuleResult {
    pub rule: &'static str,
    pub pass: bool,
    pub detail: String,
}

/// The whole check.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    pub results: Vec<RuleResult>,
}

impl Report {
    pub fn pass(&self) -> bool {
        !self.results.is_empty() && self.results.iter().all(|r| r.pass)
    }
    /// The 0..=10 score the job contract reads: 10 if every rule passed.
    pub fn score(&self) -> u8 {
        if self.pass() {
            10
        } else {
            0
        }
    }
}

/// `sha256(spec text)` as 64 hex chars: the job's `spec_hash`.
pub fn spec_hash(spec_text: &str) -> String {
    hex::encode(Sha256::digest(spec_text.as_bytes()))
}

/// The canary hash of one row (values joined by `,`, each trimmed).
pub fn canary_hash(row: &[&str]) -> [u8; 32] {
    let joined: Vec<&str> = row.iter().map(|v| v.trim()).collect();
    let mut h = Sha256::new();
    h.update(CANARY_TAG.as_bytes());
    h.update(joined.join(",").as_bytes());
    h.finalize().into()
}

fn split_list(v: &str) -> Vec<String> {
    v.split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

/// Parse a spec. Errors name the bad line.
pub fn parse_spec(text: &str) -> Result<Spec, String> {
    let mut lines = text.lines().map(str::trim).filter(|l| !l.is_empty());
    if lines.next() != Some(MAGIC) {
        return Err(format!("spec must start with {MAGIC}"));
    }
    let mut spec = Spec {
        columns: Vec::new(),
        ids: Vec::new(),
        total_column: None,
        control_total: None,
        canaries: Vec::new(),
    };
    for line in lines {
        let (key, val) = line
            .split_once(':')
            .ok_or_else(|| format!("not `key: value`: {line}"))?;
        let val = val.trim();
        match key.trim() {
            "columns" => spec.columns = split_list(val),
            "ids" => spec.ids = split_list(val),
            "total_column" => spec.total_column = Some(val.to_string()),
            "control_total" => {
                spec.control_total =
                    Some(parse_cents(val).ok_or_else(|| format!("bad control_total: {val}"))?)
            }
            "canary" => {
                let mut h = [0u8; 32];
                hex::decode_to_slice(val, &mut h)
                    .map_err(|_| format!("canary must be 64 hex chars: {val}"))?;
                spec.canaries.push(h);
            }
            other => return Err(format!("unknown spec key: {other}")),
        }
    }
    if spec.columns.is_empty() || spec.columns.len() > MAX_COLUMNS {
        return Err(format!("columns: 1 to {MAX_COLUMNS} names"));
    }
    if spec.ids.is_empty() || spec.ids.len() > MAX_ROWS {
        return Err(format!("ids: 1 to {MAX_ROWS}"));
    }
    if spec.canaries.len() > MAX_CANARIES {
        return Err(format!("at most {MAX_CANARIES} canaries"));
    }
    if let Some(c) = &spec.total_column {
        if !spec.columns.contains(c) {
            return Err(format!("total_column {c} is not a column"));
        }
    }
    if spec.control_total.is_some() && spec.total_column.is_none() {
        return Err("control_total needs total_column".into());
    }
    Ok(spec)
}

/// `"1234.50"` or `"-3.10"` to cents. Exactly two decimals.
pub fn parse_cents(s: &str) -> Option<i64> {
    let (neg, body) = match s.strip_prefix('-') {
        Some(b) => (true, b),
        None => (false, s),
    };
    let (whole, frac) = body.split_once('.')?;
    if whole.is_empty()
        || whole.len() > 12
        || frac.len() != 2
        || !whole.bytes().all(|b| b.is_ascii_digit())
        || !frac.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }
    let v = whole.parse::<i64>().ok()? * 100 + frac.parse::<i64>().ok()?;
    Some(if neg { -v } else { v })
}

/// Cents back to `"1234.50"`.
pub fn fmt_cents(c: i64) -> String {
    let sign = if c < 0 { "-" } else { "" };
    let a = c.unsigned_abs();
    format!("{sign}{}.{:02}", a / 100, a % 100)
}

/// A real calendar date `YYYY-MM-DD`.
pub fn valid_date(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return false;
    }
    let num = |r: std::ops::Range<usize>| -> Option<u32> {
        let p = &s[r];
        if p.bytes().all(|c| c.is_ascii_digit()) {
            p.parse().ok()
        } else {
            None
        }
    };
    let (Some(y), Some(m), Some(d)) = (num(0..4), num(5..7), num(8..10)) else {
        return false;
    };
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    let days = match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return false,
    };
    (1900..=2100).contains(&y) && d >= 1 && d <= days
}

fn res(rule: &'static str, pass: bool, detail: String) -> RuleResult {
    RuleResult { rule, pass, detail }
}

/// Run every rule on a delivered CSV. Later rules still run (and say why)
/// when an earlier one fails, unless the file cannot be read at all.
pub fn check(spec: &Spec, deliverable: &str) -> Report {
    let mut results = Vec::new();
    let lines: Vec<&str> = deliverable
        .lines()
        .map(|l| l.trim_end_matches('\r'))
        .filter(|l| !l.trim().is_empty())
        .collect();

    // 1. format
    let header: Vec<&str> = lines
        .first()
        .map(|h| h.split(',').map(str::trim).collect())
        .unwrap_or_default();
    let want: Vec<&str> = spec.columns.iter().map(String::as_str).collect();
    let mut rows: Vec<Vec<&str>> = Vec::new();
    let format = if lines.is_empty() {
        Err("empty delivery".to_string())
    } else if header != want {
        Err(format!(
            "header is `{}`, expected `{}`",
            header.join(","),
            want.join(",")
        ))
    } else if lines.len() - 1 > MAX_ROWS {
        Err(format!("more than {MAX_ROWS} rows"))
    } else {
        let mut err = None;
        for (i, l) in lines.iter().enumerate().skip(1) {
            let cells: Vec<&str> = l.split(',').map(str::trim).collect();
            if l.contains('"') {
                err = Some(format!("row {i}: quotes are not allowed"));
            } else if cells.len() != want.len() {
                err = Some(format!(
                    "row {i} has {} values, expected {}",
                    cells.len(),
                    want.len()
                ));
            } else if cells.iter().any(|c| c.is_empty()) {
                err = Some(format!("row {i} has an empty value"));
            }
            if err.is_some() {
                break;
            }
            rows.push(cells);
        }
        match err {
            Some(e) => Err(e),
            None => Ok(format!("{} rows, header matches", rows.len())),
        }
    };
    match format {
        Ok(d) => results.push(res("format", true, d)),
        Err(d) => {
            results.push(res("format", false, d));
            // Nothing below can be read reliably.
            for r in ["coverage", "values", "control_total", "canaries"] {
                results.push(res(r, false, "skipped: format failed".into()));
            }
            return Report { results };
        }
    }

    // 2. coverage
    let got: Vec<&str> = rows.iter().map(|r| r[0]).collect();
    let missing: Vec<&str> = spec
        .ids
        .iter()
        .map(String::as_str)
        .filter(|id| !got.contains(id))
        .collect();
    let mut extra = Vec::new();
    let mut seen: Vec<&str> = Vec::new();
    let mut repeats = Vec::new();
    for id in &got {
        if !spec.ids.iter().any(|w| w == id) {
            extra.push(*id);
        } else if seen.contains(id) {
            repeats.push(*id);
        }
        seen.push(id);
    }
    let cov_ok = missing.is_empty() && extra.is_empty() && repeats.is_empty();
    let mut why = Vec::new();
    if !missing.is_empty() {
        why.push(format!("missing {}", list(&missing)));
    }
    if !extra.is_empty() {
        why.push(format!("not asked for {}", list(&extra)));
    }
    if !repeats.is_empty() {
        why.push(format!("repeated {}", list(&repeats)));
    }
    results.push(res(
        "coverage",
        cov_ok,
        if cov_ok {
            format!("all {} ids, once each", spec.ids.len())
        } else {
            why.join("; ")
        },
    ));

    // 3. values
    let col = |name: &str| spec.columns.iter().position(|c| c == name);
    let date_col = col("date");
    let total_col = spec.total_column.as_deref().and_then(col);
    let mut bad = Vec::new();
    let mut sum: i64 = 0;
    let mut sum_ok = true;
    for r in &rows {
        if let Some(c) = date_col {
            if !valid_date(r[c]) {
                bad.push(format!("{} date `{}`", r[0], r[c]));
            }
        }
        if let Some(c) = total_col {
            match parse_cents(r[c]) {
                Some(v) => match sum.checked_add(v) {
                    Some(s) => sum = s,
                    None => sum_ok = false,
                },
                None => {
                    sum_ok = false;
                    bad.push(format!("{} amount `{}`", r[0], r[c]));
                }
            }
        }
    }
    results.push(res(
        "values",
        bad.is_empty(),
        if bad.is_empty() {
            "every date and amount is well formed".into()
        } else {
            let shown: Vec<&str> = bad.iter().take(3).map(String::as_str).collect();
            format!("bad: {}", list(&shown))
        },
    ));

    // 4. control total
    match spec.control_total {
        None => results.push(res("control_total", true, "none asked".into())),
        Some(want) if sum_ok && sum == want => results.push(res(
            "control_total",
            true,
            format!("rows add up to {}", fmt_cents(want)),
        )),
        Some(want) if sum_ok => results.push(res(
            "control_total",
            false,
            format!(
                "rows add up to {}, expected {}",
                fmt_cents(sum),
                fmt_cents(want)
            ),
        )),
        Some(_) => results.push(res(
            "control_total",
            false,
            "cannot add up: an amount is malformed".into(),
        )),
    }

    // 5. canaries
    let hashes: Vec<[u8; 32]> = rows.iter().map(|r| canary_hash(r)).collect();
    let hit = spec.canaries.iter().filter(|c| hashes.contains(c)).count();
    let n = spec.canaries.len();
    results.push(res(
        "canaries",
        hit == n,
        if n == 0 {
            "none set".into()
        } else {
            format!("{hit} of {n} hidden spot-check rows exactly right")
        },
    ));

    Report { results }
}

fn list(v: &[&str]) -> String {
    if v.len() > 5 {
        format!("{} and {} more", v[..5].join(", "), v.len() - 5)
    } else {
        v.join(", ")
    }
}

/// Parse the spec and check, in one call. A spec that does not parse fails.
pub fn check_text(spec_text: &str, deliverable: &str) -> Report {
    match parse_spec(spec_text) {
        Ok(s) => check(&s, deliverable),
        Err(e) => Report {
            results: vec![res("spec", false, e)],
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOOD: &str = "invoice_id,date,vendor,total\n\
        INV-1,2026-11-03,Acme Paper,100.00\n\
        INV-2,2026-11-04,Blue Freight,250.50\n\
        INV-3,2026-11-05,Cloud Host,49.99\n";

    fn spec_text() -> String {
        let c = hex::encode(canary_hash(&[
            "INV-2",
            "2026-11-04",
            "Blue Freight",
            "250.50",
        ]));
        format!(
            "HTR1\ncolumns: invoice_id,date,vendor,total\nids: INV-1,INV-2,INV-3\n\
             total_column: total\ncontrol_total: 400.49\ncanary: {c}\n"
        )
    }

    fn rule(r: &Report, name: &str) -> RuleResult {
        r.results.iter().find(|x| x.rule == name).unwrap().clone()
    }

    #[test]
    fn good_delivery_passes_every_rule() {
        let r = check_text(&spec_text(), GOOD);
        assert!(r.pass(), "{r:?}");
        assert_eq!(r.score(), 10);
        assert_eq!(r.results.len(), 5);
    }

    #[test]
    fn crlf_and_spaces_are_fine() {
        let d = GOOD.replace('\n', "\r\n").replace(",", " , ");
        assert!(check_text(&spec_text(), &d).pass());
    }

    #[test]
    fn wrong_header_fails_format_and_skips_rest() {
        let d = GOOD.replace("invoice_id,date", "id,date");
        let r = check_text(&spec_text(), &d);
        assert!(!rule(&r, "format").pass);
        assert!(rule(&r, "canaries").detail.starts_with("skipped"));
        assert_eq!(r.score(), 0);
    }

    #[test]
    fn fluent_filler_fails() {
        let d = "invoice_id,date,vendor,total\n\
            INV-1,2026-11-03,Acme Paper,100.00\n\
            INV-2,2026-11-04,Blue Freight,250.00\n\
            INV-3,2026-11-05,Cloud Host,50.49\n";
        // Adds up (the cheat copied the control total) but the canary row is wrong.
        let r = check_text(&spec_text(), d);
        assert!(rule(&r, "control_total").pass);
        assert!(!rule(&r, "canaries").pass);
        assert!(!r.pass());
    }

    #[test]
    fn missing_extra_and_repeat_rows_fail_coverage() {
        let d = "invoice_id,date,vendor,total\n\
            INV-1,2026-11-03,Acme Paper,100.00\n\
            INV-1,2026-11-03,Acme Paper,100.00\n\
            INV-9,2026-11-04,Blue Freight,250.50\n";
        let c = rule(&check_text(&spec_text(), d), "coverage");
        assert!(!c.pass);
        assert!(c.detail.contains("missing INV-2, INV-3"), "{}", c.detail);
        assert!(c.detail.contains("not asked for INV-9"));
        assert!(c.detail.contains("repeated INV-1"));
    }

    #[test]
    fn bad_values_fail() {
        let d = GOOD
            .replace("2026-11-04", "2026-02-30")
            .replace("49.99", "49.9");
        let r = check_text(&spec_text(), &d);
        let v = rule(&r, "values");
        assert!(!v.pass);
        assert!(v.detail.contains("2026-02-30") && v.detail.contains("49.9"));
        assert!(!rule(&r, "control_total").pass);
    }

    #[test]
    fn quotes_and_ragged_rows_fail_format() {
        let d = GOOD.replace("Acme Paper", "\"Acme, Paper\"");
        assert!(!rule(&check_text(&spec_text(), &d), "format").pass);
        let d = GOOD.replace("Cloud Host,49.99", "Cloud Host");
        assert!(!rule(&check_text(&spec_text(), &d), "format").pass);
        assert!(!check_text(&spec_text(), "").pass());
    }

    #[test]
    fn spec_errors() {
        assert!(parse_spec("columns: a").is_err());
        assert!(parse_spec("HTR1\ncolumns: a\nids: x\nfoo: 1").is_err());
        assert!(parse_spec("HTR1\ncolumns: a\nids: x\ncanary: zz").is_err());
        assert!(parse_spec("HTR1\ncolumns: a\nids: x\ntotal_column: b").is_err());
        assert!(parse_spec("HTR1\ncolumns: a\nids: x\ncontrol_total: 1.00").is_err());
        assert!(!check_text("nope", GOOD).pass());
    }

    #[test]
    fn money_and_dates() {
        assert_eq!(parse_cents("1234.50"), Some(123450));
        assert_eq!(parse_cents("-3.10"), Some(-310));
        assert_eq!(parse_cents("3.1"), None);
        assert_eq!(parse_cents("3"), None);
        assert_eq!(parse_cents("1e3.00"), None);
        assert_eq!(fmt_cents(-310), "-3.10");
        assert_eq!(fmt_cents(5), "0.05");
        assert!(valid_date("2024-02-29"));
        assert!(!valid_date("2023-02-29"));
        assert!(!valid_date("2023-13-01"));
        assert!(!valid_date("23-01-01"));
    }

    #[test]
    fn spec_hash_is_sha256_of_text() {
        assert_eq!(
            spec_hash("abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
}
