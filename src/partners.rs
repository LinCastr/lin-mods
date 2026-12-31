//! What mods say about each other in their own files: the ones they need and the ones they don't work with. RimWorld has
//! it in `About.xml` and Baldur's Gate 3 in the `meta.lsx` of the .pak.

use crate::games::Game;
use crate::problems::{Problem, Why};
use std::collections::{BTreeMap, BTreeSet};

/// A mod that the game loads.
#[derive(Debug, Default, Clone)]
pub struct One {
    pub id: String,
    pub name: String,
    pub needs: Vec<Need>,
    /// The ids it doesn't work with.
    pub against: BTreeSet<String>,
}

#[derive(Debug, Default, Clone, PartialEq)]
pub struct Need {
    /// Any of these does.
    pub ids: Vec<String>,
    pub name: String,
    pub page: Option<String>,
}

/// The mods that a game loads, and the names of the ones that are there and off, by their ids.
pub type All = (Vec<One>, BTreeMap<String, String>);

pub fn check(g: &Game) -> Vec<Problem> {
    crate::rimworld::partners(g).or_else(|| crate::larian::partners(g)).map(|(on, off)| wrong(&on, &off)).unwrap_or_default()
}

fn wrong(on: &[One], off: &BTreeMap<String, String>) -> Vec<Problem> {
    let names: BTreeMap<&str, &str> = on.iter().map(|o| (o.id.as_str(), o.name.as_str())).collect();
    let mut out = Vec::new();
    // Both may say it: once is enough.
    let mut told = BTreeSet::new();
    for o in on {
        let missing = o.needs.iter().filter(|n| !n.ids.iter().any(|i| names.contains_key(i.as_str())));
        let missing: Vec<(String, Option<String>)> = missing
            .map(|n| match n.ids.iter().find_map(|i| off.get(i)) {
                Some(name) => (tr!("{name} (off)", "{name} (desligado)"), None),
                None => (n.name.clone(), n.page.clone()),
            })
            .collect();
        if !missing.is_empty() {
            out.push(Problem { name: o.name.clone(), why: Why::Needs(missing) });
        }
        let with = o.against.iter().filter(|i| **i != o.id && told.insert((o.id.as_str().min(i), o.id.as_str().max(i)))).filter_map(|i| names.get(i.as_str()).copied());
        let with: Vec<&str> = with.collect();
        if !with.is_empty() {
            out.push(Problem { name: o.name.clone(), why: Why::Against(with.join(", ")) });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_what_is_missing_and_what_clashes() {
        let one = |id: &str, needs: &[&[&str]], against: &[&str]| One {
            id: id.into(),
            name: id.to_uppercase(),
            needs: needs.iter().map(|n| Need { ids: n.iter().map(|i| i.to_string()).collect(), name: n[0].into(), page: Some("p".into()) }).collect(),
            against: against.iter().map(|a| a.to_string()).collect(),
        };
        let on = [one("a", &[&["b"], &["gone", "c"], &["gone"], &["off"]], &["b", "gone"]), one("b", &[], &["a", "b"]), one("c", &[], &[])];
        let got = wrong(&on, &[("off".to_string(), "Off".to_string())].into());
        assert_eq!(got.len(), 2);
        assert_eq!((&got[0].name[..], &got[0].why), ("A", &Why::Needs(vec![("gone".into(), Some("p".into())), ("Off (off)".into(), None)])));
        assert_eq!(got[1], Problem { name: "A".into(), why: Why::Against("B".into()) });
    }
}
