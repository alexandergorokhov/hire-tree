//! A bank is a folder of `*.json` skill packs.

use crate::pack::{Pack, Problem};
use std::path::Path;

pub struct Bank {
    pub packs: Vec<Pack>,
}

impl Bank {
    /// Load every pack in `dir`. Fails on the first pack with a problem that
    /// is more than stale rules, naming the file.
    pub fn load(dir: &Path, today: &str) -> Result<Bank, String> {
        let mut files: Vec<_> = std::fs::read_dir(dir)
            .map_err(|e| format!("{}: {e}", dir.display()))?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.extension().is_some_and(|x| x == "json"))
            .collect();
        files.sort();
        let mut packs = Vec::new();
        for f in files {
            let text = std::fs::read_to_string(&f).map_err(|e| format!("{}: {e}", f.display()))?;
            let pack = Pack::from_json(&text).map_err(|e| format!("{}: {e}", f.display()))?;
            let bad: Vec<Problem> = pack.fatal(today);
            if !bad.is_empty() {
                let lines: Vec<String> = bad
                    .iter()
                    .map(|p| format!("  {}: {}", p.at, p.what))
                    .collect();
                return Err(format!("{}:\n{}", f.display(), lines.join("\n")));
            }
            if packs.iter().any(|p: &Pack| p.id == pack.id) {
                return Err(format!(
                    "{}: pack id {} is used twice",
                    f.display(),
                    pack.id
                ));
            }
            packs.push(pack);
        }
        Ok(Bank { packs })
    }

    pub fn get(&self, id: &str) -> Option<&Pack> {
        self.packs.iter().find(|p| p.id == id)
    }
}
