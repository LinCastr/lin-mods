//! Searching mods on the Nexus (GraphQL API v2, no key needed), on Thunderstore and on Hexium
//! (the community's package list, cached for an hour), and spotting mods already installed
//! from the other site.

use crate::mods::{Mod, Source};
use crate::thunderstore::{PackageRef, Store};
use anyhow::{Context, Result, anyhow};
use std::collections::HashMap;
use std::fs;
use std::io::{BufReader, BufWriter, Read, Write};
use std::sync::Mutex;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sort {
    Popular,
    Updated,
    Name,
}

/// One search result.
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct Listing {
    pub source: Option<Source>,
    /// Nexus mod ID, or a package as `PackageRef::parse` reads it.
    pub id: String,
    /// The account of the author.
    pub namespace: String,
    pub name: String,
    pub author: String,
    pub summary: String,
    pub version: String,
    pub downloads: u64,
    pub icon_url: Option<String>,
    pub page: String,
    /// Thunderstore dependencies ("Namespace-Name"), loader packs left out.
    pub deps: Vec<String>,
    /// What the page of the Nexus, or a catalog, says that the mod needs: ID and name.
    #[serde(default)]
    pub needs: Vec<(u64, String)>,
}

const PAGE: usize = 60;

/// What comes before a name in the search to see the mods of an author.
pub const AUTHOR: &str = "author:";

/// "author:Somebody" is the author; anything else is a search.
fn of_author(query: &str) -> (Option<&str>, &str) {
    let q = query.trim();
    match q.split_at_checked(AUTHOR.len()).filter(|(a, _)| a.eq_ignore_ascii_case(AUTHOR)) {
        Some((_, name)) if !name.trim().is_empty() => (Some(name.trim()), ""),
        Some(_) => (None, ""),
        None => (None, q),
    }
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .user_agent(concat!("linmods/", env!("CARGO_PKG_VERSION")))
        .timeout_connect(Duration::from_secs(15))
        .timeout_read(Duration::from_secs(60))
        .build()
}

// ---- Nexus -------------------------------------------------------------------

/// What the search on the Nexus is limited to, as on the site.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Filter {
    /// Index of `NEXUS_SORTS`.
    pub sort: usize,
    /// Added in the last days (0: any time).
    pub days: u64,
    pub category: Option<String>,
    pub language: Option<String>,
    /// All of them.
    pub tags: Vec<String>,
}

/// Fields the Nexus sorts by, and in which direction.
pub const NEXUS_SORTS: [(&str, &str); 9] = [
    ("downloads", "DESC"),
    ("endorsements", "DESC"),
    ("uniqueDownloads", "DESC"),
    ("createdAt", "DESC"),
    ("updatedAt", "DESC"),
    ("lastComment", "DESC"),
    ("name", "ASC"),
    ("size", "DESC"),
    ("random", ""),
];

/// The categories, languages and tags of a game's mods on the Nexus, with how many mods each has.
#[derive(Debug, Clone, Default)]
pub struct Facets {
    pub categories: Vec<(String, u64)>,
    pub languages: Vec<(String, u64)>,
    pub tags: Vec<(String, u64)>,
}

/// The variables of the query. Category, language and tags go in the filter that comes after the counting, so that
/// the lists to choose from stay whole.
fn nexus_query(domain: &str, query: &str, f: &Filter, adult: bool, now: u64) -> serde_json::Value {
    let mut filter = serde_json::json!({
        "gameDomainName": [{"value": domain}],
        "status": [{"value": "published"}],
    });
    if !adult {
        filter["adultContent"] = serde_json::json!([{"value": false}]);
    }
    let (author, q) = of_author(query);
    if let Some(a) = author {
        filter["uploader"] = serde_json::json!([{"value": a}]);
    }
    if !q.is_empty() {
        filter["nameStemmed"] = serde_json::json!([{"value": q}]);
    }
    if f.days > 0 {
        filter["createdAt"] = serde_json::json!([{"value": now.saturating_sub(f.days * 86400).to_string(), "op": "GTE"}]);
    }
    let mut post = serde_json::json!({});
    if let Some(c) = &f.category {
        post["categoryName"] = serde_json::json!([{"value": c}]);
    }
    if let Some(l) = &f.language {
        post["languageName"] = serde_json::json!([{"value": l}]);
    }
    if !f.tags.is_empty() {
        post["tag"] = f.tags.iter().map(|t| serde_json::json!({"value": t})).collect();
    }
    let (field, dir) = NEXUS_SORTS.get(f.sort).copied().unwrap_or(NEXUS_SORTS[0]);
    let sort = match field {
        "random" => serde_json::json!([{field: {"seed": now % 100_000}}]),
        "downloads" if !q.is_empty() => serde_json::json!([{"relevance": {"direction": "DESC"}}, {"downloads": {"direction": "DESC"}}]),
        _ => serde_json::json!([{field: {"direction": dir}}]),
    };
    let facets = serde_json::json!({"categoryName": [], "languageName": [], "tag": []});
    serde_json::json!({"filter": filter, "post": post, "sort": sort, "facets": facets, "count": PAGE})
}

pub fn nexus_search(domain: &str, query: &str, f: &Filter, adult: bool) -> Result<(Vec<Listing>, Facets)> {
    let body = serde_json::json!({
        "query": format!("query($filter: ModsFilter, $post: ModsFilter, $facets: ModsFacet, $sort: [ModsSort!], $count: Int) {{ mods(filter: $filter, postFilter: $post, facets: $facets, sort: $sort, count: $count) {{ facetsData nodes {{ {FIELDS} {} }} }} }}", crate::deps::REQUIREMENTS),
        "variables": nexus_query(domain, query, f, adult, crate::records::now()),
    });
    let v: serde_json::Value = crate::nexus::named(agent().post(&crate::nexus::graphql()))
        .send_json(body)
        .map_err(|e| anyhow!(e.to_string()))
        .context(tr!("couldn't reach the Nexus", "falha ao falar com o Nexus"))?
        .into_json()?;
    if let Some(err) = v["errors"][0]["message"].as_str() {
        return Err(anyhow!("Nexus: {err}"));
    }
    let counted = |k: &str| {
        let all = v["data"]["mods"]["facetsData"][k].as_object();
        let mut all: Vec<(String, u64)> = all.into_iter().flatten().filter_map(|(k, n)| Some((k.clone(), n.as_u64()?))).filter(|(_, n)| *n > 0).collect();
        all.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        all
    };
    let facets = Facets { categories: counted("categoryName"), languages: counted("languageName"), tags: counted("tag") };
    Ok((listings(domain, &v["data"]["mods"]["nodes"]), facets))
}

/// What a result needs, in the answers of the Nexus.
const FIELDS: &str = "modId name summary version author uploader { name } pictureUrl thumbnailUrl downloads";

fn listings(domain: &str, nodes: &serde_json::Value) -> Vec<Listing> {
    let s = |n: &serde_json::Value, k: &str| n[k].as_str().unwrap_or("").trim().to_string();
    let one = |n: &serde_json::Value| {
        let id = n["modId"].as_u64()?;
        Some(Listing {
            source: Some(Source::Nexus),
            id: id.to_string(),
            name: s(n, "name"),
            author: s(n, "author"),
            namespace: s(&n["uploader"], "name"),
            summary: s(n, "summary"),
            version: s(n, "version"),
            downloads: n["downloads"].as_u64().unwrap_or(0),
            icon_url: n["thumbnailUrl"].as_str().or(n["pictureUrl"].as_str()).map(String::from),
            page: crate::nexus::mod_page(domain, id),
            needs: crate::deps::requirements(n).into_iter().filter(|(need, _)| *need != id).collect(),
            ..Default::default()
        })
    };
    nodes.as_array().into_iter().flatten().filter_map(one).collect()
}

/// These mods, by name, with only the ones that have this in their names.
pub fn nexus_mods(domain: &str, ids: &[u64], query: &str) -> Result<Vec<Listing>> {
    let mut out = Vec::new();
    for some in ids.chunks(50) {
        let ids: Vec<_> = some.iter().map(|id| serde_json::json!({"gameDomain": domain, "modId": id})).collect();
        let query = format!("query($ids: [CompositeDomainWithIdInput!]!, $count: Int) {{ legacyModsByDomain(ids: $ids, count: $count) {{ nodes {{ {FIELDS} {} }} }} }}", crate::deps::REQUIREMENTS);
        let v = crate::nexus::ask(&query, serde_json::json!({"ids": ids, "count": some.len()}))?;
        out.extend(listings(domain, &v["legacyModsByDomain"]["nodes"]));
    }
    let q = normalize(query);
    out.retain(|l| q.is_empty() || normalize(&l.name).contains(&q));
    out.sort_by_key(|l| l.name.to_lowercase());
    Ok(out)
}

// ---- Thunderstore ----------------------------------------------------------------

#[derive(Clone)]
struct TsPackage {
    listing: Listing,
    updated: String,
    rating: i64,
    adult: bool,
    deprecated: bool,
}

type TsCache = HashMap<String, (Instant, Vec<TsPackage>)>;
static TS_CACHE: Mutex<Option<TsCache>> = Mutex::new(None);

fn ts_cache_file(store: Store, community: &str) -> std::path::PathBuf {
    store.cache_dir().join(format!("{community}-packages.json"))
}

/// The community's whole package list: memory, then disk (an hour), then the site.
fn ts_packages(store: Store, community: &str) -> Result<Vec<TsPackage>> {
    const TTL: Duration = Duration::from_secs(3600);
    let key = format!("{}/{community}", store.label());
    let known = || TS_CACHE.lock().unwrap_or_else(|e| e.into_inner()).as_ref().and_then(|m| m.get(&key)).filter(|(t, _)| t.elapsed() < TTL).map(|(_, list)| list.clone());
    if let Some(list) = known() {
        return Ok(list);
    }
    // The check for updates and the search can ask at the same time: the second waits for what the first gets.
    static ASKING: Mutex<()> = Mutex::new(());
    let _one = ASKING.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(list) = known() {
        return Ok(list);
    }
    let file = ts_cache_file(store, community);
    let fresh = fs::metadata(&file).and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|e| e < TTL));
    let kept = fresh.then_some(&file).and_then(|f| parse_ts(store, community, BufReader::new(fs::File::open(f).ok()?), &mut std::io::sink()).ok());
    let list = match kept {
        Some(list) => list,
        None => {
            let url = format!("{}/c/{community}/api/v1/package/", store.site());
            let answer = agent()
                .get(&url)
                .call()
                .map_err(|e| anyhow!(e.to_string()))
                .with_context(|| crate::thunderstore::unreachable(store))?
                .into_reader();
            // Lethal Company's has 340 MB: it is read a package at a time, and only what is used here is kept.
            fs::create_dir_all(store.cache_dir())?;
            let tmp = file.with_extension("part");
            let mut keep = BufWriter::new(fs::File::create(&tmp)?);
            let list = parse_ts(store, community, BufReader::with_capacity(1 << 16, answer.take(4 << 30)), &mut keep);
            match list.is_ok() && keep.flush().is_ok() {
                true => fs::rename(&tmp, &file)?,
                false => _ = fs::remove_file(&tmp),
            }
            list?
        }
    };
    TS_CACHE
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get_or_insert_with(HashMap::new)
        .insert(key, (Instant::now(), list.clone()));
    Ok(list)
}

/// What is read of a package, and kept in the disk, in the form that the site has.
#[derive(Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct Raw {
    #[serde(deserialize_with = "or_none")]
    owner: String,
    #[serde(deserialize_with = "or_none")]
    name: String,
    #[serde(deserialize_with = "or_none")]
    categories: Vec<String>,
    #[serde(deserialize_with = "or_none")]
    date_updated: String,
    #[serde(deserialize_with = "or_none")]
    rating_score: i64,
    #[serde(deserialize_with = "or_none")]
    is_deprecated: bool,
    #[serde(deserialize_with = "or_none")]
    has_nsfw_content: bool,
    #[serde(deserialize_with = "or_none")]
    versions: Vec<RawVersion>,
}

#[derive(Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct RawVersion {
    #[serde(deserialize_with = "or_none")]
    version_number: String,
    #[serde(deserialize_with = "or_none")]
    date_created: String,
    #[serde(deserialize_with = "or_none")]
    downloads: u64,
    // Only of the newest one, in the disk.
    #[serde(deserialize_with = "or_none", skip_serializing_if = "String::is_empty")]
    description: String,
    #[serde(deserialize_with = "or_none", skip_serializing_if = "String::is_empty")]
    icon: String,
    #[serde(deserialize_with = "or_none", skip_serializing_if = "Vec::is_empty")]
    dependencies: Vec<String>,
}

/// `null` is the same as nothing.
fn or_none<'de, D: serde::Deserializer<'de>, T: Default + serde::Deserialize<'de>>(d: D) -> Result<T, D::Error> {
    Ok(<Option<T> as serde::Deserialize>::deserialize(d)?.unwrap_or_default())
}

/// Reads the list a package at a time. `keep` gets the same list, without what isn't used here.
fn parse_ts(store: Store, community: &str, text: impl Read, keep: &mut dyn Write) -> Result<Vec<TsPackage>> {
    struct Reader<'a>(Store, &'a str, &'a mut dyn Write);
    impl<'de> serde::de::Visitor<'de> for Reader<'_> {
        type Value = Vec<TsPackage>;
        fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            f.write_str("a list of packages")
        }
        fn visit_seq<A: serde::de::SeqAccess<'de>>(self, mut all: A) -> Result<Self::Value, A::Error> {
            let mut out = Vec::new();
            let mut before = "[";
            while let Some(mut p) = all.next_element::<Raw>()? {
                for v in p.versions.iter_mut().skip(1) {
                    (v.description, v.icon, v.dependencies) = Default::default();
                }
                let kept = self.2.write_all(before.as_bytes()).map_err(serde_json::Error::io).and_then(|()| serde_json::to_writer(&mut *self.2, &p));
                kept.map_err(serde::de::Error::custom)?;
                before = ",";
                out.extend(package(self.0, self.1, p));
            }
            self.2.write_all(if out.is_empty() && before == "[" { b"[]" } else { b"]" }).map_err(serde::de::Error::custom)?;
            Ok(out)
        }
    }
    let mut from = serde_json::Deserializer::from_reader(text);
    serde::Deserializer::deserialize_seq(&mut from, Reader(store, community, keep)).context(store.label())
}

fn package(store: Store, community: &str, p: Raw) -> Option<TsPackage> {
    let downloads = p.versions.iter().map(|v| v.downloads).sum();
    let latest = p.versions.into_iter().next()?;
    let trim = |s: String| s.trim().to_string();
    let (ns, name) = (trim(p.owner), trim(p.name));
    let r = PackageRef { namespace: ns.clone(), name: name.clone(), version: None, store };
    // Loader packs, modpacks and r2modman itself are not mods to install here.
    if crate::thunderstore::is_loader_pack(&r) || p.categories.iter().any(|c| c.eq_ignore_ascii_case("modpacks")) || r.full_name() == "ebkr-r2modman" {
        return None;
    }
    let deps = latest.dependencies.iter().filter_map(|d| PackageRef::parse(d).ok()).filter(|d| !crate::thunderstore::is_loader_pack(d)).map(|d| d.full_name()).collect();
    Some(TsPackage {
        listing: Listing {
            source: Some(store.source()),
            id: r.versioned(),
            page: crate::thunderstore::package_page(community, &r),
            name: name.replace('_', " "),
            author: ns.clone(),
            namespace: ns,
            summary: trim(latest.description),
            version: trim(latest.version_number),
            downloads,
            icon_url: Some(latest.icon).filter(|i| !i.is_empty()),
            deps,
            needs: Vec::new(),
        },
        updated: trim(p.date_updated),
        rating: p.rating_score,
        adult: p.has_nsfw_content,
        deprecated: p.is_deprecated,
    })
}

/// Latest version of every package in the community, by `PackageRef::key`.
pub fn ts_latest(store: Store, community: &str) -> Result<HashMap<String, String>> {
    Ok(ts_packages(store, community)?
        .into_iter()
        .map(|p| (p.listing.id.to_lowercase(), p.listing.version))
        .collect())
}

/// The packages of the community that their authors marked as deprecated, as above.
pub fn ts_deprecated(store: Store, community: &str) -> Result<Vec<String>> {
    Ok(ts_packages(store, community)?.into_iter().filter(|p| p.deprecated).map(|p| p.listing.id.to_lowercase()).collect())
}

/// Every version of a package and when it came out (Unix time), newest first.
pub fn ts_versions(community: &str, r: &PackageRef) -> Result<Vec<(String, u64)>> {
    ts_packages(r.store, community)?;
    let all: Vec<Raw> = serde_json::from_reader(BufReader::new(fs::File::open(ts_cache_file(r.store, community))?))?;
    let pkg = all.into_iter().find(|p| p.owner.eq_ignore_ascii_case(&r.namespace) && p.name.eq_ignore_ascii_case(&r.name));
    let pkg = pkg.with_context(|| crate::thunderstore::not_found(r.store))?;
    Ok(pkg.versions.into_iter().map(|v| (v.version_number, unix_time(&v.date_created))).collect())
}

/// "2026-10-11T12:00:00Z" → Unix time of that day. 0 when it isn't a date.
pub fn unix_time(s: &str) -> u64 {
    let n: Vec<i64> = s.get(..10).unwrap_or_default().split('-').filter_map(|p| p.parse().ok()).collect();
    let [y, m, d] = n[..] else { return 0 };
    let y = if m <= 2 { y - 1 } else { y };
    let (era, yoe) = (y.div_euclid(400), y.rem_euclid(400));
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let days = era * 146097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719468;
    u64::try_from(days * 86400).unwrap_or(0)
}

pub fn ts_search(store: Store, community: &str, query: &str, sort: Sort, adult: bool, deprecated: bool) -> Result<Vec<Listing>> {
    let (author, q) = of_author(query);
    let q = normalize(q);
    let mut list: Vec<TsPackage> = ts_packages(store, community)?
        .into_iter()
        .filter(|p| (adult || !p.adult) && (deprecated || !p.deprecated))
        .filter(|p| author.is_none_or(|a| p.listing.namespace.eq_ignore_ascii_case(a)))
        .filter(|p| q.is_empty() || normalize(&p.listing.name).contains(&q) || normalize(&p.listing.author).contains(&q))
        .collect();
    match sort {
        Sort::Popular => list.sort_by(|a, b| b.listing.downloads.cmp(&a.listing.downloads).then(b.rating.cmp(&a.rating))),
        Sort::Updated => list.sort_by(|a, b| b.updated.cmp(&a.updated)),
        Sort::Name => list.sort_by_key(|p| p.listing.name.to_lowercase()),
    }
    // With a search, exact name matches first.
    if !q.is_empty() {
        list.sort_by_key(|p| normalize(&p.listing.name) != q);
    }
    Ok(list.into_iter().take(PAGE).map(|p| p.listing).collect())
}

// ---- Installed or similar --------------------------------------------------------

/// Name for comparing across sites: lowercase letters and digits only, without the
/// loader suffixes packages add ("NPCMapLocations_BepInEx").
pub fn normalize(s: &str) -> String {
    let mut n: String = s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect();
    for suffix in ["bepinex5", "bepinex", "melonloader", "smapi"] {
        if n.len() > suffix.len() + 2 && n.ends_with(suffix) {
            n.truncate(n.len() - suffix.len());
        }
    }
    n
}

/// How a result relates to what is installed.
#[derive(Debug, Clone, PartialEq)]
pub enum Match {
    None,
    /// The same mod, from the same site. `newer` = the site has a newer version.
    Installed { newer: bool },
    /// A mod with the same name, installed from the other site (or unknown origin).
    Similar { name: String, from: Source },
}

pub fn match_installed(l: &Listing, installed: &[Mod]) -> Match {
    let newer = |m: &Mod| m.version.as_deref().is_some_and(|v| !l.version.is_empty() && crate::nexus::is_newer(&l.version, v));
    let same = installed.iter().find(|m| match l.source {
        Some(Source::Nexus) => m.nexus_key.as_ref().is_some_and(|(d, id)| crate::nexus::is(d) && id.to_string() == l.id),
        Some(Source::GameBanana) => m.nexus_key.as_ref().is_some_and(|(d, id)| crate::gamebanana::is(d) && id.to_string() == l.id),
        Some(Source::Thunderstore | Source::Hexium) => m.package().is_some_and(|p| p.key() == l.id.to_lowercase()),
        Some(Source::Catalog) => m.nexus_key.as_ref().is_some_and(|(d, id)| crate::catalog::is(d) && id.to_string() == l.id),
        Some(Source::GitHub | Source::Unknown) | None => false,
    });
    if let Some(m) = same {
        return Match::Installed { newer: newer(m) };
    }
    let key = normalize(&l.name);
    if key.len() < 3 {
        return Match::None;
    }
    match installed.iter().find(|m| normalize(&m.name) == key) {
        Some(m) => Match::Similar { name: m.name.clone(), from: m.source },
        None => Match::None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn installed(name: &str, source: Source) -> Mod {
        let mut m = crate::mods::Mod::bare(name);
        m.source = source;
        if source == Source::Nexus {
            m.nexus_key = Some(("stardewvalley".into(), 239));
            m.version = Some("3.5.0".into());
        }
        m
    }

    #[test]
    fn filters_of_the_nexus() {
        let all = nexus_query("witcher3", " ", &Filter::default(), false, 1000);
        assert_eq!(all["post"], serde_json::json!({}));
        assert!(all["filter"]["nameStemmed"].is_null() && all["filter"]["createdAt"].is_null());
        assert_eq!(all["filter"]["adultContent"][0]["value"], false);
        assert_eq!(all["sort"], serde_json::json!([{"downloads": {"direction": "DESC"}}]));
        let f = Filter { sort: 6, days: 7, category: Some("Armour".into()), language: Some("English".into()), tags: vec!["A".into(), "B".into()] };
        let some = nexus_query("witcher3", "map", &f, true, 7 * 86400 + 5);
        assert_eq!(some["filter"]["createdAt"], serde_json::json!([{"value": "5", "op": "GTE"}]));
        assert_eq!(some["post"], serde_json::json!({"categoryName": [{"value": "Armour"}], "languageName": [{"value": "English"}], "tag": [{"value": "A"}, {"value": "B"}]}));
        assert_eq!(some["sort"], serde_json::json!([{"name": {"direction": "ASC"}}]));
        assert!(some["filter"]["adultContent"].is_null());
        let by = nexus_query("witcher3", "Author: Some One", &Filter::default(), false, 1000);
        assert_eq!((&by["filter"]["uploader"][0]["value"], by["filter"]["nameStemmed"].is_null()), (&"Some One".into(), true));
        assert_eq!((of_author("author:"), of_author("authority")), ((None, ""), (None, "authority")));
    }

    #[test]
    fn spots_the_same_mod_on_the_other_site() {
        assert_eq!(normalize("NPC_Map_Locations_BepInEx"), normalize("NPC Map Locations"));
        let have = [installed("NPC Map Locations", Source::Nexus)];
        let ts = Listing { source: Some(Source::Thunderstore), id: "x-NPC_Map_Locations".into(), name: "NPC Map Locations".into(), ..Default::default() };
        assert_eq!(match_installed(&ts, &have), Match::Similar { name: "NPC Map Locations".into(), from: Source::Nexus });
        let nexus = Listing { source: Some(Source::Nexus), id: "239".into(), name: "NPC Map Locations".into(), version: "3.5.2".into(), ..Default::default() };
        assert_eq!(match_installed(&nexus, &have), Match::Installed { newer: true });
        let other = Listing { source: Some(Source::Nexus), id: "1".into(), name: "Other".into(), ..Default::default() };
        assert_eq!(match_installed(&other, &have), Match::None);
    }

    #[test]
    fn dates_become_unix_time() {
        assert_eq!(unix_time("1970-01-02T00:00:00Z"), 86400);
        assert_eq!(unix_time("2024-02-29T10:00:00Z"), 1709164800);
        assert_eq!(unix_time("soon"), 0);
    }

    #[test]
    fn reads_the_thunderstore_list() {
        let text = r#"[
          {"owner":"A","name":"Cool_Mod","categories":["Mods"],"date_updated":"2026-01-02","rating_score":5,"is_deprecated":false,"has_nsfw_content":false,
           "versions":[{"version_number":"1.1.0","description":"Does things","icon":"https://x/i.png","downloads":10,"dependencies":["BepInEx-BepInExPack-5.4.2100","B-Lib-1.0.0"]},{"version_number":"1.0.0","downloads":5}]},
          {"owner":"BepInEx","name":"BepInExPack_PEAK","categories":[],"versions":[{"version_number":"5","downloads":1}]},
          {"owner":"C","name":"Old","categories":[],"is_deprecated":true,"versions":[{"version_number":"1","downloads":99}]}
        ]"#;
        let mut kept = Vec::new();
        let list = parse_ts(Store::Thunderstore, "peak", text.as_bytes(), &mut kept).unwrap();
        // What is kept in the disk says the same, also about the ones that aren't shown.
        let mut again = Vec::new();
        let same = parse_ts(Store::Thunderstore, "peak", &kept[..], &mut again).unwrap();
        let said = |l: &[TsPackage]| l.iter().map(|p| format!("{:?}", (&p.listing, &p.updated, p.rating, p.adult, p.deprecated))).collect::<Vec<_>>();
        assert_eq!((said(&same), &again), (said(&list), &kept));
        assert!(String::from_utf8(kept).unwrap().contains("BepInExPack_PEAK"));
        let nothing = &mut std::io::sink();
        assert!(parse_ts(Store::Thunderstore, "peak", &text.as_bytes()[..200], nothing).is_err());
        let null = r#"[{"owner":"A","name":"B","categories":null,"versions":[{"version_number":"1","icon":null}]}]"#;
        assert_eq!(parse_ts(Store::Thunderstore, "peak", null.as_bytes(), nothing).unwrap().len(), 1);
        assert_eq!(list.len(), 2, "loader pack skipped");
        let same = &parse_ts(Store::Hexium, "peak", text.as_bytes(), nothing).unwrap()[0].listing;
        assert_eq!((same.id.as_str(), same.page.as_str()), ("hexium:A-Cool_Mod", "https://peak.hexium.gg/mods/A/Cool_Mod"));
        let mut here = installed("Cool Mod", Source::Thunderstore);
        (here.ts_key, here.version) = (Some(("A".into(), "Cool_Mod".into())), Some("1.1.0".into()));
        assert_eq!(match_installed(&list[0].listing, std::slice::from_ref(&here)), Match::Installed { newer: false });
        assert_eq!(match_installed(same, &[here]), Match::Similar { name: "Cool Mod".into(), from: Source::Thunderstore });
        let cool = &list[0].listing;
        assert_eq!((cool.id.as_str(), cool.name.as_str(), cool.downloads), ("A-Cool_Mod", "Cool Mod", 15));
        assert_eq!(cool.deps, ["B-Lib"]);
        assert!(list[1].deprecated && !list[1].adult && !list[0].deprecated);
    }
}
