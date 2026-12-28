//! Yakuza, Like a Dragon and Judgment: Shin Ryu Mod Manager, which has a version for Linux, makes the list of files that
//! its loader has the game read from `mods/`. The app gets it, keeps the order of the mods in it, and runs it when "Play"
//! finds the mods, or the game, changed.

use crate::deploy::{Deploy, exists};
use crate::games::{Game, Loader};
use crate::mistria::stamp;
use crate::records::{self, Records};
use crate::{fetch, proton};
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

const REPO: &str = "SRMM-Studio/ShinRyuModManager";
const PROGRAM: &str = "ShinRyuModManager";
const NAME: &str = "Shin Ryu Mod Manager";
/// Its loader, and the DLL that has the game load it.
const ASI: &str = "YakuzaParless.asi";
const DLL: &str = "version.dll";
/// The name that the DLL needs in the games up to Yakuza 6.
const OLD_DLL: &str = "dinput8.dll";
const OLD_GAMES: [&str; 8] = ["Yakuza0.exe", "Yakuza0_DC.exe", "YakuzaKiwami.exe", "YakuzaKiwami_R.exe", "Yakuza3.exe", "Yakuza4.exe", "Yakuza5.exe", "Yakuza6.exe"];
/// The mods in order, what the loader reads, and its settings.
const ORDER: &str = "ModList.ml";
const LIST: &str = "YakuzaParless.mlo";
const SETTINGS: &str = "YakuzaParless.ini";
/// What it makes of the mods that change the inside of the game's archives.
const PACKED: &str = "Parless";

/// What the app knows of a game after the last run.
#[derive(Default, Serialize, Deserialize)]
struct Seen {
    mods: String,
    /// What wasn't in the folder of the game's program before.
    made: Vec<String>,
}

/// The folder of the game's program, where all this goes.
fn at(g: &Game) -> Option<PathBuf> {
    let rel = g.def.filter(|_| g.loader == Loader::Files)?.srmm.as_ref()?;
    Some(g.dir().join(rel))
}

fn dir() -> PathBuf {
    records::data_dir().join("shinryu")
}

fn seen_file(g: &Game) -> PathBuf {
    dir().join(format!("{}.json", g.steam.appid))
}

fn seen(g: &Game) -> Option<Seen> {
    serde_json::from_str(&fs::read_to_string(seen_file(g)).ok()?).ok()
}

fn save(g: &Game, s: &Seen) -> Result<()> {
    fs::create_dir_all(dir())?;
    Ok(fs::write(seen_file(g), serde_json::to_string(s)?)?)
}

/// The folders of the app's mods that are on, the one that wins first.
fn mine(g: &Game, recs: &Records) -> Vec<String> {
    let start = format!("{}/", g.mods_rel());
    let mut out: Vec<String> = Vec::new();
    for f in recs.mods.iter().rev().filter(|r| r.off.is_none()).flat_map(|r| &r.files) {
        if f.get(..start.len()).is_some_and(|s| s.eq_ignore_ascii_case(&start))
            && let Some((folder, _)) = f[start.len()..].split_once('/')
            && !out.iter().any(|o| o == folder)
        {
            out.push(folder.into());
        }
    }
    out
}

/// The files of the mods that are on, and their order. `None`: there is no mod.
fn mods(g: &Game, at: &Path) -> Option<String> {
    let mut files = Vec::new();
    for d in fs::read_dir(at.join("mods")).into_iter().flatten().flatten().filter(|e| e.file_name() != PACKED).map(|e| e.path()).filter(|d| d.is_dir()) {
        crate::install::walk(&d, &mut files);
    }
    files.sort();
    let order = mine(g, &records::load(g.steam.appid)).join("/");
    (!files.is_empty()).then(|| files.iter().map(|f| format!("{} {}\n", f.display(), stamp(f))).collect::<String>() + &order)
}

/// An update of the game changes the archives that the mods change too.
fn now(g: &Game, mods: &str) -> String {
    format!("{}\n{mods}", g.steam.build().unwrap_or_default())
}

/// The list that the loader reads isn't the one of the mods that are on.
pub fn waiting(g: &Game) -> bool {
    let Some(at) = at(g) else { return false };
    mods(g, &at).is_some_and(|m| !at.join(LIST).is_file() || seen(g).is_none_or(|s| s.mods != now(g, &m)))
}

/// The mods in the order of a `ModList.ml`: the profiles of the manager that each is on in, and its folder.
type Order = Vec<(u8, String)>;

const HEAD: &[u8] = b"SRMM_ML\x02";

/// The manager's profile in use, and its mods.
fn read_order(b: &[u8]) -> Option<(u8, Order)> {
    let mut b = b.strip_prefix(HEAD)?;
    let mut take = |n: usize| -> Option<&[u8]> {
        let (x, rest) = b.split_at_checked(n)?;
        b = rest;
        Some(x)
    };
    let profile = take(1)?[0];
    let number = |b: &[u8]| u16::from_le_bytes([b[0], b[1]]);
    let mut out = Order::new();
    for _ in 0..number(take(2)?) {
        let on = take(1)?[0];
        let len = number(take(2)?).into();
        out.push((on, String::from_utf8(take(len)?.to_vec()).ok()?));
    }
    Some((profile, out))
}

fn write_order(profile: u8, order: &Order) -> Vec<u8> {
    let mut b = HEAD.to_vec();
    b.push(profile);
    b.extend((order.len() as u16).to_le_bytes());
    for (on, name) in order {
        b.push(*on);
        b.extend((name.len() as u16).to_le_bytes());
        b.extend(name.as_bytes());
    }
    b
}

/// The app's mods first, then the others that are `there`, as they were. The manager adds the ones that are in neither.
fn ordered(old: Option<&[u8]>, mine: &[String], there: impl Fn(&str) -> bool) -> Vec<u8> {
    let (profile, old) = old.and_then(read_order).unwrap_or_default();
    let others = old.into_iter().filter(|(_, n)| !mine.contains(n) && there(n));
    write_order(profile, &mine.iter().map(|n| (u8::MAX, n.clone())).chain(others).collect())
}

/// Its newest version. Without a connection, the one that is here.
fn program() -> Result<PathBuf> {
    let (at, version) = (dir().join("program"), dir().join("version"));
    let there = |d: &Path| [PROGRAM, ASI, DLL].iter().all(|f| d.join(f).is_file());
    let newest = || -> Result<()> {
        let a = crate::loaders::github_asset(REPO, None, |n| n.starts_with("ShinRyuModManager-Linux") && n.ends_with(".zip") && !n.contains("Slim"))?;
        if there(&at) && fs::read_to_string(&version).is_ok_and(|v| v == a.url) {
            return Ok(());
        }
        fs::create_dir_all(dir())?;
        let (zip, new) = (dir().join("new.zip"), dir().join("new"));
        let want = fetch::Expected { size: a.size, sha256: a.sha256, ..Default::default() };
        fetch::file(&a.url, &zip, &want, &|| true, &mut |_, _| {}).with_context(|| tr!("couldn't download {}", "falha ao baixar {}", NAME))?;
        let _ = fs::remove_dir_all(&new);
        let out = crate::install::extract_zip(&zip, &new);
        let _ = fs::remove_file(&zip);
        out?;
        if !there(&new) {
            bail!("{NAME}: {}", a.name);
        }
        fs::set_permissions(new.join(PROGRAM), fs::Permissions::from_mode(0o755))?;
        let _ = fs::remove_dir_all(&at);
        fs::rename(&new, &at)?;
        fs::write(&version, &a.url)?;
        crate::log::line(&format!("{NAME}: {}", a.url));
        Ok(())
    };
    match newest() {
        Err(e) if !there(&at) => Err(e),
        r => {
            if let Err(e) = r {
                crate::log::line(&format!("{NAME}: {e:#}"));
            }
            Ok(at)
        }
    }
}

/// The name of the DLL in this game.
fn dll(at: &Path) -> &'static str {
    let names: Vec<String> = fs::read_dir(at).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect();
    if OLD_GAMES.iter().any(|o| names.iter().any(|n| n.eq_ignore_ascii_case(o))) { OLD_DLL } else { DLL }
}

fn put(tx: &mut Deploy, bytes: &[u8], to: &Path) -> Result<()> {
    if fs::read(to).is_ok_and(|old| old == bytes) {
        return Ok(());
    }
    let tmp = dir().join("tmp");
    fs::write(&tmp, bytes)?;
    let copied = tx.copy(&tmp, to);
    let _ = fs::remove_file(&tmp);
    copied
}

/// Has the loader read the mods that are on, when something changed since the last time. It can take a while: archives of
/// the game are packed again.
pub fn before_play(g: &Game) -> Result<()> {
    if !waiting(g) {
        return Ok(());
    }
    let _lock = records::lock(g.steam.appid)?;
    let Some(at) = at(g) else { return Ok(()) };
    crate::folders::closed(g)?;
    let from = program()?;
    let dll = dll(&at);
    let old = seen(g).map(|s| s.made).unwrap_or_default();
    let packed = format!("mods/{PACKED}");
    // Some may be of a manager that the user put there.
    let made: Vec<String> = [ASI, dll, ORDER, LIST, SETTINGS, "srmm-logs", "srmm-libs", &packed].into_iter().filter(|f| old.iter().any(|o| o == f) || !exists(&at.join(f))).map(String::from).collect();
    let own = |f: &str| made.iter().any(|m| m == f);
    // First, so that what is made can always be undone.
    save(g, &Seen { mods: String::new(), made: made.clone() })?;

    let mut tx = Deploy::new(g.dir());
    for (file, to) in [(ASI, ASI), (DLL, dll)] {
        if own(to) {
            put(&mut tx, &fs::read(from.join(file))?, &at.join(to))?;
        }
    }
    let order = ordered(fs::read(at.join(ORDER)).ok().as_deref(), &mine(g, &records::load(g.steam.appid)), |n| at.join("mods").join(n).is_dir());
    put(&mut tx, &order, &at.join(ORDER))?;
    tx.commit();

    let env = [("DOTNET_SYSTEM_GLOBALIZATION_INVARIANT", "1".into()), ("DOTNET_BUNDLE_EXTRACT_BASE_DIR", dir().join("net"))];
    let said = crate::mistria::call(NAME, &from.join(PROGRAM), &["--cli", "--silent"], &at, &env, &dir().join("last.log"))?;
    // It also says that all went well when it doesn't know the game.
    if !at.join(LIST).is_file() {
        bail!("{NAME}: {said}");
    }
    // The loader would look for the manager in the game's folder at every start.
    if own(SETTINGS)
        && let Ok(text) = fs::read_to_string(at.join(SETTINGS))
    {
        let mut tx = Deploy::new(g.dir());
        put(&mut tx, text.replace("RebuildMLO=1", "RebuildMLO=0").as_bytes(), &at.join(SETTINGS))?;
        tx.commit();
    }
    if let Some(m) = mods(g, &at) {
        save(g, &Seen { mods: now(g, &m), made })?;
    }
    proton::fix(g)
}

/// The caller holds the game's lock. Until "Play" makes a new one, there is no list: one with files that are gone could
/// close the game. Without mods, all that the app put there goes away.
pub fn sync(g: &Game) -> Result<()> {
    let Some((at, seen)) = at(g).zip(seen(g)) else { return Ok(()) };
    let none = mods(g, &at).is_none();
    let gone: Vec<PathBuf> = seen.made.iter().filter(|f| none || *f == LIST && waiting(g)).map(|f| at.join(f)).filter(|p| exists(p)).collect();
    if !gone.is_empty() {
        crate::folders::closed(g)?;
        let mut tx = Deploy::new(g.dir());
        for p in &gone {
            tx.set_aside(p)?;
        }
        tx.commit();
    }
    if none {
        fs::remove_file(seen_file(g))?;
        if let Some(d) = seen.made.iter().filter_map(|f| f.strip_suffix(".dll")).find(|d| proton::has_override(&g.steam, d)) {
            proton::set_dll(&g.steam, d, false)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_what_the_manager_had_in_its_list() {
        let old = write_order(3, &vec![(1, "Hand".into()), (255, "Mine".into()), (1, "Gone".into()), (0, "Off é".into())]);
        let new = ordered(Some(&old), &["Other".into(), "Mine".into()], |n| n != "Gone");
        assert_eq!(read_order(&new).unwrap(), (3, vec![(255, "Other".into()), (255, "Mine".into()), (1, "Hand".into()), (0, "Off é".into())]));
        // What the real one writes.
        assert_eq!(ordered(None, &["A".into()], |_| true), b"SRMM_ML\x02\x00\x01\x00\xff\x01\x00A");
        for n in 0..new.len() {
            assert!(read_order(&new[..n]).is_none(), "{n}");
        }
    }
}
