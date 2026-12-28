//! RE Engine games read a .pak only as the next "patch" of their own: re_chunk_000.pak.patch_NNN.pak,
//! with no number missing. The .pak files of mods wait in a folder of the app, and links with the
//! right names point at them. Every change of the mods makes the links again. Loose files, which only REFramework
//! reads, go in one more .pak while it isn't there.
//!
//! Helldivers 2 does the same with data/<bundle>.patch_N, from 0 for each bundle, and wants
//! .gpu_resources and .stream beside each: empty ones will do.

use crate::fomod::{self, Folder};
use crate::games::Game;
use crate::records::{self, is_safe};
use anyhow::{Context, Result, bail};
use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

pub const PAKS: &str = ".linmods-paks";

pub fn applies(g: &Game) -> bool {
    g.def.is_some_and(|d| d.patches || d.bundles) && g.loader == crate::games::Loader::Files
}

/// What REFramework is, to these games.
const FRAMEWORK: &str = "dinput8.dll";
const LOOSE: &str = "natives/";
/// The loose files of all the mods, and what they were when it was made.
const PACKED: &str = "linmods-natives.pak";
const MADE_OF: &str = "linmods-natives.txt";

/// Without REFramework the games of the RE Engine don't see loose files: the app gives them in a .pak. Not to the ones
/// that need it for a .pak too.
pub fn packs(g: &Game) -> bool {
    applies(g) && g.def.is_some_and(|d| d.patches && !d.needs.iter().any(|n| n.mods.starts_with(PAKS))) && !crate::deploy::exists(&g.dir().join(FRAMEWORK))
}

/// Makes the .pak of the loose files again when they change, or takes it out. Its place, when there is one.
fn pack<'a>(g: &Game, files: impl Iterator<Item = &'a String>) -> Result<Option<String>> {
    let dir = g.dir().join(PAKS);
    let (pak, made) = (dir.join(PACKED), dir.join(MADE_OF));
    let mut loose: Vec<(String, PathBuf)> = Vec::new();
    if packs(g) {
        for f in files.filter(|f| f.get(..LOOSE.len()).is_some_and(|s| s.eq_ignore_ascii_case(LOOSE))) {
            if !loose.iter().any(|(n, _)| n.eq_ignore_ascii_case(f)) {
                loose.push((f.clone(), g.dir().join(f)));
            }
        }
    }
    if loose.is_empty() {
        if pak.exists() || made.exists() {
            closed(g)?;
            for f in [&pak, &made] {
                if f.exists() {
                    fs::remove_file(f)?;
                }
            }
            // Only when nothing else is there.
            let _ = fs::remove_dir(&dir);
        }
        return Ok(None);
    }
    loose.sort();
    let line = |(n, p): &(String, PathBuf)| {
        let m = fs::metadata(p)?;
        let when = m.modified()?.duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos();
        Ok(format!("{n}\t{}\t{when}\n", m.len()))
    };
    let now = loose.iter().map(line).collect::<Result<String>>()?;
    if !pak.is_file() || fs::read_to_string(&made).ok().as_ref() != Some(&now) {
        closed(g)?;
        fs::create_dir_all(&dir)?;
        let tmp = dir.join(format!("{PACKED}.part"));
        crate::repak::write(&tmp, &loose).inspect_err(|_| {
            let _ = fs::remove_file(&tmp);
        })?;
        fs::rename(&tmp, &pak)?;
        fs::write(&made, now)?;
    }
    Ok(Some(format!("{PAKS}/{PACKED}")))
}

fn closed(g: &Game) -> Result<()> {
    if crate::proton::running(&g.steam) {
        bail!("{}", tr!("close {} first", "feche {} antes", g.steam.name));
    }
    Ok(())
}

fn number(name: &str) -> Option<u32> {
    name.to_lowercase().strip_prefix("re_chunk_000.pak.patch_")?.strip_suffix(".pak")?.parse().ok()
}

/// Where Helldivers 2 has its bundles.
const DATA: &str = "data";
const PARTS: [&str; 3] = ["", ".gpu_resources", ".stream"];

/// "9ba626afa44a3aa3.patch_0.stream": the bundle, the number and what comes after.
pub fn bundle(name: &str) -> Option<(String, u32, &'static str)> {
    let name = name.to_lowercase();
    let (id, rest) = name.split_once(".patch_")?;
    let digits = rest.len() - rest.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    let part = PARTS.into_iter().find(|p| *p == &rest[digits..])?;
    (id.len() == 16 && id.chars().all(|c| c.is_ascii_hexdigit())).then_some((id.into(), rest[..digits].parse().ok()?, part))
}

/// The options that the author of a mod for Helldivers 2 wrote in its manifest.json.
pub fn manifest(root: &Path, stem: &str) -> Option<fomod::Module> {
    let mut dirs = vec![root.to_path_buf()];
    let inner: Vec<PathBuf> = fs::read_dir(root).ok()?.flatten().map(|e| e.path()).collect();
    if let [one] = &inner[..] {
        dirs.push(one.clone());
    }
    let (dir, m) = dirs.into_iter().find_map(|d| {
        let text = fomod::decode(&fs::read(d.join("manifest.json")).ok()?);
        Some((d, serde_json::from_str::<serde_json::Value>(text.trim_start_matches('\u{feff}')).ok()?))
    })?;
    let base = dir.strip_prefix(root).ok()?.to_path_buf();
    // Only what is directly in each folder: another option may have the ones inside.
    let files = |folder: &str| -> Vec<(String, String)> {
        let folder = folder.replace('\\', "/");
        let rel = base.join(folder.trim_matches('/'));
        if !folder.is_empty() && !is_safe(&rel.to_string_lossy()) {
            return Vec::new();
        }
        let there = fs::read_dir(root.join(&rel)).into_iter().flatten().flatten().filter(|e| e.path().is_file()).map(|e| e.file_name().to_string_lossy().to_string());
        let mut names: Vec<String> = there.filter(|n| bundle(n).is_some()).collect();
        names.sort();
        names.into_iter().map(|n| rel.join(n).to_string_lossy().to_string()).map(|f| (f.clone(), format!("{PAKS}/{stem}/{f}"))).collect()
    };
    let text = |v: &serde_json::Value| v.as_str().unwrap_or_default().to_string();
    let folder = |v: &serde_json::Value| Folder {
        name: text(&v["Name"]),
        description: text(&v["Description"]),
        image: v["Image"].as_str().map(|i| base.join(i.replace('\\', "/")).to_string_lossy().to_string()).filter(|i| is_safe(i)),
        items: v["Include"].as_array().into_iter().flatten().filter_map(|i| i.as_str()).flat_map(files).collect(),
    };
    let options = m["Options"].as_array().filter(|o| !o.is_empty())?;
    // The first managers had only a list of folders to choose one from.
    if options.iter().all(|o| o.is_string()) {
        let list = options.iter().map(|o| (text(o), files(o.as_str().unwrap_or_default()))).collect();
        return Some(fomod::versions(stem, Vec::new(), vec![(String::new(), list)]));
    }
    let list = options.iter().map(|o| (folder(o), o["SubOptions"].as_array().into_iter().flatten().map(folder).collect())).collect();
    Some(fomod::options(stem, list))
}

/// The links there are, by name, and the last patch that is the game's.
fn now(dir: &Path) -> (Vec<(String, PathBuf)>, u32) {
    let (mut links, mut last) = (Vec::new(), 0);
    for e in fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        let Some(n) = number(&name) else { continue };
        match fs::read_link(e.path()) {
            Ok(to) if to.starts_with(PAKS) => links.push((name, to)),
            _ => last = last.max(n),
        }
    }
    links.sort();
    (links, last)
}

/// Links the .pak files of the mods that are on, the last of the app's list last: it wins. The
/// caller holds the game's lock.
pub fn sync(g: &Game) -> Result<()> {
    let recs = records::load(g.steam.appid);
    let on = recs.mods.iter().filter(|r| r.off.is_none());
    let files = on.flat_map(|r| r.files.iter().filter(|f| !r.replaced.contains_key(*f) && !r.hidden.contains_key(*f)));
    let there: Vec<&String> = files.filter(|f| is_safe(f) && g.dir().join(f).is_file()).collect();
    let files = there.iter().copied().filter(|f| Path::new(f).starts_with(PAKS));
    if g.def.is_some_and(|d| d.bundles) {
        return bundles(g, files);
    }
    // Loose files win over any .pak with REFramework, and so does theirs.
    let loose = pack(g, there.iter().copied())?;
    let paks = files.filter(|f| f.to_lowercase().ends_with(".pak")).chain(loose.iter());
    let (old, last) = now(g.dir());
    let new: Vec<(String, PathBuf)> = paks.enumerate().map(|(i, f)| (format!("re_chunk_000.pak.patch_{:03}.pak", last as usize + 1 + i), PathBuf::from(f))).collect();
    relink(g, g.dir(), old, new)
}

/// The game reads the patches of a bundle until a number is missing, and the last one wins.
fn bundles<'a>(g: &Game, files: impl Iterator<Item = &'a String>) -> Result<()> {
    let dir = g.dir().join(crate::deploy::Names::new(g.dir()).fit(Path::new(DATA)));
    let up = Path::new("..").join(PAKS);
    let (mut old, mut next) = (Vec::new(), BTreeMap::<String, u32>::new());
    for e in fs::read_dir(&dir).into_iter().flatten().flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        let Some((id, n, _)) = bundle(&name) else { continue };
        match fs::read_link(e.path()) {
            Ok(to) if to.starts_with(&up) => old.push((name, to)),
            // Not of the app: the numbers of the mods come after.
            _ => {
                let next = next.entry(id).or_default();
                *next = (*next).max(n + 1);
            }
        }
    }
    old.sort();
    // The three files of a patch are together only by name: in the order of the mods, whatever the order of the files.
    let mut patches: Vec<(_, [Option<&String>; 3])> = Vec::new();
    for f in files {
        let (at, name) = f.rsplit_once('/').unwrap_or(("", f));
        let Some((id, n, part)) = bundle(name) else { continue };
        let key = (at.to_string(), id, n);
        let i = patches.iter().position(|(k, _)| *k == key).unwrap_or_else(|| {
            patches.push((key, [None; 3]));
            patches.len() - 1
        });
        patches[i].1[PARTS.iter().position(|p| *p == part).unwrap_or(0)] = Some(f);
    }
    let empty = Path::new(PAKS).join("empty");
    let mut new = Vec::new();
    for ((_, id, _), parts) in patches {
        let next = next.entry(id.clone()).or_default();
        for (part, f) in PARTS.iter().zip(parts) {
            new.push((format!("{id}.patch_{next}{part}"), Path::new("..").join(f.map_or(empty.clone(), PathBuf::from))));
        }
        *next += 1;
    }
    new.sort();
    if new.iter().any(|(_, to)| to.ends_with(&empty)) && !g.dir().join(&empty).is_file() {
        fs::write(g.dir().join(&empty), "")?;
    }
    let unused = !new.iter().any(|(_, to)| to.ends_with(&empty));
    relink(g, &dir, old, new)?;
    if unused {
        let _ = fs::remove_file(g.dir().join(&empty));
    }
    Ok(())
}

fn relink(g: &Game, dir: &Path, old: Vec<(String, PathBuf)>, new: Vec<(String, PathBuf)>) -> Result<()> {
    if old == new {
        return Ok(());
    }
    closed(g)?;
    for (name, _) in old {
        fs::remove_file(dir.join(name))?;
    }
    for (name, to) in new {
        symlink(to, dir.join(&name)).with_context(|| name)?;
    }
    Ok(())
}
