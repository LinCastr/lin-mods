//! Groups and notes in the list of mods.

use super::browse_tab::{self, Pending};
use super::versions_prompt::{self, Pick};
use super::{AppWindow, ModItem, PickItem, State, refresh_mods, set_msg};
use crate::games::Game;
use crate::labels::{self, Labels};
use crate::{mods, records};
use slint::{ComponentHandle, Model};
use std::cell::RefCell;
use std::rc::Rc;

/// Puts the headers of the groups in the list, each with its mods and the groups inside it. Mods without a
/// group come first. With a search or a filter on, only groups that have something to show.
pub fn arrange(items: Vec<ModItem>, labels: &Labels, filtered: bool) -> Vec<ModItem> {
    let mut groups: Vec<(String, Vec<ModItem>)> = labels.tree().into_iter().map(|n| (n, Vec::new())).collect();
    let mut out = Vec::new();
    for mut m in items {
        // What the user wrote, after what the list says by itself.
        let note = labels.notes.get(m.id.as_str()).map(String::as_str).unwrap_or_default();
        m.note = [m.note.as_str(), note].into_iter().filter(|n| !n.is_empty()).collect::<Vec<_>>().join(" · ").into();
        let name = labels.group_of(&m.id).map(|g| labels.groups[g].name.to_lowercase());
        match name.and_then(|n| groups.iter_mut().find(|(g, _)| g.to_lowercase() == n)) {
            Some((_, inside)) => inside.push(m),
            None => out.push(m),
        }
    }
    // The mods in the group and in the ones inside it: all, and the ones that are on.
    let count = |name: &str| {
        let of = groups.iter().filter(|(n, _)| n == name || labels::is_in(n, name)).flat_map(|(_, l)| l);
        of.fold((0, 0), |(all, on), m| (all + 1, on + m.enabled as usize))
    };
    let counts: Vec<(usize, usize)> = groups.iter().map(|(n, _)| count(n)).collect();
    let is_folded = |name: &str| !filtered && labels.groups.iter().any(|g| g.folded && g.name.eq_ignore_ascii_case(name));
    let mut closed: Option<String> = None;
    for ((name, inside), (all, on)) in groups.into_iter().zip(counts) {
        if filtered && all == 0 || closed.as_ref().is_some_and(|c| labels::is_in(&name, c)) {
            continue;
        }
        let folded = is_folded(&name);
        out.push(ModItem {
            header: true,
            name: name.rsplit('/').next().unwrap_or_default().into(),
            depth: name.matches('/').count() as i32,
            version: tr!("{on} of {}", "{on} de {}", all).into(),
            folded,
            id: name.as_str().into(),
            ..Default::default()
        });
        if folded {
            closed = Some(name);
        } else {
            out.extend(inside);
        }
    }
    out
}

/// The mods a command of the menu is about: the selected ones, when the click was on one of them.
fn targets(state: &State, id: &str) -> Vec<String> {
    if id.is_empty() || state.selection.ids.contains(id) { state.selection.ids.iter().cloned().collect() } else { vec![id.into()] }
}

fn done(ui: &AppWindow, state: &State, r: anyhow::Result<()>) {
    if let Err(e) = r {
        set_msg(ui, format!("{e:#}"), true);
    }
    refresh_mods(ui, state);
}

/// Answer of the list of groups: one of them, a new one, or none.
pub fn picked(ui: &AppWindow, state: &mut State, ids: Vec<String>, i: usize) {
    let Some(g) = state.game().cloned() else { return };
    let groups = records::load(g.steam.appid).labels.groups;
    match groups.get(i) {
        Some(to) => done(ui, state, labels::set_group(&g, &ids, Some(&to.name))),
        None if i == groups.len() => {
            let hint = tr!("With a \"/\", a group goes inside another: Looks/Hats", "Com uma \"/\", um grupo vai dentro de outro: Visual/Chapéus");
            browse_tab::confirm(ui, state, &tr!("New group", "Grupo novo"), &hint, &tr!("Create", "Criar"), Pending::NewGroup(ids));
            super::profile_menu::ask_name(ui, "");
        }
        None => done(ui, state, labels::set_group(&g, &ids, None)),
    }
}

pub fn create(ui: &AppWindow, state: &State, ids: &[String]) {
    let Some(g) = state.game() else { return };
    done(ui, state, labels::set_group(g, ids, Some(&ui.get_confirm_value())));
}

pub fn rename(ui: &AppWindow, state: &State, name: &str) {
    let Some(g) = state.game() else { return };
    done(ui, state, labels::rename_group(g, name, &ui.get_confirm_value()));
}

pub fn note(ui: &AppWindow, state: &State, id: &str) {
    let Some(g) = state.game() else { return };
    done(ui, state, labels::set_note(g, id, &ui.get_confirm_value()));
}

fn ask_group(ui: &AppWindow, state: &mut State, g: &Game, id: &str) {
    let ids = targets(state, id);
    let groups = records::load(g.steam.appid).labels.groups;
    let line = |title: String, current: bool| PickItem { title: title.into(), current, ..Default::default() };
    let mut items: Vec<PickItem> = groups.iter().map(|x| line(x.name.clone(), ids.iter().all(|i| x.mods.contains(i)))).collect();
    items.push(line(tr!("New group…", "Grupo novo…"), false));
    if ids.iter().any(|i| groups.iter().any(|x| x.mods.contains(i))) {
        items.push(line(tr!("No group", "Sem grupo"), false));
    }
    let title = if ids.len() == 1 { tr!("Group of the mod", "Grupo do mod") } else { tr!("Group of {} mods", "Grupo de {} mods", ids.len()) };
    versions_prompt::show(ui, state, &title, items, Pick::Group(ids));
}

pub fn connect(ui: &AppWindow, state: &Rc<RefCell<State>>) {
    let on = |f: fn(&AppWindow, &mut State, &Game, &str)| {
        let (weak, state) = (ui.as_weak(), state.clone());
        move |text: slint::SharedString| {
            let game = state.borrow().game().cloned();
            if let (Some(ui), Some(g)) = (weak.upgrade(), game) {
                f(&ui, &mut state.borrow_mut(), &g, &text);
            }
        }
    };
    ui.on_group_mod(on(ask_group));
    ui.on_note_mod(on(|ui, state, g, id| {
        let name = mods::list(g).into_iter().find(|m| m.id == id).map_or(id.to_string(), |m| m.name);
        let old = records::load(g.steam.appid).labels.notes.remove(id).unwrap_or_default();
        browse_tab::confirm(ui, state, &tr!("Note on {name}", "Nota em {name}"), "", &tr!("Save", "Salvar"), Pending::Note(id.into()));
        super::profile_menu::ask_name(ui, &old);
    }));
    ui.on_pin_mod(on(|ui, state, g, id| {
        let ids = targets(state, id);
        let pinned = records::load(g.steam.appid).labels.pinned.contains(id);
        done(ui, state, labels::pin(g, &ids, !pinned));
    }));
    ui.on_fold_group(on(|ui, state, g, name| done(ui, state, labels::fold(g, name))));
    ui.on_group_up(on(|ui, state, g, name| done(ui, state, labels::move_group(g, name, -1))));
    ui.on_group_down(on(|ui, state, g, name| done(ui, state, labels::move_group(g, name, 1))));
    ui.on_delete_group(on(|ui, state, g, name| done(ui, state, labels::delete_group(g, name))));
    ui.on_rename_group(on(|ui, state, _, name| {
        browse_tab::confirm(ui, state, &tr!("Rename the group", "Renomear o grupo"), "", &tr!("Rename", "Renomear"), Pending::RenameGroup(name.into()));
        super::profile_menu::ask_name(ui, name);
    }));
}

/// Ids of the mods on the screen, without the headers.
pub fn shown(ui: &AppWindow) -> Vec<String> {
    ui.get_mods().iter().filter(|m| !m.header).map(|m| m.id.to_string()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::labels::Group;

    #[test]
    fn groups_keep_their_mods_under_the_header() {
        let item = |id: &str, enabled| ModItem { id: id.into(), name: id.into(), enabled, ..Default::default() };
        let group = |name: &str, folded, mods: &[&str]| Group { name: name.into(), folded, mods: mods.iter().map(|m| m.to_string()).collect() };
        let labels = Labels { groups: vec![group("Looks", false, &["b", "d"]), group("Fixes", true, &["a"]), group("Later", false, &[])], notes: [("b".into(), "4K".into())].into(), ..Default::default() };
        let all = || ["a", "b", "c", "d"].iter().map(|i| item(i, *i != "d")).collect::<Vec<_>>();
        let names = |v: &[ModItem]| v.iter().map(|m| m.name.to_string()).collect::<Vec<_>>().join(" ");
        let out = arrange(all(), &labels, false);
        assert_eq!(names(&out), "c Looks b d Fixes Later");
        assert_eq!((out[1].version.as_str(), out[2].note.as_str()), ("1 of 2", "4K"));
        assert_eq!(names(&arrange(all()[..1].to_vec(), &labels, true)), "Fixes a", "a search opens the groups");

        // "Looks" has no mods of its own, and isn't in the list by itself.
        let mut labels = Labels { groups: vec![group("Looks/Hats", false, &["b", "d"]), group("Fixes", false, &["a"]), group("looks/Hair", false, &["c"])], ..Default::default() };
        let out = arrange(all(), &labels, false);
        assert_eq!(names(&out), "Looks Hats b d Hair c Fixes a");
        assert_eq!((out[0].version.as_str(), out[0].depth, out[1].depth, out[1].id.as_str()), ("2 of 3", 0, 1, "Looks/Hats"));
        labels.groups.insert(0, group("Looks", true, &[]));
        assert_eq!(names(&arrange(all(), &labels, false)), "Looks Fixes a");
        assert_eq!(names(&arrange(all()[..2].to_vec(), &labels, true)), "Looks Hats b Fixes a");
    }
}
