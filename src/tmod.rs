//! tModLoader (Terraria): which mods are on. It keeps their names in `Mods/enabled.json`, in the player's folder, and
//! finds the mods there and in what Steam keeps from the Workshop.

use crate::deploy::USER;
use crate::games::{Game, Loader};
use crate::records;
use anyhow::{Context, Result, bail};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::{BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

const LIST: &str = "enabled.json";

pub fn applies(g: &Game) -> bool {
    g.loader == Loader::Files && g.def.is_some_and(|d| d.tmod)
}

fn folder(g: &Game) -> Option<PathBuf> {
    g.user_dir().filter(|_| applies(g)).map(|d| d.join("Mods"))
}

/// What a .tmod says about itself.
#[derive(Debug, Default, PartialEq)]
struct Info {
    name: String,
    /// The mods that it doesn't work without.
    needs: Vec<String>,
}

fn number(r: &mut impl Read) -> Option<u32> {
    let mut b = [0; 4];
    r.read_exact(&mut b).ok()?;
    Some(u32::from_le_bytes(b))
}

/// Text as .NET writes it: the length in groups of 7 bits, and UTF-8.
fn text(r: &mut impl Read) -> Option<String> {
    let mut len = 0u32;
    for i in 0..5 {
        let mut b = [0];
        r.read_exact(&mut b).ok()?;
        len |= u32::from(b[0] & 0x7f).checked_shl(i * 7)?;
        if b[0] < 0x80 {
            break;
        }
    }
    let mut out = Vec::new();
    r.take(u64::from(len)).read_to_end(&mut out).ok()?;
    (out.len() == len as usize).then(|| String::from_utf8_lossy(&out).into_owned())
}

/// The ones from before 0.11 are written in another way, and no tModLoader of today loads them.
fn info(at: &Path) -> Option<Info> {
    let mut r = BufReader::new(File::open(at).ok()?);
    let mut start = [0; 4];
    r.read_exact(&mut start).ok()?;
    let loader = text(&mut r).filter(|_| &start == b"TMOD")?;
    let mut parts = loader.split('.').map(|n| n.parse::<u32>().unwrap_or(0));
    if (parts.next()?, parts.next()?) < (0, 11) {
        return None;
    }
    // The sum, the signature and the size.
    r.seek_relative(20 + 256 + 4).ok()?;
    let name = text(&mut r)?;
    text(&mut r)?;
    let (mut before, mut here) = (0u64, None);
    for _ in 0..number(&mut r)? {
        let file = text(&mut r)?;
        let (size, packed) = (number(&mut r)?, number(&mut r)?);
        if file == "Info" {
            here = Some((before, size != packed, packed));
        }
        before += u64::from(packed);
    }
    let mut out = Info { name, needs: Vec::new() };
    let Some((offset, squeezed, len)) = here else { return Some(out) };
    r.seek(SeekFrom::Current(offset as i64)).ok()?;
    let raw = r.take(u64::from(len));
    out.needs = if squeezed { needs(flate2::read::DeflateDecoder::new(raw)) } else { needs(raw) };
    Some(out)
}

/// `Info`: keys, some alone, some with a text and some with a list that ends with an empty one.
fn needs(r: impl Read) -> Vec<String> {
    let mut r = BufReader::new(r.take(1 << 20));
    while let Some(key) = text(&mut r).filter(|k| !k.is_empty()) {
        match key.as_str() {
            "dllReferences" | "modReferences" | "weakReferences" | "sortAfter" | "sortBefore" => {
                let list: Vec<String> = std::iter::from_fn(|| text(&mut r).filter(|t| !t.is_empty())).collect();
                if key == "modReferences" {
                    // "Name@1.2": the oldest version that does.
                    return list.iter().map(|n| n.split('@').next().unwrap_or(n).to_string()).collect();
                }
            }
            "side" => {
                let _ = r.read_exact(&mut [0]);
            }
            k if k.starts_with('!') || ["noCompile", "includeSource", "translationMod", "hideCode", "hideResources"].contains(&k) => {}
            _ => {
                text(&mut r);
            }
        }
    }
    Vec::new()
}

fn is_tmod(p: &Path) -> bool {
    p.extension().is_some_and(|e| e == "tmod")
}

fn stem(p: &Path) -> String {
    p.file_stem().unwrap_or_default().to_string_lossy().into_owned()
}

/// The mod of an item of the Workshop. It has one for each version of tModLoader, in folders with their numbers.
fn newest(item: &Path) -> Option<PathBuf> {
    let mut files = Vec::new();
    crate::install::walk(item, &mut files);
    let version = |p: &PathBuf| {
        let dir = p.parent()?.file_name()?.to_str()?;
        let (year, month) = dir.split_once('.')?;
        Some((year.parse::<u32>().ok()?, month.parse::<u32>().ok()?))
    };
    files.into_iter().filter(|p| is_tmod(p)).max_by_key(version)
}

/// The name of an item of the Workshop in the list.
pub fn name_of(g: &Game, id: u64) -> Option<String> {
    newest(&crate::workshop::folder(g, id)?).map(|p| stem(&p))
}

/// Every mod that tModLoader can load, by its name.
fn all(g: &Game) -> BTreeMap<String, PathBuf> {
    let here = folder(g).and_then(|d| fs::read_dir(d).ok()).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| is_tmod(p));
    let from_steam = crate::workshop::ids(g).into_iter().filter_map(|id| newest(&crate::workshop::folder(g, id)?));
    here.map(|p| (info(&p).map_or_else(|| stem(&p), |i| i.name), p)).chain(from_steam.map(|p| (stem(&p), p))).collect()
}

fn read(at: &Path) -> Result<BTreeSet<String>> {
    match fs::read_to_string(at) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(BTreeSet::new()),
        t => {
            let t = t.with_context(|| at.display().to_string())?;
            let list: Option<BTreeSet<String>> = serde_json::from_str(t.trim_start_matches('\u{feff}')).with_context(|| at.display().to_string())?;
            Ok(list.unwrap_or_default())
        }
    }
}

fn write(g: &Game, at: &Path, list: &BTreeSet<String>) -> Result<()> {
    // It writes the whole list again when it closes the menu of mods.
    crate::folders::closed(g)?;
    fs::create_dir_all(at.parent().context("list")?)?;
    let tmp = at.with_extension("json.linmods");
    fs::write(&tmp, serde_json::to_string_pretty(list)?)?;
    Ok(fs::rename(&tmp, at)?)
}

/// The names that are on. None in the other games, and when the list can't be read.
pub fn enabled(g: &Game) -> Option<BTreeSet<String>> {
    read(&folder(g)?.join(LIST)).inspect_err(|e| crate::log::line(&format!("{e:#}"))).ok()
}

/// The list of a profile. The caller holds the game's lock.
pub fn set(g: &Game, list: &BTreeSet<String>) -> Result<()> {
    match folder(g).map(|d| d.join(LIST)) {
        Some(at) if read(&at)? != *list => write(g, &at, list),
        _ => Ok(()),
    }
}

/// What changed with a mod.
#[derive(Debug, Default, PartialEq)]
pub struct Changed {
    /// The ones it needs, or that need it.
    pub also: Vec<String>,
    /// What it needs and isn't on the disk.
    pub missing: Vec<String>,
}

/// Turns a mod on, with the ones it needs, or off, with the ones that need it: tModLoader refuses one without the other.
pub fn switch(g: &Game, name: &str, on: bool) -> Result<Changed> {
    let _lock = records::lock(g.steam.appid)?;
    let at = folder(g).context("tModLoader")?.join(LIST);
    let all = all(g);
    if !all.contains_key(name) {
        bail!("{}", tr!("mod not found: {id}", "mod não encontrado: {id}", id = name));
    }
    let mut list = read(&at)?;
    let old = list.clone();
    let of = |n: &String| all.get(n).and_then(|p| info(p)).map(|i| i.needs).unwrap_or_default();
    let users: BTreeMap<String, Vec<String>> = if on { BTreeMap::new() } else { list.iter().map(|n| (n.clone(), of(n))).collect() };
    let mut out = Changed::default();
    let (mut left, mut seen) = (vec![name.to_string()], BTreeSet::new());
    while let Some(n) = left.pop() {
        if !seen.insert(n.clone()) {
            continue;
        }
        if on && !all.contains_key(&n) {
            out.missing.push(n);
            continue;
        }
        let new = if on { list.insert(n.clone()) } else { list.remove(&n) };
        if new && n != name {
            out.also.push(n.clone());
        }
        match on {
            true => left.extend(of(&n)),
            false => left.extend(users.iter().filter(|(_, needs)| needs.contains(&n)).map(|(u, _)| u.clone())),
        }
    }
    if list != old {
        write(g, &at, &list)?;
    }
    Ok(out)
}

/// Brings the list in line with the mods of the app that are on. What is chosen inside the game stays. The caller holds
/// the game's lock.
pub fn sync(g: &Game) -> Result<()> {
    let Some(dir) = folder(g) else { return Ok(()) };
    let mut recs = records::load(g.steam.appid);
    let start = format!("{USER}/Mods/");
    let files = recs.mods.iter().filter(|r| r.off.is_none()).flat_map(|r| &r.files).filter_map(|f| f.strip_prefix(&start));
    let mine: BTreeSet<String> = files.map(|f| dir.join(f)).filter(|p| is_tmod(p)).map(|p| info(&p).map_or_else(|| stem(&p), |i| i.name)).collect();
    let had: BTreeSet<String> = recs.listed.iter().cloned().collect();
    if mine == had {
        return Ok(());
    }
    let at = dir.join(LIST);
    let mut list = read(&at)?;
    let old = list.clone();
    // The Workshop can have the same one.
    let others = all(g);
    list.retain(|n| !had.contains(n) || mine.contains(n) || others.contains_key(n));
    list.extend(mine.difference(&had).cloned());
    if list != old {
        write(g, &at, &list)?;
    }
    recs.listed = mine.into_iter().collect();
    records::save(g.steam.appid, &recs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_a_mod_needs() {
        let s = |t: &str| [&[t.len() as u8], t.as_bytes()].concat();
        let info = [s("dllReferences"), s("x"), s(""), s("author"), s("Ann"), s("!hideCode"), s("side"), vec![1], s("displayName.en-US"), s("A"), s("modReferences"), s("Lib@1.0.2"), s("Other"), s(""), s("")].concat();
        assert_eq!(needs(&info[..]), ["Lib", "Other"]);
        assert!(needs(&info[..20]).is_empty() && needs(&[0xff; 9][..]).is_empty());
    }
}
