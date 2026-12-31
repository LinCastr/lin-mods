//! RimWorld: a mod does nothing until `ModsConfig.xml` lists it, and the order there matters. This puts the mods of the
//! app in it, each one after what it needs: what the mods say in `About.xml`, and the rules that the players keep
//! (github.com/RimSort/Community-Rules-Database, CC0). The user's own choices in the game stay.

use crate::folders::closed;
use crate::games::{Game, Loader};
use crate::load_order::Row;
use crate::partners::{All, Need, One};
use crate::problems::{Problem, Why};
use crate::records;
use crate::tmod::Changed;
use anyhow::{Context, Result};
use roxmltree::Node;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, SystemTime};

const FOLDER: &str = "Ludeon Studios/RimWorld by Ludeon Studios/Config";
const RULES: &str = "https://raw.githubusercontent.com/RimSort/Community-Rules-Database/main/communityRules.json";
const CORE: &str = "ludeon.rimworld";

pub fn applies(g: &Game) -> bool {
    g.loader == Loader::Files && g.def.is_some_and(|d| d.nexus.as_deref() == Some("rimworld"))
}

/// The game writes it the first time it opens.
fn config(g: &Game) -> Option<PathBuf> {
    let dir = match g.steam.uses_proton() {
        true => crate::plugins::user_dir(g)?.join("AppData/LocalLow"),
        false => crate::steam::home().join(".config/unity3d"),
    };
    Some(dir.join(FOLDER).join("ModsConfig.xml")).filter(|f| f.is_file())
}

/// What has to come before and after a mod, by their ids in lower case.
#[derive(Debug, Default, Clone, PartialEq)]
struct Rules {
    after: BTreeSet<String>,
    before: BTreeSet<String>,
    /// At the start, right after the game's own, or at the end.
    first: bool,
    last: bool,
    /// The ones it doesn't work with.
    against: BTreeSet<String>,
}

/// What a mod says about itself, for one version of the game.
#[derive(Debug, Default, Clone, PartialEq)]
struct About {
    /// In lowercase.
    id: String,
    name: String,
    rules: Rules,
    needs: Vec<Need>,
}

fn child<'a, 'b>(n: Node<'a, 'b>, name: &str) -> Option<Node<'a, 'b>> {
    n.children().find(|c| c.is_element() && c.tag_name().name().eq_ignore_ascii_case(name))
}

fn items<'a, 'b>(list: Option<Node<'a, 'b>>) -> Vec<Node<'a, 'b>> {
    list.into_iter().flat_map(|n| n.children().filter(|l| l.is_element() && l.tag_name().name().eq_ignore_ascii_case("li"))).collect()
}

/// `version`: "1.6".
fn about(xml: &str, version: &str) -> Option<About> {
    let doc = roxmltree::Document::parse_with_options(xml.trim_start_matches('\u{feff}'), roxmltree::ParsingOptions { allow_dtd: true, ..Default::default() }).ok()?;
    let root = doc.root_element();
    let exact = |n: Node| n.text().map(|t| t.trim().to_string()).filter(|t| !t.is_empty());
    let text = |n: Node| exact(n).map(|t| t.to_lowercase());
    let mut a = About { id: child(root, "packageId").and_then(text)?, ..Default::default() };
    a.name = child(root, "name").and_then(exact).unwrap_or_else(|| a.id.clone());
    // The list for this version, or else the one for all.
    let list = |name: &str| items(child(root, &format!("{name}ByVersion")).and_then(|n| child(n, &format!("v{version}"))).or(child(root, name)));
    let r = &mut a.rules;
    for name in ["loadAfter", "forceLoadAfter"] {
        r.after.extend(list(name).into_iter().filter_map(text));
    }
    for name in ["loadBefore", "forceLoadBefore"] {
        r.before.extend(list(name).into_iter().filter_map(text));
    }
    r.against.extend(list("incompatibleWith").into_iter().filter_map(text));
    for l in list("modDependencies") {
        let Some(id) = child(l, "packageId").and_then(text) else { continue };
        r.after.insert(id.clone());
        let name = child(l, "displayName").and_then(exact).unwrap_or_else(|| id.clone());
        // "steam://url/CommunityFilePage/2009463077", or the page itself.
        let steam = child(l, "steamWorkshopUrl").and_then(exact).and_then(|u| u.rsplit(['/', '=']).find_map(|n| n.parse().ok()));
        let other = child(l, "downloadUrl").and_then(exact).filter(|u| u.starts_with("https://"));
        let ids = std::iter::once(id).chain(items(child(l, "alternativePackageIds")).into_iter().filter_map(text)).collect();
        a.needs.push(Need { ids, name, page: steam.map(crate::workshop::page).or(other) });
    }
    Some(a)
}

/// The same of a file, read again only when it changes: the window asks often, and there can be hundreds.
fn about_of(f: &Path, version: &str) -> Option<Arc<About>> {
    type Known = HashMap<PathBuf, (SystemTime, String, Option<Arc<About>>)>;
    static KNOWN: Mutex<Option<Known>> = Mutex::new(None);
    let made = fs::metadata(f).and_then(|m| m.modified()).ok()?;
    let known = || KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some((t, v, a)) = known().get_or_insert_default().get(f)
        && (*t, v.as_str()) == (made, version)
    {
        return a.clone();
    }
    let a = fs::read(f).ok().and_then(|b| about(&crate::fomod::decode(&b), version)).map(Arc::new);
    known().get_or_insert_default().insert(f.into(), (made, version.into(), a.clone()));
    a
}

/// The version of the game that is installed: "1.6".
fn version(g: &Game) -> String {
    let v = fs::read_to_string(g.dir().join("Version.txt")).unwrap_or_default();
    v.trim().splitn(3, '.').take(2).collect::<Vec<_>>().join(".")
}

/// The game writes this after the ids of the ones from the Workshop, when there are two with the same.
const FROM_STEAM: &str = "_steam";

fn bare(id: &str) -> String {
    let id = id.to_lowercase();
    id.strip_suffix(FROM_STEAM).map(String::from).unwrap_or(id)
}

fn is_games(id: &str) -> bool {
    id == CORE || id.starts_with("ludeon.rimworld.")
}

/// The rules of the players, by the id of the mod they are about.
fn community(json: &str) -> Result<HashMap<String, Rules>> {
    let v: serde_json::Value = serde_json::from_str(json)?;
    let ids = |v: &serde_json::Value| v.as_object().into_iter().flat_map(|m| m.keys()).map(|k| k.to_lowercase()).collect();
    let on = |v: &serde_json::Value| v["value"].as_bool() == Some(true);
    let all = v["rules"].as_object().context("rules")?;
    Ok(all.iter().map(|(id, r)| (id.to_lowercase(), Rules { after: ids(&r["loadAfter"]), before: ids(&r["loadBefore"]), first: on(&r["loadTop"]), last: on(&r["loadBottom"]), against: ids(&r["incompatibleWith"]) })).collect())
}

/// The same mods, moving only what a rule asks for: what goes before a mod is put there with it.
fn sorted(list: &[String], rules: &HashMap<String, Rules>) -> Vec<String> {
    let rank = |id: &String| match rules.get(&bare(id)) {
        _ if id == CORE => 0,
        _ if is_games(id) => 1,
        Some(r) if r.first => 2,
        Some(r) if r.last => 4,
        _ => 3,
    };
    let mut list = list.to_vec();
    list.sort_by_key(rank);
    let there: HashMap<String, &String> = list.iter().map(|id| (bare(id), id)).collect();
    let mut needs: HashMap<&String, Vec<&String>> = HashMap::new();
    for id in &list {
        let r = rules.get(&bare(id));
        needs.entry(id).or_default().extend(r.iter().flat_map(|r| &r.after).filter_map(|a| there.get(a).copied()));
        for after in r.iter().flat_map(|r| &r.before).filter_map(|b| there.get(b).copied()) {
            needs.entry(after).or_default().push(id);
        }
    }
    let mut done: HashSet<&String> = HashSet::new();
    let mut out: Vec<String> = Vec::new();
    // Without calling itself: a list can have a thousand mods. In a circle, the first one of the list goes first.
    for id in &list {
        let mut stack = vec![(id, false)];
        while let Some((id, ready)) = stack.pop() {
            if ready {
                out.push(id.clone());
            } else if done.insert(id) {
                stack.push((id, true));
                let mut before: Vec<&String> = needs[id].iter().copied().filter(|n| !done.contains(n)).collect();
                before.sort_by_key(|n| std::cmp::Reverse(list.iter().position(|l| l == *n)));
                stack.extend(before.into_iter().map(|n| (n, false)));
            }
        }
    }
    out
}

/// `activeMods` of the file, and the file with another list in its place.
fn active(xml: &str) -> Option<Vec<String>> {
    let doc = roxmltree::Document::parse(xml.trim_start_matches('\u{feff}')).ok()?;
    let list = doc.root_element().children().find(|n| n.has_tag_name("activeMods"))?;
    Some(list.children().filter(|n| n.has_tag_name("li")).filter_map(|n| Some(n.text()?.trim().to_string())).collect())
}

fn with_active(xml: &str, ids: &[String]) -> Option<String> {
    let end = if xml.contains("\r\n") { "\r\n" } else { "\n" };
    let start = xml.find("<activeMods>")? + "<activeMods>".len();
    let stop = start + xml[start..].find("</activeMods>")?;
    let escape = |t: &str| t.replace('&', "&amp;").replace('<', "&lt;");
    let list: String = ids.iter().map(|i| format!("    <li>{}</li>{end}", escape(i))).collect();
    Some(format!("{}{end}{list}  {}", &xml[..start], &xml[stop..]))
}

fn rules_file() -> PathBuf {
    crate::meta::cache_root().join("rimworld-rules.json")
}

/// Gets the rules of the players, at most once a day. True: there were none before.
fn learn() -> Result<bool> {
    let at = rules_file();
    let fresh = |age: u64| fs::metadata(&at).and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|e| e.as_secs() < age));
    if fresh(24 * 3600) {
        return Ok(false);
    }
    // Tests answer in the site's place.
    let test = if cfg!(debug_assertions) { std::env::var("LINMODS_GITHUB").ok().map(|b| b + "/communityRules.json") } else { None };
    let text = crate::fetch::agent().get(&test.unwrap_or_else(|| RULES.into())).timeout(Duration::from_secs(20)).call()?.into_string()?;
    community(&text)?;
    let first = !at.is_file();
    fs::create_dir_all(crate::meta::cache_root())?;
    let tmp = at.with_extension("part");
    fs::write(&tmp, text)?;
    fs::rename(&tmp, &at)?;
    Ok(first)
}

/// Before "Play": the rules, which the changes of mods don't wait for.
pub fn before_play(g: &Game) -> Result<()> {
    if !applies(g) || !learn().inspect_err(|e| crate::log::line(&format!("rules of RimWorld: {e:#}"))).unwrap_or(false) {
        return Ok(());
    }
    let _lock = records::lock(g.steam.appid)?;
    write(g, true)
}

// ---- Mods that others go on with --------------------------------------------------------

/// The list that the mod Use This Instead reads (MIT): mods whose authors left, and the ones that took their place.
const REPLACED: &str = "https://raw.githubusercontent.com/emipa606/UseThisInstead/main/replacements.json.gz";

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct Replaced {
    old_workshop_id: String,
    old_package_id: String,
    new_workshop_id: String,
    new_name: String,
    new_author: String,
    new_versions: Vec<String>,
}

/// The list, asked for once a week.
fn replacements() -> Result<Vec<Replaced>> {
    let at = crate::meta::cache_root().join("rimworld-replaced.json");
    let fresh = fs::metadata(&at).and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|e| e.as_secs() < 7 * 24 * 3600));
    if !fresh {
        let test = if cfg!(debug_assertions) { std::env::var("LINMODS_GITHUB").ok().map(|b| b + "/replacements.json.gz") } else { None };
        let got = (|| {
            let answer = crate::fetch::agent().get(&test.unwrap_or_else(|| REPLACED.into())).timeout(Duration::from_secs(20)).call()?;
            let mut text = String::new();
            // It has 2 MB.
            let whole = std::io::Read::take(flate2::read::GzDecoder::new(answer.into_reader()), 64 << 20);
            std::io::Read::read_to_string(&mut { whole }, &mut text)?;
            read_replaced(&text)?;
            fs::create_dir_all(crate::meta::cache_root())?;
            let tmp = at.with_extension("part");
            fs::write(&tmp, text)?;
            Ok::<_, anyhow::Error>(fs::rename(&tmp, &at)?)
        })();
        // The one from before still helps.
        if let Err(e) = got
            && !at.is_file()
        {
            return Err(e);
        }
    }
    read_replaced(&fs::read_to_string(&at)?)
}

fn read_replaced(text: &str) -> Result<Vec<Replaced>> {
    let v: serde_json::Value = serde_json::from_str(text)?;
    // One that is written in another way is left out.
    Ok(v["rules"].as_array().context("rules")?.iter().filter_map(|r| serde_json::from_value(r.clone()).ok()).collect())
}

/// Name, id and whether the author says that the mod is for this version of the game.
fn made_for(xml: &str, version: &str) -> Option<(String, String, bool)> {
    let doc = roxmltree::Document::parse_with_options(xml.trim_start_matches('\u{feff}'), roxmltree::ParsingOptions { allow_dtd: true, ..Default::default() }).ok()?;
    let child = |name: &str| doc.root_element().children().find(|n| n.is_element() && n.tag_name().name().eq_ignore_ascii_case(name));
    let text = |name: &str| child(name).and_then(|n| n.text()).map(|t| t.trim().to_string()).unwrap_or_default();
    let versions = child("supportedVersions")?;
    Some((text("name"), text("packageId").to_lowercase(), versions.children().filter_map(|n| n.text()).any(|t| t.trim() == version)))
}

/// The mods in use that weren't made for the installed version, when somebody goes on with them.
pub fn replaced(g: &Game) -> Vec<Problem> {
    if !applies(g) {
        return Vec::new();
    }
    let version = version(g);
    if version.is_empty() {
        return Vec::new();
    }
    let read = |f: &Path| made_for(&crate::fomod::decode(&fs::read(f).ok()?), &version);
    let recs = records::load(g.steam.appid);
    // The name in the list, the folder and what the mod says.
    let mut old: Vec<(String, String, String)> = Vec::new();
    let mut add = |f: &Path, name: Option<&String>, on: &dyn Fn(&str) -> bool| {
        if let Some((own, id, false)) = read(f)
            && on(&id)
        {
            let folder = f.parent().and_then(Path::parent).and_then(Path::file_name).unwrap_or_default().to_string_lossy().to_string();
            old.push((name.cloned().unwrap_or(own), folder, id));
        }
    };
    for r in recs.mods.iter().filter(|r| r.off.is_none()) {
        for f in r.files.iter().filter(|f| f.to_lowercase().ends_with("/about/about.xml") && records::is_safe(f)) {
            add(&g.dir().join(f), Some(&r.name), &|_| true);
        }
    }
    let active = config(g).and_then(|c| active(&crate::fomod::decode(&fs::read(c).ok()?))).unwrap_or_default();
    if let Some(workshop) = workshop(g) {
        for f in in_folder(&workshop) {
            add(&f, None, &|id| active.iter().any(|a| bare(a) == id));
        }
    }
    if old.is_empty() {
        return Vec::new();
    }
    let list = match replacements() {
        Ok(l) => l,
        Err(e) => {
            crate::log::line(&format!("replaced mods of RimWorld: {e:#}"));
            return Vec::new();
        }
    };
    let newer = |folder: &str, id: &str| {
        let same = |r: &&Replaced| r.old_workshop_id == folder || !r.old_package_id.is_empty() && r.old_package_id.eq_ignore_ascii_case(id);
        list.iter().filter(same).find(|r| r.new_versions.contains(&version) && r.new_workshop_id.bytes().all(|b| b.is_ascii_digit()))
    };
    let page = |r: &Replaced| format!("https://steamcommunity.com/sharedfiles/filedetails/?id={}", r.new_workshop_id);
    old.into_iter().filter_map(|(name, folder, id)| newer(&folder, &id).map(|r| Problem { name, why: Why::Replaced(version.clone(), format!("{} ({})", r.new_name, r.new_author), page(r)) })).collect()
}

/// The folder of the Steam Workshop, where the game reads the mods from.
fn workshop(g: &Game) -> Option<PathBuf> {
    g.dir().parent().and_then(Path::parent).map(|s| s.join("workshop/content").join(g.steam.appid.to_string()))
}

/// The caller holds the game's lock.
pub fn sync(g: &Game) -> Result<()> {
    write(g, false)
}

/// `About.xml` of the mods in a folder.
fn in_folder(dir: &Path) -> impl Iterator<Item = PathBuf> {
    let inner = |d: &Path, name: &str| fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.path()).find(|p| p.file_name().is_some_and(|n| n.eq_ignore_ascii_case(name)));
    fs::read_dir(dir).into_iter().flatten().flatten().filter_map(move |e| inner(&inner(&e.path(), "About")?, "About.xml"))
}

fn is_about(f: &str) -> bool {
    matches!(f.to_lowercase().split('/').collect::<Vec<_>>()[..], ["mods", _, "about", "about.xml"]) && records::is_safe(f)
}

/// A mod that the game finds.
struct Found {
    /// What the list calls it.
    key: String,
    about: Arc<About>,
    /// Its number in the Workshop.
    item: Option<u64>,
}

fn found(g: &Game, version: &str) -> Vec<Found> {
    let here = ["Data", "Mods"].into_iter().flat_map(|d| in_folder(&g.dir().join(d)).collect::<Vec<_>>());
    let mut out: Vec<Found> = here.filter_map(|f| about_of(&f, version)).map(|a| Found { key: a.id.clone(), about: a, item: None }).collect();
    let ids: HashSet<String> = out.iter().map(|f| f.key.clone()).collect();
    for f in workshop(g).iter().flat_map(|d| in_folder(d)) {
        let item = f.parent().and_then(Path::parent).and_then(Path::file_name).and_then(|n| n.to_str()?.parse().ok());
        if let (Some(a), Some(_)) = (about_of(&f, version), item) {
            let key = if ids.contains(&a.id) { format!("{}{FROM_STEAM}", a.id) } else { a.id.clone() };
            out.push(Found { key, about: a, item });
        }
    }
    out
}

/// The key of what is in the list, which can have another letter case, or say that it is from the Workshop with only one there.
fn key_of(entry: &str, all: &HashMap<String, &Found>) -> String {
    let id = entry.to_lowercase();
    if all.contains_key(&id) { id } else { Some(bare(&id)).filter(|b| all.contains_key(b)).unwrap_or(id) }
}

/// The list without "_steam" in the names of the mods that are there only once now: the game wouldn't find them.
fn tidy(list: &[String], all: &[Found]) -> Vec<String> {
    let keys: HashSet<&str> = all.iter().map(|f| f.key.as_str()).collect();
    let once = |id: &String| Some(bare(id)).filter(|b| !keys.contains(id.to_lowercase().as_str()) && b.len() < id.len() && keys.contains(b.as_str()));
    list.iter().map(|id| once(id).unwrap_or_else(|| id.clone())).collect()
}

/// The rules of the players, with what the mods say. What the user chose is stronger than both.
fn rules(all: &[Found], own: &BTreeSet<(String, String)>) -> HashMap<String, Rules> {
    let mut rules = fs::read_to_string(rules_file()).ok().and_then(|t| community(&t).ok()).unwrap_or_default();
    for f in all {
        let r = rules.entry(f.about.id.clone()).or_default();
        r.after.extend(f.about.rules.after.iter().cloned());
        r.before.extend(f.about.rules.before.iter().cloned());
        r.against.extend(f.about.rules.against.iter().cloned());
    }
    with_own(&mut rules, own);
    rules
}

fn with_own(rules: &mut HashMap<String, Rules>, own: &BTreeSet<(String, String)>) {
    for (first, then) in own {
        let r = rules.entry(first.clone()).or_default();
        r.after.remove(then);
        r.before.insert(then.clone());
        rules.entry(then.clone()).or_default().before.remove(first);
    }
}

/// The game's list as it is: where, the text and the mods.
fn open(at: &Path) -> Result<(String, Vec<String>)> {
    let text = crate::fomod::decode(&fs::read(at).with_context(|| at.display().to_string())?);
    let now = active(&text).with_context(|| at.display().to_string())?;
    Ok((text, now))
}

/// Writes another list. False: it is the same.
fn put(g: &Game, at: &Path, (text, now): &(String, Vec<String>), new: &[String]) -> Result<bool> {
    if new == now {
        return Ok(false);
    }
    closed(g)?;
    let text = with_active(text, new).with_context(|| at.display().to_string())?;
    let tmp = at.with_extension("xml.linmods");
    fs::write(&tmp, text)?;
    fs::rename(&tmp, at)?;
    Ok(true)
}

fn write(g: &Game, again: bool) -> Result<()> {
    let mut recs = records::load(g.steam.appid);
    let files: Vec<PathBuf> = recs.mods.iter().filter(|r| r.off.is_none()).flat_map(|r| &r.files).filter(|f| is_about(f)).map(|f| g.dir().join(f)).collect();
    if files.is_empty() && recs.listed.is_empty() {
        return Ok(());
    }
    // Without the file, this waits for "Play" after the game was open once.
    let Some(at) = config(g) else { return Ok(()) };
    let old = open(&at)?;
    let now = &old.1;
    let version = version(g);
    let mut mine: Vec<String> = Vec::new();
    for a in files.iter().filter_map(|f| about_of(f, &version)) {
        if !mine.contains(&a.id) {
            mine.push(a.id.clone());
        }
    }
    let on = |id: &String| now.iter().any(|n| n.eq_ignore_ascii_case(id));
    // The order that the user gave them in the game stays until the mods change.
    if !again && mine == recs.listed {
        return Ok(());
    }
    // The ones that are there keep their places. One that the user turned off in the game stays off.
    let gone = |n: &&String| recs.listed.iter().any(|m| m.eq_ignore_ascii_case(n)) && !mine.iter().any(|m| m.eq_ignore_ascii_case(n));
    let come = mine.iter().filter(|m| !on(m) && !recs.listed.contains(m));
    let all = found(g, &version);
    let new = sorted(&tidy(&now.iter().filter(|n| !gone(n)).chain(come).cloned().collect::<Vec<_>>(), &all), &rules(&all, &recs.own_order));
    put(g, &at, &old, &new)?;
    recs.listed = mine;
    records::save(g.steam.appid, &recs)
}

// ---- The mods of the Workshop --------------------------------------------------------

pub fn never_open(g: &Game) -> String {
    tr!("open {} once so it creates its list of mods, then press Play here", "abra {} uma vez para ele criar a lista de mods e depois use o Jogar daqui", g.steam.name)
}

/// The mods of the Workshop, by their numbers: what the list calls each one, and whether it is on.
pub fn switches(g: &Game) -> HashMap<u64, (String, bool)> {
    let Some(now) = list(g) else { return HashMap::new() };
    let all = found(g, &version(g));
    let by_key: HashMap<String, &Found> = all.iter().map(|f| (f.key.clone(), f)).collect();
    let on: HashSet<String> = now.iter().map(|n| key_of(n, &by_key)).collect();
    all.iter().filter_map(|f| Some((f.item?, (f.key.clone(), on.contains(&f.key))))).collect()
}

/// Turns a mod on, with the ones it needs, or off, with the ones that need it, and puts them in order. The mods of the
/// app that need it stay: they have a switch of their own.
pub fn switch(g: &Game, name: &str, on: bool) -> Result<Changed> {
    let _lock = records::lock(g.steam.appid)?;
    let at = config(g).with_context(|| never_open(g))?;
    let old = open(&at)?;
    let version = version(g);
    let all = found(g, &version);
    let by_key: HashMap<String, &Found> = all.iter().map(|f| (f.key.clone(), f)).collect();
    let this = by_key.get(&name.to_lowercase()).with_context(|| tr!("mod not found: {id}", "mod não encontrado: {id}", id = name))?;
    let mut new: Vec<(String, String)> = old.1.iter().map(|n| (key_of(n, &by_key), n.clone())).collect();
    let mut out = Changed::default();
    if on {
        let mut left = vec![*this];
        while let Some(f) = left.pop() {
            if new.iter().any(|(k, _)| *k == f.key) {
                continue;
            }
            new.push((f.key.clone(), f.key.clone()));
            if f.key != this.key {
                out.also.push(f.about.name.clone());
            }
            for n in &f.about.needs {
                if new.iter().any(|(k, _)| n.ids.contains(&bare(k))) {
                    continue;
                }
                match n.ids.iter().find_map(|i| all.iter().find(|f| f.about.id == *i)) {
                    Some(f) => left.push(f),
                    None if out.missing.contains(&n.name) => {}
                    None => out.missing.push(n.name.clone()),
                }
            }
        }
    } else {
        let recs = records::load(g.steam.appid);
        let mine: HashSet<String> = recs.mods.iter().filter(|r| r.off.is_none()).flat_map(|r| &r.files).filter(|f| is_about(f)).filter_map(|f| Some(about_of(&g.dir().join(f), &version)?.id.clone())).collect();
        new.retain(|(k, _)| *k != this.key);
        let mut gone = vec![this.about.id.clone()];
        while let Some(id) = gone.pop() {
            let there: HashSet<String> = new.iter().map(|(k, _)| bare(k)).collect();
            let lost = |k: &String| by_key.get(k).is_some_and(|f| !mine.contains(k) && f.about.needs.iter().any(|n| n.ids.contains(&id) && !n.ids.iter().any(|i| there.contains(i))));
            for f in new.iter().filter(|(k, _)| lost(k)).map(|(k, _)| by_key[k]).collect::<Vec<_>>() {
                new.retain(|(k, _)| *k != f.key);
                out.also.push(f.about.name.clone());
                gone.push(f.about.id.clone());
            }
        }
    }
    let new: Vec<String> = new.into_iter().map(|(_, n)| n).collect();
    let new = tidy(&new, &all);
    put(g, &at, &old, &if on { sorted(&new, &rules(&all, &records::load(g.steam.appid).own_order)) } else { new })?;
    Ok(out)
}

/// Puts the whole list in order, moving only what the mods and the rules of the players ask. The list of before stays in
/// `ModsConfig.xml.bak`. False: nothing had to move.
pub fn sort(g: &Game) -> Result<bool> {
    if let Err(e) = learn() {
        crate::log::line(&format!("rules of RimWorld: {e:#}"));
    }
    let _lock = records::lock(g.steam.appid)?;
    let at = config(g).with_context(|| never_open(g))?;
    let old = open(&at)?;
    let all = found(g, &version(g));
    let new = sorted(&tidy(&old.1, &all), &rules(&all, &records::load(g.steam.appid).own_order));
    if new == old.1 {
        return Ok(false);
    }
    closed(g)?;
    fs::copy(&at, at.with_extension("xml.bak"))?;
    put(g, &at, &old, &new)
}

// ---- The order, by hand ---------------------------------------------------------------

/// The mods that the game loads, the first one first.
pub fn rows(g: &Game) -> Option<Vec<Row>> {
    let now = list(g)?;
    let recs = records::load(g.steam.appid);
    let all = found(g, &version(g));
    let by_key: HashMap<String, &Found> = all.iter().map(|f| (f.key.clone(), f)).collect();
    let names = names(g, &recs, &all);
    let name = |id: &str| names.get(id).cloned().unwrap_or_else(|| id.to_string());
    let there: HashSet<String> = now.iter().map(|n| bare(n)).collect();
    let row = |n: String| {
        let id = bare(&n);
        let note = match by_key.get(&key_of(&n, &by_key)) {
            None if !is_games(&id) => tr!("not installed", "não instalado"),
            _ => {
                let after: Vec<String> = recs.own_order.iter().filter(|(a, b)| *a == id && there.contains(b)).map(|(_, b)| name(b)).collect();
                if after.is_empty() { String::new() } else { tr!("you put it before {}", "você pôs antes de {}", crate::load_order::few(&after)) }
            }
        };
        Row { name: name(&id), fixed: is_games(&id), note, id: n }
    };
    Some(now.into_iter().map(row).collect())
}

/// The names by their ids, as in the app's list for the mods that are of it.
fn names(g: &Game, recs: &records::Records, all: &[Found]) -> HashMap<String, String> {
    let version = version(g);
    let mut out: HashMap<String, String> = all.iter().map(|f| (f.about.id.clone(), f.about.name.clone())).collect();
    for r in recs.mods.iter().filter(|r| r.off.is_none()) {
        out.extend(r.files.iter().filter(|f| is_about(f)).filter_map(|f| Some((about_of(&g.dir().join(f), &version)?.id.clone(), r.name.clone()))));
    }
    out
}

/// Puts a mod in the place `to` (from 0). It stays there when the others are put in order.
pub fn move_to(g: &Game, id: &str, to: usize) -> Result<()> {
    let _lock = records::lock(g.steam.appid)?;
    let at = config(g).with_context(|| never_open(g))?;
    let old = open(&at)?;
    let from = old.1.iter().position(|n| n.eq_ignore_ascii_case(id)).filter(|_| !is_games(&bare(id))).with_context(|| tr!("mod not found: {id}", "mod não encontrado: {id}"))?;
    let mut new = old.1.clone();
    let this = new.remove(from);
    let to = to.min(new.len());
    new.insert(to, this);
    let mut recs = records::load(g.steam.appid);
    let all = found(g, &version(g));
    recs.own_order = chosen(&new, from, to, &recs.own_order, |own| rules(&all, own));
    if put(g, &at, &old, &new)? {
        records::save(g.steam.appid, &recs)?;
    }
    Ok(())
}

/// What the user wants after moving a mod from one place to another: only what the rules would undo is kept.
fn chosen(new: &[String], from: usize, to: usize, own: &BTreeSet<(String, String)>, rules: impl Fn(&BTreeSet<(String, String)>) -> HashMap<String, Rules>) -> BTreeSet<(String, String)> {
    let this = bare(&new[to]);
    // The ones it went over.
    let over = if from < to { from..to } else { to + 1..from + 1 };
    let pairs: Vec<(String, String)> = new[over].iter().map(|o| if from < to { (bare(o), this.clone()) } else { (this.clone(), bare(o)) }).collect();
    let mut own: BTreeSet<(String, String)> = own.iter().filter(|(a, b)| !pairs.contains(&(b.clone(), a.clone()))).cloned().collect();
    // Each one that is kept can show another that was behind it, but there is an end to them.
    for _ in 0..=pairs.len() {
        let rules = rules(&own);
        let then = sorted(new, &rules);
        let place: HashMap<String, usize> = then.iter().enumerate().map(|(i, n)| (bare(n), i)).collect();
        let undone: Vec<_> = pairs.iter().filter(|(a, b)| place[a] > place[b] && !own.contains(&(a.clone(), b.clone()))).cloned().collect();
        if undone.is_empty() {
            break;
        }
        // The ones that a rule names, or else all: the others can come along with them.
        let says = |(a, b): &&(String, String)| rules.get(a).is_some_and(|r| r.after.contains(b)) || rules.get(b).is_some_and(|r| r.before.contains(a));
        let named: Vec<_> = undone.iter().filter(says).cloned().collect();
        own.extend(if named.is_empty() { undone } else { named });
    }
    own
}

/// Forgets what the user chose: the mods go back to where the rules put them.
pub fn forget(g: &Game) -> Result<()> {
    {
        let _lock = records::lock(g.steam.appid)?;
        let mut recs = records::load(g.steam.appid);
        recs.own_order.clear();
        records::save(g.steam.appid, &recs)?;
    }
    sort(g).map(|_| ())
}

/// What is on, in order. `None` in the other games, and before the game was open once.
pub fn list(g: &Game) -> Option<Vec<String>> {
    let at = config(g).filter(|_| applies(g))?;
    open(&at).inspect_err(|e| crate::log::line(&format!("{e:#}"))).ok().map(|(_, now)| now)
}

/// Of a list, only what is the game's own: Core and the expansions.
pub fn without_mods(list: Vec<String>) -> Vec<String> {
    list.into_iter().filter(|id| is_games(&id.to_lowercase())).collect()
}

/// The list of a profile, without the mods that aren't there any more. The caller holds the game's lock.
pub fn set(g: &Game, list: &[String]) -> Result<()> {
    let Some(at) = config(g).filter(|_| applies(g)) else { return Ok(()) };
    let all = found(g, &version(g));
    let by_key: HashMap<String, &Found> = all.iter().map(|f| (f.key.clone(), f)).collect();
    let new: Vec<String> = list.iter().filter(|id| is_games(&id.to_lowercase()) || by_key.contains_key(&key_of(id, &by_key))).cloned().collect();
    put(g, &at, &open(&at)?, &tidy(&new, &all)).map(|_| ())
}

/// The mods in use, and what each says about the others.
pub fn partners(g: &Game) -> Option<All> {
    if !applies(g) {
        return None;
    }
    let version = version(g);
    let all = found(g, &version);
    let by_key: HashMap<String, &Found> = all.iter().map(|f| (f.key.clone(), f)).collect();
    let recs = records::load(g.steam.appid);
    // By the names in the app's list.
    let (mut mine, mut off) = (HashMap::new(), BTreeMap::new());
    for r in &recs.mods {
        for f in r.files.iter().filter(|f| is_about(f)) {
            match &r.off {
                None => mine.extend(about_of(&g.dir().join(f), &version).map(|a| (a.id.clone(), r.name.clone()))),
                Some(at) => off.extend(about_of(&g.dir().join(at).join(f), &version).map(|a| (a.id.clone(), r.name.clone()))),
            }
        }
    }
    // Before the game was open once, the ones that it will find.
    let now: BTreeSet<String> = match list(g) {
        Some(now) => now.iter().map(|n| key_of(n, &by_key)).collect(),
        None => all.iter().filter(|f| f.item.is_none()).map(|f| f.key.clone()).collect(),
    };
    let rules = rules(&all, &recs.own_order);
    let mut on = Vec::new();
    for f in &all {
        let (id, name) = (f.about.id.clone(), mine.get(&f.key).unwrap_or(&f.about.name).clone());
        if now.contains(&f.key) {
            on.push(One { needs: f.about.needs.clone(), against: rules.get(&id).map(|r| r.against.clone()).unwrap_or_default(), id, name });
        } else {
            off.insert(id, name);
        }
    }
    Some((on, off))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(l: &[&str]) -> Vec<String> {
        l.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn reads_what_a_mod_says() {
        let xml = "\u{feff}<?xml version=\"1.0\"?><ModMetaData><name>x</name><packageId>Ann.Cool</packageId><loadAfter><li>All.One</li></loadAfter><loadAfterByVersion><v1.5><li>Old.One</li></v1.5><v1.6><li>New.One</li></v1.6></loadAfterByVersion><loadBefore><li>Late</li></loadBefore><modDependencies><li><packageId>brrainz.Harmony</packageId><displayName>Harmony</displayName></li></modDependencies></ModMetaData>";
        let rules = |after: &[&str]| Rules { after: v(after).into_iter().collect(), before: ["late".to_string()].into(), ..Default::default() };
        let got = about(xml, "1.6").unwrap();
        assert_eq!((got.id.as_str(), got.name.as_str(), got.rules), ("ann.cool", "x", rules(&["new.one", "brrainz.harmony"])));
        assert_eq!(about(xml, "1.4").unwrap().rules, rules(&["all.one", "brrainz.harmony"]));
        let xml = "<ModMetaData><packageId>a.b</packageId><incompatibleWith><li>Foe.One</li></incompatibleWith><modDependencies><li><packageId>One.X</packageId><displayName>One</displayName><steamWorkshopUrl>steam://url/CommunityFilePage/77</steamWorkshopUrl><alternativePackageIds><li>Two.X</li></alternativePackageIds></li><li><packageId>c</packageId><downloadUrl>http://c</downloadUrl></li></modDependencies></ModMetaData>";
        let got = about(xml, "1.6").unwrap();
        assert_eq!(got.needs, [Need { ids: v(&["one.x", "two.x"]), name: "One".into(), page: Some(crate::workshop::page(77)) }, Need { ids: v(&["c"]), name: "c".into(), page: None }]);
        assert_eq!(got.rules.against, ["foe.one".to_string()].into());
        assert!(about("<a>", "1.6").is_none() && about("<ModMetaData/>", "1.6").is_none());
    }

    #[test]
    fn moves_only_what_the_rules_ask() {
        let rules = community(r#"{"timestamp":1,"rules":{
            "Harmony":{"loadBefore":{"ludeon.rimworld":{"name":"Core"}}},
            "lib":{"loadTop":{"value":true}}, "textures":{"loadBottom":{"value":true,"comment":"x"}},
            "b":{"loadAfter":{"d":{},"nothere":{}}}, "x":{"loadAfter":{"y":{}}}, "y":{"loadAfter":{"x":{}}}}}"#).unwrap();
        let list = v(&["ludeon.rimworld", "a", "ludeon.rimworld.royalty", "textures", "b", "c", "d", "lib", "harmony", "x", "y"]);
        let new = sorted(&list, &rules);
        assert_eq!(new, v(&["harmony", "ludeon.rimworld", "ludeon.rimworld.royalty", "lib", "a", "d", "b", "c", "y", "x", "textures"]));
        assert_eq!(sorted(&new, &rules).len(), new.len());
        assert_eq!(sorted(&v(&["b", "a"]), &HashMap::new()), v(&["b", "a"]));
        assert_eq!(sorted(&v(&["b_steam", "d"]), &rules), v(&["d", "b_steam"]));
    }

    #[test]
    fn what_the_user_puts_somewhere_stays_there() {
        let base = || community(r#"{"rules":{"b":{"loadAfter":{"a":{}}},"top":{"loadTop":{"value":true}},"end":{"loadBottom":{"value":true}}}}"#).unwrap();
        let rules = |own: &BTreeSet<(String, String)>| {
            let mut r = base();
            with_own(&mut r, own);
            r
        };
        let pair = |a: &str, b: &str| (a.to_string(), b.to_string());
        let none = BTreeSet::new();
        // From, to, and the list after it.
        let own = chosen(&v(&["ludeon.rimworld", "top", "b", "a", "x", "end"]), 3, 2, &none, rules);
        assert_eq!(own, [pair("b", "a")].into());
        // Back to where it was: nothing is left.
        assert!(chosen(&v(&["ludeon.rimworld", "top", "a", "b", "x", "end"]), 2, 3, &own, rules).is_empty());
        // Where no rule says anything there is nothing to keep.
        assert!(chosen(&v(&["ludeon.rimworld", "top", "x", "a", "b", "end"]), 4, 2, &none, rules).is_empty());
        for (list, from, to) in [
            (v(&["ludeon.rimworld", "x", "top", "a", "b", "end"]), 4, 1),
            (v(&["ludeon.rimworld", "a", "b", "x", "top", "end"]), 1, 4),
            (v(&["x", "ludeon.rimworld", "top", "a", "b", "end"]), 4, 0),
            (v(&["ludeon.rimworld", "end", "top", "a", "b", "x"]), 5, 1),
            (v(&["b", "ludeon.rimworld", "top", "a", "x", "end"]), 3, 0),
        ] {
            let own = chosen(&list, from, to, &none, rules);
            assert_eq!(sorted(&list, &rules(&own)), list, "{own:?}");
        }
    }

    #[test]
    fn changes_only_the_list() {
        let xml = "<?xml version=\"1.0\"?>\n<ModsConfigData>\n  <version>1.6</version>\n  <activeMods>\n    <li>ludeon.rimworld</li>\n  </activeMods>\n  <knownExpansions>\n    <li>x</li>\n  </knownExpansions>\n</ModsConfigData>";
        assert_eq!(active(xml).unwrap(), ["ludeon.rimworld"]);
        assert_eq!(with_active(xml, &v(&["ludeon.rimworld"])).unwrap(), xml);
        let new = with_active(xml, &v(&["a&b", "c"])).unwrap();
        assert_eq!(active(&new).unwrap(), ["a&b", "c"]);
        assert!(new.contains("<li>x</li>"));
    }
}
