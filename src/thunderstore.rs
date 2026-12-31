//! Thunderstore packages (the r2modman site): find a package, resolve its dependencies,
//! download and install them. The loader itself (BepInExPack) is left to the loader
//! installer, so packs are skipped as dependencies. Hexium is another site that answers the
//! same way.

use crate::games::{Game, Loader};
use crate::records::Record;
use crate::steam::SteamGame;
use anyhow::{Context, Result, anyhow, bail};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

/// The site of a package. Never a guess: the same name can be somebody else's on the other.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Store {
    #[default]
    Thunderstore,
    Hexium,
}

impl Store {
    pub fn label(self) -> &'static str {
        match self {
            Store::Thunderstore => "Thunderstore",
            Store::Hexium => "Hexium",
        }
    }

    pub fn source(self) -> crate::mods::Source {
        match self {
            Store::Thunderstore => crate::mods::Source::Thunderstore,
            Store::Hexium => crate::mods::Source::Hexium,
        }
    }

    /// Before the name of a package written down.
    fn mark(self) -> &'static str {
        match self {
            Store::Thunderstore => "",
            Store::Hexium => "hexium:",
        }
    }

    /// Test builds can point to a server of their own.
    pub fn site(self) -> String {
        let (var, address) = match self {
            Store::Thunderstore => ("LINMODS_THUNDERSTORE", "https://thunderstore.io"),
            Store::Hexium => ("LINMODS_HEXIUM", "https://hexium.gg"),
        };
        std::env::var(var).ok().filter(|_| cfg!(debug_assertions)).unwrap_or_else(|| address.into())
    }

    /// Does the site keep its files there?
    fn keeps(self, url: &str) -> bool {
        let of_test = || cfg!(debug_assertions) && url.starts_with("http://127.0.0.1:") && url.starts_with(&format!("{}/", self.site()));
        url.starts_with(match self {
            Store::Thunderstore => "https://thunderstore.io/",
            Store::Hexium => "https://cdn.hexium.gg/",
        }) || of_test()
    }

    pub fn cache_dir(self) -> PathBuf {
        std::env::var_os("XDG_CACHE_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .unwrap_or_else(|| crate::steam::home().join(".cache"))
            .join("linmods")
            .join(self.label().to_lowercase())
    }
}

/// The game of an address of Hexium's, "https://<game>.hexium.gg/<the rest>", and the rest.
fn on_hexium(page: &str) -> Option<(&str, &str)> {
    let (host, rest) = page.strip_prefix("https://")?.split_once('/')?;
    host.strip_suffix(".hexium.gg").filter(|g| plain_slug(g)).map(|g| (g, rest))
}

/// Is it a page of one of the stores?
pub fn is_page(url: &str) -> bool {
    url.starts_with("https://thunderstore.io/") || on_hexium(url).is_some()
}

/// A package as the user names it: `Namespace-Name`, `Namespace-Name-1.2.3`, a
/// thunderstore.io page or an r2modman `ror2mm://` link. Of Hexium, `hexium:Namespace-Name`
/// or its page.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PackageRef {
    pub namespace: String,
    pub name: String,
    pub version: Option<String>,
    #[serde(default)]
    pub store: Store,
}

/// One version of a package, from the API.
#[derive(Debug, Clone)]
pub struct Package {
    pub namespace: String,
    pub name: String,
    pub version: String,
    pub download_url: String,
    pub dependencies: Vec<String>,
    pub store: Store,
}

impl Package {
    /// Folder name r2modman uses (`BepInEx/plugins/<Namespace-Name>`), which the mod list
    /// also reads.
    pub fn folder(&self) -> String {
        format!("{}-{}", self.namespace, self.name)
    }

    pub fn display_name(&self) -> String {
        self.name.replace('_', " ")
    }
}

fn plain(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn version_ok(s: &str) -> bool {
    !s.is_empty() && s.split('.').all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()))
}

impl PackageRef {
    pub fn parse(input: &str) -> Result<Self> {
        let s = input.trim();
        match s.strip_prefix(Store::Hexium.mark()) {
            Some(rest) => Self::parse_in(Store::Hexium, rest),
            None => Self::parse_in(Store::Thunderstore, s),
        }
    }

    /// A name without a mark is of this store.
    fn parse_in(mut store: Store, s: &str) -> Result<Self> {
        let bad = || anyhow!("{}", tr!("not a Thunderstore package: {s}", "não é um pacote da Thunderstore: {s}"));
        let parts: Vec<&str> = if let Some(rest) = s.strip_prefix("ror2mm://v1/install/") {
            // ror2mm://v1/install/thunderstore.io/<ns>/<name>/<version>/
            let p: Vec<&str> = rest.trim_end_matches('/').split('/').collect();
            match p.as_slice() {
                [host, ns, name, ver] => {
                    if *host == "hexium.gg" || host.ends_with(".hexium.gg") {
                        store = Store::Hexium;
                    }
                    vec![ns, name, ver]
                }
                _ => return Err(bad()),
            }
        } else if let Some((_, rest)) = on_hexium(s) {
            store = Store::Hexium;
            match rest.split(['?', '#']).next().unwrap_or("").trim_end_matches('/').split('/').collect::<Vec<_>>().as_slice() {
                ["mods", ns, name] => vec![ns, name],
                _ => return Err(bad()),
            }
        } else if let Some(rest) = s.strip_prefix("https://thunderstore.io/").or_else(|| s.strip_prefix("thunderstore.io/")) {
            let p: Vec<&str> = rest.split(['?', '#']).next().unwrap_or("").trim_end_matches('/').split('/').collect();
            match p.as_slice() {
                ["c", _, "p", ns, name] | ["package", ns, name] => vec![ns, name],
                ["c", _, "p", ns, name, "v", ver] => vec![ns, name, ver],
                _ => return Err(bad()),
            }
        } else {
            // Namespace-Name[-1.2.3]; names may not contain '-', but the namespaces do.
            let (full, version) = match s.rsplit_once('-') {
                Some((full, v)) if v.contains('.') && version_ok(v) => (full, Some(v)),
                _ => (s, None),
            };
            let (ns, name) = full.rsplit_once('-').ok_or_else(bad)?;
            [ns, name].into_iter().chain(version).collect()
        };
        let (ns, name) = (parts[0], parts[1]);
        let version = parts.get(2).map(|v| v.to_string());
        if !ns.split('-').all(plain) || !plain(name) || version.as_deref().is_some_and(|v| !version_ok(v)) {
            return Err(bad());
        }
        Ok(PackageRef { namespace: ns.into(), name: name.into(), version, store })
    }

    /// With the version, when the name came with one: `parse` reads it back.
    pub fn versioned(&self) -> String {
        match &self.version {
            Some(v) => format!("{}{}-{v}", self.store.mark(), self.full_name()),
            None => format!("{}{}", self.store.mark(), self.full_name()),
        }
    }

    /// The same for every version, and for every way of writing the name.
    pub fn key(&self) -> String {
        format!("{}{}", self.store.mark(), self.full_name()).to_lowercase()
    }

    pub fn full_name(&self) -> String {
        format!("{}-{}", self.namespace, self.name)
    }
}

/// The loader packs (BepInExPack, BepInExPack_<Game>, MelonLoader) are installed by the
/// loader installer, not as mods.
pub fn is_loader_pack(r: &PackageRef) -> bool {
    // UE4SS takes the place of the shimloaders, which only work with the folders of r2modman.
    let shim = ["unreal_shimloader", "votv_shimloader"].iter().any(|n| r.name.eq_ignore_ascii_case(n));
    shim || r.name.starts_with("BepInExPack") || r.name.eq_ignore_ascii_case("MelonLoader") || r.full_name() == "BepInEx-BepInEx"
}

pub fn unreachable(store: Store) -> String {
    tr!("couldn't reach {}", "falha ao falar com o site {}", store.label())
}

pub fn not_found(store: Store) -> String {
    tr!("{}: package not found", "{}: pacote não encontrado", store.label())
}

/// `path` is after the address of the site. None: there is nothing there.
fn get(store: Store, path: &str) -> Result<Option<serde_json::Value>> {
    let url = format!("{}/api/experimental/{path}", store.site());
    let mut answer = crate::fetch::agent().get(&url).call();
    // A long list of mods asks for more than the site takes at once: it says how long to wait.
    for _ in 0..6 {
        let Err(ureq::Error::Status(429, r)) = &answer else { break };
        let wait = r.header("Retry-After").and_then(|s| s.trim().parse().ok()).unwrap_or(15);
        std::thread::sleep(std::time::Duration::from_secs(wait.min(60)));
        answer = crate::fetch::agent().get(&url).call();
    }
    match answer {
        Ok(r) => Ok(Some(r.into_json()?)),
        Err(ureq::Error::Status(404, _)) => Ok(None),
        Err(e) => Err(anyhow!(e).context(unreachable(store))),
    }
}

fn package_from(store: Store, v: &serde_json::Value) -> Result<Package> {
    let s = |k: &str| v[k].as_str().map(String::from).ok_or_else(|| anyhow!("{}: missing {k}", store.label()));
    Ok(Package {
        namespace: s("namespace")?,
        name: s("name")?,
        version: s("version_number")?,
        download_url: s("download_url")?,
        dependencies: v["dependencies"].as_array().into_iter().flatten().filter_map(|d| d.as_str().map(String::from)).collect(),
        store,
    })
}

/// The requested version, or the latest one. None: the site has no such package.
fn find(r: &PackageRef) -> Result<Option<Package>> {
    let (ns, name) = (&r.namespace, &r.name);
    let found = match &r.version {
        Some(v) => get(r.store, &format!("package/{ns}/{name}/{v}/"))?,
        None => get(r.store, &format!("package/{ns}/{name}/"))?.map(|p| p["latest"].clone()),
    };
    found.map(|v| package_from(r.store, &v)).transpose()
}

pub fn fetch(r: &PackageRef) -> Result<Package> {
    find(r)?.with_context(|| not_found(r.store))
}

/// The package and every dependency, dependencies first, without loader packs. Each
/// dependency comes in its latest version (the version in the list is a minimum).
pub fn resolve(root: &PackageRef) -> Result<Vec<Package>> {
    let mut order = Vec::new();
    let mut seen = HashSet::new();
    visit(root, &mut seen, &mut order, 0)?;
    Ok(order)
}

fn visit(r: &PackageRef, seen: &mut HashSet<String>, order: &mut Vec<Package>, depth: u32) -> Result<()> {
    if depth > 20 || !seen.insert(r.full_name().to_lowercase()) || is_loader_pack(r) {
        return Ok(());
    }
    let mut pkg = find(r).with_context(|| r.full_name())?;
    // Mods of Hexium also ask for libraries that are only on Thunderstore.
    if pkg.is_none() && depth > 0 && r.store == Store::Hexium {
        pkg = find(&PackageRef { store: Store::Thunderstore, ..r.clone() }).with_context(|| r.full_name())?;
    }
    let pkg = pkg.with_context(|| not_found(r.store)).with_context(|| r.full_name())?;
    for d in &pkg.dependencies {
        if let Ok(mut dep) = PackageRef::parse_in(pkg.store, d) {
            dep.version = None;
            visit(&dep, seen, order, depth + 1)?;
        }
    }
    order.push(pkg);
    Ok(())
}

/// Downloads the package zip (cached: a version never changes).
pub fn download(p: &Package, mut progress: impl FnMut(u64, u64)) -> Result<PathBuf> {
    if !p.store.keeps(&p.download_url) {
        bail!("{}: unexpected download address", p.store.label());
    }
    let dir = p.store.cache_dir();
    fs::create_dir_all(&dir)?;
    let path = dir.join(format!("{}-{}.zip", p.folder(), p.version));
    if path.is_file() {
        return Ok(path);
    }
    crate::fetch::file(&p.download_url, &path, &Default::default(), &|| true, &mut progress)?;
    Ok(path)
}

/// Thunderstore's game list (the one r2modman uses), cached for a day: maps Steam AppIDs
/// to communities ("peak", "riskofrain2"...).
pub fn schema() -> Option<serde_json::Value> {
    daily(&schema_file(), || get(Store::Thunderstore, "schema/dev/latest/").ok()?)
}

fn schema_file() -> PathBuf {
    Store::Thunderstore.cache_dir().join("schema.json")
}

/// Hexium's own list of games.
fn games_file() -> PathBuf {
    Store::Hexium.cache_dir().join("games.json")
}

/// A list that is asked for once a day. The old one, when the site doesn't answer.
fn daily(p: &Path, ask: impl FnOnce() -> Option<serde_json::Value>) -> Option<serde_json::Value> {
    let fresh = fs::metadata(p)
        .and_then(|m| m.modified())
        .is_ok_and(|t| t.elapsed().is_ok_and(|e| e.as_secs() < 24 * 3600));
    if !fresh && let Some(v) = ask() {
        let _ = p.parent().map(fs::create_dir_all);
        let _ = fs::write(p, v.to_string());
        return Some(v);
    }
    saved(p)
}

fn saved(p: &Path) -> Option<serde_json::Value> {
    serde_json::from_str(&fs::read_to_string(p).ok()?).ok()
}

/// Community from the cached game lists only (never touches the network): for the UI.
pub fn community_cached(store: Store, game: &SteamGame) -> Option<String> {
    let slug = saved(&schema_file()).and_then(|v| community_in(&v, game));
    match store {
        Store::Thunderstore => slug,
        Store::Hexium => game_in(&saved(&games_file())?, slug.as_deref(), &game.name),
    }
}

pub fn package_page(community: &str, r: &PackageRef) -> String {
    let (ns, name) = (&r.namespace, &r.name);
    match r.store {
        Store::Thunderstore => format!("https://thunderstore.io/c/{community}/p/{ns}/{name}/"),
        Store::Hexium => format!("https://{community}.hexium.gg/mods/{ns}/{name}"),
    }
}

/// CHANGELOG.md of a version. `None`: it has none.
pub fn changelog(r: &PackageRef, version: &str) -> Result<Option<String>> {
    Ok(get(r.store, &format!("package/{}/{}/{version}/changelog/", r.namespace, r.name))?.and_then(|v| v["markdown"].as_str().map(String::from)))
}

/// What the store calls the game, if it has it.
pub fn community_for(store: Store, game: &SteamGame) -> Option<String> {
    let slug = schema().and_then(|v| community_in(&v, game));
    match store {
        Store::Thunderstore => slug,
        Store::Hexium => game_in(&daily(&games_file(), || get(Store::Hexium, "community/").ok()?)?, slug.as_deref(), &game.name),
    }
}

/// As above, for who needs one.
pub fn community_of(store: Store, game: &SteamGame) -> Result<String> {
    community_for(store, game).with_context(|| tr!("this game is not on {}", "este jogo não está no site {}", store.label()))
}

/// Hexium's name for a game: its list has no numbers of Steam, but uses Thunderstore's names for the games of both.
fn game_in(list: &serde_json::Value, slug: Option<&str>, name: &str) -> Option<String> {
    let plain = |s: &str| s.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase();
    let ids = || list["results"].as_array().into_iter().flatten().filter_map(|g| Some((g["identifier"].as_str().filter(|i| plain_slug(i))?, g["name"].as_str()?)));
    let found = ids().find(|(id, _)| Some(*id) == slug).or_else(|| ids().find(|(_, n)| plain(n) == plain(name)))?;
    Some(found.0.to_string())
}

fn community_in(schema: &serde_json::Value, game: &SteamGame) -> Option<String> {
    let (key, g) = game_of(schema, game)?;
    // The community is in the package index URL: .../c/<community>/api/...
    let from_index = g["r2modman"][0]["packageIndex"].as_str().and_then(|u| u.split("/c/").nth(1)).and_then(|r| r.split('/').next()).map(String::from);
    Some(from_index.unwrap_or_else(|| key.clone()))
}

/// The mod loader that the packages of a game are for, by the list that was got before.
pub fn loader_cached(game: &SteamGame) -> Option<Loader> {
    loader_in(&saved(&schema_file())?, game)
}

fn loader_in(schema: &serde_json::Value, game: &SteamGame) -> Option<Loader> {
    match game_of(schema, game)?.1["r2modman"][0]["packageLoader"].as_str()? {
        "bepinex" => Some(Loader::BepInEx),
        "melonloader" => Some(Loader::MelonLoader),
        _ => None,
    }
}

fn game_of<'a>(schema: &'a serde_json::Value, game: &SteamGame) -> Option<(&'a String, &'a serde_json::Value)> {
    let id = game.appid.to_string();
    let plain = |s: &str| s.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase();
    let name = plain(&game.name);
    schema["games"].as_object()?.iter().find(|(_, g)| {
        // Games of other launchers go by name.
        let same_name = game.other.is_some() && g["meta"]["displayName"].as_str().is_some_and(|n| plain(n) == name);
        // Half of the games only have their stores in the part for r2modman.
        let lists = std::iter::once(&g["distributions"]).chain(g["r2modman"].as_array().into_iter().flatten().map(|r| &r["distributions"]));
        let on_steam = game.other.is_none()
            && lists.filter_map(|l| l.as_array()).flatten().any(|d| d["platform"] == "steam" && d["identifier"].as_str() == Some(id.as_str()));
        on_steam || same_name
    })
}

/// Does the package belong to this community? The sites only serve the package page
/// under its own community.
pub fn in_community(community: &str, r: &PackageRef) -> bool {
    if !plain_slug(community) {
        return false;
    }
    crate::fetch::agent().head(&package_page(community, r)).call().is_ok()
}

fn plain_slug(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// Does the app know where the packages go in this game?
pub fn takes_packages(g: &Game) -> bool {
    match g.loader {
        Loader::Smapi => false,
        Loader::Files => g.def.is_some_and(|d| !d.packages.is_empty()),
        Loader::BepInEx | Loader::MelonLoader => true,
    }
}

/// Which of the games a package from a link (which doesn't say the game) is for: the
/// first game, in the given order, whose community has the package.
pub fn game_for<'a>(r: &PackageRef, games: &'a [Game]) -> Option<&'a Game> {
    games
        .iter()
        .filter(|g| takes_packages(g))
        .find(|g| community_for(r.store, &g.steam).is_some_and(|c| in_community(&c, r)))
}

/// Is this package (any version) already in the game? Then a dependency is not reinstalled.
pub fn installed(game: &Game, p: &Package) -> bool {
    if game.loader != Loader::BepInEx {
        let same = |t: &crate::records::TsSource| t.namespace.eq_ignore_ascii_case(&p.namespace) && t.name.eq_ignore_ascii_case(&p.name);
        return crate::records::load(game.steam.appid).mods.iter().any(|r| r.thunderstore.as_ref().is_some_and(same));
    }
    let unit = format!("BepInEx/plugins/{}", p.folder());
    game.dir().join(&unit).exists() || game.dir().join(crate::deploy::DISABLED).join(&unit).exists()
}

/// Installs the package with its dependencies. Returns the records, root package last.
pub fn install(game: &Game, r: &PackageRef, replace: bool, mut on_step: impl FnMut(&str)) -> Result<Vec<Record>> {
    if !takes_packages(game) {
        bail!("{}", tr!("the app doesn't install packages of {} in this game", "o app não instala pacotes do site {} neste jogo", r.store.label()));
    }
    let list = resolve(r)?;
    let mut done = Vec::new();
    for p in &list {
        let is_root = p.namespace.eq_ignore_ascii_case(&r.namespace) && p.name.eq_ignore_ascii_case(&r.name);
        if !is_root && installed(game, p) {
            continue;
        }
        on_step(&format!("{} {}", p.display_name(), p.version));
        match put(game, p, replace) {
            Err(e) if list.len() > 1 && e.is::<crate::install::Nothing>() => crate::log::line(&format!("{e:#}")),
            r => done.push(r?),
        }
    }
    Ok(done)
}

/// Downloads and installs one package, without its dependencies.
pub fn put(game: &Game, p: &Package, replace: bool) -> Result<Record> {
    let zip = download(p, |_, _| {})?;
    let source = crate::records::TsSource { namespace: p.namespace.clone(), name: p.name.clone(), version: p.version.clone(), store: p.store };
    crate::install::install_thunderstore(game, &zip, &p.folder(), &p.display_name(), Some(source), replace)
        .with_context(|| tr!("installing {}", "instalando {}", p.folder()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_package_names_and_links() {
        let want = |v: Option<&str>| PackageRef { namespace: "Owner".into(), name: "Cool_Mod".into(), version: v.map(String::from), store: Store::Thunderstore };
        assert_eq!(PackageRef::parse("Owner-Cool_Mod").unwrap(), want(None));
        assert_eq!(PackageRef::parse("Owner-Cool_Mod-1.2.3").unwrap(), want(Some("1.2.3")));
        assert_eq!(PackageRef::parse("https://thunderstore.io/c/peak/p/Owner/Cool_Mod/").unwrap(), want(None));
        assert_eq!(PackageRef::parse("https://thunderstore.io/c/peak/p/Owner/Cool_Mod/v/1.2.3/").unwrap(), want(Some("1.2.3")));
        assert_eq!(PackageRef::parse("https://thunderstore.io/package/Owner/Cool_Mod/").unwrap(), want(None));
        assert_eq!(PackageRef::parse("ror2mm://v1/install/thunderstore.io/Owner/Cool_Mod/1.2.3/").unwrap(), want(Some("1.2.3")));
        for bad in ["Owner", "../x-y", "Owner-Cool_Mod-1.x", "Owner-Co/ol", "https://evil.example/c/p/p/A/B/", "Owner-Mod-1.2-3"] {
            assert!(PackageRef::parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_package_keeps_its_store() {
        let of = |ns: &str, v: Option<&str>| PackageRef { namespace: ns.into(), name: "Cool_Mod".into(), version: v.map(String::from), store: Store::Hexium };
        for (text, want) in [
            ("hexium:Owner-Cool_Mod", of("Owner", None)),
            // Its namespaces can have a hyphen.
            ("hexium:The-Owner-Cool_Mod-1.2.3", of("The-Owner", Some("1.2.3"))),
            ("https://valheim.hexium.gg/mods/The-Owner/Cool_Mod", of("The-Owner", None)),
            ("ror2mm://v1/install/hexium.gg/Owner/Cool_Mod/1.2.3/", of("Owner", Some("1.2.3"))),
        ] {
            let r = PackageRef::parse(text).unwrap();
            assert_eq!(r, want, "{text}");
            assert_eq!(PackageRef::parse(&r.versioned()).unwrap(), r);
        }
        assert_eq!(PackageRef::parse("sinai-dev-UnityExplorer-4.9.0").unwrap(), PackageRef { namespace: "sinai-dev".into(), name: "UnityExplorer".into(), version: Some("4.9.0".into()), store: Store::Thunderstore });
        for bad in ["-Owner-Cool_Mod", "hexium:Owner", "https://valheim.hexium.gg/", "https://valheim.hexium.gg.example.org/mods/A/B", "https://a/b.hexium.gg/mods/A/B"] {
            assert!(PackageRef::parse(bad).is_err(), "{bad}");
        }
        assert_ne!(PackageRef::parse("hexium:Owner-Cool_Mod").unwrap().key(), PackageRef::parse("Owner-Cool_Mod").unwrap().key());
        assert!(Store::Hexium.keeps("https://cdn.hexium.gg/upload/1/1.0.0.zip") && !Store::Thunderstore.keeps("https://cdn.hexium.gg/upload/1/1.0.0.zip"));
        assert!(!Store::Hexium.keeps("http://cdn.hexium.gg/a.zip"));
        // Of before there were two.
        let old: crate::records::TsSource = serde_json::from_str(r#"{"namespace":"a","name":"b","version":"1.0.0"}"#).unwrap();
        assert_eq!(old.store, Store::Thunderstore);
    }

    #[test]
    fn finds_the_games_of_hexium() {
        let list = serde_json::json!({"results": [{"identifier": "riskofrain2", "name": "RoR2"}, {"identifier": "nuclear-option", "name": "Nuclear Option"}, {"identifier": "../x", "name": "Bad"}]});
        assert_eq!(game_in(&list, Some("riskofrain2"), "Risk of Rain 2").as_deref(), Some("riskofrain2"));
        assert_eq!(game_in(&list, None, "Nuclear Option").as_deref(), Some("nuclear-option"));
        assert!(game_in(&list, Some("peak"), "PEAK").is_none() && game_in(&list, None, "Bad").is_none());
    }

    #[test]
    fn finds_the_community_of_a_steam_game() {
        let schema = serde_json::json!({"games": {
            "peak": {"distributions": [{"platform": "steam", "identifier": "3527290"}],
                     "r2modman": [{"packageIndex": "https://thunderstore.io/c/peak/api/v1/package-listing-index/"}]},
            "other": {"meta": {"displayName": "Other: Game"}, "distributions": [{"platform": "epic-games-store", "identifier": "3527290"}]},
            "ror2": {"distributions": [{"platform": "steam", "identifier": "632360"}]},
            "blue-prince": {"distributions": [], "r2modman": [{"distributions": [{"platform": "steam", "identifier": "1569580"}]}]},
            "none": {"r2modman": null}
        }});
        let steam = |appid| SteamGame { appid, name: "Other Game".into(), dir: PathBuf::new(), other: None };
        assert_eq!(community_in(&schema, &steam(3527290)).as_deref(), Some("peak"));
        assert_eq!(community_in(&schema, &steam(632360)).as_deref(), Some("ror2"));
        assert_eq!(community_in(&schema, &steam(1569580)).as_deref(), Some("blue-prince"));
        assert_eq!(community_in(&schema, &steam(1)), None);
        // From another launcher: by name.
        let epic = crate::launchers::Launcher { name: "Heroic", run: Vec::new(), prefix: None, exe: None };
        assert_eq!(community_in(&schema, &SteamGame { other: Some(epic), ..steam(1) }).as_deref(), Some("other"));
    }

    #[test]
    fn loader_packs_are_not_mods() {
        for p in ["BepInEx-BepInExPack-5.4.2100", "BepInEx-BepInExPack_PEAK", "LavaGang-MelonLoader-0.6.1"] {
            assert!(is_loader_pack(&PackageRef::parse(p).unwrap()), "{p}");
        }
        assert!(!is_loader_pack(&PackageRef::parse("Owner-Cool_Mod").unwrap()));
    }
}
