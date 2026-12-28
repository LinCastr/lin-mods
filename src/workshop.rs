//! The mods that Steam keeps for a game (Steam Workshop), to look: which ones are there, since when, and whether
//! there is a newer one that Steam didn't get yet. Subscribing is done on their pages. Those of tModLoader and RimWorld can
//! be turned on and off (see `tmod` and `rimworld`).

use crate::games::Game;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::time::Duration;

/// Public, without a key.
const DETAILS: &str = "https://api.steampowered.com/ISteamRemoteStorage/GetPublishedFileDetails/v1/";

/// What the site says about one.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Info {
    name: String,
    updated: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub id: u64,
    /// Its number, while the site wasn't asked.
    pub name: String,
    pub size: u64,
    /// When the version that is here was made.
    pub made: u64,
    /// There is one that Steam didn't download yet.
    pub old: bool,
    /// In the games whose list the app writes: its name there, and whether it is on.
    pub switch: Option<(String, bool)>,
}

pub fn page(id: u64) -> String {
    format!("https://steamcommunity.com/sharedfiles/filedetails/?id={id}")
}

fn cache(g: &Game) -> PathBuf {
    crate::meta::cache_root().join(format!("workshop-{}.json", g.steam.appid))
}

fn known(g: &Game) -> BTreeMap<u64, Info> {
    fs::read_to_string(cache(g)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

/// Where one is.
pub fn folder(g: &Game, id: u64) -> Option<PathBuf> {
    Some(g.dir().parent()?.parent()?.join(format!("workshop/content/{}/{id}", g.steam.appid)))
}

pub fn ids(g: &Game) -> Vec<u64> {
    installed(g).into_iter().map(|(id, ..)| id).collect()
}

/// What Steam wrote about the ones that are in the disk: number, size and date.
fn installed(g: &Game) -> Vec<(u64, u64, u64)> {
    if g.steam.other.is_some() {
        return Vec::new();
    }
    let read = || {
        let steamapps = g.dir().parent()?.parent()?;
        let text = fs::read_to_string(steamapps.join(format!("workshop/appworkshop_{}.acf", g.steam.appid))).ok()?;
        let all = crate::vdf::parse(&text);
        let items = all.get("AppWorkshop").unwrap_or(&all).get("WorkshopItemsInstalled")?;
        let number = |v: &crate::vdf::Vdf, key: &str| v.str(key).and_then(|n| n.parse().ok()).unwrap_or(0);
        Some(items.entries().iter().filter_map(|(id, v)| Some((id.parse().ok()?, number(v, "size"), number(v, "timeupdated")))).collect())
    };
    read().unwrap_or_default()
}

/// By name.
pub fn list(g: &Game) -> Vec<Item> {
    let here = installed(g);
    if here.is_empty() {
        return Vec::new();
    }
    let known = known(g);
    let on = crate::tmod::enabled(g);
    let of_rimworld = crate::rimworld::switches(g);
    let switch = |id| of_rimworld.get(&id).cloned().or_else(|| crate::tmod::name_of(g, id).zip(on.as_ref()).map(|(n, on)| (n.clone(), on.contains(&n))));
    let item = |(id, size, made): (u64, u64, u64)| {
        let info = known.get(&id).filter(|i| !i.name.is_empty());
        Item { id, name: info.map_or(id.to_string(), |i| i.name.clone()), size, made, old: made > 0 && info.is_some_and(|i| i.updated > made), switch: switch(id) }
    };
    let mut out: Vec<Item> = here.into_iter().map(item).collect();
    out.sort_by_key(|i| i.name.to_lowercase());
    out
}

/// Is there one that the site wasn't asked about today?
pub fn is_due(g: &Game) -> bool {
    let here = installed(g);
    let fresh = fs::metadata(cache(g)).and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|e| e.as_secs() < 24 * 3600));
    let known = known(g);
    !here.is_empty() && (!fresh || here.iter().any(|(id, ..)| !known.contains_key(id)))
}

/// Asks Steam for the names and dates.
pub fn learn(g: &Game) -> Result<()> {
    let test = if cfg!(debug_assertions) { std::env::var("LINMODS_WORKSHOP").ok() } else { None };
    let at = test.unwrap_or_else(|| DETAILS.into());
    let ids = ids(g);
    let mut out = BTreeMap::new();
    for some in ids.chunks(100) {
        let mut form = vec![("itemcount".to_string(), some.len().to_string())];
        form.extend(some.iter().enumerate().map(|(i, id)| (format!("publishedfileids[{i}]"), id.to_string())));
        let form: Vec<(&str, &str)> = form.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
        let answer: serde_json::Value = serde_json::from_str(&crate::fetch::agent().post(&at).timeout(Duration::from_secs(20)).send_form(&form)?.into_string()?)?;
        let all = answer["response"]["publishedfiledetails"].as_array().context("publishedfiledetails")?;
        // One that its author hid comes without a name. It is written too, not to be asked again every time.
        for id in some {
            let v = all.iter().find(|v| v["publishedfileid"].as_str() == Some(&id.to_string()));
            let info = v.map(|v| Info { name: v["title"].as_str().unwrap_or_default().trim().into(), updated: v["time_updated"].as_u64().unwrap_or(0) });
            out.insert(*id, info.unwrap_or_default());
        }
    }
    fs::create_dir_all(crate::meta::cache_root())?;
    let tmp = cache(g).with_extension("part");
    fs::write(&tmp, serde_json::to_string(&out)?)?;
    Ok(fs::rename(&tmp, cache(g))?)
}

/// Turns one on or off, by the name that the game's list has for it.
pub fn switch(g: &Game, name: &str, on: bool) -> Result<crate::tmod::Changed> {
    if crate::rimworld::applies(g) { crate::rimworld::switch(g, name, on) } else { crate::tmod::switch(g, name, on) }
}

/// What to say after the list was put in order.
pub fn sorted(moved: bool) -> String {
    match moved {
        true => tr!("The mods are in the order that they ask for. The list of before is in ModsConfig.xml.bak.", "Os mods estão na ordem que eles pedem. A lista de antes está em ModsConfig.xml.bak."),
        false => tr!("The mods already are in the order that they ask for.", "Os mods já estão na ordem que eles pedem."),
    }
}

/// What to say after one was turned on or off.
pub fn said(c: &crate::tmod::Changed, on: bool) -> String {
    let also = c.also.join(", ");
    let mut out = match (c.also.is_empty(), on) {
        (true, true) => tr!("Turned on.", "Ligado."),
        (true, false) => tr!("Turned off.", "Desligado."),
        (false, true) => tr!("Turned on, with what it needs: {also}", "Ligado, com o que ele precisa: {also}"),
        (false, false) => tr!("Turned off, with what needs it: {also}", "Desligado, com o que precisa dele: {also}"),
    };
    if !c.missing.is_empty() {
        out = format!("{out}\n{}", tr!("It needs these, which aren't here: {}", "Ele precisa destes, que não estão aqui: {}", c.missing.join(", ")));
    }
    out
}
