//! OpenMW reads Morrowind's own folder, where the app puts the mods, but keeps the lists of what it loads in its
//! `openmw.cfg`: one `content=` line for each plugin, and one `fallback-archive=` for each .bsa. This keeps the lines
//! of the app's mods there, when the file points at this Morrowind.

use crate::games::Game;
use crate::plugins::Kind;
use crate::records;
use anyhow::{Context, Result};
use std::fs;
use std::path::{Path, PathBuf};

const PLUGIN: &str = "content";
const ARCHIVE: &str = "fallback-archive";

/// The file of the version installed by the system, and of the one from Flathub.
fn configs() -> [PathBuf; 2] {
    let home = crate::steam::home();
    [home.join(".config/openmw/openmw.cfg"), home.join(".var/app/org.openmw.OpenMW/config/openmw/openmw.cfg")]
}

/// `key=value` of a line.
fn of(line: &str) -> Option<(&str, &str)> {
    let (k, v) = line.split_once('=')?;
    let k = k.trim();
    (!k.starts_with('#')).then(|| (k, v.trim()))
}

/// A folder as the file writes it: in quotes, with `&` before a quote or another `&`.
fn folder(v: &str) -> String {
    let Some(inner) = v.strip_prefix('"') else { return v.into() };
    let mut out = String::new();
    let mut chars = inner.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => break,
            '&' => out.extend(chars.next()),
            c => out.push(c),
        }
    }
    out
}

/// The files that read this game's folder.
fn here(g: &Game) -> Vec<(PathBuf, String)> {
    let Ok(data) = g.mods_dir().canonicalize() else { return Vec::new() };
    let reads = |text: &str| text.lines().filter_map(of).any(|(k, v)| k == "data" && Path::new(&folder(v)).canonicalize().is_ok_and(|p| p == data));
    configs().into_iter().filter_map(|c| Some((fs::read_to_string(&c).ok()?, c))).filter(|(t, _)| reads(t)).map(|(t, c)| (c, t)).collect()
}

/// The line of a file of a mod, if OpenMW wants one.
fn line(g: &Game, file: &str) -> Option<String> {
    let p = Path::new(file);
    let name = p.file_name()?.to_str()?;
    if !p.parent()?.to_string_lossy().eq_ignore_ascii_case(g.mods_rel()) {
        return None;
    }
    let key = match name.rsplit_once('.')?.1.to_lowercase().as_str() {
        "esp" | "esm" | "omwaddon" | "omwscripts" => PLUGIN,
        "bsa" => ARCHIVE,
        _ => return None,
    };
    Some(format!("{key}={name}"))
}

/// Adds and takes out the lines of the mods, when these change. The order that the user gave them, and the ones turned
/// off in OpenMW's launcher, stay. The caller holds the game's lock.
pub fn sync(g: &Game) -> Result<()> {
    if crate::plugins::kind(g) != Some(Kind::Morrowind) {
        return Ok(());
    }
    let files = here(g);
    let mut recs = records::load(g.steam.appid);
    if files.is_empty() {
        return Ok(());
    }
    let mut mine: Vec<String> = Vec::new();
    for l in recs.mods.iter().filter(|r| r.off.is_none()).flat_map(|r| &r.files).filter_map(|f| line(g, f)) {
        if !mine.iter().any(|m| m.eq_ignore_ascii_case(&l)) {
            mine.push(l);
        }
    }
    if mine == recs.listed {
        return Ok(());
    }
    for (at, old) in files {
        let new = with(&old, &recs.listed, &mine);
        if new != old {
            let tmp = at.with_extension("cfg.linmods");
            fs::write(&tmp, new).with_context(|| at.display().to_string())?;
            fs::rename(&tmp, &at)?;
        }
    }
    recs.listed = mine;
    records::save(g.steam.appid, &recs)
}

fn with(old: &str, before: &[String], mine: &[String]) -> String {
    let has = |list: &[String], l: &str| of(l).is_some_and(|(k, v)| list.iter().any(|m| m.eq_ignore_ascii_case(&format!("{k}={v}"))));
    let mut lines: Vec<String> = old.lines().filter(|l| !has(before, l) || has(mine, l)).map(String::from).collect();
    let mut new: Vec<&String> = mine.iter().filter(|m| !before.contains(m) && !has(&lines, m)).collect();
    // The masters go before what may need them.
    new.sort_by_key(|l| !l.to_lowercase().ends_with(".esm"));
    for l in new {
        let key = of(l).map_or("", |(k, _)| k);
        let at = lines.iter().rposition(|x| of(x).is_some_and(|(k, _)| k == key)).map_or(lines.len(), |i| i + 1);
        lines.insert(at, l.clone());
    }
    lines.join("\n") + "\n"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_the_order_of_the_user() {
        let list = |l: &[&str]| l.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let old = "# content=x.esp\nfallback-archive=Morrowind.bsa\ncontent=Morrowind.esm\ncontent=b.esp\ncontent=own.esp\ncontent=a.esp\ndata=\"/x\"\n";
        let was = list(&["content=a.esp", "content=b.esp", "content=off.esp"]);
        let new = with(old, &was, &list(&["content=a.esp", "content=off.esp", "content=n.esp", "content=n.esm", "fallback-archive=n.bsa"]));
        assert_eq!(new, "# content=x.esp\nfallback-archive=Morrowind.bsa\nfallback-archive=n.bsa\ncontent=Morrowind.esm\ncontent=own.esp\ncontent=a.esp\ncontent=n.esm\ncontent=n.esp\ndata=\"/x\"\n");
        assert_eq!(folder("\"/a &&b/&\"c\" # no"), "/a &b/\"c");
    }
}
