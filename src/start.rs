//! What goes along when a game starts: GameMode, MangoHud, Gamescope, and what the game's Proton can do by itself.
//! Steam keeps it in the game's launch options, which the app only reads: it makes the new line, and the user pastes it.
//! The games that the app starts (me3) have theirs in the record.
//! And one start with Proton's log on.

use crate::games::Game;
use crate::{me3, play, proton, records, steam, tools};
use anyhow::{Context, Result, bail};
use std::fs;
use std::path::PathBuf;

const COMMAND: &str = "%command%";

#[derive(Debug, Clone, Copy, PartialEq)]
enum How {
    /// A program that goes in front of the game's.
    Program(&'static str),
    Gamescope,
}

#[derive(Debug, Clone)]
pub struct Extra {
    pub key: &'static str,
    pub name: &'static str,
    /// What it does, in the window.
    pub what: String,
    /// It is in this system.
    pub there: bool,
    pub on: bool,
    how: How,
}

/// The words of a launch option as they were typed, quotes included.
fn words(line: &str) -> Vec<String> {
    let (mut out, mut word, mut quote, mut skip) = (Vec::new(), String::new(), None, false);
    for c in line.chars() {
        if quote.is_none() && !skip && c.is_whitespace() {
            if !word.is_empty() {
                out.push(std::mem::take(&mut word));
            }
            continue;
        }
        word.push(c);
        match (quote, c) {
            _ if skip => skip = false,
            (None | Some('"'), '\\') => skip = true,
            (Some(q), c) if c == q => quote = None,
            (None, '"' | '\'') => quote = Some(c),
            _ => {}
        }
    }
    if !word.is_empty() {
        out.push(word);
    }
    out
}

fn is_variable(w: &str) -> bool {
    w.split_once('=').is_some_and(|(n, _)| !n.is_empty() && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'))
}

/// A launch option: what goes before the game's command, and from the command on.
struct Line {
    before: Vec<String>,
    after: Vec<String>,
}

impl Line {
    fn read(text: &str) -> Line {
        let mut before = words(text);
        match before.iter().position(|w| w == COMMAND) {
            Some(i) => {
                let after = before.split_off(i);
                Line { before, after }
            }
            // Without it, everything is for the game.
            None => Line { after: std::iter::once(COMMAND.to_string()).chain(before).collect(), before: Vec::new() },
        }
    }

    fn text(&self) -> String {
        if self.before.is_empty() && self.after.len() < 2 {
            return String::new();
        }
        self.before.iter().chain(&self.after).cloned().collect::<Vec<_>>().join(" ")
    }

    fn program(&self, name: &str) -> Option<usize> {
        self.before.iter().position(|w| w.rsplit('/').next() == Some(name))
    }

    /// The words of Gamescope: from its name to the "--" that ends its options.
    fn gamescope(&self) -> Option<std::ops::Range<usize>> {
        let start = self.program("gamescope")?;
        let end = self.before[start..].iter().position(|w| w == "--")?;
        Some(start..start + end)
    }

    fn has(&self, how: How) -> bool {
        match how {
            How::Program("mangohud") => self.program("mangohud").is_some() || self.gamescope().is_some_and(|r| self.before[r].iter().any(|w| w == "--mangoapp")),
            How::Program(p) => self.program(p).is_some(),
            How::Gamescope => self.gamescope().is_some(),
        }
    }

    fn set(&mut self, how: How, on: bool) {
        if self.has(how) == on {
            return;
        }
        let first = self.before.iter().take_while(|w| is_variable(w)).count();
        match (how, on) {
            // MangoHud doesn't go inside Gamescope, which has a switch for it.
            (How::Program("mangohud"), true) if self.gamescope().is_some() => {
                let end = self.gamescope().map_or(first, |r| r.end);
                self.before.insert(end, "--mangoapp".into());
            }
            (How::Program(p), true) => {
                let at = self.gamescope().map_or(first, |r| r.end + 1);
                self.before.insert(at, p.into());
            }
            (How::Program(p), false) => {
                self.before.retain(|w| w.rsplit('/').next() != Some(p) && !(p == "mangohud" && w == "--mangoapp"));
            }
            (How::Gamescope, true) => {
                let hud = self.has(How::Program("mangohud"));
                self.set(How::Program("mangohud"), false);
                let mut new: Vec<String> = vec!["gamescope".into()];
                if let Some((w, h)) = screen() {
                    new.extend(["-W".into(), w.to_string(), "-H".into(), h.to_string()]);
                }
                new.push("-f".into());
                if hud {
                    new.push("--mangoapp".into());
                }
                new.push("--".into());
                self.before.splice(first..first, new);
            }
            (How::Gamescope, false) => {
                let hud = self.has(How::Program("mangohud"));
                if let Some(r) = self.gamescope() {
                    self.before.drain(r.start..=r.end);
                }
                self.set(How::Program("mangohud"), hud);
            }
        }
    }
}

/// The size of the biggest screen that is on: without it, Gamescope makes the game 1280x720.
fn screen() -> Option<(u32, u32)> {
    let read = |p: PathBuf| fs::read_to_string(p).unwrap_or_default();
    let on = |d: &PathBuf| read(d.join("status")).trim() == "connected" && read(d.join("enabled")).trim() == "enabled";
    let size = |d: PathBuf| {
        let modes = read(d.join("modes"));
        let (w, h) = modes.lines().next()?.split_once('x')?;
        Some((w.parse().ok()?, h.parse().ok()?))
    };
    fs::read_dir("/sys/class/drm").ok()?.flatten().map(|e| e.path()).filter(on).filter_map(size).max_by_key(|(w, h): &(u32, u32)| w * h)
}

/// Is it the app that starts it, and not Steam?
pub fn ours(g: &Game) -> bool {
    me3::starts(g)
}

/// The line the game has now.
pub fn line(g: &Game) -> String {
    if ours(g) { records::load(g.steam.appid).start } else { steam::launch_options(g.steam.appid).into_iter().next().unwrap_or_default() }
}

/// What can go along, and what this line has.
pub fn extras(g: &Game, line: &str) -> Vec<Extra> {
    if g.steam.other.is_some() {
        // Their launchers have switches for these.
        return Vec::new();
    }
    let line = Line::read(line);
    let one = |key, name, what, how| {
        let program = if let How::Program(p) = how { p } else { "gamescope" };
        Extra { key, name, what, there: proton::have(program), on: line.has(how), how }
    };
    vec![
        one("gamemode", "GameMode", tr!("Asks the system for all its speed while the game is open", "Pede ao sistema toda a velocidade enquanto o jogo está aberto"), How::Program("gamemoderun")),
        one("mangohud", "MangoHud", tr!("Shows the frames per second and the temperatures over the game", "Mostra os quadros por segundo e as temperaturas por cima do jogo"), How::Program("mangohud")),
        one("gamescope", "Gamescope", tr!("Gives the game a screen of its own: helps with alt-tab and with the size of the window", "Dá ao jogo uma tela só dele: ajuda com o alt-tab e com o tamanho da janela"), How::Gamescope),
    ]
}

/// The line with one of them on or off.
pub fn with(g: &Game, line: &str, key: &str, on: bool) -> Result<String> {
    let all = extras(g, line);
    let e = all.iter().find(|e| e.key == key).with_context(|| tr!("choose one of: {}", "escolha um destes: {}", all.iter().map(|e| e.key).collect::<Vec<_>>().join(", ")))?;
    if on && !e.there {
        bail!("{}", tr!("{} isn't installed on this system", "o {} não está instalado neste sistema", e.name));
    }
    let mut l = Line::read(line);
    l.set(e.how, on);
    Ok(l.text())
}

/// Keeps the line of a game that the app starts.
pub fn save(g: &Game, line: &str) -> Result<()> {
    let _lock = records::lock(g.steam.appid)?;
    let mut recs = records::load(g.steam.appid);
    recs.start = line.into();
    records::save(g.steam.appid, &recs)
}

/// What goes before the command of a game that the app starts.
pub fn before(g: &Game) -> Vec<String> {
    Line::read(&records::load(g.steam.appid).start).before
}

/// Opens the window of Steam where the line is pasted.
pub fn open_steam(g: &Game) {
    let page = format!("steam://gameproperties/{}", g.steam.appid);
    if let Err(e) = std::process::Command::new("xdg-open").arg(page).spawn() {
        crate::log::line(&format!("Steam: {e}"));
    }
}

// ---- Proton's log -------------------------------------------------------------

/// Where Proton puts the log of this game.
pub fn log_of(g: &Game) -> PathBuf {
    crate::log::path().with_file_name("proton").join(format!("steam-{}.log", g.steam.appid))
}

/// Starts the game once with Proton's log on, and waits until it closes. The log goes to `log_of`.
///
/// Proton has a file for this in its own folder, `user_settings.py`. It is a program: this one only answers for this
/// game and for some minutes, so that it does nothing if it is left behind.
pub fn with_log(g: &Game) -> Result<PathBuf> {
    let by_hand = || tr!("put this in the game's launch options on Steam: {}", "coloque isto nas opções de inicialização do jogo na Steam: {}", format!("PROTON_LOG=1 {COMMAND}"));
    let program = tools::proton_of_game(g).with_context(|| tr!("the Proton of {} wasn't found: open the game once and try again", "o Proton de {} não foi encontrado: abra o jogo uma vez e tente de novo", g.steam.name))?;
    if proton::running(&g.steam) {
        bail!("{}", tr!("close {} first", "feche {} antes", g.steam.name));
    }
    let settings = program.join("user_settings.py");
    if settings.exists() {
        bail!("{}: {}", tr!("this Proton already has settings of yours", "este Proton já tem configurações suas"), by_hand());
    }
    let log = log_of(g);
    let dir = log.parent().context("log")?;
    fs::create_dir_all(dir)?;
    let old = log.with_extension("log.old");
    if log.exists() {
        fs::rename(&log, old)?;
    }
    let text = serde_json::json!({ "PROTON_LOG": "1", "PROTON_LOG_DIR": dir });
    let until = records::now() + 600;
    let appid = g.steam.appid;
    let code = format!("# Made by linmods for one start of the game {appid}. It can be deleted.\nimport os, time\nuser_settings = {text} if os.environ.get(\"SteamAppId\") == \"{appid}\" and time.time() < {until} else {{}}\n");
    fs::write(&settings, code).with_context(|| format!("{}: {}", settings.display(), by_hand()))?;
    let done = play::run(g);
    let _ = fs::remove_file(&settings);
    done?;
    if !log.is_file() {
        bail!("{}", tr!("Proton wrote no log", "o Proton não escreveu um log"));
    }
    Ok(log)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(line: &str, how: How, on: bool) -> String {
        let mut l = Line::read(line);
        l.set(how, on);
        l.text()
    }

    #[test]
    fn only_its_own_words_change() {
        let mode = How::Program("gamemoderun");
        assert_eq!(set("", mode, true), "gamemoderun %command%");
        assert_eq!(set("-novid", mode, true), "gamemoderun %command% -novid");
        let swap = r#"WINEDLLOVERRIDES="winhttp=n,b" bash -c 'exec "${@/A B.exe/C.exe}"' -- %command%"#;
        let both = set(swap, mode, true);
        assert_eq!(both, r#"WINEDLLOVERRIDES="winhttp=n,b" gamemoderun bash -c 'exec "${@/A B.exe/C.exe}"' -- %command%"#);
        assert_eq!(set(&both, mode, false), swap);
        assert_eq!(set(swap, mode, false), swap);
        assert_eq!(set("gamemoderun %command%", mode, false), "");
        assert!(Line::read("/usr/bin/gamemoderun %command%").has(mode));
    }

    #[test]
    fn mangohud_goes_through_gamescope() {
        let hud = How::Program("mangohud");
        let own = "gamescope -W 2560 -H 1440 -r 144 -- %command%";
        let with = set(own, hud, true);
        assert_eq!(with, "gamescope -W 2560 -H 1440 -r 144 --mangoapp -- %command%");
        assert!(Line::read(&with).has(hud));
        assert_eq!(set(&with, hud, false), own);
        assert_eq!(set(&with, How::Gamescope, false), "mangohud %command%");
        assert_eq!(set(own, How::Program("gamemoderun"), true), "gamescope -W 2560 -H 1440 -r 144 -- gamemoderun %command%");
        let scope = set("A=1 mangohud %command%", How::Gamescope, true);
        assert!(scope.starts_with("A=1 gamescope ") && scope.ends_with(" -f --mangoapp -- %command%"), "{scope}");
    }
}
