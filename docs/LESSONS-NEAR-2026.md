# NEAR Hackathon 2026: why Hire Tree did not place, and what changed

Hire Tree was a finalist in AI Agents (1 of 5) and placed out of the 3 prizes.
Winners: 1 Kavren, 2 Arras, 3 Pursestrings (posted by Illia on X, 2026-12-04).
No judge feedback was published; the reasons below come from comparing the
winners' READMEs with ours.

| # | Why we lost | What winners did | What this repo does now |
|---|---|---|---|
| 1 | No quick demo: every check needed a local build (`make judge` ~3 min, `make start` ~7 min, swarm replay ~20 min) | A page a judge can open and check in 5 minutes | `cargo run --release -p hire-tree-demo`: one command, any OS, no NEAR node, page opens by itself |
| 2 | The core check was an AI score, and our own README showed it fooled 7 of 7 times before rubric 2 | Deterministic rules plus hidden canary rows anyone can re-run | `core/src/rules.rs` + `contracts/rules-checker`: 5 fixed rules, hidden spot-check rows stored as hashes; the AI judge stays only for work rules cannot check |
| 3 | Headline result was a simulation with fake fUSD on testnet | Mainnet with real USDC, a real customer, or an outside agent using it | Not fixed yet: needs a real user or mainnet, which the repo rules forbid for now |
| 4 | Too many ideas at once (trees, bids, bonds, pools, early pay, Intents, sybil, wash, rubric 2) | One concrete job up front | README and demo lead with one job: 12 invoices to a CSV |
| 5 | No demo video link in the README | A 1:30 to 2 min video at the top | Not done yet: record the local demo page |

Lessons to keep:
- Escrow for agent work and AI spending guardrails are the two most crowded
  patterns (4 of 5 AI Agents finalists paid only for checked work). Say the one
  difference in the first sentence: here, the sub-hiring tree, and spot-check
  hashes that pass down the tree without revealing the answers.
- Our README auto-score put Hire Tree #291 of 2,029, yet it was shortlisted:
  README scores do not predict judges.
- Real use beats simulation. Lead with one concrete job, not a feature list.

Full retro: `contests/near-hackathon/design/retro.md` in contest-mission-control.
