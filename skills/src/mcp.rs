//! The Skill Bank as an MCP server (JSON-RPC 2.0, one message per line on
//! stdio), so Claude, ChatGPT apps or any MCP client can call the skills as
//! checked data.

use crate::bank::Bank;
use crate::cite::{check, Answer};
use crate::engine::{brief, Profile};
use serde_json::{json, Value};

pub const PROTOCOL: &str = "2024-11-05";

pub const INSTRUCTIONS: &str = "Skill Bank: domain skills written and signed by licensed professionals. Answer only from what these tools return. Call `intake` for the questions, `brief` with the person's answers, and quote each point's source. If you write your own answer, run `check_answer` and show it only if it passes. Never present a draft skill as professional advice; show its notice.";

pub fn tools() -> Vec<Value> {
    let skill = json!({ "type": "string", "description": "Skill pack id from list_skills" });
    let profile = json!({ "type": "object", "description": "Intake answers: question key -> one of its options", "additionalProperties": { "type": "string" } });
    vec![
        json!({ "name": "list_skills", "description": "Skills in the bank: id, country, title, scope, whether a licensed author signed it.",
                "inputSchema": { "type": "object", "properties": {} } }),
        json!({ "name": "intake", "description": "The questions a skill asks before it can brief someone, with the allowed answers.",
                "inputSchema": { "type": "object", "properties": { "skill": skill }, "required": ["skill"] } }),
        json!({ "name": "brief", "description": "A cited brief for one person: every point that applies, each with its official source and the source's own words; what only a licensed professional may do; and which questions would unlock more.",
                "inputSchema": { "type": "object", "properties": { "skill": skill, "profile": profile }, "required": ["skill", "profile"] } }),
        json!({ "name": "check_answer", "description": "Check an answer you wrote: it passes only if every citation names a rule that applies to this profile, is not stale, and quotes that rule's source word for word.",
                "inputSchema": { "type": "object", "properties": { "skill": skill, "profile": profile,
                    "answer": { "type": "object", "properties": { "text": { "type": "string" },
                        "citations": { "type": "array", "items": { "type": "object", "properties": { "rule": { "type": "string" }, "quote": { "type": "string" } }, "required": ["rule", "quote"] } } },
                        "required": ["text", "citations"] } }, "required": ["skill", "profile", "answer"] } }),
        json!({ "name": "check_job", "description": "Run an answer as a verified job: the job's checklist (citations found in sources, every hand-off that applies shown, the pack passes its worked cases), each item's result, and the outcome: pass (paid), fail (not paid, on the record) or unclear (goes to dispute).",
                "inputSchema": { "type": "object", "properties": { "skill": skill, "profile": profile,
                    "answer": { "type": "object", "description": "text, citations [{rule, quote}], and handoffs: the hand-off ids shown to the person" } },
                    "required": ["skill", "profile", "answer"] } }),
        json!({ "name": "book_consult", "description": "The skill author's own booking link and consult price, when they published one.",
                "inputSchema": { "type": "object", "properties": { "skill": skill }, "required": ["skill"] } }),
    ]
}

fn profile_of(a: &Value) -> Result<Profile, String> {
    match a.get("profile") {
        None => Ok(Profile::new()),
        Some(v) => serde_json::from_value(v.clone())
            .map_err(|_| "profile must map each question key to one option string".to_string()),
    }
}

pub fn call(bank: &Bank, name: &str, a: &Value, today: &str) -> Result<Value, String> {
    let pack = || {
        let id = a["skill"].as_str().ok_or("skill is required")?;
        bank.get(id)
            .ok_or(format!("no skill {id}; call list_skills"))
    };
    match name {
        "list_skills" => Ok(json!(bank
            .packs
            .iter()
            .map(|p| json!({
                "id": p.id, "version": p.version, "country": p.country, "title": p.title,
                "scope": p.scope, "signed": p.status == crate::pack::Status::Signed,
            }))
            .collect::<Vec<_>>())),
        "intake" => Ok(json!(pack()?.intake)),
        "brief" => Ok(json!(brief(pack()?, &profile_of(a)?, today))),
        "check_answer" => {
            let ans: Answer =
                serde_json::from_value(a["answer"].clone()).map_err(|e| format!("answer: {e}"))?;
            Ok(json!(check(pack()?, &profile_of(a)?, &ans, today)))
        }
        "check_job" => {
            let p = pack()?;
            let ans: Answer =
                serde_json::from_value(a["answer"].clone()).map_err(|e| format!("answer: {e}"))?;
            let spec = crate::job::skill_answer_job(p);
            let results = crate::job::check_skill_answer(p, &profile_of(a)?, &ans, today);
            Ok(
                json!({ "track": spec.track(), "outcome": crate::job::outcome(&spec, &results), "spec": spec,
                       "results": results.iter().map(|(id, r)| json!({ "item": id, "check": r })).collect::<Vec<_>>() }),
            )
        }
        "book_consult" => {
            let p = pack()?;
            match &p.offer.calendar {
                Some(link) => Ok(json!({ "calendar": link, "consult_usd_cents": p.offer.consult_usd_cents,
                                         "author": p.author.name, "licence": p.author.licence })),
                None => Err(format!("not built yet: skill {} has no booking link until its author connects a calendar", p.id)),
            }
        }
        _ => Err(format!("unknown tool {name}")),
    }
}

/// Answer one JSON-RPC message (None for notifications).
pub fn handle(bank: &Bank, msg: &Value, today: &str) -> Option<Value> {
    let id = msg.get("id")?.clone();
    let ok = |result: Value| Some(json!({ "jsonrpc": "2.0", "id": id, "result": result }));
    match msg["method"].as_str().unwrap_or_default() {
        "initialize" => ok(json!({
            "protocolVersion": PROTOCOL,
            "capabilities": { "tools": {} },
            "serverInfo": { "name": "skill-bank", "version": env!("CARGO_PKG_VERSION") },
            "instructions": INSTRUCTIONS,
        })),
        "ping" => ok(json!({})),
        "tools/list" => ok(json!({ "tools": tools() })),
        "tools/call" => {
            let name = msg["params"]["name"].as_str().unwrap_or_default();
            let args = msg["params"].get("arguments").cloned().unwrap_or(json!({}));
            let (text, err) = match call(bank, name, &args, today) {
                Ok(v) => (v.to_string(), false),
                Err(e) => (e, true),
            };
            ok(json!({ "content": [{ "type": "text", "text": text }], "isError": err }))
        }
        m => Some(
            json!({ "jsonrpc": "2.0", "id": id, "error": { "code": -32601, "message": format!("unknown method {m}") } }),
        ),
    }
}
