//! Baldur's Gate 3: the .pak files go in a folder of the Windows user, and the game loads only
//! the ones listed in modsettings.lsx, in that order.

use crate::deploy::exists;
use crate::games::Game;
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
        let tmp = at.with_extension("lsx.linmods");
        fs::write(&tmp, new)?;
        fs::rename(&tmp, &at)?;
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

/// The list without `gone` and with `mods` at the end.
fn with(text: &str, gone: &[String], mods: &[Module]) -> Result<String> {
    const OPEN: &str = "<node id=\"ModuleShortDesc\">";
    const CLOSE: &str = "</node>";
    let broken = || tr!("modsettings.lsx isn't as the game writes it", "o modsettings.lsx não está como o jogo escreve");
    roxmltree::Document::parse(text).with_context(broken)?;
    let start = text.find("<node id=\"Mods\">").with_context(broken)?;
    let out = |uuid: &str| gone.iter().any(|g| g.eq_ignore_ascii_case(uuid)) || mods.iter().any(|m| m.uuid.eq_ignore_ascii_case(uuid));
    let (mut kept, mut end, mut rest) = (Vec::new(), None, start);
    while let Some(a) = text[rest..].find(OPEN).map(|i| rest + i) {
        let b = text[a..].find(CLOSE).map(|i| a + i + CLOSE.len()).with_context(broken)?;
        let block = &text[a..b];
        let uuid = block.split("id=\"UUID\"").nth(1).and_then(|s| s.split("value=\"").nth(1)).and_then(|s| s.split('"').next()).unwrap_or("");
        if !out(uuid) {
            kept.push(block.to_string());
        }
        (end, rest) = (Some(b), b);
    }
    // The game's own module is always there: without it this isn't a list to change.
    let end = end.with_context(broken)?;
    let first = text[start..].find(OPEN).map(|i| start + i).with_context(broken)?;
    let indent = text[..first].rsplit('\n').next().filter(|s| s.trim().is_empty()).unwrap_or("").to_string();
    for m in mods {
        let line = |id: &str, kind: &str, value: &str| format!("\n{indent}    <attribute id=\"{id}\" type=\"{kind}\" value=\"{}\"/>", escape(value));
        kept.push(format!(
            "{OPEN}{}{}{}{}{}{}\n{indent}{CLOSE}",
            line("Folder", "LSString", &m.folder),
            line("MD5", "LSString", &m.md5),
            line("Name", "LSString", &m.name),
            line("PublishHandle", "uint64", &m.publish),
            line("UUID", "guid", &m.uuid),
            line("Version64", "int64", &m.version),
        ));
    }
    Ok(format!("{}{}{}", &text[..first], kept.join(&format!("\n{indent}")), &text[end..]))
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
    let mut f = fs::File::open(p)?;
    let (list, version) = entries(&mut f)?;
    for e in list.iter().map(Vec::as_slice) {
        let name = name_of(e);
        let parts: Vec<&str> = name.split('/').collect();
        if !matches!(parts[..], ["mods", _, "meta.lsx"]) {
            continue;
        }
        let (at, packed, size, flags) = if version == 18 {
            let high = u16::from_le_bytes(number(e, 260)?) as u64;
            (u32_at(e, 256)? as u64 | high << 32, u32_at(e, 264)? as usize, u32_at(e, 268)? as usize, e[263])
        } else {
            (u64_at(e, 256)?, u64_at(e, 264)? as usize, u64_at(e, 272)? as usize, u32_at(e, 284)? as u8)
        };
        let data = part(&mut f, at, packed)?;
        let data = unpack(data, flags & 15, size)?;
        return Ok(Some(String::from_utf8_lossy(&data).into_owned()));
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
    fn broken_paks_are_refused() {
        let p = std::env::temp_dir().join(format!("linmods-pak-{}", std::process::id()));
        for bad in [&b"LSPK"[..], b"LSPK\x12\0\0\0\xff\xff\xff\xff\0\0\0\0\xff\xff\xff\xff", b"LSPK\x12\0\0\0\x14\0\0\0\0\0\0\0\x08\0\0\0\xff\xff\xff\xff\0\0\0\0", b"nothing of the kind, really"] {
            fs::write(&p, bad).unwrap();
            assert!(meta(&p).is_err());
        }
        fs::remove_file(p).unwrap();
    }
}
