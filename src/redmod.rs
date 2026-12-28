//! Cyberpunk 2077: REDmod, the game's own format for mods (`mods/<name>/info.json`). A program that comes as a free DLC
//! prepares them, and the game reads what it made when it starts with `-modded`.

use crate::games::{Game, Loader};
use crate::{deploy, mistria, proton, records, tools};
use anyhow::{Result, bail};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, Instant};

const PROGRAM: &str = "tools/redmod/bin/redMod.exe";
/// What it makes, and nothing else: the game's community tells who has a problem to empty it.
const MADE: &str = "r6/cache/modded";
const FLAG: &str = "-modded";
const INFO: &str = "info.json";
/// What a mod can have beside its `info.json`.
const PARTS: [&str; 4] = ["archives", "customSounds", "scripts", "tweaks"];

fn is_for(def: Option<&crate::defs::GameDef>) -> bool {
    def.is_some_and(|d| d.nexus.as_deref() == Some("cyberpunk2077"))
}

fn applies(g: &Game) -> bool {
    g.loader == Loader::Files && is_for(g.def)
}

/// The mods of this kind in a folder with the files of an archive: where each is, and its name. Other mods can have an
/// `info.json` of their own.
pub fn find(def: &crate::defs::GameDef, root: &Path, files: &[PathBuf], stem: &str) -> Vec<(PathBuf, String)> {
    if !is_for(Some(def)) {
        return Vec::new();
    }
    let one = |f: &PathBuf| {
        let d = f.parent().filter(|_| f.file_name().is_some_and(|n| n.eq_ignore_ascii_case(INFO)))?;
        // In "mods", the archive already is as the game folder.
        if d.parent().filter(|p| p.starts_with(root)).and_then(Path::file_name).is_some_and(|n| n.eq_ignore_ascii_case("mods")) {
            return None;
        }
        let v = crate::mods::lenient_json(&fs::read_to_string(f).ok()?)?;
        let name = v["name"].as_str()?;
        let has_part = files.iter().filter_map(|f| f.strip_prefix(d).ok()).any(|r| r.components().count() > 1 && r.components().next().is_some_and(|c| PARTS.iter().any(|p| c.as_os_str().eq_ignore_ascii_case(p))));
        let sounds = v["customSounds"].as_array().is_some_and(|s| !s.is_empty());
        if !has_part && !sounds {
            return None;
        }
        let folder = d.file_name().filter(|_| d != root).map(|n| n.to_string_lossy().to_string());
        let own = Some(name.to_string()).filter(|n| crate::install::is_plain_name(n));
        Some((d.to_path_buf(), folder.or(own).unwrap_or_else(|| stem.to_string())))
    };
    files.iter().filter_map(one).collect()
}

/// The files of the mods that are on. `None`: there is no mod of this kind.
fn mods(g: &Game) -> Option<String> {
    let mut files = Vec::new();
    for d in fs::read_dir(g.dir().join("mods")).into_iter().flatten().flatten().map(|e| e.path()).filter(|d| d.join(INFO).is_file()) {
        crate::install::walk(&d, &mut files);
    }
    files.sort();
    (!files.is_empty()).then(|| files.iter().map(|f| format!("{} {}\n", f.display(), mistria::stamp(f))).collect())
}

fn dir() -> PathBuf {
    records::data_dir().join("redmod")
}

/// How things were after the last run.
fn seen(g: &Game) -> PathBuf {
    dir().join(g.steam.appid.to_string())
}

/// An update of the game changes the scripts that the mods change too.
fn now(g: &Game, mods: &str) -> String {
    format!("{} {}\n{mods}", g.steam.build().unwrap_or_default(), mistria::stamp(&g.dir().join(PROGRAM)))
}

/// There are mods that REDmod didn't prepare yet.
pub fn waiting(g: &Game) -> bool {
    applies(g) && g.dir().join(PROGRAM).is_file() && mods(g).is_some_and(|m| !fs::read_to_string(seen(g)).is_ok_and(|t| t == now(g, &m)))
}

/// The launch option without which the game leaves these mods out.
pub fn missing_option(g: &Game) -> Option<(&'static str, String)> {
    if !applies(g) || g.steam.other.is_some() || !g.dir().join(PROGRAM).is_file() || mods(g).is_none() {
        return None;
    }
    let set = crate::steam::launch_options(g.steam.appid).iter().any(|o| o.contains(FLAG));
    (!set).then(|| ("REDmod", format!("%command% {FLAG}")))
}

/// The program only sees the folder of the game when the quotes come after the "=", which is not how Wine writes them.
fn script(g: &Game) -> String {
    let game = tools::windows_path(g.dir()).trim_end_matches('\\').replace('%', "%%");
    let program = PROGRAM.replace('/', "\\");
    format!("@echo off\r\nchcp 65001 >nul\r\n\"{game}\\{program}\" deploy -force -root=\"{game}\"\r\nexit /b %ERRORLEVEL%\r\n")
}

fn deploy(g: &Game) -> Result<()> {
    if proton::running(&g.steam) {
        bail!("{}", tr!("close {} first", "feche {} antes", g.steam.name));
    }
    fs::create_dir_all(dir())?;
    let bat = dir().join("deploy.bat");
    fs::write(&bat, script(g))?;
    let since = std::time::SystemTime::now() - Duration::from_millis(100);
    let mut child = tools::windows(g, &bat)?.current_dir(g.dir()).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn()?;
    let start = Instant::now();
    let done = loop {
        if let Some(s) = child.try_wait()? {
            break s.success();
        }
        if start.elapsed() > Duration::from_secs(600) {
            let _ = child.kill();
            let _ = child.wait();
            break false;
        }
        std::thread::sleep(Duration::from_millis(100));
    };
    // It also says that all went well when it found no mod.
    let made = fs::metadata(g.dir().join(MADE).join("mods.json")).and_then(|m| m.modified()).is_ok_and(|t| t >= since);
    if !done || !made {
        let log = fs::read(g.dir().join("tools/redmod/bin/REDmodLog.txt")).unwrap_or_default();
        let log = String::from_utf8_lossy(&log).to_string();
        bail!("REDmod: {}", log.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("?").trim());
    }
    Ok(())
}

/// Prepares the mods, when something changed since the last time. It can take some minutes.
pub fn before_play(g: &Game) -> Result<()> {
    if !waiting(g) {
        return Ok(());
    }
    let _lock = records::lock(g.steam.appid)?;
    deploy(g)?;
    if let Some(m) = mods(g) {
        fs::write(seen(g), now(g, &m))?;
    }
    Ok(())
}

/// Without mods, what REDmod made of them goes away. The caller holds the game's lock.
pub fn undo(g: &Game) -> Result<()> {
    if !applies(g) || !seen(g).is_file() || mods(g).is_some() {
        return Ok(());
    }
    let at = g.dir().join(MADE);
    if deploy::exists(&at) {
        let mut tx = deploy::Deploy::new(g.dir());
        tx.set_aside(&at)?;
        tx.commit();
    }
    fs::remove_file(seen(g))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_its_own_mods_are_found() {
        let root = std::env::temp_dir().join(format!("linmods-redmod-{}", std::process::id()));
        let put = |p: &str, t: &str| {
            fs::create_dir_all(root.join(p).parent().unwrap()).unwrap();
            fs::write(root.join(p), t).unwrap();
        };
        put("Horn/info.json", r#"{"name":"Loud Horn","version":"1.0"}"#);
        put("Horn/archives/a.archive", "");
        put("Quiet/info.json", r#"{"name":"Quiet","customSounds":[{"name":"a","type":"mod_skip"}]}"#);
        put("Other/info.json", r#"{"name":"Not one"}"#);
        put("mods/There/info.json", r#"{"name":"There"}"#);
        put("mods/There/tweaks/a.tweak", "");
        let mut files = Vec::new();
        crate::install::walk(&root, &mut files);
        files.sort();
        let steam = crate::steam::SteamGame { appid: 1091500, name: "Cyberpunk 2077".into(), dir: root.clone(), other: None };
        let def = crate::defs::find(&steam).unwrap();
        let found = |r: &Path| find(def, r, &files, "stem").into_iter().map(|(_, n)| n).collect::<Vec<_>>();
        assert_eq!(found(&root), ["Horn", "Quiet"]);
        // The archive is the mod: it goes by its own name.
        assert_eq!(find(def, &root.join("Horn"), &files[..2], "stem")[0].1, "Loud Horn");
        fs::remove_dir_all(root).unwrap();
    }
}
