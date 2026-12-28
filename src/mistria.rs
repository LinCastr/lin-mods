//! Fields of Mistria: a program of its community (Mods of Mistria Installer, which has a version for Linux) puts the mods
//! of `mods/` in the game's archive. The app gets it and runs it when "Play" finds the mods, or the game, changed.

use crate::games::{Game, Loader};
use crate::{fetch, records};
use anyhow::{Context, Result, bail};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant, UNIX_EPOCH};

const REPO: &str = "Garethp/Mods-of-Mistria-Installer";
const FILE: &str = "ModsOfMistriaInstaller-cli-linux";
const NAME: &str = "Mods of Mistria Installer";
/// What it changes; it keeps the game's own beside it.
const ARCHIVE: &str = "assets.zip";
/// Every mod has one.
const MARK: &str = "manifest.toml";

fn applies(g: &Game) -> bool {
    g.loader == Loader::Files && g.def.is_some_and(|d| d.nexus.as_deref() == Some("fieldsofmistria"))
}

fn dir() -> PathBuf {
    records::data_dir().join("mistria")
}

/// How things were after the last run.
fn seen(g: &Game) -> PathBuf {
    dir().join(g.steam.appid.to_string())
}

pub fn stamp(p: &Path) -> String {
    let Ok(m) = fs::metadata(p) else { return "-".into() };
    let at = m.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).unwrap_or_default();
    format!("{} {}", m.len(), at.as_nanos())
}

/// The files of the mods that are on. `None`: there is no mod.
fn mods(g: &Game) -> Option<String> {
    let mut files = Vec::new();
    for d in fs::read_dir(g.mods_dir()).into_iter().flatten().flatten().map(|e| e.path()).filter(|d| d.join(MARK).is_file()) {
        crate::install::walk(&d, &mut files);
    }
    files.sort();
    (!files.is_empty()).then(|| files.iter().map(|f| format!("{} {}\n", f.display(), stamp(f))).collect())
}

fn now(g: &Game, mods: &str) -> String {
    format!("{}\n{mods}", stamp(&g.dir().join(ARCHIVE)))
}

/// The mods in the game's archive aren't the ones that are on.
pub fn waiting(g: &Game) -> bool {
    applies(g) && mods(g).is_some_and(|m| !fs::read_to_string(seen(g)).is_ok_and(|t| t == now(g, &m)))
}

/// Its newest version. Without a connection, the one that is here.
fn program() -> Result<PathBuf> {
    let (at, version) = (dir().join(FILE), dir().join("version"));
    let newest = || -> Result<()> {
        let a = crate::loaders::github_asset(REPO, None, |n| n == FILE)?;
        if at.is_file() && fs::read_to_string(&version).is_ok_and(|v| v == a.url) {
            return Ok(());
        }
        fs::create_dir_all(dir())?;
        let new = dir().join("new");
        let want = fetch::Expected { size: a.size, sha256: a.sha256, ..Default::default() };
        fetch::file(&a.url, &new, &want, &|| true, &mut |_, _| {}).with_context(|| tr!("couldn't download {}", "falha ao baixar {}", NAME))?;
        fs::set_permissions(&new, fs::Permissions::from_mode(0o755))?;
        fs::rename(&new, &at)?;
        fs::write(&version, &a.url)?;
        crate::log::line(&format!("{NAME}: {}", a.url));
        Ok(())
    };
    match newest() {
        Err(e) if !at.is_file() => Err(e),
        r => {
            if let Err(e) = r {
                crate::log::line(&format!("{NAME}: {e:#}"));
            }
            Ok(at)
        }
    }
}

fn run(g: &Game, program: &Path, args: &[&str]) -> Result<()> {
    if crate::proton::running(&g.steam) {
        bail!("{}", tr!("close {} first", "feche {} antes", g.steam.name));
    }
    // It waits for a key at the end without that variable.
    call(NAME, program, args, g.dir(), &[("EXIT_ON_COMPLETE", "true".into())], &dir().join("last.log")).map(|_| ())
}

/// Runs a program for Linux until its end, five minutes at most. Returns the last line that it wrote.
pub fn call(name: &str, program: &Path, args: &[&str], at: &Path, env: &[(&str, PathBuf)], log: &Path) -> Result<String> {
    let out = fs::File::create(log)?;
    let mut child = Command::new(program).args(args).current_dir(at).envs(env.iter().map(|(k, v)| (k, v))).stdin(Stdio::null()).stdout(out.try_clone()?).stderr(out).spawn()?;
    let start = Instant::now();
    let done = loop {
        if let Some(s) = child.try_wait()? {
            break s.success();
        }
        if start.elapsed() > Duration::from_secs(300) {
            let _ = child.kill();
            let _ = child.wait();
            break false;
        }
        std::thread::sleep(Duration::from_millis(100));
    };
    let text = String::from_utf8_lossy(&fs::read(log)?).to_string();
    let last = text.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or_default().to_string();
    if !done {
        bail!("{name}: {last}");
    }
    Ok(last)
}

/// Puts the mods in the game, when something changed since the last time. It can take a while.
pub fn before_play(g: &Game) -> Result<()> {
    if !waiting(g) {
        return Ok(());
    }
    let _lock = records::lock(g.steam.appid)?;
    let program = program()?;
    run(g, &program, &[])?;
    if let Some(m) = mods(g) {
        fs::write(seen(g), now(g, &m))?;
    }
    Ok(())
}

/// Without mods, the game has its own archive again. The caller holds the game's lock.
pub fn undo(g: &Game) -> Result<()> {
    if !applies(g) || !seen(g).is_file() || mods(g).is_some() {
        return Ok(());
    }
    run(g, &dir().join(FILE), &["--uninstall"])?;
    fs::remove_file(seen(g))?;
    Ok(())
}
