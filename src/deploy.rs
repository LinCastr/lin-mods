//! Writing to a game folder so that it can be undone. Every install goes through `Deploy`:
//! it logs each change and, unless `commit` is called, puts everything back when dropped. With the game's lock held,
//! the log is also on disk (`~/.local/share/linmods/undo/`), for the next start when the app is killed halfway.

use anyhow::{Context, Result};
use std::collections::HashMap;
use std::fs;
use std::io::{ErrorKind, Write};
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

/// Disabled mods, out of the loader's sight.
pub const DISABLED: &str = ".linmods-disabled";
/// Copies of files that a newer mod replaced: `<n>/<path in the game>`.
pub const KEPT: &str = ".linmods-replaced";
/// Link to a folder of the Windows user, for games that read mods from there.
pub const USER: &str = ".linmods-user";

/// Is there anything at this path (a broken symlink counts)?
pub fn exists(p: &Path) -> bool {
    fs::symlink_metadata(p).is_ok()
}

/// The name of the folder beside this link that only differs from its own in letter case (see `aliases`).
pub fn case_link(p: &Path) -> Option<std::ffi::OsString> {
    let to = fs::read_link(p).ok()?;
    let (name, of) = (p.file_name()?, to.file_name()?);
    (to.components().count() == 1 && name != of && name.to_string_lossy().to_lowercase() == of.to_string_lossy().to_lowercase()).then(|| of.to_owned())
}

/// Spells paths the way the game folder already does. Windows ignores letter case and Linux
/// doesn't: without this, `bepinex/Plugins` becomes a second folder beside `BepInEx/plugins`.
pub struct Names {
    base: PathBuf,
    /// Lower-case path → how it is spelled, for paths this archive will create.
    seen: HashMap<String, PathBuf>,
}

impl Names {
    pub fn new(base: &Path) -> Self {
        Names { base: base.to_path_buf(), seen: HashMap::new() }
    }

    pub fn fit(&mut self, rel: &Path) -> PathBuf {
        let mut out = PathBuf::new();
        let mut key = String::new();
        for c in rel.components() {
            let name = c.as_os_str();
            let lower = name.to_string_lossy().to_lowercase();
            key = format!("{key}/{lower}");
            if let Some(known) = self.seen.get(&key) {
                out = known.clone();
                continue;
            }
            let dir = self.base.join(&out);
            let found = if let Some(real) = case_link(&dir.join(name)) {
                Some(real)
            } else if exists(&dir.join(name)) {
                None
            } else {
                let same = |n: &std::ffi::OsString| n.to_string_lossy().to_lowercase() == lower && case_link(&dir.join(n)).is_none();
                fs::read_dir(&dir).ok().and_then(|rd| rd.flatten().map(|e| e.file_name()).find(same))
            };
            out.push(found.as_deref().unwrap_or(name));
            self.seen.insert(key.clone(), out.clone());
        }
        out
    }
}

enum Undo {
    /// Something this install created: a file, or a folder (removed only if empty).
    Remove(PathBuf),
    Back { from: PathBuf, to: PathBuf },
}

impl Undo {
    fn run(&self) -> std::io::Result<()> {
        match self {
            Undo::Remove(p) if p.is_dir() && !p.is_symlink() => fs::remove_dir(p),
            Undo::Remove(p) => fs::remove_file(p),
            // Logged, but it didn't get to move.
            Undo::Back { from, .. } if !exists(from) => Ok(()),
            // A copy to another drive that stopped halfway: what is still there is the good one.
            Undo::Back { from, to } if exists(to) && from.symlink_metadata()?.dev() != to.symlink_metadata()?.dev() => {
                if from.is_dir() && !from.is_symlink() { Err(ErrorKind::AlreadyExists.into()) } else { fs::remove_file(from) }
            }
            Undo::Back { from, to } => rename(from, to),
        }
    }

    fn tell(&self, e: &std::io::Error) {
        let (Undo::Remove(p) | Undo::Back { from: p, .. }) = self;
        if e.kind() != ErrorKind::NotFound {
            crate::log::line(&format!("undoing an install, {}: {e}", p.display()));
        }
    }
}

/// The log on disk: parts that end in a zero byte. First what the game's record was, the game's folder and `aside`; then
/// the changes, each one written before it is made.
struct Journal {
    at: PathBuf,
    file: fs::File,
    len: u64,
}

impl Journal {
    fn add(&mut self, parts: &[&[u8]]) -> std::io::Result<()> {
        let line: Vec<u8> = parts.iter().flat_map(|p| p.iter().copied().chain([0])).collect();
        self.file.write_all(&line)?;
        self.len += line.len() as u64;
        Ok(())
    }
}

fn journals() -> PathBuf {
    crate::records::data_dir().join("undo")
}

/// The changes to a game that were left halfway: number of the log, and the log.
fn left(appid: u32) -> Vec<(u32, PathBuf)> {
    let number = |p: &Path| p.file_name()?.to_str()?.strip_prefix(&format!("{appid}-"))?.parse().ok();
    let mut all: Vec<(u32, PathBuf)> = fs::read_dir(journals()).into_iter().flatten().flatten().filter_map(|e| Some((number(&e.path())?, e.path()))).collect();
    all.sort();
    all
}

/// The games with changes that were left halfway, or that are being made now.
pub fn unfinished() -> std::collections::BTreeSet<u32> {
    fs::read_dir(journals()).into_iter().flatten().flatten().filter_map(|e| e.file_name().to_str()?.split_once('-')?.0.parse().ok()).collect()
}

/// Undoes what the app was doing to a game when it was killed. The caller has just got the game's lock: whoever was
/// writing the log is gone. Says whether anything was undone.
pub fn recover(appid: u32) -> bool {
    let mut any = false;
    for (_, p) in left(appid).into_iter().rev() {
        any |= recover_one(appid, &p).unwrap_or_else(|e| {
            crate::log::line(&format!("undoing {}: {e:#}", p.display()));
            false
        });
    }
    any
}

fn recover_one(appid: u32, at: &Path) -> Result<bool> {
    let bytes = fs::read(at)?;
    // What comes after the last zero wasn't all written, and that change wasn't made.
    let end = bytes.iter().rposition(|b| *b == 0).map_or(0, |i| i + 1);
    let mut pos = 0;
    let mut parts = bytes[..end].split_inclusive(|b| *b == 0).map(|p| {
        let start = pos;
        pos += p.len();
        (start as u64, &p[..p.len() - 1])
    });
    let path = |b: &[u8]| Some(PathBuf::from(std::ffi::OsString::from_vec(b.to_vec()))).filter(|p| p.is_absolute());
    let head = (parts.next(), parts.next().and_then(|p| path(p.1)), parts.next().and_then(|p| path(p.1)));
    let (Some((_, was)), Some(base), Some(aside)) = head else {
        // Killed before the first change.
        fs::remove_file(at)?;
        return Ok(false);
    };
    if !base.is_dir() {
        // On a drive that isn't there now.
        return Ok(false);
    }
    let mut steps = Vec::new();
    while let Some((start, kind)) = parts.next() {
        let step = match kind {
            b"R" => parts.next().and_then(|p| path(p.1)).map(Undo::Remove),
            b"B" => parts.next().and_then(|p| path(p.1)).zip(parts.next().and_then(|p| path(p.1))).map(|(from, to)| Undo::Back { from, to }),
            _ => None,
        };
        let Some(step) = step else { break };
        steps.push((step, start));
    }
    let undo = crate::records::stamp(appid).as_bytes() == was;
    if undo {
        let file = fs::File::options().write(true).open(at)?;
        for (u, start) in steps.iter().rev() {
            u.run().unwrap_or_else(|e| u.tell(&e));
            die();
            // Killed again, it goes on from here: undoing twice would take away what came back.
            file.set_len(*start)?;
        }
    }
    // When the record was already the new one, only this was left to do.
    fs::remove_file(at)?;
    if !undo && aside.starts_with(base.join(KEPT)) {
        let _ = fs::remove_dir_all(&aside);
        let _ = fs::remove_dir(base.join(KEPT));
    }
    crate::log::line(&format!("{appid}: the app was closed in the middle of a change, {}", if undo { "which was undone" } else { "which was finished" }));
    Ok(undo && !steps.is_empty())
}

/// For the tests: debug builds stop here the `LINMODS_DIE_AT`-th time, as if they had been killed.
fn die() {
    #[cfg(debug_assertions)]
    {
        static LEFT: std::sync::OnceLock<Option<AtomicU32>> = std::sync::OnceLock::new();
        let left = LEFT.get_or_init(|| std::env::var("LINMODS_DIE_AT").ok()?.parse().ok().map(AtomicU32::new));
        if left.as_ref().is_some_and(|l| l.fetch_sub(1, Ordering::Relaxed) == 1) {
            std::process::exit(9);
        }
    }
}

pub struct Deploy {
    base: PathBuf,
    /// Where replaced files wait until the install is committed. Inside the game folder, so
    /// moving them there is a rename.
    aside: PathBuf,
    /// Each change, and how long the log on disk was before it.
    log: Vec<(Undo, u64)>,
    /// The game whose lock is held, and what its record is at the start.
    of: Option<(u32, String)>,
    journal: Option<Journal>,
    count: u32,
    done: bool,
}

impl Deploy {
    pub fn new(game_dir: &Path) -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let aside = game_dir.join(KEPT).join(format!("undo-{}-{n}", std::process::id()));
        let of = crate::records::held().map(|id| (id, crate::records::stamp(id)));
        Deploy { base: game_dir.to_path_buf(), aside, log: Vec::new(), of, journal: None, count: 0, done: false }
    }

    /// Logs a change that is about to be made.
    fn note(&mut self, u: Undo) -> Result<()> {
        die();
        if let (None, Some((appid, was))) = (&self.journal, &self.of) {
            fs::create_dir_all(journals())?;
            let n = left(*appid).last().map_or(0, |(n, _)| n + 1);
            let at = journals().join(format!("{appid}-{n}"));
            let file = fs::File::create_new(&at).with_context(|| tr!("creating {}", "criando {}", at.display()))?;
            let j = self.journal.insert(Journal { at, file, len: 0 });
            j.add(&[was.as_bytes(), std::path::absolute(&self.base)?.as_os_str().as_bytes(), std::path::absolute(&self.aside)?.as_os_str().as_bytes()])?;
        }
        let mut len = 0;
        if let Some(j) = &mut self.journal {
            len = j.len;
            let full = |p: &Path| std::path::absolute(p).map(|p| p.into_os_string().into_vec());
            match &u {
                Undo::Remove(p) => j.add(&[b"R", &full(p)?])?,
                Undo::Back { from, to } => j.add(&[b"B", &full(from)?, &full(to)?])?,
            }
        }
        self.log.push((u, len));
        die();
        Ok(())
    }

    pub fn mkdirs(&mut self, dir: &Path) -> Result<()> {
        let missing: Vec<&Path> = dir.ancestors().take_while(|d| !d.is_dir()).collect();
        for d in missing.into_iter().rev() {
            // A file in the way makes this fail, and it isn't ours to remove.
            if !exists(d) {
                self.note(Undo::Remove(d.to_path_buf()))?;
            }
            fs::create_dir(d).with_context(|| tr!("creating {}", "criando {}", d.display()))?;
        }
        Ok(())
    }

    fn mkparent(&mut self, p: &Path) -> Result<()> {
        p.parent().map_or(Ok(()), |d| self.mkdirs(d))
    }

    /// Moves a file or folder. Whatever is at `to` is set aside first.
    pub fn move_to(&mut self, from: &Path, to: &Path) -> Result<()> {
        if exists(to) {
            self.set_aside(to)?;
        }
        self.mkparent(to)?;
        self.note(Undo::Back { from: to.to_path_buf(), to: from.to_path_buf() })?;
        rename(from, to).with_context(|| tr!("moving {} to {}", "movendo {} para {}", from.display(), to.display()))
    }

    /// Takes a file or folder out of the way until the end of the install. Returns where it is.
    pub fn set_aside(&mut self, p: &Path) -> Result<PathBuf> {
        self.count += 1;
        let to = self.aside.join(self.count.to_string());
        self.move_to(p, &to)?;
        Ok(to)
    }

    /// Copies a file, replacing what is there.
    pub fn copy(&mut self, src: &Path, dst: &Path) -> Result<()> {
        if exists(dst) {
            self.set_aside(dst)?;
        }
        self.mkparent(dst)?;
        self.note(Undo::Remove(dst.to_path_buf()))?;
        fs::copy(src, dst).with_context(|| tr!("copying to {}", "copiando para {}", dst.display()))?;
        Ok(())
    }

    /// Copies a file or folder, skipping symlinks and special files (see `install::walk`).
    pub fn copy_tree(&mut self, src: &Path, dst: &Path) -> Result<()> {
        let t = fs::symlink_metadata(src)?.file_type();
        if t.is_dir() {
            self.mkdirs(dst)?;
            for e in fs::read_dir(src)? {
                let e = e?;
                self.copy_tree(&e.path(), &dst.join(e.file_name()))?;
            }
        } else if t.is_file() {
            self.copy(src, dst)?;
        }
        Ok(())
    }

    /// Makes `at` a link to a folder.
    pub fn link(&mut self, to: &Path, at: &Path) -> Result<()> {
        if exists(at) {
            self.set_aside(at)?;
        }
        self.note(Undo::Remove(at.to_path_buf()))?;
        std::os::unix::fs::symlink(to, at).with_context(|| tr!("creating {}", "criando {}", at.display()))
    }

    /// Keeps the changes, and deletes the replaced files and the folders of the app's own that they left empty.
    pub fn commit(mut self) {
        die();
        self.done = true;
        // Before the replaced files: without them it can't be undone.
        if let Some(j) = self.journal.take() {
            let _ = fs::remove_file(&j.at);
        }
        die();
        let ours = [self.base.join(KEPT), self.base.join(DISABLED)];
        for (u, _) in &self.log {
            let Undo::Back { to, .. } = u else { continue };
            for d in to.ancestors().skip(1).take_while(|d| ours.iter().any(|o| d.starts_with(o)) && !d.starts_with(&self.aside)) {
                if fs::remove_dir(d).is_err() {
                    break;
                }
            }
        }
        let _ = fs::remove_dir_all(&self.aside);
        if let Some(kept) = self.aside.parent() {
            let _ = fs::remove_dir(kept);
        }
    }
}

impl Drop for Deploy {
    fn drop(&mut self) {
        if self.done {
            return;
        }
        for (u, len) in self.log.drain(..).rev() {
            u.run().unwrap_or_else(|e| u.tell(&e));
            die();
            if let Some(j) = &self.journal {
                let _ = j.file.set_len(len);
            }
        }
        if let Some(j) = &self.journal {
            let _ = fs::remove_file(&j.at);
        }
    }
}

/// Rename that also works when a folder inside the game is a link to another drive.
pub fn rename(from: &Path, to: &Path) -> std::io::Result<()> {
    match fs::rename(from, to) {
        Err(e) if e.kind() == ErrorKind::CrossesDevices => {
            copy_all(from, to)?;
            if from.is_dir() { fs::remove_dir_all(from) } else { fs::remove_file(from) }
        }
        r => r,
    }
}

fn copy_all(from: &Path, to: &Path) -> std::io::Result<()> {
    let t = fs::symlink_metadata(from)?.file_type();
    if t.is_symlink() {
        std::os::unix::fs::symlink(fs::read_link(from)?, to)
    } else if t.is_dir() {
        fs::create_dir_all(to)?;
        for e in fs::read_dir(from)? {
            let e = e?;
            copy_all(&e.path(), &to.join(e.file_name()))?;
        }
        Ok(())
    } else {
        fs::copy(from, to)?;
        // Saves are listed by date.
        if let (Ok(time), Ok(f)) = (fs::metadata(from).and_then(|m| m.modified()), fs::File::options().write(true).open(to)) {
            let _ = f.set_modified(time);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base(name: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("linmods-deploy-{name}-{}", std::process::id()));
        fs::create_dir_all(&p).unwrap();
        p
    }

    /// Every path under `dir`, with file contents.
    fn tree(dir: &Path) -> Vec<(PathBuf, Option<String>)> {
        let mut out = Vec::new();
        for e in fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                out.push((p.clone(), None));
                out.extend(tree(&p));
            } else {
                out.push((p.clone(), fs::read_to_string(&p).ok()));
            }
        }
        out.sort();
        out
    }

    #[test]
    fn names_follow_the_disk() {
        let b = base("names");
        fs::create_dir_all(b.join("BepInEx/plugins")).unwrap();
        fs::write(b.join("BepInEx/plugins/Cool.dll"), "").unwrap();
        let mut n = Names::new(&b);
        assert_eq!(n.fit(Path::new("bepinex/PLUGINS/cool.DLL")), Path::new("BepInEx/plugins/Cool.dll"));
        // Not on disk yet: the first spelling wins.
        assert_eq!(n.fit(Path::new("BepInEx/plugins/New/a")), Path::new("BepInEx/plugins/New/a"));
        assert_eq!(n.fit(Path::new("BepInEx/plugins/new/b")), Path::new("BepInEx/plugins/New/b"));
        fs::remove_dir_all(b).unwrap();
    }

    #[test]
    fn rollback_restores_everything() {
        let b = base("undo");
        let (game, src) = (b.join("game"), b.join("src"));
        fs::create_dir_all(game.join("Mods/Old")).unwrap();
        fs::create_dir_all(&src).unwrap();
        fs::write(game.join("Mods/Old/x"), "old").unwrap();
        fs::write(game.join("a.dll"), "1").unwrap();
        fs::write(src.join("f"), "new").unwrap();
        let before = tree(&game);
        {
            let mut d = Deploy::new(&game);
            d.copy(&src.join("f"), &game.join("a.dll")).unwrap();
            d.copy(&src.join("f"), &game.join("a.dll")).unwrap();
            d.copy(&src.join("f"), &game.join("deep/er/file")).unwrap();
            d.set_aside(&game.join("Mods/Old")).unwrap();
            d.copy_tree(&src, &game.join("Mods/Old")).unwrap();
            assert_ne!(tree(&game), before);
        }
        assert_eq!(tree(&game), before);
        fs::remove_dir_all(b).unwrap();
    }

    #[test]
    fn commit_keeps_the_new_files() {
        let b = base("commit");
        fs::write(b.join("a"), "1").unwrap();
        fs::write(b.join("src"), "2").unwrap();
        let mut d = Deploy::new(&b);
        d.copy(&b.join("src"), &b.join("a")).unwrap();
        d.commit();
        assert_eq!(fs::read_to_string(b.join("a")).unwrap(), "2");
        assert!(!b.join(KEPT).exists());
        fs::remove_dir_all(b).unwrap();
    }
}
