//! What the user writes on the mods of the list: groups (with a header that folds) and notes.
//! They change nothing in the game.

use crate::games::Game;
use crate::records::{self, Records};
use anyhow::{Result, bail};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
pub struct Labels {
    /// In the order they show. One inside another has both names: "Looks/Hats".
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub groups: Vec<Group>,
    /// Mod id → note.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub notes: BTreeMap<String, String>,
    /// Mods that stay in the version they are: no notice of a new one, and "Update all" skips them.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub pinned: BTreeSet<String>,
    /// Mods that are off → when they were turned off (Unix time).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub off: BTreeMap<String, u64>,
}

#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
pub struct Group {
    pub name: String,
    #[serde(default)]
    pub folded: bool,
    #[serde(default)]
    pub mods: BTreeSet<String>,
}

impl Labels {
    pub fn is_empty(&self) -> bool {
        *self == Labels::default()
    }

    pub fn group_of(&self, id: &str) -> Option<usize> {
        self.groups.iter().position(|g| g.mods.contains(id))
    }

    fn find(&mut self, name: &str) -> Option<&mut Group> {
        self.groups.iter_mut().find(|g| g.name.to_lowercase() == name.to_lowercase())
    }

    /// The names of all of them, each with the ones inside it after it. One that is only in the name of others is
    /// there too.
    pub fn tree(&self) -> Vec<String> {
        let mut all: Vec<String> = Vec::new();
        for g in &self.groups {
            for (i, _) in g.name.match_indices('/').chain([(g.name.len(), "")]) {
                if !all.iter().any(|n| same(n, &g.name[..i])) {
                    all.push(g.name[..i].into());
                }
            }
        }
        fn put(all: &[String], inside: &str, out: &mut Vec<String>) {
            for n in all.iter().filter(|n| same(parent(n), inside)) {
                out.push(n.clone());
                put(all, n, out);
            }
        }
        let mut out = Vec::new();
        put(&all, "", &mut out);
        out
    }

    /// The group with this name, made if it was only in the names of others.
    fn have(&mut self, name: &str) -> &mut Group {
        let at = self.groups.iter().position(|g| same(&g.name, name)).unwrap_or_else(|| {
            let at = self.groups.iter().position(|g| is_in(&g.name, name)).unwrap_or(self.groups.len());
            self.groups.insert(at, Group { name: name.into(), ..Group::default() });
            at
        });
        &mut self.groups[at]
    }

    /// A mod was turned on or off.
    pub fn turned(&mut self, id: &str, on: bool) {
        if on {
            self.off.remove(id);
        } else {
            self.off.insert(id.into(), records::now());
        }
    }

    /// Mods that are gone lose their labels; their groups stay.
    pub fn keep_only(&mut self, there: &BTreeSet<String>) {
        self.notes.retain(|id, _| there.contains(id));
        self.pinned.retain(|id| there.contains(id));
        self.off.retain(|id, _| there.contains(id));
        self.groups.iter_mut().for_each(|g| g.mods.retain(|id| there.contains(id)));
    }
}

fn same(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

/// The group that this one is in; empty for the ones of the list itself.
pub fn parent(name: &str) -> &str {
    name.rsplit_once('/').map_or("", |n| n.0)
}

/// Is the group inside the other one, at any depth?
pub fn is_in(name: &str, other: &str) -> bool {
    name.match_indices('/').any(|(i, _)| same(&name[..i], other))
}

fn edit(game: &Game, change: impl FnOnce(&mut Labels) -> Result<()>) -> Result<()> {
    let _lock = records::lock(game.steam.appid)?;
    let mut recs: Records = records::load(game.steam.appid);
    change(&mut recs.labels)?;
    records::save(game.steam.appid, &recs)
}

fn checked(name: &str) -> Result<String> {
    let parts: Vec<&str> = name.split('/').map(str::trim).collect();
    if parts.iter().any(|p| p.is_empty() || p.chars().count() > 40 || p.chars().any(char::is_control)) {
        bail!("{}", tr!("the name needs 1 to 40 characters", "o nome precisa ter de 1 a 40 caracteres"));
    }
    if parts.len() > 4 {
        bail!("{}", tr!("a group can be inside 3 others at most", "um grupo pode ficar dentro de no máximo 3 outros"));
    }
    Ok(parts.join("/"))
}

/// Puts mods in a group, which is created if there is none by that name. `None`: out of any group.
pub fn set_group(game: &Game, ids: &[String], name: Option<&str>) -> Result<()> {
    let name = name.map(checked).transpose()?;
    edit(game, |l| {
        l.groups.iter_mut().for_each(|g| g.mods.retain(|m| !ids.contains(m)));
        let Some(name) = name else { return Ok(()) };
        if l.find(&name).is_none() {
            l.groups.push(Group { name: name.clone(), ..Group::default() });
        }
        if let Some(g) = l.find(&name) {
            g.mods.extend(ids.iter().cloned());
        }
        Ok(())
    })
}

pub fn rename_group(game: &Game, name: &str, new: &str) -> Result<()> {
    let new = checked(new)?;
    edit(game, |l| {
        if !same(&new, name) && l.tree().iter().any(|n| same(n, &new)) {
            bail!("{}", tr!("there is already a group named {new}", "já existe um grupo com o nome {new}"));
        }
        if is_in(&new, name) {
            bail!("{}", tr!("a group can't be inside itself", "um grupo não pode ficar dentro dele mesmo"));
        }
        l.have(name);
        rename(l, name, &new)
    })
}

/// The group, and the ones inside it with it.
fn rename(l: &mut Labels, name: &str, new: &str) -> Result<()> {
    for g in l.groups.iter_mut().filter(|g| same(&g.name, name) || is_in(&g.name, name)) {
        g.name = checked(&format!("{new}{}", g.name.split('/').skip(name.split('/').count()).map(|p| format!("/{p}")).collect::<String>()))?;
    }
    Ok(())
}

/// The mods stay, without a group. The groups inside it go to where it was.
pub fn delete_group(game: &Game, name: &str) -> Result<()> {
    edit(game, |l| {
        l.groups.retain(|g| !same(&g.name, name));
        let outside = parent(name).to_string();
        let depth = name.split('/').count();
        for mut g in l.groups.extract_if(.., |g| is_in(&g.name, name)).collect::<Vec<_>>() {
            let rest = g.name.split('/').skip(depth).collect::<Vec<_>>().join("/");
            g.name = if outside.is_empty() { rest } else { format!("{outside}/{rest}") };
            match l.find(&g.name) {
                Some(there) => there.mods.extend(g.mods),
                None => l.groups.push(g),
            }
        }
        Ok(())
    })
}

/// Moves a group up (-1) or down (1), among the ones that are in the same place.
pub fn move_group(game: &Game, name: &str, by: isize) -> Result<()> {
    edit(game, |l| {
        for n in l.tree() {
            l.have(&n);
        }
        let beside: Vec<usize> = (0..l.groups.len()).filter(|i| same(parent(&l.groups[*i].name), parent(name))).collect();
        if let Some(i) = beside.iter().position(|i| same(&l.groups[*i].name, name))
            && let Some(j) = i.checked_add_signed(by).and_then(|j| beside.get(j))
        {
            l.groups.swap(beside[i], *j);
        }
        Ok(())
    })
}

pub fn fold(game: &Game, name: &str) -> Result<()> {
    edit(game, |l| {
        let g = l.have(name);
        g.folded = !g.folded;
        Ok(())
    })
}

pub fn pin(game: &Game, ids: &[String], on: bool) -> Result<()> {
    edit(game, |l| {
        if on {
            l.pinned.extend(ids.iter().cloned());
        } else {
            l.pinned.retain(|id| !ids.contains(id));
        }
        Ok(())
    })
}

/// An empty text takes the note away.
pub fn set_note(game: &Game, id: &str, text: &str) -> Result<()> {
    let text: String = text.trim().chars().take(500).collect();
    edit(game, |l| {
        if text.is_empty() {
            l.notes.remove(id);
        } else {
            l.notes.insert(id.into(), text);
        }
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn groups_inside_groups() {
        let mut l = Labels { groups: ["A/B/C", "D", "a/E"].map(|n| Group { name: n.into(), ..Default::default() }).into(), ..Default::default() };
        assert_eq!(l.tree(), ["A", "A/B", "A/B/C", "a/E", "D"]);
        l.have("A").folded = true;
        assert_eq!(l.groups[0], Group { name: "A".into(), folded: true, ..Default::default() });
        rename(&mut l, "a", "X/Y").unwrap();
        assert_eq!(l.tree(), ["X", "X/Y", "X/Y/B", "X/Y/B/C", "X/Y/E", "D"]);
        assert!(rename(&mut l, "X", "1/2/3").is_err(), "too deep");
        assert_eq!((checked(" Looks / Hats ").unwrap().as_str(), checked("a//b").is_err()), ("Looks/Hats", true));
        assert!(is_in("a/b", "A") && !is_in("ab/c", "a") && !is_in("a", "a"));
    }
}
