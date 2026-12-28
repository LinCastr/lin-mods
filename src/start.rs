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

/// The script that starts a game where it only sees its own files. It stays in the app's folder, so that the game opens
/// also without the app.
const CLOSED: &str = "linmods-closed";

#[derive(Debug, Clone, Copy, PartialEq)]
enum How {
    /// A program that goes in front of the game's.
    Program(&'static str),
    Gamescope,
    /// Something that the game's Proton does when this has the value 1.
    Variable(&'static str),
    /// `CLOSED`, with bubblewrap.
    Closed,
}

#[derive(Debug, Clone)]
pub struct Extra {
    pub key: &'static str,
    pub name: String,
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
        self.before.iter().position(|w| w.trim_matches(['"', '\'']).rsplit('/').next() == Some(name))
    }

    /// The words of Gamescope: from its name to the "--" that ends its options.
    fn gamescope(&self) -> Option<std::ops::Range<usize>> {
        let start = self.program("gamescope")?;
        let end = self.before[start..].iter().position(|w| w == "--")?;
        Some(start..start + end)
    }

    /// What is set for the game, by its name.
    fn variables(&self) -> impl Iterator<Item = (&str, &str)> {
        self.before.iter().take_while(|w| is_variable(w)).filter_map(|w| w.split_once('='))
    }

    fn has(&self, how: How) -> bool {
        match how {
            How::Program("mangohud") => self.program("mangohud").is_some() || self.gamescope().is_some_and(|r| self.before[r].iter().any(|w| w == "--mangoapp")),
            How::Program(p) => self.program(p).is_some(),
            How::Closed => self.program(CLOSED).is_some(),
            How::Gamescope => self.gamescope().is_some(),
            How::Variable(v) => self.variables().any(|(n, value)| n == v && !["", "0"].contains(&value.trim_matches(['"', '\'']))),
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
                self.before.retain(|w| w.trim_matches(['"', '\'']).rsplit('/').next() != Some(p) && !(p == "mangohud" && w == "--mangoapp"));
            }
            // The last one, right before the game: the others need what it closes.
            (How::Closed, true) => self.before.push(format!("\"{}\"", closed().display())),
            (How::Closed, false) => {
                if let Some(i) = self.program(CLOSED) {
                    self.before.remove(i);
                }
            }
            (How::Variable(v), _) => {
                self.before.retain(|w| !is_variable(w) || w.split_once('=').is_none_or(|(n, _)| n != v));
                if on {
                    self.before.insert(0, format!("{v}=1"));
                }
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

fn closed() -> PathBuf {
    records::data_dir().join(CLOSED)
}

fn write_closed() -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let (to, text) = (closed(), include_str!("../assets/closed.sh"));
    if fs::read_to_string(&to).is_ok_and(|t| t == text) {
        return Ok(());
    }
    fs::create_dir_all(records::data_dir())?;
    let new = to.with_extension("new");
    fs::write(&new, text)?;
    fs::set_permissions(&new, fs::Permissions::from_mode(0o755))?;
    Ok(fs::rename(new, to)?)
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
    let one = |key, name: &str, what, how| {
        let there = match how {
            How::Program(p) => proton::have(p),
            How::Gamescope => proton::have("gamescope"),
            How::Closed => proton::have("bwrap"),
            How::Variable(_) => true,
        };
        Extra { key, name: String::from(name), what, there, on: line.has(how), how }
    };
    let mut all = vec![
        one("gamemode", "GameMode", tr!("Asks the system for all its speed while the game is open", "Pede ao sistema toda a velocidade enquanto o jogo está aberto"), How::Program("gamemoderun")),
        one("mangohud", "MangoHud", tr!("Shows the frames per second and the temperatures over the game", "Mostra os quadros por segundo e as temperaturas por cima do jogo"), How::Program("mangohud")),
        one("gamescope", "Gamescope", tr!("Gives the game a screen of its own: helps with alt-tab and with the size of the window", "Dá ao jogo uma tela só dele: ajuda com o alt-tab e com o tamanho da janela"), How::Gamescope),
    ];
    // A game for Linux keeps its saves in the user's folder, and the ones that the app starts need files of the app.
    if g.steam.uses_proton() && !ours(g) {
        let name = tr!("Only its own files", "Só os arquivos dele");
        let what = tr!("The game and its mods see their folders and Steam's, and not your documents, the browser or your keys. New: if the game doesn't open, turn it off", "O jogo e os mods veem as pastas deles e as da Steam, e não os seus documentos, o navegador ou as suas chaves. É novo: se o jogo não abrir, desligue");
        all.push(one("closed", &name, what, How::Closed));
        // An update of the app can have a newer one, and it could have been deleted.
        if line.has(How::Closed)
            && let Err(e) = write_closed()
        {
            crate::log::line(&format!("{CLOSED}: {e:#}"));
        }
    }
    // Only some builds of Proton can (GE-Proton, Proton-CachyOS), and theirs is the word on what they know.
    let knows = tools::proton_of_game(g).and_then(|p| fs::read_to_string(p.join("proton")).ok()).unwrap_or_default();
    for (key, name, what, variable) in [
        ("optiscaler", "OptiScaler", tr!("Swaps the upscaler of the game (DLSS, FSR or XeSS) for another one. Never in online games: it can get you banned", "Troca o upscaler do jogo (DLSS, FSR ou XeSS) por outro. Nunca em jogos online: pode dar banimento"), "PROTON_USE_OPTISCALER"),
        ("dlss", "DLSS", tr!("The newest DLSS in the place of the game's, on NVIDIA cards. Never in online games: it can get you banned", "O DLSS mais novo no lugar do que vem no jogo, em placas NVIDIA. Nunca em jogos online: pode dar banimento"), "PROTON_DLSS_UPGRADE"),
        ("fsr4", "FSR 4", tr!("FSR 4 in the place of the game's FSR 3.1, on AMD cards. Never in online games: it can get you banned", "O FSR 4 no lugar do FSR 3.1 do jogo, em placas AMD. Nunca em jogos online: pode dar banimento"), "PROTON_FSR4_UPGRADE"),
        ("xess", "XeSS", tr!("The newest XeSS in the place of the game's. Never in online games: it can get you banned", "O XeSS mais novo no lugar do que vem no jogo. Nunca em jogos online: pode dar banimento"), "PROTON_XESS_UPGRADE"),
    ] {
        if knows.contains(variable) || line.has(How::Variable(variable)) {
            all.push(one(key, name, what, How::Variable(variable)));
        }
    }
    all
}

/// The line with one of them on or off.
pub fn with(g: &Game, line: &str, key: &str, on: bool) -> Result<String> {
    let all = extras(g, line);
    let e = all.iter().find(|e| e.key == key).with_context(|| tr!("choose one of: {}", "escolha um destes: {}", all.iter().map(|e| e.key).collect::<Vec<_>>().join(", ")))?;
    if on && !e.there {
        bail!("{}", tr!("{} isn't installed on this system", "o {} não está instalado neste sistema", e.name));
    }
    if e.how == How::Closed && on {
        write_closed()?;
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

/// Has Steam update the game only when it is opened, or as in its settings.
pub fn wait_to_update(g: &Game, on: bool) -> Result<()> {
    if crate::shortcuts::steam_open() {
        bail!("{}", tr!("close Steam first, or change it there: Properties of the game, Updates", "feche a Steam antes, ou mude por lá: Propriedades do jogo, Atualizações"));
    }
    g.steam.wait_to_update(on).with_context(|| tr!("couldn't change Steam's file about {}", "não foi possível mudar o arquivo da Steam sobre {}", g.steam.name))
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
    fn variables_go_first() {
        let dlss = How::Variable("PROTON_DLSS_UPGRADE");
        let with = set("A=\"x y\" gamemoderun %command%", dlss, true);
        assert_eq!(with, "PROTON_DLSS_UPGRADE=1 A=\"x y\" gamemoderun %command%");
        assert_eq!(set(&with, dlss, false), "A=\"x y\" gamemoderun %command%");
        assert_eq!(set("PROTON_DLSS_UPGRADE=0 %command%", dlss, true), "PROTON_DLSS_UPGRADE=1 %command%");
        // A version of DLSS chosen by hand counts as on.
        assert!(Line::read("PROTON_DLSS_UPGRADE=310.2.1 %command%").has(dlss) && !Line::read("%command% PROTON_DLSS_UPGRADE=1").has(dlss));
        assert_eq!(set("", dlss, true), "PROTON_DLSS_UPGRADE=1 %command%");
    }

    #[test]
    fn the_closed_folders_go_next_to_the_game() {
        let on = set("gamescope -f -- mangohud %command% -novid", How::Closed, true);
        assert!(on.starts_with("gamescope -f -- mangohud \"/") && on.ends_with("/linmods-closed\" %command% -novid"), "{on}");
        assert_eq!(set(&on, How::Closed, false), "gamescope -f -- mangohud %command% -novid");
        let mode = set(&set("", How::Closed, true), How::Program("gamemoderun"), true);
        assert!(mode.starts_with("gamemoderun \"/"), "{mode}");
    }

    #[test]
    fn mangohud_goes_through_gamescope() {
        let hud = How::Program("mangohud");
        assert_eq!(set("\"/usr/bin/mangohud\" %command%", hud, false), "");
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
