//! `--json`: what the lists of the command line say, for other programs.

use crate::games::Game;
use crate::{browse, games, labels, mods, plugins, profiles, records};
use anyhow::{Result, bail};
use serde_json::{Value, json};

/// The answer of a command. The names here don't change with the language.
pub fn of(args: &[&str]) -> Result<Value> {
    let one = |q: &str| super::game(q);
    Ok(match args {
        ["games"] => {
            super::require_launcher()?;
            games::moddable_games().iter().map(game).collect()
        }
        ["mods", q] => list_of(&one(q)?),
        ["conflicts", q] => mods::contests(&one(q)?).into_iter().map(|c| json!({ "winner": c.winner, "loser": c.loser, "files": c.files })).collect(),
        ["profiles", q] => profiles::names(&one(q)?).into_iter().enumerate().map(|(i, n)| json!({ "name": n, "in_use": i == 0 })).collect(),
        ["plugins", q] => plugins::list(&one(q)?)?.into_iter().map(|p| json!({ "name": p.name, "on": p.active, "missing": p.missing })).collect(),
        ["search", q, site, words @ ..] => {
            let g = one(q)?;
            let installed = mods::list(&g);
            let here = |l: &browse::Listing| matches!(browse::match_installed(l, &installed), browse::Match::Installed { .. });
            super::search(&g, site, &words.join(" "))?.iter().map(|l| json!({ "id": l.id, "name": l.name, "version": l.version, "author": l.author, "summary": l.summary, "downloads": l.downloads, "page": l.page, "installed": here(l) })).collect()
        }
        _ => bail!("--json: games, mods, conflicts, profiles, plugins, search"),
    })
}

fn game(g: &Game) -> Value {
    json!({
        "appid": g.steam.appid,
        "name": g.steam.name,
        "folder": g.dir(),
        "loader": g.kind(),
        "loader_installed": g.installed_loader.is_some(),
        "proton": g.steam.uses_proton(),
        "launcher": g.steam.other.as_ref().map_or("Steam", |o| o.name),
        "profile": profiles::names(g).first(),
    })
}

fn list_of(g: &Game) -> Value {
    let labels: labels::Labels = records::load(g.steam.appid).labels;
    mods::list(g)
        .into_iter()
        .map(|m| {
            json!({
                "id": m.id,
                "name": m.name,
                "version": m.version,
                "author": m.author,
                "on": m.enabled,
                "group": labels.group_of(&m.id).map(|i| &labels.groups[i].name),
                "note": labels.notes.get(&m.id),
                "kept": labels.pinned.contains(&m.id),
                "off_since": labels.off.get(&m.id).filter(|_| !m.enabled),
                "package": m.package().map(|p| p.key()),
                "nexus": m.nexus_key.as_ref().filter(|_| m.source == mods::Source::Nexus).map(|(d, id)| json!({ "game": d, "mod": id, "file": m.nexus.as_ref().map(|n| n.file_id) })),
            })
        })
        .collect()
}
