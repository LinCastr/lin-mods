//! Mods that are known not to work on Linux, whatever the app does: the list in assets/broken.toml, and programs for
//! Windows in a game's version for Linux.

use crate::games::Game;
use crate::problems::{Problem, Why};
use crate::records::{self, Record};
use serde::Deserialize;
use std::sync::OnceLock;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    /// The mod's page on the Nexus.
    game: String,
    id: u64,
    /// The first version that works.
    works: String,
}

#[derive(Deserialize)]
struct File {
    #[serde(rename = "mod")]
    mods: Vec<Entry>,
}

fn list() -> &'static [Entry] {
    static LIST: OnceLock<Vec<Entry>> = OnceLock::new();
    LIST.get_or_init(|| toml::from_str::<File>(include_str!("../assets/broken.toml")).expect("assets/broken.toml").mods)
}

fn why(g: &Game, r: &Record) -> Option<Why> {
    if g.def.is_some_and(|d| d.for_linux) && r.files.iter().any(|f| [".dll", ".asi"].iter().any(|e| f.to_lowercase().ends_with(e))) {
        return Some(Why::ForWindows);
    }
    let n = r.nexus.as_ref()?;
    let version = n.version.as_deref()?;
    let e = list().iter().find(|e| e.id == n.mod_id && e.game == n.domain)?;
    crate::nexus::is_newer(&e.works, version).then(|| Why::Broken(e.works.clone(), crate::nexus::mod_page(&e.game, e.id)))
}

/// The mods that are on and can't work, the ones for another version of the game included.
pub fn check(g: &Game) -> Vec<Problem> {
    let recs = records::load(g.steam.appid);
    let mut out = crate::extender::check(g);
    out.extend(crate::rimworld::replaced(g));
    out.extend(recs.mods.iter().filter(|r| r.off.is_none()).filter_map(|r| Some(Problem { name: r.name.clone(), why: why(g, r)? })));
    out.extend(crate::partners::check(g));
    out
}

/// For the end of an install.
pub fn warning(g: &Game, r: &Record) -> Option<String> {
    let own = why(g, r).map(|w| Problem { name: r.name.clone(), why: w });
    own.or_else(|| crate::partners::check(g).into_iter().find(|p| p.name == r.name)).map(|p| p.text())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_is_valid() {
        assert!(list().iter().all(|e| e.id > 0 && e.works.starts_with(|c: char| c.is_ascii_digit())));
    }
}
