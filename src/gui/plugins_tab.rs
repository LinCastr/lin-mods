//! The Plugins tab: which plugins the game loads, and sorting them with LOOT.

use super::{AppWindow, PluginItem, PropRow, State, set_msg, set_progress};
use crate::games::Game;
use crate::plugins::{self, Notes};
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::atomic::{AtomicU32, Ordering};

thread_local! {
    /// What LOOT says about the plugins of the list, by their name in lower case.
    static NOTES: RefCell<HashMap<String, Notes>> = RefCell::new(HashMap::new());
}

/// Only the last list asked for is shown.
static ASKED: AtomicU32 = AtomicU32::new(0);

/// Reads the plugins in a thread: every one of them is opened.
pub fn refresh(ui: &AppWindow, g: &Game) {
    let has = plugins::kind(g).is_some();
    ui.set_has_plugins(has);
    let mine = ASKED.fetch_add(1, Ordering::Relaxed) + 1;
    if !has {
        ui.set_plugins(ModelRc::default());
        if ui.get_game_tab() == 3 {
            ui.set_game_tab(0);
        }
        return;
    }
    if ui.get_game_tab() != 3 {
        return;
    }
    let (weak, g) = (ui.as_weak(), g.clone());
    std::thread::spawn(move || {
        let (list, undo) = (plugins::list(&g), plugins::can_undo(&g));
        let _ = weak.upgrade_in_event_loop(move |ui| {
            if ASKED.load(Ordering::Relaxed) != mine {
                return;
            }
            let (list, note) = match list {
                Ok(l) => (l, String::new()),
                Err(e) => (Vec::new(), format!("{e:#}")),
            };
            let items: Vec<PluginItem> = list
                .into_iter()
                .map(|p| PluginItem {
                    needs: if p.active { p.missing.join(", ") } else { String::new() }.into(),
                    name: p.name.into(),
                    on: p.active,
                    fixed: p.fixed,
                    ..Default::default()
                })
                .collect();
            ui.set_plugins(ModelRc::new(VecModel::from(items)));
            ui.set_plugins_note(note.into());
            ui.set_can_undo_sort(undo);
        });
        // Every plugin is read whole: it comes after the list.
        let notes = plugins::notes(&g).inspect_err(|e| crate::log::line(&format!("LOOT: {e:#}"))).unwrap_or_default();
        let owned: HashSet<String> = crate::records::load(g.steam.appid).mods.iter().flat_map(|r| &r.files).filter_map(|f| Some(f.rsplit('/').next()?.to_lowercase())).collect();
        let _ = weak.upgrade_in_event_loop(move |ui| {
            if ASKED.load(Ordering::Relaxed) != mine {
                return;
            }
            let list = ui.get_plugins();
            for i in 0..list.row_count() {
                let Some(mut p) = list.row_data(i) else { continue };
                let name = p.name.to_lowercase();
                let Some(n) = notes.get(&name).filter(|_| p.on) else { continue };
                p.note = n.list[0].1.as_str().into();
                p.level = n.list[0].0 as i32;
                // The game's own files stay as they are.
                p.dirty = n.dirty && owned.contains(&name);
                list.set_row_data(i, p);
            }
            NOTES.with(|o| o.replace(notes));
        });
    });
}

pub fn connect(ui: &AppWindow, state: &Rc<RefCell<State>>) {
    let (weak, st) = (ui.as_weak(), state.clone());
    ui.on_open_plugins(move || {
        if let (Some(ui), Some(g)) = (weak.upgrade(), st.borrow().game()) {
            refresh(&ui, g);
        }
    });
    let (weak, st) = (ui.as_weak(), state.clone());
    ui.on_toggle_plugin(move |name, on| {
        if let (Some(ui), Some(g)) = (weak.upgrade(), st.borrow().game()) {
            if let Err(e) = plugins::set_active(g, &name, on) {
                set_msg(&ui, format!("{name}: {e:#}"), true);
            }
            refresh(&ui, g);
        }
    });
    let weak = ui.as_weak();
    ui.on_show_plugin_notes(move |name| {
        let Some(ui) = weak.upgrade() else { return };
        let rows = NOTES.with(|n| n.borrow().get(&name.to_lowercase()).cloned()).unwrap_or_default();
        let titles = [tr!("Note", "Nota"), tr!("Warning", "Aviso"), tr!("Error", "Erro")];
        let rows: Vec<PropRow> = rows.list.into_iter().map(|(level, text)| PropRow { label: titles[level as usize].to_uppercase().into(), value: text.into() }).collect();
        ui.set_props_title(tr!("What LOOT says about {name}", "O que o LOOT diz de {name}").into());
        ui.set_props(ModelRc::new(VecModel::from(rows)));
        ui.set_props_open(true);
    });
    let (weak, st) = (ui.as_weak(), state.clone());
    ui.on_clean_plugin(move |name| {
        let Some(ui) = weak.upgrade() else { return };
        let Some(g) = st.borrow().game().cloned() else { return };
        set_progress(&ui, tr!("Cleaning {name} with xEdit…", "Limpando {name} com o xEdit…"));
        ui.set_busy(true);
        let weak = weak.clone();
        std::thread::spawn(move || {
            let r = plugins::clean(&g, &name);
            let _ = weak.upgrade_in_event_loop(move |ui| {
                ui.set_busy(false);
                match r {
                    Ok(true) => set_msg(&ui, tr!("{name} is clean.", "{name} está limpo."), false),
                    Ok(false) => set_msg(&ui, tr!("xEdit closed without changing {name}.", "O xEdit fechou sem mudar {name}."), true),
                    Err(e) => set_msg(&ui, format!("{name}: {e:#}"), true),
                }
                ui.invoke_open_plugins();
            });
        });
    });
    let (weak, st) = (ui.as_weak(), state.clone());
    ui.on_undo_sort(move || {
        if let (Some(ui), Some(g)) = (weak.upgrade(), st.borrow().game()) {
            match plugins::undo_sort(g) {
                Ok(()) => set_msg(&ui, tr!("The plugins are in the order they had before.", "Os plugins voltaram à ordem que tinham."), false),
                Err(e) => set_msg(&ui, format!("{e:#}"), true),
            }
            refresh(&ui, g);
        }
    });
    let (weak, st) = (ui.as_weak(), state.clone());
    ui.on_sort_plugins(move || {
        let Some(ui) = weak.upgrade() else { return };
        let Some(g) = st.borrow().game().cloned() else { return };
        set_progress(&ui, tr!("Sorting the plugins…", "Ordenando os plugins…"));
        ui.set_busy(true);
        let weak = weak.clone();
        std::thread::spawn(move || {
            let r = plugins::sort(&g);
            let _ = weak.upgrade_in_event_loop(move |ui| {
                ui.set_busy(false);
                match r {
                    Ok(0) => set_msg(&ui, tr!("The plugins are already in LOOT's order.", "Os plugins já estão na ordem do LOOT."), false),
                    Ok(n) => set_msg(&ui, tr!("Sorted: {n} plugins changed place.", "Ordenado: {n} plugins mudaram de lugar."), false),
                    Err(e) => set_msg(&ui, tr!("Not sorted: {e:#}", "Não ordenado: {e:#}"), true),
                }
                ui.invoke_open_plugins();
            });
        });
    });
}
