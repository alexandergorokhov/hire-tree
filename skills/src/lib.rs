//! Skill Bank: domain skills that licensed professionals author and sign.
//!
//! - [`pack`]: the skill pack format and its validator.
//! - [`engine`]: the cited brief, built only from loaded, fresh rules, and
//!   the worked-case benchmark.
//! - [`cite`]: the citation check for answers written by any model.
//! - [`job`]: the job spec: which track a job is on (verified or
//!   subscription), its checklist, and the skill-answer job.
//! - [`bank`]: loading a folder of packs.
//! - [`mcp`]: the tools as an MCP server.
//!
//! What is public here is the format and the checks anyone can rerun.

pub mod bank;
pub mod cite;
pub mod engine;
pub mod job;
pub mod mcp;
pub mod pack;

/// Today's date (UTC) as ISO `YYYY-MM-DD`, or `SKILLBANK_TODAY` when set
/// (tests and reproducible runs).
pub fn today() -> String {
    if let Ok(d) = std::env::var("SKILLBANK_TODAY") {
        return d;
    }
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    civil(secs / 86_400)
}

/// Days since 1970-01-01 to an ISO date (Howard Hinnant's civil_from_days).
pub fn civil(days: u64) -> String {
    let z = days as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

#[cfg(test)]
mod tests {
    #[test]
    fn civil_dates() {
        assert_eq!(super::civil(0), "1970-01-01");
        assert_eq!(super::civil(20_420), "2025-11-28");
        assert_eq!(super::civil(19_782), "2024-02-29");
    }
}
