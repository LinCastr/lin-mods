//! Skyrim and the games like it ask for the same folder as "data", "Data\\MESHES" and "Data\\meshes". When none is spelled
//! as on the disk, Wine reads the whole folder to find it, each time: with 2000 files in Data that took 385 µs instead of 6.
//! Links with the other spellings, beside the folders that mods use, answer at once.

use crate::deploy::{Deploy, case_link, exists};
use crate::games::Game;
use crate::records;
use anyhow::Result;
use std::fs;
use std::path::{Path, PathBuf};

const DATA: &str = "Data";

/// The folders of a folder, and its links that this made.
fn inside(dir: &Path) -> (Vec<PathBuf>, Vec<PathBuf>) {
    let all: Vec<_> = fs::read_dir(dir).into_iter().flatten().flatten().collect();
    let dirs = all.iter().filter(|e| e.file_type().is_ok_and(|t| t.is_dir())).map(|e| e.path()).collect();
    let links = all.iter().map(|e| e.path()).filter(|p| case_link(p).is_some()).collect();
    (dirs, links)
}

/// Makes the links that are missing, or takes them away when no mod has files in the folders of Data. The caller holds the
/// game's lock.
pub fn sync(g: &Game) -> Result<()> {
    let in_folder = |f: &String| f.split_once('/').is_some_and(|(top, rest)| top.eq_ignore_ascii_case(DATA) && rest.contains('/'));
    let wanted = g.steam.uses_proton() && records::load(g.steam.appid).mods.iter().any(|r| r.off.is_none() && r.files.iter().any(in_folder));
    let data = g.dir().join(DATA);
    let (dirs, mut links) = inside(&data);
    links.extend(inside(g.dir()).1);
    let mut tx = Deploy::new(g.dir());
    for l in links.iter().filter(|l| !wanted || !l.is_dir()) {
        tx.set_aside(l)?;
    }
    if wanted {
        for dir in dirs.iter().chain(Some(&data).filter(|d| d.is_dir())) {
            let Some(name) = dir.file_name().and_then(|n| n.to_str()) else { continue };
            for other in [name.to_lowercase(), name.to_uppercase()] {
                let at = dir.with_file_name(&other);
                // Also where the disk itself ignores letter case.
                if !exists(&at) {
                    tx.link(Path::new(name), &at)?;
                }
            }
        }
    }
    tx.commit();
    Ok(())
}
