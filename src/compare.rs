//! The mods that are on, against another profile of the game or the list of somebody else: what is missing here, what is
//! only here, and what has another version.

use crate::games::Game;
use crate::profile_code::Profile;
use crate::{mods, profiles, thunderstore};
use anyhow::Result;

#[derive(Debug, Default, PartialEq)]
pub struct Difference {
    pub missing: Vec<String>,
    pub extra: Vec<String>,
    /// Name, the version here and the one there.
    pub versions: Vec<(String, String, String)>,
    pub same: usize,
}

impl Difference {
    /// `whose`: the name of the other list.
    pub fn text(&self, whose: &str) -> String {
        if self.missing.is_empty() && self.extra.is_empty() && self.versions.is_empty() {
            return tr!("The same mods are on in both ({}).", "Os mesmos mods estão ligados nos dois ({}).", self.same);
        }
        let mut parts = Vec::new();
        let mut part = |title: String, lines: Vec<String>| {
            if !lines.is_empty() {
                parts.push(format!("{title}\n{}", lines.iter().map(|l| format!("  {l}")).collect::<Vec<_>>().join("\n")));
            }
        };
        part(tr!("Only in {whose} ({}):", "Só em {whose} ({}):", self.missing.len()), self.missing.clone());
        part(tr!("Only here ({}):", "Só aqui ({}):", self.extra.len()), self.extra.clone());
        let versions = self.versions.iter().map(|(n, a, b)| if b.is_empty() { n.clone() } else { format!("{n}  {a} → {b}") }).collect();
        part(tr!("Another version there ({}):", "Outra versão lá ({}):", self.versions.len()), versions);
        parts.push(tr!("The same in both: {}.", "Iguais nos dois: {}.", self.same));
        parts.join("\n\n")
    }
}

/// Another profile of the game. A mod has one version for all of them.
pub fn with_profile(g: &Game, name: &str) -> Result<Difference> {
    let there = profiles::on_in(g, name)?;
    let mut d = Difference::default();
    for m in mods::list(g) {
        match (m.enabled, there.contains(&m.id)) {
            (true, true) => d.same += 1,
            (true, false) => d.extra.push(m.name),
            (false, true) => d.missing.push(m.name),
            _ => {}
        }
    }
    Ok(d)
}

/// The list of a code or a file.
pub fn with_list(g: &Game, p: &Profile) -> Difference {
    let mut here: Vec<mods::Mod> = mods::list(g).into_iter().filter(|m| m.enabled).collect();
    let mut d = Difference::default();
    let mut take = |is: &dyn Fn(&mods::Mod) -> bool| here.iter().position(is).map(|i| here.remove(i));
    for r in p.mods.iter().filter(|m| m.enabled && !thunderstore::is_loader_pack(&m.package)).map(|m| &m.package) {
        let same = |m: &mods::Mod| m.package().is_some_and(|o| o.key().eq_ignore_ascii_case(&r.key()));
        let name = r.name.replace('_', " ");
        match (take(&same), &r.version) {
            (None, _) => d.missing.push(name),
            (Some(m), Some(v)) if m.version.as_ref().is_some_and(|o| o != v) => d.versions.push((name, m.version.unwrap_or_default(), v.clone())),
            _ => d.same += 1,
        }
    }
    // A page of the Nexus can have several files, and the list has only their numbers.
    let mut pages: Vec<(&str, u64)> = Vec::new();
    for i in &p.extra.nexus {
        if pages.contains(&(&i.domain, i.mod_id)) {
            continue;
        }
        pages.push((&i.domain, i.mod_id));
        let same = |m: &mods::Mod| m.nexus_key.as_ref().is_some_and(|k| k.1 == i.mod_id && k.0.eq_ignore_ascii_case(&i.domain));
        let files: Vec<u64> = p.extra.nexus.iter().filter(|o| o.mod_id == i.mod_id && o.domain == i.domain).map(|o| o.file_id).collect();
        match take(&same) {
            None => d.missing.push(i.name.clone()),
            Some(m) if m.nexus.as_ref().is_some_and(|n| !files.contains(&n.file_id)) => d.versions.push((m.name, String::new(), String::new())),
            Some(_) => d.same += 1,
        }
    }
    for n in &p.extra.others {
        match take(&|m| m.name.eq_ignore_ascii_case(n)) {
            None => d.missing.push(n.clone()),
            Some(_) => d.same += 1,
        }
    }
    // The other files of the pages that both have.
    d.extra = here.into_iter().filter(|m| !m.nexus_key.as_ref().is_some_and(|k| pages.iter().any(|p| p.1 == k.1 && p.0.eq_ignore_ascii_case(&k.0)))).map(|m| m.name).collect();
    d
}
