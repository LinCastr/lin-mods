//! RimWorld: a mod does nothing until `ModsConfig.xml` lists it, and the order there matters. This puts the mods of the
//! app in it, each one after what it needs: what the mods say in `About.xml`, and the rules that the players keep
//! (github.com/RimSort/Community-Rules-Database, CC0). The user's own choices in the game stay.

use crate::folders::closed;
use crate::games::{Game, Loader};
use crate::problems::{Problem, Why};
use crate::records;
use anyhow::{Context, Result};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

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
}

/// The id of a mod and what its author says, for this version of the game ("1.6").
fn about(xml: &str, version: &str) -> Option<(String, Rules)> {
    let doc = roxmltree::Document::parse_with_options(xml.trim_start_matches('\u{feff}'), roxmltree::ParsingOptions { allow_dtd: true, ..Default::default() }).ok()?;
    let root = doc.root_element();
    let named = |n: &roxmltree::Node, name: &str| n.is_element() && n.tag_name().name().eq_ignore_ascii_case(name);
    let child = |name: &str| root.children().find(|n| named(n, name));
    let text = |n: roxmltree::Node| n.text().map(|t| t.trim().to_lowercase()).filter(|t| !t.is_empty());
    let id = child("packageId").and_then(text)?;
    let mut r = Rules::default();
    // The list for this version, or else the one for all.
    let list = |name: &str| {
        let own = child(&format!("{name}ByVersion")).and_then(|n| n.children().find(|v| named(v, &format!("v{version}"))));
        own.or(child(name)).into_iter().flat_map(|n| n.children().filter(|l| named(l, "li")).collect::<Vec<_>>()).collect::<Vec<_>>()
    };
    for name in ["loadAfter", "forceLoadAfter"] {
        r.after.extend(list(name).into_iter().filter_map(text));
    }
    for name in ["loadBefore", "forceLoadBefore"] {
        r.before.extend(list(name).into_iter().filter_map(text));
    }
    r.after.extend(list("modDependencies").iter().filter_map(|l| l.children().find(|n| named(n, "packageId")).and_then(text)));
    Some((id, r))
}

/// The rules of the players, by the id of the mod they are about.
fn community(json: &str) -> Result<HashMap<String, Rules>> {
    let v: serde_json::Value = serde_json::from_str(json)?;
    let ids = |v: &serde_json::Value| v.as_object().into_iter().flat_map(|m| m.keys()).map(|k| k.to_lowercase()).collect();
    let on = |v: &serde_json::Value| v["value"].as_bool() == Some(true);
    let all = v["rules"].as_object().context("rules")?;
    Ok(all.iter().map(|(id, r)| (id.to_lowercase(), Rules { after: ids(&r["loadAfter"]), before: ids(&r["loadBefore"]), first: on(&r["loadTop"]), last: on(&r["loadBottom"]) })).collect())
}

/// The same mods, moving only what a rule asks for: what goes before a mod is put there with it.
fn sorted(list: &[String], rules: &HashMap<String, Rules>) -> Vec<String> {
    let own = |id: &str| id == CORE || id.starts_with("ludeon.rimworld.");
    let rank = |id: &String| match rules.get(id) {
        _ if id == CORE => 0,
        _ if own(id) => 1,
        Some(r) if r.first => 2,
        Some(r) if r.last => 4,
        _ => 3,
    };
    let mut list = list.to_vec();
    list.sort_by_key(rank);
    let there: HashSet<&String> = list.iter().collect();
    let mut needs: HashMap<&String, Vec<&String>> = HashMap::new();
    for id in &list {
        let r = rules.get(id);
        needs.entry(id).or_default().extend(r.iter().flat_map(|r| &r.after).filter(|a| there.contains(a)));
        for after in r.iter().flat_map(|r| &r.before).filter_map(|b| there.get(b)) {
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
    let version = fs::read_to_string(g.dir().join("Version.txt")).unwrap_or_default();
    let version = version.trim().splitn(3, '.').take(2).collect::<Vec<_>>().join(".");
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
            // The game writes this after the ids of the ones from there, when there are two.
            add(&f, None, &|id| active.iter().any(|a| a.to_lowercase().trim_end_matches("_steam") == id));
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

fn write(g: &Game, again: bool) -> Result<()> {
    let mut recs = records::load(g.steam.appid);
    let is_about = |f: &str| matches!(f.to_lowercase().split('/').collect::<Vec<_>>()[..], ["mods", _, "about", "about.xml"]);
    let files: Vec<PathBuf> = recs.mods.iter().filter(|r| r.off.is_none()).flat_map(|r| &r.files).filter(|f| is_about(f) && records::is_safe(f)).map(|f| g.dir().join(f)).collect();
    if files.is_empty() && recs.listed.is_empty() {
        return Ok(());
    }
    // Without the file, this waits for "Play" after the game was open once.
    let Some(at) = config(g) else { return Ok(()) };
    let old = crate::fomod::decode(&fs::read(&at)?);
    let now = active(&old).with_context(|| at.display().to_string())?;
    let version = fs::read_to_string(g.dir().join("Version.txt")).unwrap_or_default();
    let version = version.trim().splitn(3, '.').take(2).collect::<Vec<_>>().join(".");
    let read = |f: &PathBuf| about(&crate::fomod::decode(&fs::read(f).ok()?), &version);
    let mut mine: Vec<String> = Vec::new();
    for (id, _) in files.iter().filter_map(read) {
        if !mine.contains(&id) {
            mine.push(id);
        }
    }
    let on = |id: &String| now.iter().any(|n| n.eq_ignore_ascii_case(id));
    // The order that the user gave them in the game stays until the mods change.
    if !again && mine == recs.listed {
        return Ok(());
    }
    let mut rules = fs::read_to_string(rules_file()).ok().and_then(|t| community(&t).ok()).unwrap_or_default();
    for (id, r) in ["Data", "Mods"].map(|d| g.dir().join(d)).into_iter().chain(workshop(g)).flat_map(|d| in_folder(&d).collect::<Vec<_>>()).filter_map(|f| read(&f)) {
        let all = rules.entry(id).or_default();
        all.after.extend(r.after);
        all.before.extend(r.before);
    }
    // One that the user turned off in the game stays off.
    let others = now.iter().filter(|n| !recs.listed.iter().chain(&mine).any(|m| m.eq_ignore_ascii_case(n))).cloned();
    let own = mine.iter().filter(|m| on(m) || !recs.listed.contains(m)).cloned();
    let new = sorted(&others.chain(own).collect::<Vec<_>>(), &rules);
    if new != now {
        closed(g)?;
        let text = with_active(&old, &new).with_context(|| at.display().to_string())?;
        let tmp = at.with_extension("xml.linmods");
        fs::write(&tmp, text)?;
        fs::rename(&tmp, &at)?;
    }
    recs.listed = mine;
    records::save(g.steam.appid, &recs)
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
        assert_eq!(about(xml, "1.6").unwrap(), ("ann.cool".into(), rules(&["new.one", "brrainz.harmony"])));
        assert_eq!(about(xml, "1.4").unwrap().1, rules(&["all.one", "brrainz.harmony"]));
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
