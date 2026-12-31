//! Baldur's Gate 3: the .pak files go in a folder of the Windows user, and the game loads only
//! the ones listed in modsettings.lsx, in that order.

use crate::deploy::exists;
use crate::games::Game;
use crate::lsf::Entry;
use crate::records::{self, Records, is_safe};
use anyhow::{Context, Result, bail};
use crate::partners::{All, Need, One};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::SystemTime;

/// What the list says about a mod, which its .pak has in Mods/<folder>/meta.lsx.
#[derive(Debug, Clone, PartialEq, Default)]
struct Module {
    folder: String,
    name: String,
    uuid: String,
    md5: String,
    version: String,
    publish: String,
}

/// The file with the list, for the games that have one.
fn list_file(g: &Game) -> Option<PathBuf> {
    let rel = g.def.filter(|_| g.loader == crate::games::Loader::Files)?.modsettings.as_ref()?;
    crate::sets::resolve(g, rel)
}

/// A .pak of the first edition of Divinity: Original Sin 2, which the Definitive Edition doesn't read: its header is at
/// the start, and the one of the later game at the end.
pub fn is_of_classic(pak: &Path) -> bool {
    let mut head = [0; 8];
    fs::File::open(pak).and_then(|mut f| f.read_exact(&mut head)).is_ok() && head == *b"LSPK\x0a\0\0\0"
}

pub fn applies(g: &Game) -> bool {
    g.def.is_some_and(|d| d.modsettings.is_some()) && g.loader == crate::games::Loader::Files
}

/// Brings the game's list in line with the mods that are on, in the order of the app's list.
/// Mods the app didn't install keep their place. The caller holds the game's lock.
pub fn sync(g: &Game) -> Result<()> {
    let Some(at) = list_file(g) else { return Ok(()) };
    let mut recs = records::load(g.steam.appid);
    let mine = modules(g, &recs);
    if mine.is_empty() && recs.listed.is_empty() {
        return Ok(());
    }
    if !at.is_file() {
        bail!("{}", tr!("open {} once so it creates its list of mods, then press Play here", "abra {} uma vez para ele criar a lista de mods e depois use o Jogar daqui", g.steam.name));
    }
    let old = fs::read_to_string(&at).with_context(|| at.display().to_string())?;
    let new = with(&old, &recs.listed, &mine)?;
    if new != old {
        if crate::proton::running(&g.steam) {
            bail!("{}", tr!("close {} first", "feche {} antes", g.steam.name));
        }
        write(&at, new)?;
    }
    recs.listed = mine.into_iter().map(|m| m.uuid).collect();
    records::save(g.steam.appid, &recs)
}

/// The modules of the mods that are on.
fn modules(g: &Game, recs: &Records) -> Vec<Module> {
    let mut out: Vec<Module> = Vec::new();
    let on = recs.mods.iter().filter(|r| r.off.is_none());
    let paks = on.flat_map(|r| r.files.iter().filter(|f| !r.replaced.contains_key(*f) && !r.hidden.contains_key(*f)));
    for f in paks.filter(|f| is_safe(f) && f.to_lowercase().ends_with(".pak")) {
        let p = g.dir().join(f);
        if !exists(&p) {
            continue;
        }
        match meta(&p) {
            Ok(Some(m)) if !out.iter().any(|x| x.uuid == m.uuid) => out.push(m),
            // Without one it only replaces files of the game, which needs no list.
            Ok(_) => {}
            Err(e) => crate::log::line(&format!("{f}: {e:#}")),
        }
    }
    out
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// The list without `gone`, and with `mods` in their order: the ones that are there already keep the places that they have
/// among the others, and a new one goes before the next of `mods`, or to the end.
fn with(text: &str, gone: &[String], mods: &[Module]) -> Result<String> {
    let l = List::read(text)?;
    let is = |m: &Module, uuid: &str| m.uuid.eq_ignore_ascii_case(uuid);
    let there: Vec<bool> = mods.iter().map(|m| l.blocks.iter().any(|(uuid, _)| is(m, uuid))).collect();
    let mut next = mods.iter().zip(&there).filter(|(_, t)| **t).map(|(m, _)| m);
    let mut blocks: Vec<(&str, String)> = Vec::new();
    for (uuid, block) in &l.blocks {
        if mods.iter().any(|m| is(m, uuid)) {
            // One that is twice in the list is there only once after this.
            blocks.extend(next.next().map(|m| (m.uuid.as_str(), l.block(m))));
        } else if !gone.iter().any(|g| g.eq_ignore_ascii_case(uuid)) {
            blocks.push((uuid, block.to_string()));
        }
    }
    for (i, m) in mods.iter().enumerate().rev().filter(|(i, _)| !there[*i]) {
        let at = mods.get(i + 1).and_then(|n| blocks.iter().position(|(uuid, _)| is(n, uuid))).unwrap_or(blocks.len());
        blocks.insert(at, (&m.uuid, l.block(m)));
    }
    Ok(l.with(&blocks.into_iter().map(|(_, b)| b).collect::<Vec<_>>()))
}

// ---- The order, by hand ---------------------------------------------------------------

/// A row of the Order tab: a mod of the app, or one that only the game's list has.
#[derive(Debug, Clone, PartialEq)]
enum Line {
    Mine(String),
    Other(String),
}

/// The modules of one that is on. Read again only when a file changes.
fn ids_of(g: &Game, r: &records::Record) -> Vec<String> {
    let paks = r.files.iter().filter(|f| is_safe(f) && f.to_lowercase().ends_with(".pak") && !r.replaced.contains_key(*f) && !r.hidden.contains_key(*f));
    paks.filter_map(|f| one_of(&g.dir().join(f))).map(|o| o.id).collect()
}

/// The mods of the app and the others of the game's list, the last one that the game loads at the end.
fn lines(g: &Game, recs: &Records, text: &str) -> Result<Vec<Line>> {
    let mut mine: HashMap<String, String> = HashMap::new();
    for r in recs.mods.iter().filter(|r| r.off.is_none()) {
        ids_of(g, r).into_iter().for_each(|u| _ = mine.entry(u).or_insert_with(|| crate::mods::id_of(r)));
    }
    let mut left: Vec<String> = recs.mods.iter().map(crate::mods::id_of).collect();
    let mut out = Vec::new();
    for (uuid, _) in List::read(text)?.blocks {
        let uuid = uuid.to_lowercase();
        match mine.get(&uuid) {
            // With the ones that the game's list doesn't have, which only replace files.
            Some(id) => {
                if let Some(i) = left.iter().position(|l| l == id) {
                    out.extend(left.drain(..=i).map(Line::Mine));
                }
            }
            None if OWN.contains(&uuid.as_str()) => {}
            None => out.push(Line::Other(uuid)),
        }
    }
    out.extend(left.into_iter().map(Line::Mine));
    Ok(out)
}

fn list_text(g: &Game) -> Option<(PathBuf, String)> {
    let at = list_file(g)?;
    let text = fs::read_to_string(&at).ok()?;
    Some((at, text))
}

/// The one that wins first, as in the other games.
pub fn rows(g: &Game) -> Option<Vec<crate::load_order::Row>> {
    let (_, text) = list_text(g)?;
    let recs = records::load(g.steam.appid);
    let all = lines(g, &recs, &text).inspect_err(|e| crate::log::line(&format!("{e:#}"))).ok()?;
    let list = List::read(&text).ok()?;
    let name = |id: &str| list.blocks.iter().find(|(u, _)| u.eq_ignore_ascii_case(id)).map(|(_, b)| unescape(List::value(b, "Name"))).filter(|n| !n.is_empty()).unwrap_or_else(|| id.into());
    let row = |l: Line| match l {
        Line::Mine(id) => crate::load_order::Row { name: recs.mods.iter().find(|r| crate::mods::id_of(r) == id).map_or(id.clone(), |r| r.name.clone()), id, fixed: false, note: String::new() },
        Line::Other(id) => crate::load_order::Row { name: name(&id), id, fixed: false, note: tr!("not installed by the app", "não foi instalado pelo app") },
    };
    Some(all.into_iter().rev().map(row).collect())
}

/// Puts one in the place `to` (from 0) of `rows`.
pub fn move_to(g: &Game, id: &str, to: usize) -> Result<()> {
    let (_, text) = list_text(g).context("modsettings.lsx")?;
    let mut all = lines(g, &records::load(g.steam.appid), &text)?;
    let from = all.iter().position(|l| matches!(l, Line::Mine(i) | Line::Other(i) if i == id)).with_context(|| tr!("mod not found: {id}", "mod não encontrado: {id}"))?;
    let this = all.remove(from);
    all.insert(all.len().saturating_sub(to), this);
    arrange(g, &all)
}

/// Writes the order: in the records for the mods of the app, and in the game's list for all.
fn arrange(g: &Game, all: &[Line]) -> Result<()> {
    if crate::proton::running(&g.steam) {
        bail!("{}", tr!("close {} first", "feche {} antes", g.steam.name));
    }
    let ids: Vec<String> = all.iter().filter_map(|l| if let Line::Mine(i) = l { Some(i.clone()) } else { None }).collect();
    let was: Vec<String> = records::load(g.steam.appid).mods.iter().map(crate::mods::id_of).collect();
    if ids != was {
        // The files that two of them have go with it.
        crate::order::set(g, &ids)?;
    }
    let _lock = records::lock(g.steam.appid)?;
    let (at, text) = list_text(g).context("modsettings.lsx")?;
    let list = List::read(&text)?;
    let recs = records::load(g.steam.appid);
    let place = |uuid: &str, r: Option<usize>| match r {
        Some(i) => all.iter().position(|l| *l == Line::Mine(crate::mods::id_of(&recs.mods[i]))),
        None => all.iter().position(|l| matches!(l, Line::Other(u) if u.eq_ignore_ascii_case(uuid))),
    };
    let mut owner: HashMap<String, usize> = HashMap::new();
    for (i, r) in recs.mods.iter().enumerate().filter(|(_, r)| r.off.is_none()) {
        ids_of(g, r).into_iter().for_each(|u| _ = owner.entry(u).or_insert(i));
    }
    let mut blocks = list.blocks.clone();
    // The game's own have no place in the list that is shown: they stay first.
    blocks.sort_by_key(|(uuid, _)| place(uuid, owner.get(&uuid.to_lowercase()).copied()).map(|p| p + 1));
    let new = list.with(&blocks.iter().map(|(_, b)| b.to_string()).collect::<Vec<_>>());
    if new != text {
        write(&at, new)?;
    }
    Ok(())
}

fn write(at: &Path, text: String) -> Result<()> {
    let tmp = at.with_extension("lsx.linmods");
    fs::write(&tmp, text)?;
    Ok(fs::rename(&tmp, at)?)
}

/// Puts the mods in the order that another list has them: a save (.lsv), a modsettings.lsx, or an order that BG3 Mod Manager
/// exported (.json). The ones that aren't in it keep their places. Gives how many it has, and the ones that aren't here.
pub fn order_from(g: &Game, from: &Path) -> Result<(usize, Vec<String>)> {
    if !applies(g) {
        bail!("{}", tr!("only for Baldur's Gate 3", "só para o Baldur's Gate 3"));
    }
    let want = read_order(from).with_context(|| from.display().to_string())?;
    let (_, text) = list_text(g).with_context(|| tr!("open {} once so it creates its list of mods, then press Play here", "abra {} uma vez para ele criar a lista de mods e depois use o Jogar daqui", g.steam.name))?;
    let recs = records::load(g.steam.appid);
    let mut all = lines(g, &recs, &text)?;
    let mut ids: HashMap<String, Line> = all.iter().filter_map(|l| if let Line::Other(u) = l { Some((u.clone(), l.clone())) } else { None }).collect();
    for r in recs.mods.iter().filter(|r| r.off.is_none()) {
        ids.extend(ids_of(g, r).into_iter().map(|u| (u, Line::Mine(crate::mods::id_of(r)))));
    }
    let (mut here, mut missing) = (Vec::new(), Vec::new());
    for e in want {
        match e.uuids.iter().find_map(|u| ids.get(u)) {
            Some(l) if !here.contains(l) => here.push(l.clone()),
            Some(_) => {}
            None if e.uuids.iter().any(|u| OWN.contains(&u.as_str())) => {}
            None => missing.push(if e.name.is_empty() { e.uuids[0].clone() } else { e.name }),
        }
    }
    let mut next = here.iter();
    for l in &mut all {
        if here.contains(l) {
            *l = next.next().context("order")?.clone();
        }
    }
    arrange(g, &all)?;
    Ok((here.len(), missing))
}

pub fn ordered(n: usize, missing: &[String]) -> String {
    let done = tr!("{n} mods are in the order of the file.", "{n} mods estão na ordem do arquivo.");
    if missing.is_empty() { done } else { format!("{done}\n{}", tr!("It also has these, which aren't here: {}", "Ele também tem estes, que não estão aqui: {}", missing.join(", "))) }
}

fn read_order(p: &Path) -> Result<Vec<Entry>> {
    let is = |e: &str| p.extension().is_some_and(|x| x.eq_ignore_ascii_case(e));
    let entries = if is("lsv") {
        crate::lsf::mods(&file_in(p, |name| name.rsplit('/').next() == Some("meta.lsf"))?.context("meta.lsf")?)?
    } else {
        let text = fs::read_to_string(p)?;
        let text = text.trim_start_matches('\u{feff}');
        if text.trim_start().starts_with('{') {
            let v: serde_json::Value = serde_json::from_str(text)?;
            let one = |m: &serde_json::Value| Some(Entry { uuids: vec![m["UUID"].as_str()?.to_lowercase()], name: m["Name"].as_str().unwrap_or_default().into() });
            v["Order"].as_array().into_iter().flatten().filter_map(one).collect()
        } else {
            listed(text, "Mods").into_iter().map(|(id, name)| Entry { uuids: vec![id], name }).collect()
        }
    };
    if entries.is_empty() {
        bail!("{}", tr!("there is no list of mods in this file", "não há uma lista de mods neste arquivo"));
    }
    Ok(entries)
}

fn unescape(s: &str) -> String {
    s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&")
}

const OPEN: &str = "<node id=\"ModuleShortDesc\">";
const CLOSE: &str = "</node>";

/// modsettings.lsx, in pieces: what comes before the mods, each one with its id, and the rest.
struct List<'a> {
    head: &'a str,
    blocks: Vec<(&'a str, &'a str)>,
    tail: &'a str,
    indent: String,
}

impl<'a> List<'a> {
    fn read(text: &'a str) -> Result<Self> {
        let broken = || tr!("modsettings.lsx isn't as the game writes it", "o modsettings.lsx não está como o jogo escreve");
        roxmltree::Document::parse(text.trim_start_matches('\u{feff}')).with_context(broken)?;
        let start = text.find("<node id=\"Mods\">").with_context(broken)?;
        // The game's own module is always there: without it this isn't a list to change.
        let first = text[start..].find(OPEN).map(|i| start + i).with_context(broken)?;
        let (mut blocks, mut end) = (Vec::new(), first);
        while let Some(a) = text[end..].find(OPEN).map(|i| end + i) {
            end = text[a..].find(CLOSE).map(|i| a + i + CLOSE.len()).with_context(broken)?;
            let block = &text[a..end];
            blocks.push((Self::value(block, "UUID"), block));
        }
        let indent = text[..first].rsplit('\n').next().filter(|s| s.trim().is_empty()).unwrap_or("").to_string();
        Ok(List { head: &text[..first], blocks, tail: &text[end..], indent })
    }

    fn value(block: &'a str, id: &str) -> &'a str {
        block.split(&format!("id=\"{id}\"")).nth(1).and_then(|s| s.split("value=\"").nth(1)).and_then(|s| s.split('"').next()).unwrap_or("")
    }

    fn block(&self, m: &Module) -> String {
        let indent = &self.indent;
        let line = |id: &str, kind: &str, value: &str| format!("\n{indent}    <attribute id=\"{id}\" type=\"{kind}\" value=\"{}\"/>", escape(value));
        format!(
            "{OPEN}{}{}{}{}{}{}\n{indent}{CLOSE}",
            line("Folder", "LSString", &m.folder),
            line("MD5", "LSString", &m.md5),
            line("Name", "LSString", &m.name),
            line("PublishHandle", "uint64", &m.publish),
            line("UUID", "guid", &m.uuid),
            line("Version64", "int64", &m.version),
        )
    }

    fn with(&self, blocks: &[String]) -> String {
        format!("{}{}{}", self.head, blocks.join(&format!("\n{}", self.indent)), self.tail)
    }
}

// ---- Reading a .pak --------------------------------------------------------

/// Bigger than any list of files or meta.lsx there is: a broken file must not fill the memory.
const LIMIT: usize = 64 << 20;

fn number<const N: usize>(b: &[u8], at: usize) -> Result<[u8; N]> {
    b.get(at..at + N).and_then(|s| s.try_into().ok()).context("the .pak ends too early")
}

fn u32_at(b: &[u8], at: usize) -> Result<u32> {
    Ok(u32::from_le_bytes(number(b, at)?))
}

fn u64_at(b: &[u8], at: usize) -> Result<u64> {
    Ok(u64::from_le_bytes(number(b, at)?))
}

fn part(f: &mut fs::File, at: u64, len: usize) -> Result<Vec<u8>> {
    if len > LIMIT {
        bail!("the .pak has a part that is too big");
    }
    f.seek(SeekFrom::Start(at))?;
    let mut b = vec![0; len];
    f.read_exact(&mut b)?;
    Ok(b)
}

fn unpack(data: Vec<u8>, method: u8, size: usize) -> Result<Vec<u8>> {
    if size > LIMIT {
        bail!("the .pak has a part that is too big");
    }
    match method {
        0 => Ok(data),
        1 => {
            let mut out = Vec::new();
            flate2::read::ZlibDecoder::new(&data[..]).take(LIMIT as u64).read_to_end(&mut out)?;
            Ok(out)
        }
        2 => Ok(lz4_flex::block::decompress(&data, size)?),
        3 => {
            let mut out = Vec::new();
            ruzstd::decoding::StreamingDecoder::new(&data[..]).map_err(|e| anyhow::anyhow!("{e}"))?.take(LIMIT as u64).read_to_end(&mut out)?;
            Ok(out)
        }
        n => bail!("unknown compression {n}"),
    }
}

/// The list of the files in a .pak: what each entry has, and the version, which says how to read it.
fn entries(f: &mut fs::File) -> Result<(Vec<Vec<u8>>, u32)> {
    let head = part(f, 0, 20)?;
    if &head[..4] != b"LSPK" {
        bail!("not a .pak of this game");
    }
    let version = u32_at(&head, 4)?;
    let entry = match version {
        15 | 16 => 296,
        18 => 272,
        v => bail!("version {v} of the .pak format isn't supported"),
    };
    let (at, size) = (u64_at(&head, 8)?, u32_at(&head, 16)? as usize);
    let list = part(f, at, size)?;
    let count = u32_at(&list, 0)? as usize;
    let len = count.checked_mul(entry).filter(|l| *l <= LIMIT).context("the .pak has too many files")?;
    let list = unpack(list.get(8..).context("the .pak ends too early")?.to_vec(), 2, len)?;
    Ok((list.chunks_exact(entry).map(<[u8]>::to_vec).collect(), version))
}

fn name_of(entry: &[u8]) -> String {
    let name = &entry[..256];
    let end = name.iter().position(|b| *b == 0).unwrap_or(name.len());
    String::from_utf8_lossy(&name[..end]).replace('\\', "/").to_lowercase()
}

/// The files that a mod has in a .pak.
pub fn names(p: &Path) -> Result<Vec<String>> {
    Ok(entries(&mut fs::File::open(p)?)?.0.iter().map(|e| name_of(e)).collect())
}

/// What the .pak says about itself. `None`: it has no module.
fn meta(p: &Path) -> Result<Option<Module>> {
    meta_text(p)?.map(|t| module(&t)).transpose()
}

fn meta_text(p: &Path) -> Result<Option<String>> {
    let is_meta = |name: &str| matches!(name.split('/').collect::<Vec<_>>()[..], ["mods", _, "meta.lsx"]);
    Ok(file_in(p, is_meta)?.map(|b| String::from_utf8_lossy(&b).into_owned()))
}

/// The first file with this name inside a .pak, or a save, which is one too.
fn file_in(p: &Path, is: impl Fn(&str) -> bool) -> Result<Option<Vec<u8>>> {
    let mut f = fs::File::open(p)?;
    let (list, version) = entries(&mut f)?;
    for e in list.iter().map(Vec::as_slice) {
        if !is(&name_of(e)) {
            continue;
        }
        let (at, packed, size, flags) = if version == 18 {
            let high = u16::from_le_bytes(number(e, 260)?) as u64;
            (u32_at(e, 256)? as u64 | high << 32, u32_at(e, 264)? as usize, u32_at(e, 268)? as usize, e[263])
        } else {
            (u64_at(e, 256)?, u64_at(e, 264)? as usize, u64_at(e, 272)? as usize, u32_at(e, 284)? as u8)
        };
        let data = part(&mut f, at, packed)?;
        return Ok(Some(unpack(data, flags & 15, size)?));
    }
    Ok(None)
}

fn module(xml: &str) -> Result<Module> {
    let doc = roxmltree::Document::parse(xml.trim_start_matches('\u{feff}').trim_end_matches('\0'))?;
    let node = doc.descendants().find(|n| n.has_tag_name("node") && n.attribute("id") == Some("ModuleInfo")).context("meta.lsx has no ModuleInfo")?;
    let get = |id: &str| node.children().find(|c| c.attribute("id") == Some(id)).and_then(|c| c.attribute("value")).unwrap_or("").to_string();
    let or = |v: String, other: &str| if v.is_empty() { other.to_string() } else { v };
    // 1.0.0.0, for the ones made before the number grew to 64 bits.
    let m = Module { folder: get("Folder"), name: get("Name"), uuid: get("UUID"), md5: get("MD5"), version: or(get("Version64"), "36028797018963968"), publish: or(get("PublishHandle"), "0") };
    if m.uuid.len() != 36 || !m.uuid.chars().all(|c| c.is_ascii_hexdigit() || c == '-') {
        bail!("meta.lsx has no valid UUID");
    }
    Ok(m)
}

// ---- What the mods say about each other ------------------------------------

/// The game's own modules, which mods say that they need: they aren't in the list. By the names in BG3 Mod Manager's.
const OWN: [&str; 22] = [
    "991c9c7a-fb80-40cb-8f0d-b92d4e80e9b1", // Gustav
    "28ac9ce2-2aba-8cda-b3b5-6e922f71b6b8", // GustavDev
    "cb555efe-2d9e-131f-8195-a89329d218ea", // GustavX
    "ed539163-bb70-431b-96a7-f5b2eda5376b", // Shared
    "3d0c5ff8-c95d-c907-ff3e-34b204f1c630", // SharedDev
    "9dff4c3b-fda7-43de-a763-ce1383039999", // Engine
    "e842840a-2449-588c-b0c4-22122cfce31b", // DiceSet_01 to 07
    "b176a0ac-d79f-ed9d-5a87-5c2c80874e10",
    "e0a4d990-7b9b-8fa9-d7c6-04017c6cf5b1",
    "77a2155f-4b35-4f0c-e7ff-4338f91426a4",
    "6efc8f44-cc2a-0273-d4b1-681d3faa411b",
    "ee4989eb-aab8-968f-8674-812ea2f4bfd7",
    "bf19bab4-4908-ef39-9065-ced469c0f877",
    "b77b6210-ac50-4cb1-a3d5-5702fb9c744c", // Honour
    "767d0062-d82c-279c-e16b-dfee7fe94cdd", // HonourX
    "ee5a55ff-eb38-0b27-c5b0-f358dc306d34", // ModBrowser
    "630daa32-70f8-3da5-41b9-154fe8410236", // MainUI
    "e1ce736b-52e6-e713-e9e7-e6abbb15a198", // CrossplayUI
    "55ef175c-59e3-b44b-3fb2-8f86acc5d550", // PhotoMode
    // What the game's tools write where there is none.
    "00000000-0000-0000-0000-000000000000",
    "game",
    "",
];

/// The modules under a node of a list: id in lowercase, and name.
fn listed(xml: &str, node: &str) -> Vec<(String, String)> {
    let Ok(doc) = roxmltree::Document::parse(xml.trim_start_matches('\u{feff}').trim_end_matches('\0')) else { return Vec::new() };
    let Some(top) = doc.descendants().find(|n| n.has_tag_name("node") && n.attribute("id") == Some(node)) else { return Vec::new() };
    let get = |n: roxmltree::Node, id: &str| n.children().find(|c| c.attribute("id") == Some(id)).and_then(|c| c.attribute("value")).unwrap_or("").to_string();
    let all = top.descendants().filter(|n| n.has_tag_name("node") && n.attribute("id") == Some("ModuleShortDesc"));
    all.map(|n| (get(n, "UUID").to_lowercase(), get(n, "Name"))).collect()
}

fn one(xml: &str) -> Option<One> {
    let m = module(xml).ok()?;
    let others = |node: &str| listed(xml, node).into_iter().filter(|(id, name)| !OWN.contains(&id.as_str()) && !name.starts_with("DiceSet_"));
    let needs = others("Dependencies").map(|(id, name)| Need { name: if name.is_empty() { id.clone() } else { name }, ids: vec![id], page: None }).collect();
    Some(One { id: m.uuid.to_lowercase(), name: m.name, needs, against: others("Conflicts").map(|(id, _)| id).collect() })
}

/// The same, read again only when the file changes: the window asks often.
fn one_of(p: &Path) -> Option<One> {
    type Known = HashMap<PathBuf, (SystemTime, Option<One>)>;
    static KNOWN: Mutex<Option<Known>> = Mutex::new(None);
    let made = fs::metadata(p).and_then(|m| m.modified()).ok()?;
    let known = || KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some((t, o)) = known().get_or_insert_default().get(p)
        && *t == made
    {
        return o.clone();
    }
    let o = meta_text(p).ok().flatten().and_then(|t| one(&t));
    known().get_or_insert_default().insert(p.into(), (made, o.clone()));
    o
}

/// The mods that Baldur's Gate 3 loads, also the ones that the app didn't install.
pub fn partners(g: &Game) -> Option<All> {
    if !applies(g) || g.def?.nexus.as_deref() != Some("baldursgate3") {
        return None;
    }
    let is_pak = |f: &str| f.to_lowercase().ends_with(".pak");
    let (mut on, mut off) = (Vec::<One>::new(), BTreeMap::new());
    let mut mine = BTreeSet::new();
    let recs = records::load(g.steam.appid);
    for r in &recs.mods {
        for f in r.files.iter().filter(|f| is_safe(f) && is_pak(f)) {
            let name = f.rsplit('/').next().unwrap_or(f).to_lowercase();
            match &r.off {
                Some(at) => off.extend(one_of(&g.dir().join(at).join(f)).map(|o| (o.id, r.name.clone()))),
                None if r.hidden.contains_key(f) || r.replaced.contains_key(f) => {}
                None => {
                    on.extend(one_of(&g.dir().join(f)).map(|o| One { name: r.name.clone(), ..o }));
                    mine.insert(name);
                }
            }
        }
    }
    let list = list_file(g).and_then(|f| fs::read_to_string(f).ok()).unwrap_or_default();
    let list: BTreeSet<String> = listed(&list, "Mods").into_iter().map(|(id, _)| id).collect();
    let there = g.user_dir().and_then(|d| fs::read_dir(d.join("Mods")).ok()).into_iter().flatten().flatten();
    for o in there.filter(|e| e.file_name().to_str().is_some_and(|n| is_pak(n) && !mine.contains(&n.to_lowercase()))).filter_map(|e| one_of(&e.path())) {
        if list.contains(&o.id) {
            on.push(o);
        } else {
            off.insert(o.id, o.name);
        }
    }
    Some((on, off))
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIST: &str = "<?xml version=\"1.0\"?>\n<save>\n  <region id=\"ModuleSettings\">\n    <node id=\"root\">\n      <children>\n        <node id=\"Mods\">\n          <children>\n            <node id=\"ModuleShortDesc\">\n              <attribute id=\"UUID\" type=\"guid\" value=\"game\"/>\n            </node>\n          </children>\n        </node>\n      </children>\n    </node>\n  </region>\n</save>\n";

    #[test]
    fn the_list_goes_back_to_what_it_was() {
        let m = |u: &str| Module { uuid: u.into(), name: "A & \"B\"".into(), ..Default::default() };
        let two = with(LIST, &[], &[m("one"), m("two")]).unwrap();
        roxmltree::Document::parse(&two).unwrap();
        let at = |t: &str, u: &str| t.find(&format!("value=\"{u}\"")).unwrap();
        assert!(at(&two, "game") < at(&two, "one") && at(&two, "one") < at(&two, "two") && two.contains("A &amp; &quot;B&quot;"));
        let swapped = with(&two, &["one".into(), "two".into()], &[m("two"), m("one")]).unwrap();
        assert!(at(&swapped, "two") < at(&swapped, "one"));
        assert_eq!(with(&swapped, &["one".into(), "two".into()], &[]).unwrap(), LIST);
        assert!(with("<save/>", &[], &[m("one")]).is_err());
    }

    #[test]
    fn reads_what_a_mod_needs() {
        let short = |id: &str, name: &str| format!("<node id=\"ModuleShortDesc\"><attribute id=\"Name\" value=\"{name}\"/><attribute id=\"UUID\" value=\"{id}\"/></node>");
        let node = |id: &str, all: &str| format!("<node id=\"{id}\"><children>{all}</children></node>");
        let (lib, foe) = ("396C5966-09b0-40a1-af3f-93a5e9ce71c0", "11111111-1111-1111-1111-111111111111");
        let needs = node("Dependencies", &(short(OWN[2], "GustavX") + &short(lib, "CommunityLibrary") + &short("x", "DiceSet_99")));
        let against = node("Conflicts", &(short(OWN[19], "") + &short(foe, "Foe")));
        let info = "<node id=\"ModuleInfo\"><attribute id=\"Name\" value=\"Mine\"/><attribute id=\"UUID\" value=\"22222222-2222-2222-2222-222222222222\"/></node>";
        let o = one(&format!("<save>{against}{needs}{info}</save>")).unwrap();
        assert_eq!((o.name.as_str(), o.needs), ("Mine", vec![Need { ids: vec![lib.to_lowercase()], name: "CommunityLibrary".into(), page: None }]));
        assert_eq!(o.against, [foe.to_string()].into());
        assert!(one(&format!("<save>{info}</save>")).unwrap().needs.is_empty());
    }

    #[test]
    fn reads_the_order_of_a_save() {
        let list = crate::lsf::tests::made(&[("AB", "One"), ("cd", "Two")], 7, 3, true);
        let mut entry = b"meta.lsf".to_vec();
        entry.resize(256, 0);
        entry.extend(40u32.to_le_bytes());
        entry.extend([0, 0, 0, 0]);
        entry.extend((list.len() as u32).to_le_bytes());
        entry.extend((list.len() as u32).to_le_bytes());
        let files = lz4_flex::block::compress(&entry);
        let mut save = b"LSPK".to_vec();
        save.extend(18u32.to_le_bytes());
        save.extend((40 + list.len() as u64).to_le_bytes());
        save.extend((files.len() as u32 + 8).to_le_bytes());
        save.resize(40, 0);
        save.extend(&list);
        save.extend(1u32.to_le_bytes());
        save.extend((files.len() as u32).to_le_bytes());
        save.extend(files);
        let p = std::env::temp_dir().join(format!("linmods-save-{}.lsv", std::process::id()));
        fs::write(&p, save).unwrap();
        let got = read_order(&p).unwrap();
        fs::remove_file(p).unwrap();
        assert_eq!(got.iter().map(|e| (e.uuids[0].as_str(), e.name.as_str())).collect::<Vec<_>>(), [("ab", "One"), ("cd", "Two")]);
    }

    #[test]
    fn broken_paks_are_refused() {
        let p = std::env::temp_dir().join(format!("linmods-pak-{}", std::process::id()));
        for bad in [&b"LSPK"[..], b"LSPK\x12\0\0\0\xff\xff\xff\xff\0\0\0\0\xff\xff\xff\xff", b"LSPK\x12\0\0\0\x14\0\0\0\0\0\0\0\x08\0\0\0\xff\xff\xff\xff\0\0\0\0", b"nothing of the kind, really"] {
            fs::write(&p, bad).unwrap();
            assert!(meta(&p).is_err());
        }
        fs::remove_file(p).unwrap();
    }
}
