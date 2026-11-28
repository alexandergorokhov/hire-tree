//! skillbank check <dir>...   validate packs and run their worked cases
//! skillbank mcp <dir>        serve the packs in <dir> over MCP on stdio
//! skillbank brief <dir> <skill> key=value...   print one brief as JSON

use ht_skills::bank::Bank;
use ht_skills::engine::{bench, brief, Profile};
use std::io::{BufRead, Write};
use std::path::Path;
use std::process::exit;

fn die(e: impl std::fmt::Display) -> ! {
    eprintln!("{e}");
    exit(1)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let today = ht_skills::today();
    match args.first().map(String::as_str) {
        Some("check") if args.len() > 1 => {
            let mut failed = 0;
            for dir in &args[1..] {
                let bank = Bank::load(Path::new(dir), &today).unwrap_or_else(|e| die(format!("FAIL {e}")));
                for p in &bank.packs {
                    let stale = p.stale(&today);
                    let res = bench(p, &today);
                    let passed = res.iter().filter(|r| r.pass).count();
                    for r in res.iter().filter(|r| !r.pass) {
                        eprintln!("FAIL {} case {}: missing {:?}, wrongly included {:?}", p.id, r.case, r.missing, r.wrongly_included);
                    }
                    if !stale.is_empty() {
                        eprintln!("warn {}: stale rules withheld until re-checked: {:?}", p.id, stale);
                    }
                    failed += res.len() - passed;
                    println!(
                        "{} {} v{} ({:?}): {} rules, {}/{} cases pass",
                        if passed == res.len() { "ok  " } else { "FAIL" },
                        p.id, p.version, p.status, p.rules.len(), passed, res.len()
                    );
                }
            }
            if failed > 0 {
                exit(1)
            }
        }
        Some("mcp") if args.len() == 2 => {
            let bank = Bank::load(Path::new(&args[1]), &today).unwrap_or_else(|e| die(e));
            let mut out = std::io::stdout();
            for line in std::io::stdin().lock().lines() {
                let Ok(line) = line else { break };
                let reply = match serde_json::from_str(&line) {
                    Ok(m) => ht_skills::mcp::handle(&bank, &m, &today),
                    Err(e) => Some(serde_json::json!({ "jsonrpc": "2.0", "id": null, "error": { "code": -32700, "message": e.to_string() } })),
                };
                if let Some(r) = reply {
                    let _ = writeln!(out, "{r}");
                    let _ = out.flush();
                }
            }
        }
        Some("brief") if args.len() >= 3 => {
            let bank = Bank::load(Path::new(&args[1]), &today).unwrap_or_else(|e| die(e));
            let pack = bank.get(&args[2]).unwrap_or_else(|| die(format!("no skill {}", args[2])));
            let mut p = Profile::new();
            for kv in &args[3..] {
                let (k, v) = kv.split_once('=').unwrap_or_else(|| die(format!("{kv}: expected key=value")));
                p.insert(k.into(), v.into());
            }
            println!("{}", serde_json::to_string_pretty(&brief(pack, &p, &today)).unwrap_or_default());
        }
        _ => die("usage: skillbank check <dir>... | skillbank mcp <dir> | skillbank brief <dir> <skill> key=value..."),
    }
}
