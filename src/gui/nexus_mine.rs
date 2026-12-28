//! Endorsing and tracking mods of the Nexus, from the menu of a mod and from the search.

use super::{AppWindow, State, set_msg};
use crate::games::Game;
use crate::{mods, nexus, nexus_account};
use slint::ComponentHandle;
use std::cell::RefCell;
use std::rc::Rc;

/// Asks the site what the account endorsed and tracks, if there is one.
pub fn learn(ui: &AppWindow) {
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        nexus_account::forget();
        if nexus::load_key().is_some()
            && let Err(e) = nexus_account::load()
        {
            crate::log::line(&format!("endorsed and tracked mods: {e:#}"));
        }
        let _ = weak.upgrade_in_event_loop(|ui| ui.invoke_nexus_mine_changed());
    });
}

/// Runs one of the two in a thread, and says how it went.
fn run(ui: &AppWindow, done: String, change: impl FnOnce() -> anyhow::Result<()> + Send + 'static) {
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let (msg, err) = change().map_or_else(|e| (tr!("The Nexus didn't change: {e:#}", "Nada mudou no Nexus: {e:#}"), true), |()| (done, false));
        let _ = weak.upgrade_in_event_loop(move |ui| {
            set_msg(&ui, msg, err);
            ui.invoke_nexus_mine_changed();
        });
    });
}

fn track(ui: &AppWindow, domain: String, id: u64, name: &str) {
    let on = !nexus_account::mine().unwrap_or_default().tracks(&domain, id);
    let done = if on { tr!("Tracking {name} on the Nexus", "Seguindo {name} no Nexus") } else { tr!("Not tracking {name} any more", "{name} não é mais seguido") };
    run(ui, done, move || nexus_account::track(&domain, id, on));
}

pub fn connect(ui: &AppWindow, state: &Rc<RefCell<State>>) {
    let on = |f: fn(&AppWindow, &Game, mods::Mod, (String, u64))| {
        let (weak, state) = (ui.as_weak(), state.clone());
        move |id: slint::SharedString| {
            let game = state.borrow().game().cloned();
            if let (Some(ui), Some(g)) = (weak.upgrade(), game)
                && let Some(m) = mods::list(&g).into_iter().find(|m| m.id == id.as_str())
                && let Some(page) = m.nexus_key.clone().filter(|(d, _)| nexus::is(d))
            {
                f(&ui, &g, m, page);
            }
        }
    };
    ui.on_endorse_mod(on(|ui, _, m, (domain, id)| {
        let on = !nexus_account::mine().unwrap_or_default().has_endorsed(&domain, id);
        let done = if on { tr!("Endorsed on the Nexus: {}", "Endossado no Nexus: {}", m.name) } else { tr!("No longer endorsed: {}", "Endosso retirado: {}", m.name) };
        let version = m.version.unwrap_or_default();
        run(ui, done, move || nexus_account::endorse(&domain, id, &version, on));
    }));
    ui.on_track_mod(on(|ui, _, m, (domain, id)| track(ui, domain, id, &m.name)));
    let (weak, st) = (ui.as_weak(), state.clone());
    ui.on_browse_track(move |id| {
        let st = st.borrow();
        if let (Some(ui), Some(g), Ok(id)) = (weak.upgrade(), st.game(), id.parse::<u64>()) {
            let name = st.browse.iter().find(|r| r.listing.id == id.to_string()).map(|r| r.listing.name.clone()).unwrap_or_default();
            track(&ui, g.nexus_domain(), id, &name);
        }
    });
}
