//! What each file of the Nexus needs, with versions, from version 3 of its API. Its author writes it file by file; the
//! list of the page, which `deps` reads without a key, is about the whole mod. Part of this API is marked
//! experimental: when it doesn't answer, the page's list is what there is.

use crate::deps::{Missing, is_loader};
use crate::{nexus, records};
use anyhow::{Result, bail};
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap};
use std::sync::Mutex;

/// A file that is installed: the id of its mod in the list, the mod's number and its own.
#[derive(Debug, Clone, PartialEq)]
pub struct Have {
    pub id: String,
    pub mod_id: u64,
    pub file_id: u64,
}

/// One of the files that would do for something that is needed.
#[derive(Debug, Clone, PartialEq)]
struct Row {
    /// The file that needs it, and which of its needs.
    source: u64,
    need: String,
    mod_id: u64,
    file: u64,
    there: bool,
}

/// The numbers of the site: the game's in the high half, the mod's or the file's in the low one.
const LOW: u64 = 0xFFFF_FFFF;

fn number(v: &Value) -> Option<u64> {
    v.as_u64().or_else(|| v.as_str()?.parse().ok())
}

/// The game's number, asked once.
fn game_number(domain: &str, mod_id: u64) -> Result<u64> {
    static KNOWN: Mutex<BTreeMap<String, u64>> = Mutex::new(BTreeMap::new());
    if let Some(n) = KNOWN.lock().unwrap_or_else(|e| e.into_inner()).get(domain) {
        return Ok(*n);
    }
    let v = nexus::ask("query($ids: [CompositeDomainWithIdInput!]!) { legacyModsByDomain(ids: $ids) { nodes { gameId } } }", json!({"ids": [{"gameDomain": domain, "modId": mod_id}]}))?;
    let Some(n) = number(&v["legacyModsByDomain"]["nodes"][0]["gameId"]) else { bail!("Nexus: no such mod") };
    KNOWN.lock().unwrap_or_else(|e| e.into_inner()).insert(domain.into(), n);
    Ok(n)
}

fn rows(answer: &Value) -> Vec<Row> {
    let one = |c: &Value| {
        Some(Row {
            source: number(&c["source_version_id"])? & LOW,
            need: c["definition_id"].as_str().map(String::from).or_else(|| Some(c["definition_id"].as_u64()?.to_string()))?,
            mod_id: number(&c["mod_id"])?,
            file: number(&c["version_id"])? & LOW,
            there: c["mod_status"] == "published",
        })
    };
    answer["data"]["candidates"].as_array().into_iter().flatten().filter_map(one).collect()
}

fn ask(files: &[u64], key: &str) -> Result<Vec<Row>> {
    // The window asks after every change: the same files need the same.
    static LAST: Mutex<Option<(Vec<u64>, Vec<Row>)>> = Mutex::new(None);
    if let Some((of, rows)) = &*LAST.lock().unwrap_or_else(|e| e.into_inner())
        && of == files
    {
        return Ok(rows.clone());
    }
    const PAGE: usize = 5000;
    let ids: Vec<String> = files.iter().map(u64::to_string).collect();
    let mut all = Vec::new();
    for page in 1..=10 {
        let v = nexus::v3("/mod-file-versions/dependencies/ranges/materialized/batch", key, &json!({"version_ids": ids, "page": page, "page_size": PAGE}))?;
        let n = v["data"]["candidates"].as_array().map_or(0, Vec::len);
        all.extend(rows(&v));
        if n < PAGE {
            break;
        }
    }
    *LAST.lock().unwrap_or_else(|e| e.into_inner()) = Some((files.to_vec(), all.clone()));
    Ok(all)
}

/// What is needed and isn't there: the id in the list → the mod's number, and whether it is only the version.
fn missing_of(have: &[Have], rows: &[Row]) -> BTreeMap<String, Vec<(u64, bool)>> {
    let mut needs: BTreeMap<(u64, &str), Vec<&Row>> = BTreeMap::new();
    for r in rows {
        needs.entry((r.source, &r.need)).or_default().push(r);
    }
    let mut out: BTreeMap<String, Vec<(u64, bool)>> = BTreeMap::new();
    for ((source, _), any) in needs {
        let Some(of) = have.iter().find(|h| h.file_id == source) else { continue };
        // Without the number of its file, the mod itself has to do.
        let does = |r: &Row| have.iter().any(|h| h.mod_id == r.mod_id & LOW && (h.file_id == r.file || h.file_id == 0));
        if any.iter().any(|r| does(r)) {
            continue;
        }
        let other = any.iter().find(|r| have.iter().any(|h| h.mod_id == r.mod_id & LOW));
        // One that can't be downloaded any more is of no help.
        let Some(r) = other.or_else(|| any.iter().find(|r| r.there)).or(any.first()) else { continue };
        let list = out.entry(of.id.clone()).or_default();
        if !list.iter().any(|(m, _)| *m == r.mod_id) {
            list.push((r.mod_id, other.is_some()));
        }
    }
    out
}

/// What isn't there, by the id in the list, and the files that say that they need something.
type Found = (HashMap<String, Vec<Missing>>, Vec<u64>);

/// What these files need and isn't there, and which of them say that they need something.
pub fn missing(domain: &str, have: &[Have], key: &str) -> Result<Found> {
    let Some(first) = have.iter().find(|h| h.file_id != 0) else { return Ok(Default::default()) };
    let game = game_number(domain, first.mod_id)? << 32;
    let mut files: Vec<u64> = have.iter().filter(|h| h.file_id != 0).map(|h| game | h.file_id).collect();
    files.sort_unstable();
    files.dedup();
    let rows = ask(&files, key)?;
    let mut said: Vec<u64> = rows.iter().map(|r| r.source).collect();
    said.dedup();
    let found = missing_of(have, &rows);
    let mut ids: Vec<String> = found.values().flatten().map(|(m, _)| m.to_string()).collect();
    ids.sort();
    ids.dedup();
    let mut names: HashMap<u64, String> = HashMap::new();
    for some in ids.chunks(2000) {
        let v = nexus::v3("/mods/batch", key, &json!({"mod_ids": some}))?;
        names.extend(v["data"]["mods"].as_array().into_iter().flatten().filter_map(|m| Some((number(&m["id"])?, m["name"].as_str()?.trim().to_string()))));
    }
    let named = |(m, version): (u64, bool)| {
        let name = names.get(&m).cloned().unwrap_or_else(|| format!("#{}", m & LOW));
        // The loader comes in another way, and what is of another game isn't for the app to get.
        if is_loader(&name) || m & !LOW != game {
            return None;
        }
        Some(Missing { unique_id: String::new(), name: if version { tr!("{name} (another version)", "{name} (outra versão)") } else { name }, nexus_id: Some(m & LOW) })
    };
    let all = found.into_iter().map(|(id, list)| (id, list.into_iter().filter_map(named).collect::<Vec<_>>())).filter(|(_, l)| !l.is_empty()).collect();
    Ok((all, said))
}

/// The files of the Nexus in the list of a game.
pub fn installed(g: &crate::games::Game) -> Vec<Have> {
    let mut out: Vec<Have> = Vec::new();
    for m in crate::mods::list(g) {
        if let Some((_, mod_id)) = m.nexus_key.filter(|(d, _)| nexus::is(d)) {
            out.push(Have { id: m.id, mod_id, file_id: m.nexus.map_or(0, |n: records::NexusSource| n.file_id) });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_right_version_has_to_be_there() {
        let g = 1704u64 << 32;
        let row = |source: u64, need: &str, mod_id: u64, file: u64, status: &str| json!({"source_version_id": (g | source).to_string(), "definition_id": need, "mod_file_id": "1", "version_id": (g | file).to_string(), "position": "1", "category": "main", "mod_status": status, "mod_id": (g | mod_id).to_string()});
        // File 10 needs mod 2 (file 21 or 22) and either mod 3 or mod 4; file 11 needs mod 5, which is gone from the site.
        let answer = json!({"data": {"candidates": [row(10, "a", 2, 21, "published"), row(10, "a", 2, 22, "published"), row(10, "b", 3, 31, "removed"), row(10, "b", 4, 41, "published"), row(11, "c", 5, 51, "hidden")]}});
        let rows = rows(&answer);
        assert_eq!(rows.len(), 5);
        let have = |list: &[(&str, u64, u64)]| list.iter().map(|(id, mod_id, file_id)| Have { id: id.to_string(), mod_id: *mod_id, file_id: *file_id }).collect::<Vec<_>>();
        let of = |list: &[(&str, u64, u64)]| missing_of(&have(list), &rows).into_iter().map(|(id, l)| (id, l.into_iter().map(|(m, v)| (m & LOW, v)).collect::<Vec<_>>())).collect::<Vec<_>>();
        assert_eq!(of(&[("A", 1, 10)]), [("A".to_string(), vec![(2, false), (4, false)])]);
        assert_eq!(of(&[("A", 1, 10), ("B", 2, 20), ("C", 3, 31)]), [("A".to_string(), vec![(2, true)])]);
        // One whose file isn't known does.
        assert!(of(&[("A", 1, 10), ("B", 2, 0), ("C", 4, 41)]).is_empty());
        assert_eq!(of(&[("Z", 9, 11)]), [("Z".to_string(), vec![(5, false)])]);
    }
}
