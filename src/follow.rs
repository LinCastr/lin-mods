//! A profile that follows the list of somebody else: a file (.r2z) at an address, that its owner writes over, or a
//! profile that Gale keeps in sync. The app says when the list changed, and changes the mods only when asked to.

use crate::games::Game;
use crate::profile_code::Profile;
use crate::{mods, records};
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::io::Read;
use std::path::Path;

/// Where the profiles of Gale are (github.com/Kesomannen/gale-sync).
const GALE: &str = "https://gale.kesomannen.com/api/profile/";
/// A list with its settings has some MB. One with saves can be bigger.
const LIMIT: u64 = 300 << 20;

/// Kept by the name of the profile (`Records::follows`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Follow {
    pub address: String,
    /// The name that the list has for its owner.
    pub name: String,
    /// The file that was installed. Empty: some of its mods are still to come.
    pub sum: String,
    /// The mods that came from it (`keys`), for the ones that leave it.
    pub had: BTreeSet<String>,
    /// Settings that it brought, as they came.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub settings: BTreeMap<String, String>,
}

/// Where a list came from, and the file it was then.
#[derive(Debug, Clone, PartialEq)]
pub struct Source {
    pub address: String,
    sum: String,
}

/// The address of a list that can change: a link to a .r2z, or a code of Gale.
pub fn address(text: &str) -> Option<String> {
    let text = text.trim();
    if text.len() == 22 && text.chars().all(|c| c.is_ascii_alphanumeric() || "-_".contains(c)) {
        return Some(format!("{GALE}{text}"));
    }
    if !is_web(text) || text.contains(char::is_whitespace) {
        return None;
    }
    if text.starts_with(GALE) {
        return Some(text.into());
    }
    let path = text.split(['?', '#']).next()?;
    if !path.to_lowercase().ends_with(".r2z") {
        return None;
    }
    // The page of a file on GitHub has the file at another address.
    Some(match text.strip_prefix("https://github.com/").and_then(|r| r.split_once("/blob/")) {
        Some((repo, rest)) => format!("https://github.com/{repo}/raw/{rest}"),
        None => text.into(),
    })
}

/// Tests have a server without a certificate.
fn is_web(text: &str) -> bool {
    text.starts_with("https://") || cfg!(debug_assertions) && text.starts_with("http://127.0.0.1:")
}

fn sum(data: &[u8]) -> String {
    Sha256::digest(data).iter().map(|b| format!("{b:02x}")).collect()
}

/// The list as it is now.
pub fn fetch(address: &str) -> Result<Profile> {
    let answer = match crate::loaders::agent().get(address).call() {
        Ok(a) => a,
        Err(ureq::Error::Status(404, _)) => bail!("{}", tr!("there is no list at this address any more", "não há mais uma lista neste endereço")),
        Err(e) => return Err(anyhow::anyhow!(e.to_string()).context(tr!("couldn't get the list", "falha ao baixar a lista"))),
    };
    let mut data = Vec::new();
    answer.into_reader().take(LIMIT).read_to_end(&mut data)?;
    let sum = sum(&data);
    let mut p = crate::profile_code::unzip(data).context(tr!("this address doesn't have a profile", "este endereço não tem um perfil"))?;
    p.from = Some(Source { address: address.into(), sum });
    Ok(p)
}

/// What the profile in use follows.
pub fn of(g: &Game) -> Option<Follow> {
    let recs = records::load(g.steam.appid);
    recs.follows.get(&recs.profile).cloned()
}

/// Is this the list that the profile in use follows?
pub fn is_from(g: &Game, p: &Profile) -> bool {
    p.from.as_ref().is_some_and(|s| of(g).is_some_and(|f| f.address == s.address))
}

/// The list, when it isn't what was installed.
pub fn news(g: &Game) -> Result<Option<Profile>> {
    let Some(f) = of(g) else { return Ok(None) };
    let p = fetch(&f.address)?;
    Ok(p.from.as_ref().is_some_and(|s| s.sum != f.sum).then_some(p))
}

pub fn stop(g: &Game) -> Result<()> {
    let _lock = records::lock(g.steam.appid)?;
    let mut recs = records::load(g.steam.appid);
    recs.follows.remove(&recs.profile.clone());
    records::save(g.steam.appid, &recs)
}

fn page_key(domain: &str, id: u64) -> String {
    format!("{}:{id}", domain.to_lowercase())
}

/// The mods that are on in the list.
fn keys(p: &Profile) -> BTreeSet<String> {
    let packages = p.mods.iter().filter(|m| m.enabled).map(|m| m.package.key().to_lowercase());
    packages.chain(p.extra.nexus.iter().map(|i| page_key(&i.domain, i.mod_id))).collect()
}

fn key_of(m: &mods::Mod) -> Option<String> {
    m.package().map(|p| p.key().to_lowercase()).or_else(|| m.nexus_key.as_ref().map(|(d, id)| page_key(d, *id)))
}

/// Can the settings of the list replace this file? Only when it is still as the list brought it.
pub fn untouched(f: Option<&Follow>, rel: &Path, there: &Path) -> bool {
    f.and_then(|f| f.settings.get(&*rel.to_string_lossy())).is_some_and(|s| std::fs::read(there).is_ok_and(|b| sum(&b) == *s))
}

/// The mods that came from the list and aren't in it any more.
fn left(g: &Game, p: &Profile) -> Vec<mods::Mod> {
    let Some(f) = of(g).filter(|_| is_from(g, p)) else { return Vec::new() };
    let now = keys(p);
    mods::list(g).into_iter().filter(|m| m.enabled && key_of(m).is_some_and(|k| f.had.contains(&k) && !now.contains(&k))).collect()
}

/// What updating does, for who decides.
pub fn describe(g: &Game, p: &Profile) -> String {
    let left: Vec<String> = left(g, p).into_iter().map(|m| m.name).collect();
    let whose = if p.name.is_empty() { tr!("Profile", "Perfil") } else { p.name.clone() };
    let mut t = crate::compare::with_list(g, p).text(&whose);
    if !left.is_empty() {
        t += "\n\n";
        t += &tr!("They left the list, and go off: {}.", "Saíram da lista, e serão desligados: {}.", left.join(", "));
    }
    t
}

/// After a list is installed: the mods that left it go off, and from here on the profile follows it. Returns the names
/// of the ones that went off.
pub fn settle(g: &Game, p: &Profile, all_there: bool) -> Result<Vec<String>> {
    let Some(s) = &p.from else { return Ok(Vec::new()) };
    let now = keys(p);
    let before = of(g).filter(|f| f.address == s.address).unwrap_or_default();
    let mut off = Vec::new();
    for m in left(g, p) {
        mods::set_enabled(g, &m.id, false)?;
        off.push(m.name);
    }
    let _lock = records::lock(g.steam.appid)?;
    let mut recs = records::load(g.steam.appid);
    let name = if p.name.is_empty() { before.name } else { p.name.clone() };
    // The ones that the person changed are the person's.
    let settings = p.configs.iter().filter_map(|(rel, bytes)| {
        let now = std::fs::read(g.dir().join("BepInEx/config").join(rel)).ok()?;
        (now == *bytes).then(|| (rel.to_string_lossy().to_string(), sum(bytes)))
    });
    let f = Follow { address: s.address.clone(), name, sum: if all_there { s.sum.clone() } else { String::new() }, had: now, settings: settings.collect() };
    recs.follows.insert(recs.profile.clone(), f);
    records::save(g.steam.appid, &recs)?;
    Ok(off)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_the_address_of_a_list() {
        let is = |t: &str| address(t);
        assert_eq!(is(" GsioqKpVRwiP7_ynX-QsuA ").unwrap(), format!("{GALE}GsioqKpVRwiP7_ynX-QsuA"));
        assert_eq!(is("https://github.com/ann/lists/blob/main/Coop.r2z").unwrap(), "https://github.com/ann/lists/raw/main/Coop.r2z");
        assert_eq!(is("https://x.org/a/Coop.R2Z?dl=1").unwrap(), "https://x.org/a/Coop.R2Z?dl=1");
        for no in ["http://x.org/a.r2z", "https://x.org/a.zip", "https://github.com/ann/lists", "018f1c2e-7b1a-7c3d-9e4f-0123456789ab", "file:///a.r2z", "stardewvalley"] {
            assert_eq!(is(no), None, "{no}");
        }
    }
}
