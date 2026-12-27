//! "It worked" and "it didn't": opens a form of the project on GitHub with the game filled in. Nothing is sent by the
//! app: the person reads it, writes what they tried and sends it, or closes the page. The games that somebody
//! confirmed have `tried` in assets/games.toml, and are in docs/tested-games.md.

use crate::games::Game;

const NEW: &str = "https://github.com/LinCastr/linmods/issues/new";

fn encoded(text: &str) -> String {
    text.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// The address of the form. It has the game, how it runs and the version of the app, and nothing about the person.
pub fn form(g: &Game, worked: bool) -> String {
    let from = g.steam.other.as_ref().map_or("Steam", |o| o.name);
    let game = format!("{} ({from}{})", g.steam.name, if g.steam.uses_proton() { ", Proton" } else { ", Linux" });
    let (form, title) = if worked { ("worked.yml", format!("{}: mods work", g.steam.name)) } else { ("bug.yml", format!("{}: mods don't work", g.steam.name)) };
    let loader = if g.installed_loader.is_some() { g.kind() } else { g.loader.label().to_string() };
    let fields = [("template", form), ("title", &title), ("game", &game), ("version", crate::update::VERSION), ("loader", &loader)];
    // The form of what doesn't work asks for the report, which has all of this.
    let fields = fields.into_iter().take(if worked { 5 } else { 2 });
    format!("{NEW}?{}", fields.map(|(k, v)| format!("{k}={}", encoded(v))).collect::<Vec<_>>().join("&"))
}

/// When somebody said that mods work in this game.
pub fn tried(g: &Game) -> Option<&str> {
    g.def.and_then(|d| d.tried.as_deref())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_goes_in_an_address() {
        assert_eq!(encoded("Baldur's Gate 3: ok & é"), "Baldur%27s%20Gate%203%3A%20ok%20%26%20%C3%A9");
    }

    #[test]
    fn the_page_has_every_game_that_was_tried() {
        let page = include_str!("../docs/tested-games.md");
        let list = include_str!("../assets/games.toml");
        let mut name = "";
        for l in list.lines() {
            name = l.strip_prefix("name = ").unwrap_or(name);
            if let Some(when) = l.strip_prefix("tried = ") {
                assert!(page.contains(&format!("| {} | {} |", name.trim_matches('"'), when.trim_matches('"'))), "{name}");
            }
        }
    }
}
