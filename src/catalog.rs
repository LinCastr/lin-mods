//! Sites that give their whole list at once and need no key: CKAN's (Kerbal Space Program), ficsit.app (Satisfactory),
//! the modlinks of Hollow Knight, and BeatMods (Beat Saber) and Geode (Geometry Dash), which have a list for each version
//! of the game. In the records their mods are pages of a domain of their own, as GameBanana's are. They go by names, and
//! the records by numbers: here a number is made of the name.

use crate::browse::{Listing, Sort};
use crate::deps::{Missing, Needed};
use crate::games::{Game, Loader};
use crate::mods::{self, Source};
use crate::records::{NexusSource, Record};
use crate::versions::{From, Version};
use anyhow::{Context, Result, anyhow, bail};
use regex::{Regex, RegexBuilder};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Site {
    /// github.com/KSP-CKAN/CKAN-meta (CC0).
    Ckan,
    Ficsit,
    /// github.com/hk-modding/modlinks (MIT).
    Modlinks,
    /// beatmods.com.
    Beatmods,
    /// geode-sdk.org.
    Geode,
}

/// What every mod of Hollow Knight needs, which isn't in the list.
const API: &str = "Modding API";
/// The loader of Beat Saber's mods, in the list of BeatMods.
const BSIPA: &str = "BSIPA";
/// The loader of Geometry Dash's mods, which isn't in the list.
const GEODE: &str = "Geode";
/// When the program of each version of Geometry Dash was built: the version isn't written in it.
const GEOMETRY_DASH: [(u32, &str); 15] = [
    (1702921605, "2.200"),
    (1704582672, "2.201"),
    (1704601266, "2.202"),
    (1704948277, "2.203"),
    (1705041028, "2.204"),
    (1717243515, "2.206"),
    (1731098609, "2.207"),
    (1731117052, "2.2071"),
    (1731130219, "2.2072"),
    (1731156923, "2.2073"),
    (1731376950, "2.2074"),
    (1768823161, "2.208"),
    (1768959392, "2.2081"),
    (1791899187, "2.209"),
    (1792203143, "2.2091"),
];
/// A version that came after these: the one of the newest loader.
const NEWEST: &str = "newest";
/// How many versions of each mod are kept: enough for games that stayed in an old one.
const MOST: usize = 25;
/// Bigger than any of the lists.
const LIMIT: u64 = 512 << 20;

impl Site {
    fn all() -> [Site; 5] {
        [Site::Ckan, Site::Ficsit, Site::Modlinks, Site::Beatmods, Site::Geode]
    }

    pub fn domain(self) -> &'static str {
        match self {
            Site::Ckan => "ckan",
            Site::Ficsit => "ficsit",
            Site::Modlinks => "modlinks",
            Site::Beatmods => "beatmods",
            Site::Geode => "geode",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Site::Ckan => "CKAN",
            Site::Ficsit => "ficsit.app",
            Site::Modlinks => "Modlinks",
            Site::Beatmods => "BeatMods",
            Site::Geode => "Geode",
        }
    }

    /// For the report of a bug.
    pub fn said(self) -> &'static str {
        match self {
            Site::Ckan => ", CKAN",
            Site::Ficsit => ", ficsit.app",
            Site::Modlinks => ", Modlinks",
            Site::Beatmods => ", BeatMods",
            Site::Geode => ", Geode",
        }
    }

    fn home(self) -> &'static str {
        match self {
            Site::Ckan => "https://github.com/KSP-CKAN/CKAN-meta",
            Site::Ficsit => "https://ficsit.app",
            Site::Modlinks => "https://github.com/hk-modding/modlinks",
            Site::Beatmods => "https://beatmods.com",
            Site::Geode => "https://geode-sdk.org",
        }
    }
}

pub fn site(domain: &str) -> Option<Site> {
    Site::all().into_iter().find(|s| domain.eq_ignore_ascii_case(s.domain()))
}

pub fn is(domain: &str) -> bool {
    site(domain).is_some()
}

/// The one with the mods of this game.
pub fn of(g: &Game) -> Option<Site> {
    g.def.filter(|_| g.loader == Loader::Files)?.catalog
}

/// A number that is always the same for a name, and that fits in any JSON.
fn number(name: &str) -> u64 {
    let hash = name.to_lowercase().bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3));
    (hash ^ (hash >> 53)) & ((1 << 53) - 1)
}

// ---- The lists ---------------------------------------------------------------------

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Entry {
    key: String,
    name: String,
    author: String,
    summary: String,
    page: String,
    icon: Option<String>,
    downloads: u64,
    /// The newest first.
    releases: Vec<Release>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Release {
    version: String,
    date: u64,
    /// The author says that it is for testing.
    early: bool,
    url: String,
    size: Option<u64>,
    sha256: Option<String>,
    #[serde(default)]
    md5: Option<String>,
    /// Of each line, one is enough.
    needs: Vec<Vec<String>>,
    /// Other names that it goes by.
    provides: Vec<String>,
    conflicts: Vec<String>,
    /// Versions of the game that it works in, the first and the last.
    game: (Option<String>, Option<String>),
    /// Only for the game's version for Linux, or for Windows.
    linux: Option<bool>,
    /// CKAN: where each part of the archive goes.
    install: Value,
    /// Geode: `needs` and `conflicts` were asked for (see `complete`).
    #[serde(default)]
    asked: bool,
}

impl Entry {
    fn id(&self) -> u64 {
        number(&self.key)
    }

    fn file(&self, r: &Release) -> u64 {
        number(&format!("{}\n{}\n{:?}", self.key, r.version, r.linux))
    }
}

fn agent() -> ureq::Agent {
    crate::fetch::agent()
}

/// Asks the site, or the server of a test.
fn address(real: &str, test: &str) -> String {
    let base = if cfg!(debug_assertions) { std::env::var("LINMODS_CATALOG").ok() } else { None };
    base.map_or(real.to_string(), |b| b + test)
}

fn bytes(url: &str) -> Result<Vec<u8>> {
    let answer = agent().get(url).timeout(Duration::from_secs(120)).call().map_err(|e| anyhow!(e.to_string()))?;
    let mut out = Vec::new();
    answer.into_reader().take(LIMIT).read_to_end(&mut out)?;
    Ok(out)
}

fn ask(site: Site, key: &str) -> Result<Vec<Entry>> {
    let raw = "https://raw.githubusercontent.com/hk-modding/modlinks/main";
    match site {
        Site::Ckan => {
            let packed = bytes(&address("https://github.com/KSP-CKAN/CKAN-meta/archive/master.tar.gz", "/ckan.tar.gz"))?;
            ckan(flate2::read::GzDecoder::new(&packed[..]))
        }
        Site::Ficsit => ficsit(),
        Site::Modlinks => {
            let text = |name: &str| Ok::<_, anyhow::Error>(String::from_utf8_lossy(&bytes(&address(&format!("{raw}/{name}"), &format!("/{name}")))?).to_string());
            modlinks(&text("ModLinks.xml")?, &text("ApiLinks.xml")?)
        }
        Site::Beatmods => {
            let base = address("https://beatmods.com", "");
            let version = key.split_once('-').map(|(_, v)| format!("&gameVersion={v}")).unwrap_or_default();
            Ok(beatmods(&serde_json::from_slice(&bytes(&format!("{base}/api/mods?gameName=BeatSaber&status=verified{version}"))?)?, &base))
        }
        Site::Geode => geode(key.split_once('-').map(|(_, v)| v)),
    }
}

type Lists = HashMap<String, Arc<Vec<Entry>>>;
static LISTS: Mutex<Option<Lists>> = Mutex::new(None);

/// The name of the list for this game: BeatMods and Geode have one for each version of it.
fn key(g: &Game, site: Site) -> String {
    let version = match site {
        Site::Beatmods => beat_saber(g),
        Site::Geode => geometry_dash(g).map(String::from),
        _ => None,
    };
    version.map_or(site.domain().to_string(), |v| format!("{}-{v}", site.domain()))
}

/// "1.40.8". It is after the kind of the program, in the first of the game's files: its size and then its text, which
/// can go on ("1.40.8_7379").
fn beat_saber(g: &Game) -> Option<String> {
    const KIND: &[u8] = b"public.app-category.games";
    let data = fs::read(g.dir().join("Beat Saber_Data/globalgamemanagers")).ok()?;
    let after = &data[data.windows(KIND.len()).position(|w| w == KIND)? + KIND.len()..];
    let start = after.iter().take(256).position(u8::is_ascii_digit)?;
    let text: String = after[start..].iter().take(16).take_while(|b| b.is_ascii_digit() || **b == b'.').map(|b| *b as char).collect();
    (text.split('.').count() == 3 && !text.ends_with('.')).then_some(text)
}

/// `None`: one that Geode was never made for.
fn geometry_dash(g: &Game) -> Option<&'static str> {
    let Some(pe) = crate::pe::Pe::open(&g.dir().join("GeometryDash.exe")) else { return Some(NEWEST) };
    match GEOMETRY_DASH.iter().rev().find(|(t, _)| *t <= pe.built)? {
        (t, _) if *t < pe.built && *t == GEOMETRY_DASH[GEOMETRY_DASH.len() - 1].0 => Some(NEWEST),
        (_, v) => Some(v),
    }
}

fn file_of(key: &str) -> PathBuf {
    crate::meta::cache_root().join(format!("catalog-{key}.json"))
}

/// What a site has about a mod, for who doesn't know the game.
fn anywhere<T>(site: Site, is: impl Fn(&Entry) -> Option<T>) -> Option<T> {
    let start = format!("catalog-{}", site.domain());
    let names = fs::read_dir(crate::meta::cache_root()).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().to_string());
    let keys = names.filter(|n| n.starts_with(&start)).filter_map(|n| Some(n.strip_prefix("catalog-")?.strip_suffix(".json")?.to_string()));
    keys.filter_map(|k| known(&k)).find_map(|l| l.iter().find_map(&is))
}

/// The list as it is here, without asking the site.
fn known(key: &str) -> Option<Arc<Vec<Entry>>> {
    let mut lists = LISTS.lock().unwrap_or_else(|e| e.into_inner());
    let lists = lists.get_or_insert_default();
    if let Some(l) = lists.get(key) {
        return Some(l.clone());
    }
    let list: Arc<Vec<Entry>> = Arc::new(serde_json::from_str(&fs::read_to_string(file_of(key)).ok()?).ok()?);
    lists.insert(key.into(), list.clone());
    Some(list)
}

/// The list, asked for once a day.
fn list(g: &Game, site: Site) -> Result<Arc<Vec<Entry>>> {
    let key = &key(g, site);
    let at = file_of(key);
    let fresh = fs::metadata(&at).and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|e| e.as_secs() < 24 * 3600));
    if fresh && let Some(l) = known(key) {
        return Ok(l);
    }
    let asked = ask(site, key);
    if matches!(site, Site::Beatmods | Site::Geode) && asked.as_ref().is_ok_and(Vec::is_empty) {
        bail!("{}", tr!("{} has no mods for this version of the game yet", "o {} ainda não tem mods para esta versão do jogo", site.label()));
    }
    match asked.and_then(|l| if l.is_empty() { bail!("the list is empty") } else { Ok(l) }) {
        Ok(mut l) => {
            // What was asked about a version of a mod is still true.
            let old = known(key).unwrap_or_default();
            let old: HashMap<&str, &Release> = old.iter().filter_map(|e| Some((e.key.as_str(), e.releases.first().filter(|r| r.asked)?))).collect();
            for e in l.iter_mut() {
                if let Some(o) = old.get(e.key.as_str()).filter(|o| e.releases.first().is_some_and(|r| r.version == o.version)) {
                    e.releases[0] = Release { needs: o.needs.clone(), conflicts: o.conflicts.clone(), asked: true, ..e.releases[0].clone() };
                }
            }
            let l = Arc::new(l);
            keep(key, &l)?;
            Ok(l)
        }
        Err(e) => {
            crate::log::line(&format!("{}: {e:#}", site.label()));
            // The one from before still helps.
            known(key).map_or_else(|| Err(e.context(tr!("couldn't reach {}", "falha ao falar com {}", site.label()))), Ok)
        }
    }
}

fn keep(key: &str, l: &Arc<Vec<Entry>>) -> Result<()> {
    let at = file_of(key);
    fs::create_dir_all(crate::meta::cache_root())?;
    let tmp = at.with_extension("part");
    fs::write(&tmp, serde_json::to_string(&**l)?)?;
    fs::rename(&tmp, &at)?;
    LISTS.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_default().insert(key.into(), l.clone());
    Ok(())
}

/// The list with what these mods need, and what those need too. Geode only says it in the page of each version, which is
/// asked for here, once.
fn complete(g: &Game, site: Site, ids: &[u64]) -> Result<Arc<Vec<Entry>>> {
    let mut l = list(g, site)?;
    if site != Site::Geode {
        return Ok(l);
    }
    let base = address("https://api.geode-sdk.org", "");
    let mut seen = HashSet::from([number(GEODE)]);
    let mut wave: Vec<u64> = ids.to_vec();
    let mut new = false;
    loop {
        wave.retain(|id| seen.insert(*id));
        let these: Vec<usize> = (0..l.len()).filter(|i| wave.contains(&l[*i].id()) && !l[*i].releases.is_empty()).collect();
        if these.is_empty() {
            break;
        }
        let ask: Vec<(usize, String)> = these.iter().filter(|i| !l[**i].releases[0].asked).map(|i| (*i, format!("{base}/v1/mods/{}/versions/{}", l[*i].key, l[*i].releases[0].version))).collect();
        for ((i, url), answer) in ask.iter().zip(at_once(&ask, |(_, url)| bytes(url).and_then(|b| Ok(serde_json::from_slice::<Value>(&b)?)))) {
            match answer {
                Ok(v) => {
                    let r = &mut Arc::make_mut(&mut l)[*i].releases[0];
                    (r.needs, r.conflicts) = geode_needs(&v["payload"]);
                    r.asked = true;
                    new = true;
                }
                Err(e) => crate::log::line(&format!("{url}: {e:#}")),
            }
        }
        wave = these.iter().flat_map(|i| &l[*i].releases[0].needs).flatten().map(|n| number(n)).collect();
    }
    if new {
        let key = key(g, site);
        // It isn't a newer list because of this.
        let date = fs::metadata(file_of(&key)).and_then(|m| m.modified());
        keep(&key, &l)?;
        if let Ok(d) = date {
            let _ = fs::File::options().write(true).open(file_of(&key)).and_then(|f| f.set_modified(d));
        }
    }
    Ok(l)
}

/// A few questions at a time, the answers in the same order.
fn at_once<T: Sync, R: Send>(all: &[T], ask: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let mut out = Vec::new();
    for some in all.chunks(6) {
        std::thread::scope(|s| {
            let asked: Vec<_> = some.iter().map(|t| s.spawn(|| ask(t))).collect();
            out.extend(asked.into_iter().filter_map(|a| a.join().ok()));
        });
    }
    out
}

/// The content of each file of a .tar, with its name.
fn tar(mut from: impl Read, mut each: impl FnMut(&str, &[u8])) -> Result<()> {
    let mut head = [0u8; 512];
    let mut data = Vec::new();
    while from.read_exact(&mut head).is_ok() && head[0] != 0 {
        let text = |b: &[u8]| String::from_utf8_lossy(b.split(|c| *c == 0).next().unwrap_or_default()).trim().to_string();
        let size = u64::from_str_radix(&text(&head[124..136]), 8).ok().filter(|s| *s < LIMIT).context("the archive is broken")?;
        data.clear();
        from.by_ref().take(size.next_multiple_of(512)).read_to_end(&mut data)?;
        if data.len() < size as usize {
            bail!("the archive ends too early");
        }
        // Long names come before the file, in an entry of another kind: nothing here needs them.
        if matches!(head[156], b'0' | 0) {
            each(&text(&head[..100]), &data[..size as usize]);
        }
    }
    Ok(())
}

/// A text, or a list of them.
fn texts(v: &Value) -> Vec<String> {
    match v {
        Value::String(s) => vec![s.clone()],
        Value::Array(l) => l.iter().filter_map(|s| s.as_str().map(String::from)).collect(),
        _ => Vec::new(),
    }
}

/// The order of two versions of any kind ("1.10", "v2-beta"), as CKAN has it: by turns, what isn't a number and what is.
fn by_version(a: &str, b: &str) -> std::cmp::Ordering {
    let cut = |s: &str, digit: bool| s.find(|c: char| c.is_ascii_digit() != digit).unwrap_or(s.len());
    let (mut a, mut b) = (a, b);
    while !a.is_empty() || !b.is_empty() {
        let ((x, rest_a), (y, rest_b)) = (a.split_at(cut(a, false)), b.split_at(cut(b, false)));
        let ((n, rest_a), (m, rest_b)) = (rest_a.split_at(cut(rest_a, true)), rest_b.split_at(cut(rest_b, true)));
        let (n, m) = (n.trim_start_matches('0'), m.trim_start_matches('0'));
        let found = x.cmp(y).then(n.len().cmp(&m.len())).then_with(|| n.cmp(m));
        if found.is_ne() {
            return found;
        }
        (a, b) = (rest_a, rest_b);
    }
    std::cmp::Ordering::Equal
}

fn ckan(from: impl Read) -> Result<Vec<Entry>> {
    let mut all: HashMap<String, Vec<(Value, Release)>> = HashMap::new();
    let mut counts = Value::Null;
    tar(from, |name, data| {
        if name.ends_with("/download_counts.json") {
            counts = serde_json::from_slice(data).unwrap_or_default();
            return;
        }
        let Ok(v) = serde_json::from_slice::<Value>(data) else { return };
        let (Some(key), Some(version), Some(url)) = (v["identifier"].as_str(), v["version"].as_str(), texts(&v["download"]).into_iter().next()) else { return };
        let relations = |k: &str| v[k].as_array().into_iter().flatten().map(|d| match d["any_of"].as_array() {
            Some(l) => l.iter().filter_map(|d| d["name"].as_str().map(String::from)).collect::<Vec<_>>(),
            None => d["name"].as_str().map(String::from).into_iter().collect(),
        }).filter(|l| !l.is_empty()).collect::<Vec<_>>();
        let one = |k: &str| v[k].as_str().filter(|t| *t != "any").map(String::from);
        let exact = one("ksp_version");
        let release = Release {
            // "1:2.0": the author started to count again.
            version: version.into(),
            date: v["release_date"].as_str().map(crate::browse::unix_time).unwrap_or(0),
            early: v["release_status"].as_str().is_some_and(|s| s != "stable"),
            url,
            size: v["download_size"].as_u64(),
            sha256: v["download_hash"]["sha256"].as_str().map(str::to_lowercase),
            md5: None,
            needs: relations("depends"),
            provides: texts(&v["provides"]),
            conflicts: relations("conflicts").into_iter().flatten().filter(|c| c != key).collect(),
            game: (exact.clone().or(one("ksp_version_min")), exact.or(one("ksp_version_max"))),
            linux: None,
            install: v["install"].clone(),
            asked: false,
        };
        all.entry(key.into()).or_default().push((v, release));
    })?;
    let epoch = |v: &str| v.split_once(':').and_then(|(e, _)| e.parse::<u32>().ok()).unwrap_or(0);
    let entry = |(key, mut l): (String, Vec<(Value, Release)>)| {
        l.sort_by(|(_, a), (_, b)| (epoch(&b.version), b.date).cmp(&(epoch(&a.version), a.date)).then_with(|| by_version(&b.version, &a.version)));
        let v = &l[0].0;
        let links = &v["resources"];
        let page = ["spacedock", "homepage", "repository"].iter().find_map(|k| links[k].as_str()).filter(|p| p.starts_with("http")).unwrap_or(Site::Ckan.home());
        Entry {
            name: v["name"].as_str().unwrap_or(&key).into(),
            author: texts(&v["author"]).join(", "),
            summary: v["abstract"].as_str().unwrap_or_default().into(),
            page: page.into(),
            icon: links["x_screenshot"].as_str().map(String::from),
            downloads: counts[&key].as_u64().unwrap_or(0),
            releases: l.into_iter().map(|(_, r)| r).take(MOST).collect(),
            key,
        }
    };
    Ok(all.into_iter().map(entry).collect())
}

fn ficsit() -> Result<Vec<Entry>> {
    const PAGE: usize = 100;
    let base = address("https://api.ficsit.app", "");
    let mut out: Vec<Entry> = Vec::new();
    loop {
        let query = format!(
            "{{getMods(filter:{{limit:{PAGE},offset:{},order_by:popularity,order:desc}}){{count mods{{mod_reference name short_description logo downloads authors{{user{{username}}}} versions(filter:{{limit:4,order:desc,order_by:created_at}}){{version created_at stability dependencies{{mod_id optional}} targets{{targetName link size hash}}}}}}}}}}",
            out.len()
        );
        let v: Value = agent().post(&format!("{base}/v2/query")).timeout(Duration::from_secs(60)).send_json(serde_json::json!({ "query": query })).map_err(|e| anyhow!(e.to_string()))?.into_json()?;
        let mods = v["data"]["getMods"]["mods"].as_array().with_context(|| v["errors"][0]["message"].as_str().unwrap_or("getMods").to_string())?;
        out.extend(mods.iter().filter_map(|m| factory_mod(m, &base)));
        if mods.len() < PAGE {
            break;
        }
    }
    // Some are only a page, without a file.
    out.retain(|e| !e.releases.is_empty());
    Ok(out)
}

fn factory_mod(m: &Value, base: &str) -> Option<Entry> {
    let text = |v: &Value| v.as_str().unwrap_or_default().trim().to_string();
    let key = text(&m["mod_reference"]);
    if !crate::install::is_plain_name(&key) {
        return Some(Entry::default());
    }
    let release = |v: &Value| {
        let t = v["targets"].as_array()?.iter().find(|t| t["targetName"] == "Windows")?;
        Some(Release {
            version: text(&v["version"]),
            date: crate::browse::unix_time(&text(&v["created_at"])),
            early: v["stability"] != "release",
            url: format!("{base}{}", text(&t["link"])),
            size: t["size"].as_u64(),
            sha256: t["hash"].as_str().map(String::from),
            needs: v["dependencies"].as_array().into_iter().flatten().filter(|d| d["optional"].as_bool() != Some(true)).map(|d| vec![text(&d["mod_id"])]).collect(),
            ..Default::default()
        })
    };
    Some(Entry {
        name: text(&m["name"]),
        author: m["authors"].as_array().into_iter().flatten().map(|a| text(&a["user"]["username"])).collect::<Vec<_>>().join(", "),
        summary: text(&m["short_description"]),
        page: format!("https://ficsit.app/mod/{key}"),
        icon: m["logo"].as_str().filter(|l| l.starts_with("http")).map(String::from),
        downloads: m["downloads"].as_u64().unwrap_or(0),
        releases: m["versions"].as_array().into_iter().flatten().filter_map(release).collect(),
        key,
    })
}

fn beatmods(v: &Value, base: &str) -> Vec<Entry> {
    let mods = v["mods"].as_array().map(Vec::as_slice).unwrap_or_default();
    // What a mod needs is a version of another one: the list has one of each.
    let names: HashMap<u64, &str> = mods.iter().filter_map(|m| Some((m["latest"]["id"].as_u64()?, m["mod"]["name"].as_str()?))).collect();
    let one = |m: &Value| {
        let (about, new) = (&m["mod"], &m["latest"]);
        let (name, hash) = (about["name"].as_str()?.trim(), new["zipHash"].as_str()?);
        let text = |k: &str| about[k].as_str().unwrap_or_default().trim().to_string();
        let page = text("gitUrl");
        Some(Entry {
            key: name.into(),
            name: name.into(),
            author: about["authors"].as_array().into_iter().flatten().filter_map(|a| a["displayName"].as_str().or(a["username"].as_str())).collect::<Vec<_>>().join(", "),
            summary: text("summary"),
            page: if page.starts_with("http") { page } else { Site::Beatmods.home().into() },
            icon: None,
            downloads: new["downloadCount"].as_u64().unwrap_or(0),
            releases: vec![Release {
                version: new["modVersion"].as_str()?.into(),
                date: new["createdAt"].as_str().map(crate::browse::unix_time).unwrap_or(0),
                url: format!("{base}/cdn/mod/{hash}.zip"),
                size: new["fileSize"].as_u64(),
                md5: Some(hash.to_lowercase()),
                needs: new["dependencies"].as_array().into_iter().flatten().filter_map(|d| Some(vec![names.get(&d.as_u64()?)?.to_string()])).collect(),
                ..Default::default()
            }],
        })
    };
    mods.iter().filter_map(one).filter(|e| !e.key.is_empty()).collect()
}

/// The mods for a version of Geometry Dash on Windows, and the loader that they need.
fn geode(version: Option<&str>) -> Result<Vec<Entry>> {
    const PAGE: usize = 100;
    let Some(version) = version else { return Ok(Vec::new()) };
    let base = address("https://api.geode-sdk.org", "");
    let get = |url: String| -> Result<Value> { Ok(serde_json::from_slice::<Value>(&bytes(&url)?)?["payload"].take()) };
    let of_game = if version == NEWEST { String::new() } else { format!("&gd={version}") };
    let loader = get(format!("{base}/v1/loader/versions/latest?platform=win{of_game}"))?;
    let version = loader["gd"]["win"].as_str().context("gd")?;
    let page = |n: &usize| get(format!("{base}/v1/mods?per_page={PAGE}&platforms=win&gd={version}&sort=downloads&page={n}"));
    let first = page(&1)?;
    let rest: Vec<usize> = (2..=(first["count"].as_u64().unwrap_or(0) as usize).div_ceil(PAGE)).collect();
    let mut pages = vec![first];
    for p in at_once(&rest, page) {
        pages.push(p?);
    }
    let text = |v: &Value| v.as_str().unwrap_or_default().trim().to_string();
    let win = &loader["downloads"]["win"];
    let mut out = vec![Entry {
        key: GEODE.into(),
        name: GEODE.into(),
        author: "Geode Team".into(),
        summary: "Every mod needs it.".into(),
        page: Site::Geode.home().into(),
        releases: vec![Release { version: text(&loader["version"]), date: crate::browse::unix_time(&text(&loader["created_at"])), url: text(&win["url"]), sha256: win["hash"].as_str().map(String::from), ..Default::default() }],
        ..Default::default()
    }];
    let one = |m: &Value| {
        let (key, new) = (text(&m["id"]), &m["versions"][0]);
        if !crate::install::is_plain_name(&key) || !crate::install::is_plain_name(new["version"].as_str()?) || key == GEODE {
            return None;
        }
        let owners = m["developers"].as_array().into_iter().flatten().filter(|d| d["is_owner"] == true).map(|d| text(&d["display_name"]));
        Some(Entry {
            name: text(&new["name"]),
            author: owners.collect::<Vec<_>>().join(", "),
            summary: text(&new["description"]),
            page: format!("https://geode-sdk.org/mods/{key}"),
            icon: Some(format!("{base}/v1/mods/{key}/logo")),
            downloads: m["download_count"].as_u64().unwrap_or(0),
            releases: vec![Release {
                version: text(&new["version"]),
                date: crate::browse::unix_time(&text(&new["created_at"])),
                url: text(&new["download_link"]),
                sha256: new["hash"].as_str().map(String::from),
                needs: vec![vec![GEODE.into()]],
                ..Default::default()
            }],
            key,
        })
    };
    out.extend(pages.iter().filter_map(|p| p["data"].as_array()).flatten().filter_map(one));
    Ok(out)
}

/// What a version of a mod needs, and what it doesn't work with.
fn geode_needs(v: &Value) -> (Vec<Vec<String>>, Vec<String>) {
    let of = |list: &str, kinds: &[&str]| {
        let kind = |d: &Value| d["importance"].as_str().is_some_and(|i| kinds.contains(&i));
        v[list].as_array().into_iter().flatten().filter(|d| kind(d)).filter_map(|d| Some(d["mod_id"].as_str()?.to_string())).collect::<Vec<_>>()
    };
    let needs = std::iter::once(GEODE.to_string()).chain(of("dependencies", &["required"])).map(|n| vec![n]).collect();
    (needs, of("incompatibilities", &["breaking", "conflicting"]))
}

fn modlinks(mods: &str, api: &str) -> Result<Vec<Entry>> {
    fn children<'a>(n: roxmltree::Node<'a, 'a>, name: &'a str) -> impl Iterator<Item = roxmltree::Node<'a, 'a>> {
        n.children().filter(move |c| c.tag_name().name() == name)
    }
    let text = |n: roxmltree::Node, name: &str| children(n, name).next().map(|c| c.descendants().filter_map(|t| t.is_text().then(|| t.text()).flatten()).collect::<String>().trim().to_string()).unwrap_or_default();
    // One file for all, or one for each system.
    let files = |m: roxmltree::Node, version: &str, needs: Vec<Vec<String>>| -> Vec<Release> {
        let one = |n: roxmltree::Node, linux| Release {
            version: version.into(),
            url: n.descendants().filter_map(|t| t.is_text().then(|| t.text()).flatten()).collect::<String>().trim().into(),
            sha256: n.attribute("SHA256").map(str::to_lowercase),
            needs: needs.clone(),
            linux,
            ..Default::default()
        };
        let all = children(m, "Link").next().map(|l| one(l, None));
        let own = children(m, "Links").next().map(|l| ["Linux", "Windows"].iter().filter_map(|s| Some(one(children(l, s).next()?, Some(*s == "Linux")))).collect::<Vec<_>>());
        all.into_iter().chain(own.unwrap_or_default()).filter(|r| r.url.starts_with("http")).collect()
    };
    let base = roxmltree::Document::parse(api)?;
    let base = children(base.root_element(), "Manifest").next().context("ApiLinks.xml")?;
    let mut out = vec![Entry {
        key: API.into(),
        name: API.into(),
        author: "hk-modding".into(),
        summary: "Every mod needs it.".into(),
        page: "https://github.com/hk-modding/api".into(),
        releases: files(base, &text(base, "Version"), Vec::new()),
        ..Default::default()
    }];
    let doc = roxmltree::Document::parse(mods)?;
    for m in children(doc.root_element(), "Manifest") {
        let key = text(m, "Name");
        if !crate::install::is_plain_name(&key) || key == API {
            continue;
        }
        let list = |outer: &str, inner: &'static str| children(m, outer).next().into_iter().flat_map(|l| children(l, inner).filter_map(|d| Some(d.text()?.trim().to_string())).collect::<Vec<_>>()).collect::<Vec<_>>();
        let needs = std::iter::once(API.to_string()).chain(list("Dependencies", "Dependency")).map(|d| vec![d]).collect();
        let (shown, page) = (text(m, "DisplayName"), text(m, "Repository"));
        out.push(Entry {
            name: if shown.is_empty() { key.clone() } else { shown },
            author: list("Authors", "Author").join(", "),
            summary: text(m, "Description"),
            page: if page.starts_with("http") { page } else { Site::Modlinks.home().into() },
            releases: files(m, &text(m, "Version"), needs),
            key,
            ..Default::default()
        });
    }
    Ok(out)
}

// ---- What the game takes ------------------------------------------------------------

/// The version of the game, for the lists that say which ones a mod works in, and whether it is the one for Linux.
struct Of {
    version: Option<Vec<u32>>,
    linux: bool,
}

fn parts(v: &str) -> Vec<u32> {
    v.split('.').map_while(|p| p.trim().parse().ok()).collect()
}

fn about(g: &Game) -> Of {
    // "Version 1.12.5", in one of its first lines.
    let read = || {
        let text = String::from_utf8_lossy(&fs::read(g.dir().join("readme.txt")).ok()?).to_string();
        text.lines().take(40).find_map(|l| l.trim().strip_prefix("Version ").map(parts)).filter(|v| v.len() > 1)
    };
    Of { version: if of(g) == Some(Site::Ckan) { read() } else { None }, linux: !g.steam.uses_proton() }
}

impl Of {
    fn takes(&self, r: &Release) -> bool {
        let Some(v) = &self.version else { return r.linux.is_none_or(|l| l == self.linux) };
        // "1.12" is all of the 1.12.
        let compare = |limit: &str| {
            let l = parts(limit);
            let n = l.len().min(v.len());
            v[..n].cmp(&l[..n])
        };
        r.game.0.as_deref().is_none_or(|m| compare(m).is_ge()) && r.game.1.as_deref().is_none_or(|m| compare(m).is_le())
    }

    fn best<'a>(&self, e: &'a Entry) -> Option<&'a Release> {
        let mut good = e.releases.iter().filter(|r| self.takes(r));
        good.clone().find(|r| !r.early).or_else(|| good.next())
    }
}

fn find(l: &[Entry], id: u64) -> Option<&Entry> {
    l.iter().find(|e| e.id() == id)
}

fn gone(site: Site) -> String {
    tr!("this mod is no longer on {}", "este mod não está mais em {}", site.label())
}

pub fn page(domain: &str, id: u64) -> String {
    let Some(s) = site(domain) else { return String::new() };
    anywhere(s, |e| (e.id() == id).then(|| e.page.clone())).unwrap_or(s.home().into())
}

pub fn search(g: &Game, query: &str, sort: Sort) -> Result<Vec<Listing>> {
    let site = of(g).context("no catalog")?;
    let (l, about, here) = (list(g, site)?, about(g), Here::new(g, site));
    let q = query.trim().to_lowercase();
    let author = q.strip_prefix(crate::browse::AUTHOR).map(str::trim);
    // One that has it in the name goes before the others.
    let place = |e: &Entry| match author {
        Some(a) => e.author.to_lowercase().contains(a).then_some(0),
        None if q.is_empty() || e.name.to_lowercase().contains(&q) || e.key.to_lowercase().contains(&q) => Some(0),
        None => (e.summary.to_lowercase().contains(&q) || e.author.to_lowercase().contains(&q)).then_some(1),
    };
    let mut found: Vec<(i32, &Entry, &Release)> = l.iter().filter_map(|e| Some((place(e)?, e, about.best(e)?))).collect();
    found.sort_by(|(p, a, x), (o, b, y)| {
        p.cmp(o).then_with(|| match sort {
            Sort::Popular => b.downloads.cmp(&a.downloads),
            Sort::Updated => y.date.cmp(&x.date),
            Sort::Name => std::cmp::Ordering::Equal,
        }).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    let listing = |(_, e, r): (i32, &Entry, &Release)| Listing {
        source: Some(Source::Catalog),
        id: e.id().to_string(),
        name: e.name.clone(),
        author: e.author.clone(),
        namespace: e.author.split(", ").next().unwrap_or_default().into(),
        summary: e.summary.clone(),
        version: r.version.clone(),
        downloads: e.downloads,
        icon_url: e.icon.clone(),
        page: e.page.clone(),
        needs: needed(&l, &about, &here, &[e.id()]),
        ..Default::default()
    };
    Ok(found.into_iter().take(60).map(listing).collect())
}

fn version(site: Site, e: &Entry, r: &Release, have: Option<u64>) -> Version {
    let file_id = e.file(r);
    let source = NexusSource { domain: site.domain().into(), mod_id: e.id(), file_id, version: Some(r.version.clone()) };
    Version { number: r.version.clone(), name: e.name.clone(), date: r.date, from: From::Nexus { source, whole: true }, installed: Some(file_id) == have, kept: None }
}

/// The versions that work in this game, the newest first.
pub fn versions(g: &Game, domain: &str, id: u64, have: Option<u64>) -> Result<Vec<Version>> {
    let site = site(domain).context("no catalog")?;
    let (l, about) = (list(g, site)?, about(g));
    let e = find(&l, id).with_context(|| gone(site))?;
    Ok(e.releases.iter().filter(|r| about.takes(r) || Some(e.file(r)) == have).map(|r| version(site, e, r, have)).collect())
}

/// The one to install.
pub fn to_get(g: &Game, domain: &str, id: u64) -> Result<Vec<Version>> {
    let site = site(domain).context("no catalog")?;
    let l = list(g, site)?;
    let e = find(&l, id).with_context(|| gone(site))?;
    let r = about(g).best(e).with_context(|| tr!("no version of {} works in this version of the game", "nenhuma versão de {} funciona nesta versão do jogo", e.name))?;
    Ok(vec![version(site, e, r, None)])
}

pub fn newer(g: &Game, domain: &str, id: u64, file_id: Option<u64>) -> Result<Option<String>> {
    let site = site(domain).context("no catalog")?;
    let l = list(g, site)?;
    let Some(e) = find(&l, id) else { return Ok(None) };
    let best = about(g).best(e);
    let old = e.releases.iter().position(|r| Some(e.file(r)) == file_id);
    let new = best.and_then(|b| e.releases.iter().position(|r| std::ptr::eq(r, b)));
    // The installed one isn't in the list any more: it was too old.
    Ok(best.filter(|_| old.is_none_or(|o| new.is_some_and(|n| n < o))).map(|r| r.version.clone()))
}

pub fn download(domain: &str, id: u64, file_id: u64) -> Result<crate::gamebanana::Download> {
    let site = site(domain).context("no catalog")?;
    // The mod was found in the list a moment ago, so it is here.
    let (e, r) = anywhere(site, |e| if e.id() == id { Some((e.clone(), e.releases.iter().find(|r| e.file(r) == file_id)?.clone())) } else { None }).with_context(|| gone(site))?;
    let last = r.url.split(['?', '#']).next().unwrap_or_default().rsplit('/').next().unwrap_or_default();
    let end = r.url.split(['?', '#']).next().unwrap_or_default().to_lowercase();
    let kind = [".tar.gz", ".7z", ".rar"].into_iter().find(|k| end.ends_with(k)).unwrap_or(".zip");
    let plain: String = format!("{}-{}", e.key, r.version).chars().map(|c| if c.is_ascii_alphanumeric() || " -_.".contains(c) { c } else { '_' }).collect();
    // One that is a single file keeps its name.
    let file_name = match site {
        Site::Geode if e.key != GEODE => format!("{}.geode", e.key),
        _ if end.ends_with(".dll") && crate::install::is_plain_name(last) => last.to_string(),
        _ => format!("{plain}{kind}"),
    };
    Ok(crate::gamebanana::Download { mod_name: e.name.clone(), file_name, size: r.size, md5: r.md5.clone(), sha256: r.sha256.clone(), url: r.url.clone(), version: Some(r.version.clone()) })
}

// ---- What a mod needs ----------------------------------------------------------------

/// What is installed: the numbers of this site's, and what is in the folder of the mods from anywhere else.
struct Here {
    ids: HashSet<u64>,
    folders: Vec<String>,
}

impl Here {
    fn new(g: &Game, site: Site) -> Here {
        let mut ids: HashSet<u64> = mods::list(g).into_iter().filter_map(|m| m.nexus_key).filter(|(d, _)| d.eq_ignore_ascii_case(site.domain())).map(|(_, id)| id).collect();
        let folders = fs::read_dir(g.mods_dir()).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().to_lowercase()).collect();
        // Its files are among the game's.
        if site == Site::Modlinks && g.mods_dir().with_file_name("MMHOOK_Assembly-CSharp.dll").is_file() {
            ids.insert(number(API));
        }
        if site == Site::Beatmods && g.dir().join("Beat Saber_Data/Managed/IPA.Loader.dll").is_file() {
            ids.insert(number(BSIPA));
        }
        if site == Site::Geode && g.dir().join("Geode.dll").is_file() {
            ids.insert(number(GEODE));
        }
        Here { ids, folders }
    }

    fn has(&self, l: &[Entry], key: &str) -> bool {
        let k = key.to_lowercase();
        let there = |f: &String| *f == k || f.strip_prefix(&k).is_some_and(|r| (r.ends_with(".dll") || r == ".geode") && r.starts_with(['.', '-', '_']));
        self.ids.contains(&number(key)) || self.folders.iter().any(there) || l.iter().any(|e| self.ids.contains(&e.id()) && e.releases.first().is_some_and(|r| r.provides.iter().any(|p| p.eq_ignore_ascii_case(key))))
    }
}

/// Which mod to get for one of these names.
fn provider<'a>(l: &'a [Entry], about: &Of, names: &[String]) -> Option<&'a Entry> {
    let by_name = names.iter().find_map(|n| l.iter().find(|e| e.key.eq_ignore_ascii_case(n) && about.best(e).is_some()));
    let has = |r: &Release| r.provides.iter().any(|p| names.iter().any(|n| n.eq_ignore_ascii_case(p)));
    let provides = |e: &&Entry| e.releases.iter().any(has) && about.best(e).is_some_and(has);
    by_name.or_else(|| l.iter().filter(provides).max_by_key(|e| e.downloads))
}

/// Everything that these need and isn't here, what the needed ones need too: the first ones first.
pub fn all_needed(g: &Game, domain: &str, ids: &[u64]) -> Result<Needed> {
    let site = site(domain).context("no catalog")?;
    let l = complete(g, site, ids)?;
    Ok(needed(&l, &about(g), &Here::new(g, site), ids))
}

fn needed(l: &[Entry], about: &Of, here: &Here, ids: &[u64]) -> Needed {
    let mut out: Vec<&Entry> = Vec::new();
    let mut seen: HashSet<u64> = ids.iter().copied().collect();
    let of = |e: &Entry| -> Vec<(&Entry, bool)> {
        let lines = about.best(e).map(|r| r.needs.as_slice()).unwrap_or_default();
        lines.iter().rev().filter(|names| !names.iter().any(|n| here.has(l, n))).filter_map(|names| Some((provider(l, about, names)?, false))).collect()
    };
    let mut next: Vec<(&Entry, bool)> = ids.iter().rev().filter_map(|id| find(l, *id)).flat_map(of).collect();
    // Without calling itself: a list can go around in circles.
    while let Some((e, ready)) = next.pop() {
        if ready {
            out.push(e);
        } else if seen.insert(e.id()) {
            next.push((e, true));
            next.extend(of(e));
        }
    }
    out.into_iter().map(|e| (e.id(), e.name.clone())).collect()
}

/// What the installed ones need and isn't here, by the mod in the list.
pub fn missing(g: &Game) -> Result<HashMap<String, Vec<Missing>>> {
    let Some(site) = of(g) else { return Ok(HashMap::new()) };
    let mine: Vec<(String, u64)> = mods::list(g).into_iter().filter(|m| m.enabled).filter_map(|m| Some((m.id, m.nexus_key.filter(|(d, _)| d.eq_ignore_ascii_case(site.domain()))?.1))).collect();
    if mine.is_empty() {
        return Ok(HashMap::new());
    }
    let ids: Vec<u64> = mine.iter().map(|(_, id)| *id).collect();
    let (l, about, here) = (complete(g, site, &ids)?, about(g), Here::new(g, site));
    let of = |id: u64| {
        let lines = find(&l, id).and_then(|e| about.best(e)).map(|r| r.needs.clone()).unwrap_or_default();
        let absent = lines.into_iter().filter(|names| !names.iter().any(|n| here.has(&l, n)));
        absent.map(|names| match provider(&l, &about, &names) {
            Some(e) => Missing { name: e.name.clone(), nexus_id: Some(e.id()), site: site.domain().into(), ..Default::default() },
            None => Missing { name: names.join(" / "), ..Default::default() },
        }).collect::<Vec<_>>()
    };
    Ok(mine.into_iter().map(|(id, n)| (id, of(n))).filter(|(_, l)| !l.is_empty()).collect())
}

/// The Modding API has the code of the game in it, of one version: with another, the game doesn't open. Its address
/// says which ("…/download/1.5.78.11833-77/…").
fn other_version(g: &Game, url: &str) -> Option<String> {
    let made_for = url.split('/').find_map(|p| p.split_once('-').map(|(v, _)| v).filter(|v| parts(v).len() == 4))?;
    let in_file = |p: PathBuf| fs::read(p).is_ok_and(|b| b.windows(made_for.len()).any(|w| w == made_for.as_bytes()));
    // Steam keeps the old versions of this game as betas, by their number.
    let library = g.dir().parent().and_then(Path::parent);
    let beta = library.is_some_and(|l| in_file(l.join(format!("appmanifest_{}.acf", g.steam.appid))));
    let data = g.mods_dir().parent().and_then(Path::parent).map(|d| d.join("globalgamemanagers"));
    (!beta && !data.is_some_and(in_file)).then(|| {
        tr!(
            "It is made for version {made_for} of the game. If yours is another one, the game doesn't open: in Steam, choose {made_for} in the game's Properties, Betas",
            "Ela é feita para a versão {made_for} do jogo. Se a sua for outra, o jogo não abre: na Steam, escolha {made_for} nas Propriedades do jogo, em Betas"
        )
    })
}

/// The mods that are installed and need another one that is: (mod, the one it needs).
pub fn links(g: &Game) -> Vec<(String, String)> {
    let Some((site, l)) = of(g).and_then(|s| Some((s, known(&key(g, s))?))) else { return Vec::new() };
    let about = about(g);
    let mine: Vec<(String, &Entry)> = mods::list(g).into_iter().filter_map(|m| Some((m.id, m.nexus_key.filter(|(d, _)| d.eq_ignore_ascii_case(site.domain()))?.1))).filter_map(|(id, n)| Some((id, find(&l, n)?))).collect();
    let is = |e: &Entry, name: &str| e.key.eq_ignore_ascii_case(name) || e.releases.first().is_some_and(|r| r.provides.iter().any(|p| p.eq_ignore_ascii_case(name)));
    let mut out = Vec::new();
    for (id, e) in &mine {
        for names in about.best(e).map(|r| r.needs.as_slice()).unwrap_or_default() {
            out.extend(mine.iter().filter(|(_, o)| names.iter().any(|n| is(o, n))).map(|(other, _)| (id.clone(), other.clone())));
        }
    }
    out
}

/// Installed mods that the authors say not to use with this one.
pub fn warning(g: &Game, rec: &Record) -> Option<String> {
    let s = rec.nexus.as_ref()?;
    let site = site(&s.domain)?;
    let l = known(&key(g, site))?;
    let clash = |a: &Entry, b: &Entry| about(g).best(a).is_some_and(|r| r.conflicts.iter().any(|c| c.eq_ignore_ascii_case(&b.key)));
    let new = find(&l, s.mod_id)?;
    if site == Site::Modlinks && new.key == API {
        return other_version(g, &new.releases.first()?.url);
    }
    let others = mods::list(g).into_iter().filter(|m| m.enabled).filter_map(|m| m.nexus_key).filter(|(d, id)| d.eq_ignore_ascii_case(site.domain()) && *id != s.mod_id);
    let names: Vec<String> = others.filter_map(|(_, id)| find(&l, id)).filter(|o| clash(new, o) || clash(o, new)).map(|o| o.name.clone()).collect();
    (!names.is_empty()).then(|| tr!("The authors say that it doesn't work with: {}. Keep only one of them on.", "Os autores dizem que ele não funciona com: {}. Deixe só um deles ligado.", names.join(", ")))
}

// ---- Where the files go ---------------------------------------------------------------

/// Where each file of an archive of the site goes. Nothing: the app has to find out by itself.
pub fn plan(g: &Game, s: &NexusSource, root: &Path) -> Result<Option<Vec<(PathBuf, PathBuf)>>> {
    let Some(site) = site(&s.domain) else { return Ok(None) };
    let l = list(g, site)?;
    let Some(e) = find(&l, s.mod_id) else { return Ok(None) };
    let mut files = Vec::new();
    crate::install::walk(root, &mut files);
    files.sort();
    let rel = |f: &PathBuf| f.strip_prefix(root).map(Path::to_path_buf).unwrap_or_default();
    let mods = Path::new(g.mods_rel());
    let to: PathBuf = match site {
        Site::Ckan => {
            let Some(r) = e.releases.iter().find(|r| e.file(r) == s.file_id) else { return Ok(None) };
            let names: Vec<String> = files.iter().map(|f| rel(f).to_string_lossy().to_string()).collect();
            let places = by_rules(&e.key, &r.install, &names)?;
            return Ok(Some(places.into_iter().map(|(i, to)| (files[i].clone(), PathBuf::from(to))).collect()));
        }
        // It takes the place of files of the game, beside the folder of the mods.
        Site::Modlinks if e.key == API => mods.parent().unwrap_or(mods).to_path_buf(),
        // As they go in the game folder.
        Site::Beatmods => return Ok(Some(beat_places(&files.iter().map(|f| (f.clone(), rel(f))).collect::<Vec<_>>()))),
        // The loader goes beside the game, and a mod is one file.
        Site::Geode => return Ok(None),
        Site::Ficsit | Site::Modlinks => mods.join(&e.key),
    };
    Ok(Some(files.iter().map(|f| (f.clone(), to.join(rel(f)))).collect()))
}

/// The mods are as they go in the game folder. The loader comes with a program (IPA.exe) that copies the files of its
/// folder to where the game reads them, and nothing else: here they go there at once, and leave with the mod.
fn beat_places(files: &[(PathBuf, PathBuf)]) -> Vec<(PathBuf, PathBuf)> {
    let mut out = files.to_vec();
    if files.iter().any(|(_, r)| r == Path::new("IPA.exe")) {
        out.extend(files.iter().filter_map(|(f, r)| {
            let r = r.strip_prefix("IPA").ok()?;
            let to = match r.strip_prefix("Data") {
                Ok(d) => Path::new("Beat Saber_Data").join(d),
                Err(_) if r.starts_with("Libs") || r.components().count() == 1 => r.to_path_buf(),
                Err(_) => return None,
            };
            Some((f.clone(), to))
        }));
    }
    out
}

/// CKAN's rules: for each file, by its place in `names`, where it goes in the game folder.
fn by_rules(key: &str, install: &Value, names: &[String]) -> Result<Vec<(usize, String)>> {
    let regex = |r: &str| RegexBuilder::new(r).case_insensitive(true).build().with_context(|| r.to_string());
    let usual = serde_json::json!([{ "find": key, "install_to": "GameData" }]);
    let rules = install.as_array().filter(|l| !l.is_empty()).or(usual.as_array()).context("install")?;
    let mut out: Vec<(usize, String)> = Vec::new();
    for rule in rules {
        let text = |k: &str| rule[k].as_str().map(|t| t.trim_matches('/').to_string());
        let files_too = rule["find_matches_files"].as_bool() == Some(true);
        let wanted = match (text("find"), rule["find_regexp"].as_str()) {
            (Some(f), _) => Some(regex(&format!("(?:^|/){}$", regex::escape(&f)))?),
            (None, Some(r)) => Some(regex(r)?),
            _ => None,
        };
        let top = match &wanted {
            None => text("file").context("install")?,
            // The one closest to the top.
            Some(w) => {
                let folders = names.iter().flat_map(|n| n.match_indices('/').map(|(i, _)| &n[..i]));
                let files = names.iter().filter(|_| files_too).map(String::as_str);
                let hits = folders.chain(files).filter(|p| w.is_match(p));
                let Some(top) = hits.min_by_key(|p| (p.matches('/').count(), p.len())) else {
                    bail!("{}", tr!("the archive isn't as CKAN says", "o arquivo não está como o CKAN diz"));
                };
                top.to_string()
            }
        };
        let base = match text("install_to").as_deref() {
            Some("GameRoot") | None => String::new(),
            Some(p) if ["gamedata", "ships", "missions", "saves"].contains(&p.split('/').next().unwrap_or_default().to_lowercase().as_str()) && crate::records::is_safe(p) => p.to_string(),
            Some("Scenarios") => "saves/scenarios".into(),
            Some("Tutorial") => "saves/training".into(),
            Some(p) => bail!("install_to: {p}"),
        };
        let left_out: Vec<String> = texts(&rule["filter"]).iter().map(|t| t.to_lowercase()).collect();
        let only: Vec<String> = texts(&rule["include_only"]).iter().map(|t| t.to_lowercase()).collect();
        let all = |k: &str| texts(&rule[k]).iter().map(|r| regex(r)).collect::<Result<Vec<Regex>>>();
        let (left_out_like, only_like) = (all("filter_regexp")?, all("include_only_regexp")?);
        // What is taken from the start of each name: the folder that the rule finds stays, but for the game's own.
        let own = ["gamedata", "ships"].contains(&top.to_lowercase().as_str());
        let cut = if own { top.len() + 1 } else { top.rfind('/').map_or(0, |i| i + 1) };
        for (i, n) in names.iter().enumerate() {
            let inside = n.eq_ignore_ascii_case(&top) || n.get(..top.len()).is_some_and(|s| s.eq_ignore_ascii_case(&top)) && n[top.len()..].starts_with('/');
            let has = |l: &[String]| n.split('/').any(|p| l.contains(&p.to_lowercase()));
            let chosen = only.is_empty() && only_like.is_empty() || has(&only) || only_like.iter().any(|r| r.is_match(n));
            if !inside || !chosen || has(&left_out) || left_out_like.iter().any(|r| r.is_match(n)) || out.iter().any(|(j, _)| *j == i) {
                continue;
            }
            let rest = n.get(cut..).unwrap_or_default();
            let rest = match text("as") {
                Some(name) => format!("{name}{}", &n[top.len()..]),
                None => rest.to_string(),
            };
            let to = if base.is_empty() { rest } else { format!("{base}/{rest}") };
            if !crate::records::is_safe(&to) {
                bail!("install: {to}");
            }
            out.push((i, to));
        }
    }
    if out.is_empty() {
        bail!("{}", tr!("the archive isn't as CKAN says", "o arquivo não está como o CKAN diz"));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(key: &str, needs: &[&[&str]], provides: &[&str], game: (&str, &str)) -> Entry {
        let some = |t: &str| (!t.is_empty()).then(|| t.to_string());
        let words = |l: &[&str]| l.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let r = Release { version: "1".into(), needs: needs.iter().map(|l| words(l)).collect(), provides: words(provides), game: (some(game.0), some(game.1)), ..Default::default() };
        Entry { key: key.into(), name: key.into(), releases: vec![r], ..Default::default() }
    }

    #[test]
    fn finds_what_a_mod_needs() {
        let l = [
            entry("Rockets", &[&["Manager"], &["Textures"], &["Old", "New"]], &[], ("", "")),
            entry("Manager", &[&["Rockets"]], &[], ("", "")),
            entry("SmallTextures", &[], &["Textures"], ("1.8", "1.12")),
            entry("Old", &[], &[], ("1.3", "1.3.1")),
            entry("New", &[&["Manager"]], &[], ("1.12", "")),
        ];
        let about = Of { version: Some(vec![1, 12, 5]), linux: true };
        let names = |here: Here| needed(&l, &about, &here, &[number("rockets")]).into_iter().map(|(_, n)| n).collect::<Vec<_>>();
        assert_eq!(names(Here { ids: HashSet::new(), folders: Vec::new() }), ["Manager", "SmallTextures", "New"]);
        assert_eq!(names(Here { ids: [number("SmallTextures")].into(), folders: vec!["manager.4.2.3.dll".into()] }), ["New"]);
        assert!(!about.takes(&l[3].releases[0]) && about.takes(&l[2].releases[0]));
    }

    #[test]
    fn follows_the_rules_of_ckan() {
        let names: Vec<String> = ["Cool-1.0/GameData/Cool/a.dll", "Cool-1.0/GameData/Cool/Source/a.cs", "Cool-1.0/GameData/Cool.2.0.dll", "Cool-1.0/Ships/VAB/x.craft", "Cool-1.0/readme.txt"].map(String::from).to_vec();
        let go = |rules: Value| by_rules("Cool", &rules, &names).map(|l| l.into_iter().map(|(_, t)| t).collect::<Vec<_>>());
        assert_eq!(go(Value::Null).unwrap(), ["GameData/Cool/a.dll", "GameData/Cool/Source/a.cs"]);
        assert_eq!(go(serde_json::json!([{"find": "cool", "install_to": "GameData", "filter": "source"}])).unwrap(), ["GameData/Cool/a.dll"]);
        assert_eq!(go(serde_json::json!([{"file": "Cool-1.0/GameData/Cool", "install_to": "GameData/Pack", "as": "Other", "filter_regexp": "\\.cs$"}])).unwrap(), ["GameData/Pack/Other/a.dll"]);
        assert_eq!(go(serde_json::json!([{"find_regexp": "Cool.*\\.dll$", "find_matches_files": true, "install_to": "GameData"}])).unwrap(), ["GameData/Cool.2.0.dll"]);
        assert_eq!(go(serde_json::json!([{"find": "VAB", "install_to": "Ships"}])).unwrap(), ["Ships/VAB/x.craft"]);
        assert!(go(serde_json::json!([{"find": "Nothing", "install_to": "GameData"}])).is_err());
        assert!(go(serde_json::json!([{"find": "Cool", "install_to": "../x"}])).is_err());
        assert!(go(serde_json::json!([{"find": "Cool", "install_to": "GameData", "as": "../../x"}])).is_err());
        let flat: Vec<String> = ["GameData/A/a.cfg", "Ships/SPH/b.craft"].map(String::from).to_vec();
        let both = by_rules("A", &serde_json::json!([{"file": "GameData", "install_to": "GameData"}, {"file": "Ships", "install_to": "Ships"}]), &flat).unwrap();
        assert_eq!(both, [(0, "GameData/A/a.cfg".to_string()), (1, "Ships/SPH/b.craft".to_string())]);
    }

    #[test]
    fn the_loader_of_beat_saber_goes_where_its_program_puts_it() {
        let l = |names: &[&str]| names.iter().map(|n| (PathBuf::from("/x").join(n), PathBuf::from(n))).collect::<Vec<_>>();
        let go = |names: &[&str]| beat_places(&l(names)).into_iter().map(|(_, to)| to.to_string_lossy().to_string()).collect::<Vec<_>>();
        let loader = ["IPA.exe", "IPA/winhttp.dll", "IPA/Data/Managed/IPA.Loader.dll", "IPA/Libs/a.dll", "IPA/Backups/old.dll"];
        assert_eq!(go(&loader)[..5], loader);
        assert_eq!(go(&loader)[5..], ["winhttp.dll", "Beat Saber_Data/Managed/IPA.Loader.dll", "Libs/a.dll"]);
        assert_eq!(go(&["Plugins/a.dll", "IPA/x.dll"]), ["Plugins/a.dll", "IPA/x.dll"]);
    }

    #[test]
    fn the_numbers_stay() {
        assert_eq!(number("ModuleManager"), number("modulemanager"));
        assert!(number("ModuleManager") < 1 << 53 && number("a") != number("b"));
        assert_eq!((site("CKAN"), site("nexus")), (Some(Site::Ckan), None));
    }
}
