//! The whole list that a game loads, also with the mods that the app didn't install, to see and change by hand: RimWorld
//! (the Workshop's) and Baldur's Gate 3 (the ones of the game's own manager, or put in the folder by hand).

use crate::games::Game;
use crate::{larian, order, rimworld};
use anyhow::Result;

pub struct Row {
    pub id: String,
    pub name: String,
    /// The game's own, which don't move.
    pub fixed: bool,
    pub note: String,
}

/// The list in the order it is shown. `None`: the game has none, or wasn't open yet.
pub fn rows(g: &Game) -> Option<Vec<Row>> {
    if rimworld::applies(g) { rimworld::rows(g) } else { larian::rows(g) }
}

/// Moves one to the place `to` (from 0) of what is shown.
pub fn move_to(g: &Game, id: &str, to: usize) -> Result<()> {
    if rows(g).is_none() {
        order::move_to(g, id, to)
    } else if rimworld::applies(g) {
        rimworld::move_to(g, id, to)
    } else {
        larian::move_to(g, id, to)
    }
}

/// The first names of a list that can be long.
pub fn few(names: &[String]) -> String {
    let more = if names.len() > 3 { format!(" +{}", names.len() - 3) } else { String::new() };
    format!("{}{more}", names[..names.len().min(3)].join(", "))
}
