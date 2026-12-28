//! Conflicts that the names of the files don't show: the same file inside the archives of two mods (.bsa and .ba2 of
//! Bethesda's games, .pak and .utoc of the Unreal Engine, .pak of the RE Engine, Baldur's Gate 3 and Kingdom Come), or
//! loose in one and in the archive of the other.

use crate::bsa;
use crate::games::Game;
use crate::mods::Contest;
use crate::plugins;
use crate::records::{self, Record};
use anyhow::{Context, Result, bail};
use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

/// More than the list of any archive: what a broken one may claim.
const LIMIT: u64 = 256 << 20;

/// Conflicts with the same reason, which says what the user can do.
#[derive(Debug, Clone, PartialEq)]
pub struct Inside {
    pub contest: Contest,
    pub why: String,
}

/// Files of a mod that the game reads: not the ones that another replaced or the user turned off.
fn in_use(r: &Record) -> impl Iterator<Item = &String> {
    r.files.iter().filter(|f| records::is_safe(f) && !r.replaced.contains_key(*f) && !r.hidden.contains_key(*f))
}

/// Reads every archive: not for the thread of the window.
pub fn contests(g: &Game) -> Vec<Inside> {
    let recs = records::load(g.steam.appid);
    let on: Vec<&Record> = recs.mods.iter().filter(|r| r.off.is_none()).collect();
    let mut found = if plugins::kind(g).is_some() {
        bethesda(g, &on)
    } else if crate::larian::applies(g) {
        in_order(g, &on, &|f, p| if f.ends_with(".pak") { crate::larian::names(p) } else { Ok(Vec::new()) })
    } else if g.def.and_then(|d| d.nexus.as_deref()).is_some_and(|n| n.starts_with("kingdomcomedeliverance")) {
        in_order(g, &on, &cryengine)
    } else if g.def.is_some_and(|d| d.patches) {
        re_engine(g, &on)
    } else {
        unreal(g, &on)
    };
    found.sort_by(|a, b| b.contest.files.len().cmp(&a.contest.files.len()).then_with(|| (&a.contest.winner, &a.contest.loser).cmp(&(&b.contest.winner, &b.contest.loser))));
    found
}

/// One place where a file is: the mod, and what makes it win over the others (the greatest).
type Copy<'a, O> = (&'a str, O);

/// For each file that several mods have, the mod whose copy counts against each of the others.
fn compare<O: Ord + Clone>(files: HashMap<String, Vec<Copy<O>>>, why: impl Fn(&O, &O) -> String) -> Vec<Inside> {
    let mut out: HashMap<(String, String, String), Vec<String>> = HashMap::new();
    for (file, mut copies) in files {
        copies.sort_by(|a, b| b.1.cmp(&a.1));
        let (winner, best) = copies[0].clone();
        let mut seen = vec![winner];
        for (name, order) in &copies[1..] {
            if !seen.contains(name) {
                seen.push(name);
                out.entry((winner.into(), name.to_string(), why(&best, order))).or_default().push(file.clone());
            }
        }
    }
    let inside = |((winner, loser, why), mut files): ((String, String, String), Vec<String>)| {
        files.sort();
        Inside { contest: Contest { winner, loser, files }, why }
    };
    out.into_iter().map(inside).collect()
}

/// Loose files win over any archive; among archives, the one of the plugin that is loaded last.
fn bethesda(g: &Game, on: &[&Record]) -> Vec<Inside> {
    let order: Vec<String> = plugins::order(g).unwrap_or_default().into_iter().filter(|(_, on)| *on).map(|(n, _)| n.to_lowercase()).collect();
    let stem = |p: &str| p.rsplit_once('.').map_or(p.to_string(), |(s, _)| s.to_string());
    // "Mod - Textures.bsa" goes with "Mod.esp". One that is named in the .ini comes before all the plugins.
    let place = |archive: &str| {
        let a = stem(archive);
        order.iter().rposition(|p| a == stem(p) || a.strip_prefix(&stem(p)).is_some_and(|r| r.starts_with(" - "))).map_or(0, |i| i + 1)
    };
    let data = format!("{}/", g.mods_rel().to_lowercase());
    let mut files: HashMap<String, Vec<Copy<usize>>> = HashMap::new();
    for r in on {
        for f in in_use(r) {
            let l = f.to_lowercase();
            let Some(name) = l.strip_prefix(&data).filter(|n| !n.contains('/') && bsa::is_archive(n)) else { continue };
            match bsa::Archive::open(&g.dir().join(f)) {
                Ok(a) => a.names().for_each(|n| files.entry(n.clone()).or_default().push((&r.name, place(name)))),
                Err(e) => crate::log::line(&format!("{f}: {e:#}")),
            }
        }
    }
    for r in on {
        for l in in_use(r).map(|f| f.to_lowercase()) {
            if let Some(copies) = l.strip_prefix(&data).and_then(|n| files.get_mut(n)) {
                copies.push((&r.name, usize::MAX));
            }
        }
    }
    files.retain(|_, c| c.len() > 1);
    compare(files, |best, _| match *best {
        usize::MAX => tr!("A loose file always wins over one in an archive.", "Um arquivo solto sempre vence um dentro de um pacote."),
        _ => tr!("They are in archives: the one whose plugin comes later in the Plugins tab wins.", "Estão em pacotes: vence o do plugin que vem depois na aba Plugins."),
    })
}

/// Said of the games that load the mods in the order of the app's list.
fn higher() -> String {
    tr!("They are in archives: the mod that is higher in the order wins.", "Estão em pacotes: vence o mod que está mais acima na ordem.")
}

/// Games that take the last copy in the order of the mods. `names`: what is in a file, which comes in lower case too.
fn in_order(g: &Game, on: &[&Record], names: &dyn Fn(&str, &Path) -> Result<Vec<String>>) -> Vec<Inside> {
    let mut files: HashMap<String, Vec<Copy<usize>>> = HashMap::new();
    for (i, r) in on.iter().enumerate() {
        for f in in_use(r) {
            match names(&f.to_lowercase(), &g.dir().join(f)) {
                Ok(l) => l.into_iter().for_each(|n| files.entry(n).or_default().push((&r.name, i))),
                Err(e) => crate::log::line(&format!("{f}: {e:#}")),
            }
        }
    }
    files.retain(|_, c| c.len() > 1);
    compare(files, |_, _| higher())
}

/// Kingdom Come: a .pak is a .zip, for the folder it is in: `Mods/<mod>/Data`, or one language of `Localization`.
fn cryengine(file: &str, p: &Path) -> Result<Vec<String>> {
    let parts: Vec<&str> = file.split('/').collect();
    let place = match parts[..] {
        ["mods", _, "data", .., name] if name.ends_with(".pak") => "data".to_string(),
        ["mods", _, "localization", name] => match name.strip_suffix(".pak") {
            Some(language) => format!("localization/{language}"),
            None => return Ok(Vec::new()),
        },
        _ => return Ok(Vec::new()),
    };
    let zip = zip::ZipArchive::new(std::io::BufReader::new(File::open(p)?))?;
    Ok(zip.file_names().filter(|n| !n.ends_with(['/', '\\'])).map(|n| format!("{place}/{}", n.replace('\\', "/").to_lowercase())).collect())
}

/// The archives of the RE Engine have only the numbers of the names: a file has one here when a mod has it loose too.
fn re_engine(g: &Game, on: &[&Record]) -> Vec<Inside> {
    let mut files: HashMap<u64, Vec<Copy<usize>>> = HashMap::new();
    for (i, r) in on.iter().enumerate() {
        for f in in_use(r).filter(|f| f.starts_with(crate::patches::PAKS) && f.to_lowercase().ends_with(".pak")) {
            match crate::repak::numbers(&g.dir().join(f)) {
                Ok(l) => l.into_iter().for_each(|n| files.entry(n).or_default().push((&r.name, i))),
                Err(e) => crate::log::line(&format!("{f}: {e:#}")),
            }
        }
    }
    let mut known: HashMap<u64, String> = HashMap::new();
    for r in on {
        for f in in_use(r).map(|f| f.to_lowercase()).filter(|f| f.starts_with("natives/")) {
            let n = crate::repak::number(&f);
            if let Some(copies) = files.get_mut(&n) {
                copies.push((&r.name, usize::MAX));
                known.insert(n, f);
            }
        }
    }
    files.retain(|_, c| c.len() > 1);
    let named = files.into_iter().map(|(n, c)| (known.remove(&n).unwrap_or_else(|| tr!("file {}, whose name the archive doesn't say", "arquivo {}, do qual o pacote não diz o nome", format!("{n:016x}"))), c));
    compare(named.collect(), |best, _| match *best {
        usize::MAX => tr!("A loose file always wins over one in an archive.", "Um arquivo solto sempre vence um dentro de um pacote."),
        _ => higher(),
    })
}

/// How the engine orders its archives: the number before "_P" first, then the name, the last of the alphabet winning.
fn rank(path: &str) -> (u32, String) {
    let l = path.to_lowercase();
    let stem = l.rsplit_once('.').map_or(l.as_str(), |(s, _)| s);
    let number = stem.strip_suffix("_p").map_or(0, |s| 1 + s.rsplit_once('_').and_then(|(_, n)| n.parse::<u32>().ok()).unwrap_or(0));
    (number, stem.to_string())
}

fn unreal(g: &Game, on: &[&Record]) -> Vec<Inside> {
    let mut files: HashMap<String, Vec<Copy<(u32, String)>>> = HashMap::new();
    for r in on {
        for f in in_use(r).filter(|f| f.to_lowercase().contains("content/paks/")) {
            let read = match f.rsplit('.').next().map(str::to_lowercase).as_deref() {
                Some("pak") => pak(&g.dir().join(f)),
                Some("utoc") => utoc(&g.dir().join(f)),
                _ => continue,
            };
            match read {
                Ok(names) => names.into_iter().for_each(|n| files.entry(n).or_default().push((&r.name, rank(f)))),
                Err(e) => crate::log::line(&format!("{f}: {e:#}")),
            }
        }
    }
    files.retain(|_, c| c.len() > 1);
    compare(files, |_, _| tr!("They are in archives: the game uses the one whose name comes last in the alphabet, and a number before \"_P\" counts more.", "Estão em pacotes: o jogo usa o que tem o nome por último no alfabeto, e um número antes de \"_P\" conta mais."))
}

/// Reads numbers and names one after the other.
struct Bytes<'a>(&'a [u8]);

impl<'a> Bytes<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        let (a, b) = self.0.split_at_checked(n).context("the archive ends too early")?;
        self.0 = b;
        Ok(a)
    }

    fn u32(&mut self) -> Result<u32> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into()?))
    }

    fn u64(&mut self) -> Result<u64> {
        Ok(u64::from_le_bytes(self.take(8)?.try_into()?))
    }

    /// The engine's text: its size (negative: in 16 bits) and a zero at the end.
    fn text(&mut self) -> Result<String> {
        let n = self.u32()? as i32;
        let text = if n < 0 {
            let b = self.take(n.unsigned_abs() as usize * 2)?;
            String::from_utf16_lossy(&b.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect::<Vec<_>>())
        } else {
            String::from_utf8_lossy(self.take(n as usize)?).to_string()
        };
        Ok(text.trim_end_matches('\0').to_string())
    }
}

fn part(f: &mut File, at: u64, len: u64) -> Result<Vec<u8>> {
    if len > LIMIT {
        bail!("the archive has a wrong size");
    }
    f.seek(SeekFrom::Start(at))?;
    let mut b = vec![0; len as usize];
    f.read_exact(&mut b)?;
    Ok(b)
}

/// The same file has the same name, wherever the archive says it goes.
fn full(mount: &str, rest: &str) -> String {
    format!("{mount}/{rest}").split('/').filter(|p| !p.is_empty() && *p != "..").collect::<Vec<_>>().join("/").to_lowercase()
}

/// The names of the files in a .pak. An encrypted list is an error, and one without names is empty.
fn pak(p: &Path) -> Result<Vec<String>> {
    const MAGIC: u32 = 0x5a6f_12e1;
    let mut f = File::open(p)?;
    let len = f.metadata()?.len();
    let tail = len.min(300);
    let end = part(&mut f, len - tail, tail)?;
    let at = end.windows(4).rposition(|w| w == MAGIC.to_le_bytes()).context("not an Unreal .pak")?;
    let mut b = Bytes(&end[at + 4..]);
    let (version, index, size) = (b.u32()?, b.u64()?, b.u64()?);
    b.take(20)?;
    if version >= 4 && at > 0 && end[at - 1] == 1 {
        bail!("its list is encrypted");
    }
    // 4.22 had room for four names of compressions, and a shorter number for the one of each file.
    let short = version == 8 && b.0.len() == 128;
    let list = part(&mut f, index, size)?;
    let mut b = Bytes(&list);
    let mount = b.text()?;
    let count = b.u32()?;
    let mut out = Vec::new();
    if version >= 10 {
        b.u64()?;
        if b.u32()? != 0 {
            b.take(36)?;
        }
        if b.u32()? == 0 {
            return Ok(out);
        }
        let (at, size) = (b.u64()?, b.u64()?);
        let all = part(&mut f, at, size)?;
        let mut b = Bytes(&all);
        for _ in 0..b.u32()? {
            let dir = b.text()?;
            for _ in 0..b.u32()? {
                out.push(full(&mount, &format!("{dir}/{}", b.text()?)));
                b.u32()?;
            }
        }
        return Ok(out);
    }
    for _ in 0..count {
        out.push(full(&mount, &b.text()?));
        b.take(24)?;
        let packed = if short { b.take(1)?[0] as u32 } else { b.u32()? };
        b.take(if version <= 1 { 28 } else { 20 })?;
        if version >= 3 {
            if packed != 0 {
                let blocks = b.u32()? as usize;
                b.take(blocks.saturating_mul(16))?;
            }
            b.take(5)?;
        }
    }
    Ok(out)
}

/// The names of the files in a container of Unreal 5, whose content is in the .ucas beside it.
fn utoc(p: &Path) -> Result<Vec<String>> {
    let mut f = File::open(p)?;
    let len = f.metadata()?.len();
    let all = part(&mut f, 0, len)?;
    let n = |at: usize| Bytes(all.get(at..).unwrap_or(&[])).u32().map(|n| n as usize);
    if !all.starts_with(b"-==--==--==--==-") || all.len() < 144 {
        bail!("not an Unreal .utoc");
    }
    let (version, flags) = (all[16], all[80]);
    if flags & 0b1000 == 0 {
        return Ok(Vec::new());
    }
    if flags & 0b0110 != 0 {
        bail!("its list is encrypted or signed");
    }
    let mut at = n(20)? + n(24)? * 22 + n(28)? * n(32)? + n(36)? * n(40)?;
    if version >= 4 {
        at += n(84)? * 4;
    }
    if version >= 5 {
        at += n(96)? * 4;
    }
    let mut b = Bytes(all.get(at..).context("the archive ends too early")?);
    let mount = b.text()?;
    let mut table = |size: usize| -> Result<Vec<Vec<u32>>> {
        let n = b.u32()? as usize;
        let all = b.take(n.saturating_mul(size * 4))?;
        Ok(all.chunks(size * 4).map(|c| c.as_chunks::<4>().0.iter().map(|b| u32::from_le_bytes(*b)).collect()).collect())
    };
    // Folders: name, first folder inside, next one beside, first file. Files: name, next one beside, number.
    let (dirs, files) = (table(4)?, table(3)?);
    let names = (0..b.u32()?).map(|_| b.text()).collect::<Result<Vec<_>>>()?;
    let name = |i: u32| names.get(i as usize).map_or("", String::as_str);
    let (mut out, mut left) = (Vec::new(), vec![(0u32, mount)]);
    // A broken list could go around in circles.
    let mut steps = dirs.len() + files.len();
    while let Some((i, above)) = left.pop() {
        let Some(d) = dirs.get(i as usize) else { continue };
        let here = format!("{above}/{}", name(d[0]));
        let mut file = d[3];
        while let Some(e) = files.get(file as usize).filter(|_| steps > 0) {
            steps -= 1;
            out.push(full(&here, name(e[0])));
            file = e[1];
        }
        let mut inner = d[1];
        while let Some(e) = dirs.get(inner as usize).filter(|_| steps > 0) {
            steps -= 1;
            left.push((inner, here.clone()));
            inner = e[2];
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(s: &str) -> Vec<u8> {
        [&(s.len() as u32 + 1).to_le_bytes()[..], s.as_bytes(), b"\0"].concat()
    }

    fn numbers(l: &[u32]) -> Vec<u8> {
        l.iter().flat_map(|n| n.to_le_bytes()).collect()
    }

    /// The end of a .pak whose list is at the start.
    fn footer(version: u32, size: usize, names: usize) -> Vec<u8> {
        [&[0u8; 17][..], &numbers(&[0x5a6f_12e1, version]), &0u64.to_le_bytes(), &(size as u64).to_le_bytes(), &[0; 20], &vec![0; names * 32]].concat()
    }

    fn read(b: Vec<u8>, how: fn(&Path) -> Result<Vec<String>>) -> Result<Vec<String>> {
        let dir = crate::install::TempDir::new().unwrap();
        std::fs::write(dir.0.join("a"), b).unwrap();
        how(&dir.0.join("a"))
    }

    #[test]
    fn reads_the_lists_of_unreal() {
        // Up to 4.24 each file comes with its data; the second one here is compressed, in two blocks.
        for (version, names) in [(3, 0), (8, 4), (8, 5), (9, 5)] {
            let kind = |n: u32| if names == 4 { vec![n as u8] } else { numbers(&[n]) };
            let list = [text("../../../Game/"), numbers(&[2]), text("Content/A.uasset"), vec![0; 24], kind(0), vec![0; 25], text("Content/b.uexp"), vec![0; 24], kind(1), vec![0; 20], numbers(&[2]), vec![0; 37]].concat();
            let all = [&list[..], &footer(version, list.len(), names)].concat();
            assert_eq!(read(all, pak).unwrap(), ["game/content/a.uasset", "game/content/b.uexp"], "{version}");
        }
        // Then the names are in a list of their own.
        let dirs = [numbers(&[1]), text("Content/"), numbers(&[1]), text("A.uasset"), numbers(&[0])].concat();
        let head = [text("../../../Game/"), numbers(&[1, 0, 0, 0, 1])].concat();
        let size = head.len() + 36;
        let list = [&head[..], &(size as u64).to_le_bytes(), &(dirs.len() as u64).to_le_bytes(), &[0; 20]].concat();
        let all = [&list[..], &dirs, &footer(11, size, 5)].concat();
        assert_eq!(read(all, pak).unwrap(), ["game/content/a.uasset"]);
        assert!(read(b"nothing".to_vec(), pak).is_err());
    }

    #[test]
    fn reads_the_lists_of_unreal_5() {
        let none = u32::MAX;
        let mut head = b"-==--==--==--==-".to_vec();
        head.extend(numbers(&[5, 144, 1, 0, 12, 0, 32, 0, 0]));
        head.resize(80, 0);
        head.push(8);
        head.resize(144, 0);
        head[96] = 1;
        let list = [text("../../../"), numbers(&[2, none, 1, none, none, 0, none, none, 0]), numbers(&[2, 1, 1, 0, 2, none, 1]), numbers(&[3]), text("Game"), text("A.uasset"), text("B.umap")].concat();
        let all = [&head[..], &[0; 22], &[0; 4], &list].concat();
        assert_eq!(read(all.clone(), utoc).unwrap(), ["game/a.uasset", "game/b.umap"]);
        assert!(read(all[..180].to_vec(), utoc).is_err());
    }

    #[test]
    fn the_name_decides() {
        let mut l = ["x/~mods/b.pak", "x/~mods/A_P.pak", "x/~mods/a_10_P.pak", "x/~mods/z_P.pak"];
        l.sort_by_key(|p| rank(p));
        assert_eq!(l, ["x/~mods/b.pak", "x/~mods/A_P.pak", "x/~mods/z_P.pak", "x/~mods/a_10_P.pak"]);
    }
}
