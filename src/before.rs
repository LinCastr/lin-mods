//! What can be known about a file of the Nexus before it is downloaded: the files of other mods that it would replace, and
//! the DLC that its page asks for. The site answers both without a key.

use crate::deploy::{Names, exists};
use crate::games::Game;
use crate::install::{self, Conflict};
use crate::records::NexusSource;
use anyhow::{Context, Result, anyhow};
use std::path::Path;
use std::sync::Mutex;
use std::time::Duration;

/// What there is to say about a file.
#[derive(Debug, Default, Clone)]
pub struct Found {
    /// (file in the game folder, name of the mod that owns it)
    pub taken: Vec<(String, String)>,
    pub dlc: Vec<String>,
}

impl Found {
    pub fn is_empty(&self) -> bool {
        self.taken.is_empty() && self.dlc.is_empty()
    }

    pub fn about_dlc(&self) -> Option<String> {
        (!self.dlc.is_empty()).then(|| tr!("Its page asks for DLC that isn't installed here: {}.", "A página dele pede DLC que não está instalado aqui: {}.", self.dlc.join(", ")))
    }
}

/// Somebody is waiting for the download to start: no answer in this time is no answer.
fn ask(query: String) -> Result<serde_json::Value> {
    let agent = ureq::AgentBuilder::new().user_agent(concat!("linmods/", env!("CARGO_PKG_VERSION"))).timeout(Duration::from_secs(10)).build();
    let v: serde_json::Value = crate::nexus::named(agent.post(&crate::nexus::graphql())).send_json(serde_json::json!({"query": query})).map_err(|e| anyhow!(e.to_string())).context("Nexus")?.into_json()?;
    match v["errors"][0]["message"].as_str() {
        Some(e) => Err(anyhow!("Nexus: {e}")),
        None => Ok(v),
    }
}

/// Asks the internet.
pub fn look(game: &Game, name: &str, s: &NexusSource) -> Result<Found> {
    // It becomes part of the question.
    if !s.domain.chars().all(|c| c.is_ascii_alphanumeric()) {
        return Ok(Found::default());
    }
    let page = ask(format!(
        "{{ legacyModsByDomain(ids: [{{gameDomain: \"{}\", modId: {}}}]) {{ nodes {{ gameId modRequirements {{ dlcRequirements {{ gameExpansion {{ name }} notes }} }} }} }} }}",
        s.domain, s.mod_id
    ))?;
    let node = &page["data"]["legacyModsByDomain"]["nodes"][0];
    let dlc = missing_dlc(game, node);
    let taken = match node["gameId"].as_u64().filter(|_| install::can_foresee(game)) {
        Some(id) => install::would_replace(game, name, s, &inside(id, s.file_id)?)?,
        None => Vec::new(),
    };
    Ok(Found { taken, dlc })
}

/// The names of the files in the archive; none when there are too many to ask for.
fn inside(game_id: u64, file_id: u64) -> Result<Vec<String>> {
    // The Nexus counts three for each one, and refuses questions over 10,000.
    const PAGE: usize = 3000;
    const MOST: u64 = 20_000;
    let mut all = Vec::new();
    loop {
        let v = ask(format!(
            "{{ modFileContents(filter: {{fileId: [{{value: {file_id}, op: EQUALS}}], gameId: [{{value: {game_id}, op: EQUALS}}]}}, count: {PAGE}, offset: {}) {{ totalCount nodes {{ filePath }} }} }}",
            all.len()
        ))?;
        let found = &v["data"]["modFileContents"];
        let total = found["totalCount"].as_u64().unwrap_or(0);
        if total > MOST {
            return Ok(Vec::new());
        }
        let before = all.len();
        all.extend(found["nodes"].as_array().into_iter().flatten().filter_map(|n| Some(n["filePath"].as_str()?.to_string())));
        if all.len() == before || all.len() as u64 >= total {
            return Ok(all);
        }
    }
}

/// Only the ones whose files the app knows (`GameDef::dlc`): no guesses about the others.
fn missing_dlc(game: &Game, node: &serde_json::Value) -> Vec<String> {
    let Some(def) = game.def else { return Vec::new() };
    let mut names = Names::new(game.dir());
    let mut there = |p: &String| exists(&game.dir().join(names.fit(Path::new(p))));
    let mut out = Vec::new();
    for d in node["modRequirements"]["dlcRequirements"].as_array().into_iter().flatten() {
        let name = d["gameExpansion"]["name"].as_str().unwrap_or("").trim();
        let Some((name, has)) = def.dlc.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)) else { continue };
        if !crate::deps::is_optional(d["notes"].as_str().unwrap_or("")) && !out.contains(name) && !has.iter().any(&mut there) {
            out.push(name.clone());
        }
    }
    out
}

/// The files that may replace the ones of these mods: it was asked before the download.
static AGREED: Mutex<Vec<(NexusSource, Vec<String>)>> = Mutex::new(Vec::new());

pub fn agree(s: &NexusSource, owners: Vec<String>) {
    let mut all = AGREED.lock().unwrap_or_else(|e| e.into_inner());
    all.retain(|(a, _)| !same(a, s));
    all.push((s.clone(), owners));
}

/// Was it already said that this file replaces the ones of these mods? A mod that wasn't named then is a new question.
pub fn agreed(s: &NexusSource, c: &Conflict) -> bool {
    let all = AGREED.lock().unwrap_or_else(|e| e.into_inner());
    all.iter().any(|(a, owners)| same(a, s) && c.files.iter().all(|(_, o)| owners.contains(o)))
}

fn same(a: &NexusSource, b: &NexusSource) -> bool {
    a.file_id == b.file_id && a.mod_id == b.mod_id && a.domain.eq_ignore_ascii_case(&b.domain)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_answer_is_for_the_mods_that_were_named() {
        let s = |file_id| NexusSource { domain: "skyrim".into(), mod_id: 1, file_id, version: None };
        let c = |owners: &[&str]| Conflict { files: owners.iter().map(|o| ("a.dds".to_string(), o.to_string())).collect() };
        agree(&s(900), vec!["A".into(), "B".into()]);
        assert!(agreed(&s(900), &c(&["A"])) && agreed(&s(900), &c(&["A", "B"])));
        assert!(!agreed(&s(900), &c(&["A", "C"])) && !agreed(&s(901), &c(&["A"])));
    }
}
