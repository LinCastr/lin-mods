//! One start of a game without its mods, to play online or to see if a problem is of the game itself. The mods go off, and
//! come back as they were when the game closes, or the next time the app sees that it isn't open.

use crate::deploy::Deploy;
use crate::games::Game;
use crate::profiles::{self, Profile};
use crate::records::{self, Records};
use crate::{log, mods, play, proton};
use anyhow::{Result, bail};
use serde::{Deserialize, Serialize};
use std::sync::Mutex;

/// Where the loader's DLL waits.
const LOADER: &str = ".linmods-disabled/.loader";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Aside {
    /// The profile it is in, and how it was.
    profile: String,
    before: Profile,
    /// Every mod there was: one that comes meanwhile stays on.
    known: Vec<String>,
    /// The DLL that loads the loader.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    loader: Option<String>,
}

/// The games that this is starting: until Steam opens them they don't look open.
static STARTING: Mutex<Vec<u32>> = Mutex::new(Vec::new());

fn starting() -> std::sync::MutexGuard<'static, Vec<u32>> {
    STARTING.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn is_aside(g: &Game) -> bool {
    records::load(g.steam.appid).aside.is_some()
}

/// Starts the game without mods and waits until it closes.
pub fn play(g: &Game, aside: impl FnOnce()) -> Result<()> {
    if proton::running(&g.steam) {
        bail!("{}", tr!("{} is already open", "{} já está aberto", g.steam.name));
    }
    starting().push(g.steam.appid);
    let played = put_aside(g).and_then(|()| {
        aside();
        play::start(g)
    });
    starting().retain(|id| *id != g.steam.appid);
    back(g)?;
    played
}

/// The mod whose program Steam's launch option starts in the place of the game's: without it nothing would open.
fn started_by_steam(g: &Game, recs: &Records) -> Option<String> {
    let programs = crate::bethesda::swapped_in(g);
    let owner = programs.iter().find_map(|p| recs.owner(p))?;
    Some(mods::id_of(&recs.mods[owner]))
}

fn put_aside(g: &Game) -> Result<()> {
    let _lock = records::lock(g.steam.appid)?;
    let mut recs = records::load(g.steam.appid);
    if recs.hunt.is_some() {
        bail!("{}", tr!("the app is looking for a broken mod: answer or stop first", "o app está procurando um mod com problema: responda ou pare antes"));
    }
    if recs.aside.is_some() {
        return Ok(());
    }
    let stays = started_by_steam(g, &recs);
    let known: Vec<String> = mods::list(g).into_iter().map(|m| m.id).collect();
    let off: Vec<String> = known.iter().filter(|id| Some(*id) != stays.as_ref()).cloned().collect();
    let before = profiles::current(g, &mut recs);
    let to = before.without(g, &recs, &off).without_workshop();
    let mut aside = Aside { profile: recs.profile.clone(), before, known, loader: None };
    recs.aside = Some(aside.clone());
    profiles::become_(g, recs, to)?;
    let Some(dll) = g.loader.proxy_dll().map(|d| format!("{d}.dll")).filter(|d| g.dir().join(d).is_file()) else { return Ok(()) };
    let mut recs = records::load(g.steam.appid);
    let mut tx = Deploy::new(g.dir());
    tx.move_to(&g.dir().join(&dll), &g.dir().join(LOADER).join(&dll))?;
    aside.loader = Some(dll);
    recs.aside = Some(aside);
    records::save(g.steam.appid, &recs)?;
    tx.commit();
    Ok(())
}

/// Puts the mods back, when they are aside.
pub fn back(g: &Game) -> Result<bool> {
    if !is_aside(g) {
        return Ok(false);
    }
    let _lock = records::lock(g.steam.appid)?;
    let mut recs = records::load(g.steam.appid);
    let Some(mut aside) = recs.aside.take() else { return Ok(false) };
    if proton::running(&g.steam) {
        bail!("{}", tr!("close {} first", "feche {} antes", g.steam.name));
    }
    if let Some(dll) = aside.loader.take().filter(|d| crate::install::is_plain_name(d)) {
        let (kept, to) = (g.dir().join(LOADER).join(&dll), g.dir().join(&dll));
        let mut tx = Deploy::new(g.dir());
        // One that was installed meanwhile is newer.
        if kept.is_file() && !to.exists() {
            tx.move_to(&kept, &to)?;
        }
        recs.aside = Some(aside.clone());
        records::save(g.steam.appid, &recs)?;
        tx.commit();
        let _ = std::fs::remove_dir(g.dir().join(LOADER));
        recs.aside = None;
    }
    profiles::come_back(g, recs, &aside.profile, &aside.before, &aside.known)?;
    log::line(&format!("{}: the mods are back", g.steam.name));
    Ok(true)
}

/// At the start of anything that opens the game or shows it: a crash of the app or of the computer may have left them aside.
pub fn back_if_closed(g: &Game) -> bool {
    if !is_aside(g) || starting().contains(&g.steam.appid) || proton::running(&g.steam) {
        return false;
    }
    back(g).unwrap_or_else(|e| {
        log::line(&format!("mods of {}: {e:#}", g.steam.name));
        false
    })
}
