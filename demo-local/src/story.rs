//! The one job the demo runs: 12 supplier invoices to a CSV, split into a
//! tree of three parts, each part checked by `ht_core::rules`.
//!
//! The money rules mirror the job contract: a part is paid only when its
//! check passes; an unpaid part's money goes back to whoever hired it; the
//! lead earns its fee pro rata to the parts that passed; the client gets the
//! rest back. Amounts are fUSD in cents (fake money).

use ht_core::rules::{self, Report};
use serde_json::{json, Value};

pub struct Invoice {
    pub id: &'static str,
    pub date: &'static str,
    pub vendor: &'static str,
    /// Cents.
    pub total: i64,
    /// What the worker actually reads: each supplier writes it differently.
    pub source: &'static str,
}

pub const INVOICES: [Invoice; 12] = [
    Invoice { id: "INV-2041", date: "2026-11-02", vendor: "Northwind Paper", total: 124000,
        source: "NORTHWIND PAPER\nInvoice no. INV-2041 | Issued 2 Nov 2026\n40 reams A4 @ 31.00\nTOTAL DUE: $1,240.00" },
    Invoice { id: "INV-2042", date: "2026-11-03", vendor: "Harbor Freight Lines", total: 38650,
        source: "Harbor Freight Lines - bill INV-2042\nDate: 11/03/2026\nPallet delivery x2, fuel surcharge\nAmount: 386.50 USD" },
    Invoice { id: "INV-2043", date: "2026-11-05", vendor: "Copper Kettle Supply", total: 91275,
        source: "Copper Kettle Supply\nINVOICE INV-2043, 5th November 2026\nSubtotal 845.14 + tax 67.61\nPlease pay 912.75" },
    Invoice { id: "INV-2044", date: "2026-11-06", vendor: "Bright Grid Energy", total: 52018,
        source: "Bright Grid Energy | Account 88-1021\nStatement for October, ref INV-2044, dated 2026-11-06\nUsage 3,912 kWh\nBalance owing $520.18" },
    Invoice { id: "INV-2045", date: "2026-11-09", vendor: "Atlas Cleaning Co", total: 27000,
        source: "Atlas Cleaning Co\nInv # INV-2045   Nov 9, 2026\nWeekly cleaning (4 visits) 270.00\nTotal 270.00" },
    Invoice { id: "INV-2046", date: "2026-11-10", vendor: "Summit Flour Mills", total: 213440,
        source: "SUMMIT FLOUR MILLS\nInvoice INV-2046 (10.11.2026)\n32 sacks bread flour, 25 kg\nGrand total ........ 2,134.40" },
    Invoice { id: "INV-2047", date: "2026-11-12", vendor: "Pacific Dairy Co-op", total: 68420,
        source: "Pacific Dairy Co-op\nINV-2047 / 12-Nov-2026\nButter 40 kg, cream 60 L\nDue: $684.20" },
    Invoice { id: "INV-2048", date: "2026-11-13", vendor: "Keystone Packaging", total: 45900,
        source: "Keystone Packaging\nInvoice INV-2048\nIssue date: November 13, 2026\n3,000 pastry boxes\nInvoice total: 459.00" },
    Invoice { id: "INV-2049", date: "2026-11-16", vendor: "Redline Repairs", total: 31500,
        source: "Redline Repairs - oven service\nRef INV-2049, 16/11/2026\nLabour 3h, thermostat part\nTOTAL 315.00" },
    Invoice { id: "INV-2050", date: "2026-11-18", vendor: "Greenleaf Produce", total: 17385,
        source: "Greenleaf Produce\nINVOICE INV-2050 - 18 Nov 2026\nApples 30 kg, lemons 12 kg\nAmount due 173.85" },
    Invoice { id: "INV-2051", date: "2026-11-20", vendor: "Union Sugar Traders", total: 96360,
        source: "UNION SUGAR TRADERS\nNo. INV-2051   Date 2026/11/20\nCaster sugar 1,100 kg\nPay this amount: $963.60" },
    Invoice { id: "INV-2052", date: "2026-11-23", vendor: "Metro Waste Services", total: 14200,
        source: "Metro Waste Services\nService invoice INV-2052 (23 Nov 2026)\nCommercial bin, 4 pickups\nTotal: 142.00" },
];

pub const COLUMNS: &str = "invoice_id,date,vendor,total";

/// A worker's behaviour in the demo.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Behavior {
    /// Reads every invoice and writes the right row.
    Honest,
    /// Fluent filler: right ids, dates and vendors, totals made up but
    /// nudged so they still add up to the control total. Looks right.
    Cheat,
    /// Skips the last two invoices and drops the cents.
    Lazy,
}

impl Behavior {
    pub fn parse(s: &str) -> Behavior {
        match s {
            "cheat" => Behavior::Cheat,
            "lazy" => Behavior::Lazy,
            _ => Behavior::Honest,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Behavior::Honest => "honest",
            Behavior::Cheat => "cheat",
            Behavior::Lazy => "lazy",
        }
    }
}

/// One node of the job tree.
pub struct Part {
    pub key: &'static str,
    pub title: &'static str,
    pub hirer: &'static str,
    pub worker: &'static str,
    /// Indexes into INVOICES.
    pub rows: std::ops::Range<usize>,
    /// Canary rows (indexes): answers the hirer already knows.
    pub canaries: &'static [usize],
    /// Cents.
    pub price: i64,
}

/// Client budget: 12.00 fUSD = 10.00 for the parts + 2.00 lead fee cap.
pub const BUDGET: i64 = 1200;
pub const FEE_CAP: i64 = 200;

pub const PARTS: [Part; 3] = [
    Part {
        key: "A",
        title: "Part A: invoices 2041-2046",
        hirer: "lead",
        worker: "parser-a",
        rows: 0..6,
        canaries: &[2],
        price: 500,
    },
    Part {
        key: "B",
        title: "Part B: invoices 2047-2052",
        hirer: "lead",
        worker: "parser-b",
        rows: 6..12,
        canaries: &[7, 10],
        price: 500,
    },
    // Sub-part: parser-b hires a helper for half its rows out of its own pay,
    // and passes the client's canary hash for INV-2051 down without knowing
    // the answer.
    Part {
        key: "B1",
        title: "Sub-part B1: invoices 2050-2052",
        hirer: "parser-b",
        worker: "helper",
        rows: 9..12,
        canaries: &[10],
        price: 200,
    },
];

pub fn part(key: &str) -> Option<&'static Part> {
    PARTS.iter().find(|p| p.key.eq_ignore_ascii_case(key))
}

fn row(i: &Invoice, total: i64) -> String {
    format!(
        "{},{},{},{}",
        i.id,
        i.date,
        i.vendor,
        rules::fmt_cents(total)
    )
}

/// The spec text for a part: its `sha256` is the job's `spec_hash`.
pub fn spec_text(p: &Part) -> String {
    let inv = &INVOICES[p.rows.clone()];
    let ids: Vec<&str> = inv.iter().map(|i| i.id).collect();
    let control: i64 = inv.iter().map(|i| i.total).sum();
    let mut s = format!(
        "HTR1\ncolumns: {COLUMNS}\nids: {}\ntotal_column: total\ncontrol_total: {}\n",
        ids.join(","),
        rules::fmt_cents(control)
    );
    for &c in p.canaries {
        let i = &INVOICES[c];
        let total = rules::fmt_cents(i.total);
        let h = rules::canary_hash(&[i.id, i.date, i.vendor, &total]);
        s.push_str(&format!("canary: {}\n", hex::encode(h)));
    }
    s
}

/// The CSV a worker with this behaviour delivers for these rows.
pub fn deliver(rows: std::ops::Range<usize>, b: Behavior) -> String {
    let inv = &INVOICES[rows];
    let mut out = vec![COLUMNS.to_string()];
    match b {
        Behavior::Honest => out.extend(inv.iter().map(|i| row(i, i.total))),
        Behavior::Cheat => {
            // Guessed totals: every row off, the sum unchanged.
            let n = inv.len() as i64;
            for (k, i) in inv.iter().enumerate() {
                let k = k as i64;
                let shift = if k == n - 1 { -(n - 1) * 1700 } else { 1700 };
                out.push(row(i, i.total + shift));
            }
        }
        Behavior::Lazy => {
            let keep = inv.len().saturating_sub(2);
            out.extend(
                inv[..keep]
                    .iter()
                    .map(|i| format!("{},{},{},{}", i.id, i.date, i.vendor, i.total / 100)),
            );
        }
    }
    out.join("\n") + "\n"
}

pub fn report_json(r: &Report) -> Value {
    json!({
        "pass": r.pass(),
        "score": r.score(),
        "rules": r.results.iter().map(|x| json!({
            "rule": x.rule, "pass": x.pass, "detail": x.detail,
        })).collect::<Vec<_>>(),
    })
}

/// Check a delivery for a part (the same call the rules-checker contract makes).
pub fn check(p: &Part, csv: &str) -> Report {
    rules::check_text(&spec_text(p), csv)
}

/// Run the whole job with these behaviours and return every step.
pub fn run(a: Behavior, b: Behavior, h: Behavior) -> Value {
    let pa = &PARTS[0];
    let pb = &PARTS[1];
    let pb1 = &PARTS[2];

    // Part A.
    let csv_a = deliver(pa.rows.clone(), a);
    let rep_a = check(pa, &csv_a);

    // Sub-part B1: the helper's three rows.
    let csv_b1 = deliver(pb1.rows.clone(), h);
    let rep_b1 = check(pb1, &csv_b1);

    // Part B: parser-b's own three rows, plus the helper's rows if they
    // passed; otherwise parser-b does those three itself.
    let own = deliver(6..9, b);
    let helper_rows = if rep_b1.pass() {
        csv_b1.clone()
    } else {
        deliver(9..12, b)
    };
    let body = |s: &str| -> Vec<String> { s.lines().skip(1).map(str::to_string).collect() };
    let mut lines = vec![COLUMNS.to_string()];
    lines.extend(body(&own));
    lines.extend(body(&helper_rows));
    let csv_b = lines.join("\n") + "\n";
    let rep_b = check(pb, &csv_b);

    // Money (cents of fUSD).
    let a_paid = if rep_a.pass() { pa.price } else { 0 };
    let b_paid = if rep_b.pass() { pb.price } else { 0 };
    let h_paid = if rep_b1.pass() { pb1.price } else { 0 };
    // parser-b pays the helper out of its own part; if part B fails,
    // parser-b gets nothing but has already paid a helper that passed.
    let parser_b_net = b_paid - h_paid;
    let passed_value = a_paid + b_paid;
    let lead_fee = FEE_CAP * passed_value / (pa.price + pb.price);
    let client_back = BUDGET - a_paid - b_paid - lead_fee;

    let part_json = |p: &Part, csv: &str, r: &Report, who: &str, behavior: Behavior| {
        json!({
            "key": p.key, "title": p.title, "hirer": p.hirer, "worker": who,
            "behavior": behavior.name(), "price": p.price,
            "spec": spec_text(p), "spec_hash": rules::spec_hash(&spec_text(p)),
            "delivery": csv, "report": report_json(r),
        })
    };
    json!({
        "job": "Turn 12 supplier invoices into one CSV row each (invoice_id, date, vendor, total) for the bookkeeping agent",
        "budget": BUDGET, "fee_cap": FEE_CAP,
        "invoices": INVOICES.iter().map(|i| json!({"id": i.id, "source": i.source})).collect::<Vec<_>>(),
        "parts": [
            part_json(pa, &csv_a, &rep_a, pa.worker, a),
            part_json(pb1, &csv_b1, &rep_b1, pb1.worker, h),
            part_json(pb, &csv_b, &rep_b, pb.worker, b),
        ],
        "helper_redone_by_parser_b": !rep_b1.pass(),
        "money": {
            "parser-a": a_paid,
            "parser-b": parser_b_net,
            "helper": h_paid,
            "lead": lead_fee,
            "client_back": client_back,
            "total": a_paid + parser_b_net + h_paid + lead_fee + client_back,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use Behavior::*;

    #[test]
    fn honest_tree_pays_everyone() {
        let s = run(Honest, Honest, Honest);
        for p in s["parts"].as_array().unwrap() {
            assert_eq!(p["report"]["pass"], true, "{p}");
        }
        assert_eq!(s["money"]["parser-a"], 500);
        assert_eq!(s["money"]["parser-b"], 300);
        assert_eq!(s["money"]["helper"], 200);
        assert_eq!(s["money"]["lead"], 200);
        assert_eq!(s["money"]["client_back"], 0);
    }

    #[test]
    fn money_always_adds_up_to_the_budget() {
        for a in [Honest, Cheat, Lazy] {
            for b in [Honest, Cheat, Lazy] {
                for h in [Honest, Cheat, Lazy] {
                    let s = run(a, b, h);
                    assert_eq!(s["money"]["total"], BUDGET, "{a:?} {b:?} {h:?}");
                }
            }
        }
    }

    #[test]
    fn cheat_adds_up_but_canary_catches_it() {
        let r = check(&PARTS[0], &deliver(0..6, Cheat));
        let by = |n: &str| r.results.iter().find(|x| x.rule == n).unwrap().pass;
        assert!(by("format") && by("coverage") && by("values") && by("control_total"));
        assert!(!by("canaries"));
    }

    #[test]
    fn lazy_fails_coverage() {
        let r = check(&PARTS[0], &deliver(0..6, Lazy));
        assert!(!r.pass());
        assert!(
            !r.results
                .iter()
                .find(|x| x.rule == "coverage")
                .unwrap()
                .pass
        );
    }

    #[test]
    fn helper_cheat_is_not_paid_and_parser_b_redoes_rows() {
        let s = run(Honest, Honest, Cheat);
        assert_eq!(s["helper_redone_by_parser_b"], true);
        assert_eq!(s["money"]["helper"], 0);
        assert_eq!(s["money"]["parser-b"], 500);
        assert_eq!(s["parts"][2]["report"]["pass"], true);
    }

    #[test]
    fn failed_part_goes_back_to_client() {
        let s = run(Lazy, Honest, Honest);
        assert_eq!(s["money"]["parser-a"], 0);
        assert_eq!(s["money"]["lead"], 100);
        assert_eq!(s["money"]["client_back"], 600);
    }
}
