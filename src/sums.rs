//! What each installed file was: its size and SHA-256, in a file apart from the records
//! (`~/.local/share/linmods/<appid>.sums.json`), to find on request the ones that something changed since.

use crate::deploy::{DISABLED, exists};
use crate::games::Game;
use crate::install::{is_setting, walk};
use crate::records::{self, Record, Records, is_safe, is_shared_dir};
use anyhow::Result;
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

/// By the name of the mod's record, then by the place of the file in the game's folder.
type Sums = BTreeMap<String, BTreeMap<String, (u64, String)>>;

fn file(appid: u32) -> PathBuf {
    records::data_dir().join(format!("{appid}.sums.json"))
}

fn load(appid: u32) -> Sums {
    fs::read_to_string(file(appid)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

fn save(appid: u32, sums: &Sums) -> Result<()> {
    let tmp = file(appid).with_extension("tmp");
    fs::write(&tmp, serde_json::to_vec(sums)?)?;
    Ok(fs::rename(tmp, file(appid))?)
}

fn sum(p: &Path) -> Result<(u64, String)> {
    Ok((p.metadata()?.len(), crate::fetch::sha256(p)?))
}

/// Notes what a mod has just put in the game: where each file came from, and where it is. Holding the game's lock.
/// `anew`: what was known of the mod is of another version.
pub fn note<'a>(appid: u32, recs: &Records, name: &str, files: impl Iterator<Item = (&'a Path, String)>, anew: bool) -> Result<()> {
    let mut all = load(appid);
    let there: HashSet<&String> = recs.mods.iter().map(|r| &r.name).collect();
    all.retain(|n, _| there.contains(n));
    let of = all.entry(name.to_string()).or_default();
    if anew {
        of.clear();
    }
    for (from, to) in files.filter(|(_, to)| !Path::new(to).extension().is_some_and(is_setting)) {
        of.insert(to, sum(from)?);
    }
    save(appid, &all)
}

/// The app itself changed this file, or did it for the user.
pub fn refresh(g: &Game, rel: &str) -> Result<()> {
    let mut all = load(g.steam.appid);
    let new = sum(&g.dir().join(rel))?;
    let recs = records::load(g.steam.appid);
    let Some(name) = recs.owner(rel).map(|i| &recs.mods[i].name) else { return Ok(()) };
    let Some(old) = all.get_mut(name).and_then(|l| l.iter_mut().find(|(f, _)| f.eq_ignore_ascii_case(rel))) else { return Ok(()) };
    *old.1 = new;
    save(g.steam.appid, &all)
}

/// Where a file of a mod is now: in use, off, or kept while another one is in its place.
fn now(dir: &Path, r: &Record, f: &str) -> Option<PathBuf> {
    let kept = r.replaced.get(f).or(r.hidden.get(f)).cloned();
    let off = r.off.as_ref().map(|o| format!("{o}/{f}"));
    [kept, off, Some(f.to_string()), Some(format!("{DISABLED}/{f}"))].into_iter().flatten().filter(|p| is_safe(p)).map(|p| dir.join(p)).find(|p| exists(p))
}

/// Files of each mod (by its place in the records) that aren't what was installed, and how many mods the app knows
/// nothing about, from before it kept this. Reads everything: not for the thread of the window.
pub fn changed(g: &Game) -> (Vec<(usize, Vec<String>)>, usize) {
    let (recs, sums) = (records::load(g.steam.appid), load(g.steam.appid));
    let (mut out, mut unknown) = (Vec::new(), 0);
    for (i, r) in recs.mods.iter().enumerate() {
        let Some(known) = sums.get(&r.name) else {
            unknown += 1;
            continue;
        };
        let own = |f: &str| !is_shared_dir(f) && r.files.iter().any(|x| x == f || records::is_inside(f, x));
        let differs = |f: &str, size: u64, hash: &str| now(g.dir(), r, f).is_some_and(|p| p.metadata().is_ok_and(|m| m.len() != size) || crate::fetch::sha256(&p).is_ok_and(|h| h != *hash));
        let list: Vec<String> = known.iter().filter(|(f, (size, hash))| own(f) && differs(f, *size, hash)).map(|(f, _)| f.clone()).collect();
        if !list.is_empty() {
            out.push((i, list));
        }
    }
    (out, unknown)
}

/// The files that a plan puts in the game, folders one by one.
pub fn each<'a>(units: &'a [(PathBuf, PathBuf)], files: &'a [(PathBuf, PathBuf)]) -> Vec<(PathBuf, String)> {
    let text = |p: &Path| p.to_string_lossy().replace('\\', "/");
    let mut out: Vec<(PathBuf, String)> = files.iter().map(|(from, to)| (from.clone(), text(to))).collect();
    for (from, to) in units {
        let mut all = Vec::new();
        walk(from, &mut all);
        out.extend(all.into_iter().filter_map(|f| Some((f.clone(), text(&to.join(f.strip_prefix(from).ok()?))))));
    }
    out
}
