//! The list of who wins (tab "Order"), and dragging in it and in the list of plugins.

use super::{AppWindow, OrderItem, State, refresh_mods, set_msg};
use crate::games::Game;
use crate::load_order::Row;
use crate::{mods, order, plugins};
use slint::{ComponentHandle, ModelRc, VecModel};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};

pub fn refresh(ui: &AppWindow, g: &Game, contests: &[mods::Contest]) {
    let tables = crate::me3::joins(g);
    ui.set_tables(tables);
    let scripts = tables || crate::witcher::applies(g);
    ui.set_scripts(scripts);
    if scripts {
        ui.set_scripts_join(!crate::records::load(g.steam.appid).apart);
        ui.set_scripts_joined(ModelRc::new(VecModel::from(if tables { crate::me3::list(g) } else { crate::join::list(g) }.into_iter().map(Into::into).collect::<Vec<slint::SharedString>>())));
    }
    if !order::applies(g) {
        ui.set_order(ModelRc::default());
        return;
    }
    let all = mods::list(g);
    let rows = crate::load_order::rows(g);
    let loads = crate::rimworld::applies(g) && rows.is_some();
    ui.set_order_loads(loads);
    ui.set_order_own(loads && !crate::records::load(g.steam.appid).own_order.is_empty());
    ui.set_order_from(crate::larian::applies(g) && rows.is_some());
    let rows = rows.unwrap_or_else(|| order::list(g).into_iter().map(|id| Row { name: id.clone(), id, fixed: false, note: String::new() }).collect());
    let by_id: std::collections::HashMap<&str, &mods::Mod> = all.iter().map(|m| (m.id.as_str(), m)).collect();
    let items: Vec<OrderItem> = rows
        .into_iter()
        .filter_map(|r| {
            let Some(m) = by_id.get(r.id.as_str()).filter(|_| !loads) else {
                // One that isn't in the app's list: only the game's own order has it.
                return (r.name != r.id || loads || !r.note.is_empty()).then(|| OrderItem { id: r.id.into(), name: r.name.into(), on: true, fixed: r.fixed, note: r.note.into() });
            };
            let over: Vec<&str> = contests.iter().filter(|c| c.winner == m.name).map(|c| c.loser.as_str()).collect();
            let under: Vec<&str> = contests.iter().filter(|c| c.loser == m.name).map(|c| c.winner.as_str()).collect();
            let mut note = Vec::new();
            if !over.is_empty() {
                note.push(tr!("over {}", "por cima de {}", over.join(", ")));
            }
            if !under.is_empty() {
                note.push(tr!("under {}", "por baixo de {}", under.join(", ")));
            }
            Some(OrderItem { id: r.id.into(), name: m.name.clone().into(), on: m.enabled, fixed: false, note: note.join(" · ").into() })
        })
        .collect();
    ui.set_order(ModelRc::new(VecModel::from(items)));
}

/// Only the last list asked for is shown.
static ASKED: AtomicU64 = AtomicU64::new(0);

/// The conflicts inside archives, which take a while to read: only with the tab open.
pub fn look_inside(ui: &AppWindow, g: &Game) {
    let mine = ASKED.fetch_add(1, Ordering::Relaxed) + 1;
    if ui.get_game_tab() != 2 || !order::applies(g) {
        ui.set_inside(ModelRc::default());
        return;
    }
    let (weak, g) = (ui.as_weak(), g.clone());
    std::thread::spawn(move || {
        let found = crate::packs::contests(&g);
        let _ = weak.upgrade_in_event_loop(move |ui| {
            if ASKED.load(Ordering::Relaxed) == mine {
                ui.set_inside(ModelRc::new(VecModel::from(found.into_iter().map(|i| super::conflict(i.contest, i.why)).collect::<Vec<_>>())));
            }
        });
    });
}

pub fn connect(ui: &AppWindow, state: &Rc<RefCell<State>>) {
    let (weak, st) = (ui.as_weak(), state.clone());
    ui.on_move_mod(move |id, to| {
        let Some(ui) = weak.upgrade() else { return };
        let st = st.borrow();
        let Some(g) = st.game() else { return };
        if let Err(e) = crate::load_order::move_to(g, &id, to.max(0) as usize) {
            set_msg(&ui, format!("{e:#}"), true);
        }
        refresh_mods(&ui, &st);
    });
    let (weak, st) = (ui.as_weak(), state.clone());
    ui.on_forget_order(move || {
        let Some(ui) = weak.upgrade() else { return };
        let st = st.borrow();
        let Some(g) = st.game() else { return };
        if let Err(e) = crate::rimworld::forget(g) {
            set_msg(&ui, format!("{e:#}"), true);
        }
        refresh_mods(&ui, &st);
    });
    let (weak, st) = (ui.as_weak(), state.clone());
    ui.on_take_order(move || {
        let (weak, Some(g)) = (weak.clone(), st.borrow().game().cloned()) else { return };
        // The file picker runs off the UI thread.
        std::thread::spawn(move || {
            let mut ask = rfd::FileDialog::new()
                .set_title(tr!("Choose a save or a list of mods", "Escolha um save ou uma lista de mods"))
                .add_filter(tr!("Saves and lists", "Saves e listas"), &["lsv", "lsx", "json"]);
            if let Some(d) = crate::sets::places(&g, crate::sets::What::Saves, None).into_iter().map(|p| p.at).find(|d| d.is_dir()) {
                ask = ask.set_directory(d);
            }
            let Some(file) = ask.pick_file() else { return };
            let done = crate::larian::order_from(&g, &file);
            let _ = weak.upgrade_in_event_loop(move |ui| {
                match done {
                    Ok((n, missing)) => set_msg(&ui, crate::larian::ordered(n, &missing), !missing.is_empty()),
                    Err(e) => set_msg(&ui, format!("{e:#}"), true),
                }
                ui.invoke_mods_changed(g.steam.appid as i32);
            });
        });
    });
    let (weak, st) = (ui.as_weak(), state.clone());
    ui.on_open_conflicts(move || {
        if let (Some(ui), Some(g)) = (weak.upgrade(), st.borrow().game()) {
            look_inside(&ui, g);
        }
    });
    let (weak, st) = (ui.as_weak(), state.clone());
    ui.on_join_scripts(move |on| {
        let Some(ui) = weak.upgrade() else { return };
        let st = st.borrow();
        let Some(g) = st.game() else { return };
        if let Err(e) = crate::join::set(g, on) {
            set_msg(&ui, format!("{e:#}"), true);
        }
        refresh_mods(&ui, &st);
    });
    let (weak, st) = (ui.as_weak(), state.clone());
    ui.on_move_plugin(move |name, to| {
        let Some(ui) = weak.upgrade() else { return };
        let st = st.borrow();
        let Some(g) = st.game() else { return };
        if let Err(e) = plugins::move_to(g, &name, to.max(0) as usize) {
            set_msg(&ui, tr!("{name} can't go there: {e:#}", "{name} não pode ir para lá: {e:#}"), true);
        }
        super::plugins_tab::refresh(&ui, g);
    });
}
