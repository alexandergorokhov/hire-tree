//! Rule-based checker. A job pins this account as its `checker`; at each
//! delivery the job calls `check` with the deliverable, and this contract
//! runs `ht_core::rules` on it against the job's spec. Score 10 if every rule
//! passes, 0 if not. No AI, no owner, no state but the specs: anyone can
//! re-run the same rules with `explain` (a view call) or offline with the
//! local demo, and get the same answer.
//!
//! A spec is stored under `sha256(spec text)`, which is the job's
//! `spec_hash`, so a job's rules are fixed before the work starts and cannot
//! be swapped. Anyone can `register` a spec (the caller pays its storage).

use ht_core::rules;
use near_sdk::serde_json::{self, json};
use near_sdk::store::LookupMap;
use near_sdk::{env, near, require, AccountId, NearToken, PanicOnDefault, Promise};

#[near(contract_state)]
#[derive(PanicOnDefault)]
pub struct RulesChecker {
    specs: LookupMap<String, String>,
    checks: u64,
}

fn report_json(r: &rules::Report) -> serde_json::Value {
    json!({
        "pass": r.pass(),
        "score": r.score(),
        "rules": r.results.iter().map(|x| json!({
            "rule": x.rule, "pass": x.pass, "detail": x.detail,
        })).collect::<Vec<_>>(),
    })
}

#[near]
impl RulesChecker {
    #[init]
    pub fn new() -> Self {
        Self {
            specs: LookupMap::new(b"s"),
            checks: 0,
        }
    }

    /// Store a spec under its sha256. Returns the spec hash (the job's
    /// `spec_hash`). Attach enough NEAR for its storage; the rest is refunded.
    /// Registering the same text twice is a no-op that refunds everything.
    #[payable]
    pub fn register(&mut self, spec: String) -> String {
        if let Err(e) = rules::parse_spec(&spec) {
            env::panic_str(&format!("bad spec: {e}"));
        }
        let hash = rules::spec_hash(&spec);
        let deposit = env::attached_deposit();
        if self.specs.contains_key(&hash) {
            if !deposit.is_zero() {
                Promise::new(env::predecessor_account_id())
                    .transfer(deposit)
                    .detach();
            }
            return hash;
        }
        let before = env::storage_usage();
        self.specs.insert(hash.clone(), spec);
        self.specs.flush();
        let used = env::storage_usage().saturating_sub(before);
        let cost = env::storage_byte_cost().saturating_mul(used as u128);
        require!(
            deposit >= cost,
            format!(
                "attach at least {} yoctoNEAR for storage",
                cost.as_yoctonear()
            )
        );
        let refund = deposit.saturating_sub(cost);
        if refund > NearToken::from_yoctonear(0) {
            Promise::new(env::predecessor_account_id())
                .transfer(refund)
                .detach();
        }
        env::log_str(&format!("rules-checker: spec {hash} registered"));
        hash
    }

    pub fn get_spec(&self, spec_hash: String) -> Option<String> {
        self.specs.get(&spec_hash).cloned()
    }

    /// The interface the job contract calls on its pinned checker. Every
    /// panel gets the same answer: the rules do not depend on the seed.
    #[allow(clippy::too_many_arguments, unused_variables)]
    pub fn check(
        &mut self,
        job: AccountId,
        spec_hash: String,
        deliverable_hash: String,
        seq: u32,
        seed: String,
        panel: u8,
        deliverable: Option<String>,
    ) -> u8 {
        let spec = self
            .specs
            .get(&spec_hash)
            .cloned()
            .unwrap_or_else(|| env::panic_str("unknown spec_hash: register the spec first"));
        let text = deliverable.unwrap_or_default();
        require!(
            hex::encode(env::sha256_array(text.as_bytes())) == deliverable_hash,
            "deliverable does not match deliverable_hash"
        );
        let report = rules::check_text(&spec, &text);
        self.checks += 1;
        env::log_str(&format!(
            "EVENT_JSON:{}",
            json!({
                "standard": "hiretree-rules", "version": "1", "event": "rules_checked",
                "data": { "job": job, "seq": seq, "panel": panel, "report": report_json(&report) },
            })
        ));
        report.score()
    }

    /// Re-run the rules on any text against a stored spec, with each rule's
    /// reason. Free (view).
    pub fn explain(&self, spec_hash: String, deliverable: String) -> serde_json::Value {
        match self.specs.get(&spec_hash) {
            Some(spec) => report_json(&rules::check_text(spec, &deliverable)),
            None => json!({ "error": "unknown spec_hash" }),
        }
    }

    pub fn checks(&self) -> u64 {
        self.checks
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use near_sdk::test_utils::{accounts, get_logs, VMContextBuilder};
    use near_sdk::testing_env;

    fn spec() -> String {
        let c = hex::encode(rules::canary_hash(&[
            "INV-2",
            "2026-11-04",
            "Blue Freight",
            "250.50",
        ]));
        format!(
            "HTR1\ncolumns: invoice_id,date,vendor,total\nids: INV-1,INV-2\n\
             total_column: total\ncontrol_total: 350.50\ncanary: {c}\n"
        )
    }
    const GOOD: &str = "invoice_id,date,vendor,total\n\
        INV-1,2026-11-03,Acme Paper,100.00\nINV-2,2026-11-04,Blue Freight,250.50\n";
    const BAD: &str = "invoice_id,date,vendor,total\n\
        INV-1,2026-11-03,Acme Paper,100.00\nINV-2,2026-11-04,Blue Freight,250.00\n";

    fn ctx(deposit: NearToken) {
        testing_env!(VMContextBuilder::new()
            .predecessor_account_id(accounts(0))
            .attached_deposit(deposit)
            .build());
    }

    fn h(s: &str) -> String {
        hex::encode(env::sha256_array(s.as_bytes()))
    }

    #[test]
    fn register_check_explain() {
        ctx(NearToken::from_millinear(100));
        let mut c = RulesChecker::new();
        let sh = c.register(spec());
        assert_eq!(sh, rules::spec_hash(&spec()));
        assert_eq!(c.get_spec(sh.clone()), Some(spec()));
        let call = |c: &mut RulesChecker, d: &str, p| {
            c.check(
                accounts(1),
                sh.clone(),
                h(d),
                1,
                "00".into(),
                p,
                Some(d.into()),
            )
        };
        assert_eq!(call(&mut c, GOOD, 0), 10);
        assert!(get_logs().iter().any(|l| l.contains("rules_checked")));
        assert_eq!(call(&mut c, BAD, 0), 0);
        assert_eq!(call(&mut c, BAD, 2), 0);
        assert_eq!(c.checks(), 3);
        let e = c.explain(sh, BAD.into());
        assert_eq!(e["pass"], false);
        assert_eq!(e["rules"][4]["rule"], "canaries");
        assert_eq!(e["rules"][4]["pass"], false);
    }

    #[test]
    #[should_panic(expected = "attach at least")]
    fn storage_must_be_paid() {
        ctx(NearToken::from_yoctonear(0));
        RulesChecker::new().register(spec());
    }

    #[test]
    #[should_panic(expected = "bad spec")]
    fn bad_spec_refused() {
        ctx(NearToken::from_millinear(100));
        RulesChecker::new().register("columns: a".into());
    }

    #[test]
    #[should_panic(expected = "unknown spec_hash")]
    fn unknown_spec_refused() {
        ctx(NearToken::from_millinear(100));
        let mut c = RulesChecker::new();
        c.check(
            accounts(1),
            "ab".into(),
            h(GOOD),
            1,
            "0".into(),
            0,
            Some(GOOD.into()),
        );
    }

    #[test]
    #[should_panic(expected = "does not match")]
    fn hash_must_match() {
        ctx(NearToken::from_millinear(100));
        let mut c = RulesChecker::new();
        let sh = c.register(spec());
        c.check(accounts(1), sh, h(BAD), 1, "0".into(), 0, Some(GOOD.into()));
    }
}
