//! What Steam keeps for the game, under the mods of the app.

use super::{AppWindow, WorkshopItem, date, human_size, problems_prompt, set_msg};
use crate::games::Game;
use crate::workshop;
use slint::{ComponentHandle, ModelRc, VecModel};
use std::collections::HashSet;
use std::sync::Mutex;

pub fn refresh(ui: &AppWindow, g: &Game) {
    let list = workshop::list(g);
    let count = match list.len() {
        0 => String::new(),
        1 => tr!("1 mod", "1 mod"),
        n => tr!("{n} mods", "{n} mods"),
    };
    ui.set_workshop_count(count.into());
    ui.set_workshop_sorts(list.iter().any(|i| i.switch.is_some()) && crate::rimworld::applies(g));
    let q = ui.get_filter().to_lowercase();
    let item = |i: workshop::Item| WorkshopItem {
        page: workshop::page(i.id).into(),
        text: match i.made {
            0 => human_size(i.size),
            t => format!("{} · {}", date(t), human_size(i.size)),
        }
        .into(),
        name: i.name.into(),
        old: i.old,
        can_switch: i.switch.is_some(),
        on: i.switch.as_ref().is_some_and(|(_, on)| *on),
        key: i.switch.map(|(n, _)| n).unwrap_or_default().into(),
    };
    let items: Vec<WorkshopItem> = list.into_iter().filter(|i| q.is_empty() || i.name.to_lowercase().contains(&q)).map(item).collect();
    ui.set_workshop(ModelRc::new(VecModel::from(items)));
    learn(ui, g);
}

/// Turns one on or off, in the games where the app does it.
pub fn switch(ui: &AppWindow, g: &Game, name: &str, on: bool) {
    match workshop::switch(g, name, on) {
        // Alone, the switch itself shows it.
        Ok(c) if c == Default::default() => {}
        Ok(c) => set_msg(ui, workshop::said(&c, on), !c.missing.is_empty()),
        Err(e) => set_msg(ui, format!("{e:#}"), true),
    }
    refresh(ui, g);
    problems_prompt::check(&ui.as_weak(), g.clone(), None);
}

/// Puts the mods in order: off the UI thread, because the rules of the players come from the network.
pub fn sort(ui: &AppWindow, g: Game) {
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let done = crate::rimworld::sort(&g);
        let _ = weak.upgrade_in_event_loop(move |ui| {
            match done {
                Ok(moved) => set_msg(&ui, workshop::sorted(moved), false),
                Err(e) => set_msg(&ui, format!("{e:#}"), true),
            }
            // The Order tab shows it too.
            ui.invoke_mods_changed(g.steam.appid as i32);
        });
    });
}

/// Asks Steam for the names, once for each game while the app is open.
fn learn(ui: &AppWindow, g: &Game) {
    static ASKED: Mutex<Option<HashSet<u32>>> = Mutex::new(None);
    if !workshop::is_due(g) || !ASKED.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_default().insert(g.steam.appid) {
        return;
    }
    let (weak, g) = (ui.as_weak(), g.clone());
    std::thread::spawn(move || match workshop::learn(&g) {
        Ok(()) => {
            let _ = weak.upgrade_in_event_loop(move |ui| ui.invoke_mods_changed(g.steam.appid as i32));
        }
        Err(e) => crate::log::line(&format!("names of the Steam Workshop: {e:#}")),
    });
}
