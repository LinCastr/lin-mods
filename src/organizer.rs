//! Mod Organizer 2: copies the mods of one of its profiles to a new profile here. Its folder has `ModOrganizer.ini`,
//! a folder for each mod in `mods`, with a `meta.ini`, and `profiles/<name>/modlist.txt` with the ones that are on.
//! Nothing is written there.

use crate::games::Game;
use crate::install;
use crate::records::{self, NexusSource, Record};
use crate::{labels, mods, plugins, profiles, sets, wabbajack};
use anyhow::{Context, Result, bail};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

const SETTINGS: &str = "ModOrganizer.ini";
/// What was written by the programs and by the game, and belongs to no mod.
const OVERWRITE: &str = "Overwrite";

#[derive(Debug, Clone)]
pub struct Setup {
    pub name: String,
    game: String,
    /// The one of the profile.
    dir: PathBuf,
    /// The ones that are on, the one that the others win over first, with the group each is in.
    mods: Vec<(String, PathBuf, Option<String>)>,
    /// How many are off.
    off: usize,
    size: u64,
}

/// The value of a key in an .ini written by Qt, whatever its section.
fn value(text: &str, key: &str) -> Option<String> {
    let v = text.lines().find_map(|l| l.split_once('=').filter(|(k, _)| k.trim().eq_ignore_ascii_case(key)))?.1.trim();
    let v = v.strip_prefix("@ByteArray(").and_then(|v| v.strip_suffix(')')).unwrap_or(v);
    Some(v.trim_matches('"').replace("\\\\", "\\")).filter(|v| !v.is_empty())
}

/// The folder of Mod Organizer that this is, or that this profile is of.
fn base(p: &Path) -> Option<&Path> {
    p.ancestors().take(3).find(|a| a.join(SETTINGS).is_file())
}

pub fn is(p: &Path) -> bool {
    p.is_dir() && base(p).is_some()
}

/// A folder in the settings: Wine's drive Z: is the whole disk.
fn folder(base: &Path, ini: &str, key: &str, usual: &str) -> Result<PathBuf> {
    let real = |t: String| -> Result<PathBuf> {
        let t = t.replace('\\', "/");
        match t.strip_prefix("Z:").or(t.strip_prefix("z:")).unwrap_or(&t) {
            p if p.starts_with('/') => Ok(p.into()),
            _ => bail!("{}", tr!("Mod Organizer keeps its files in {t}, which the app can't find from here", "o Mod Organizer guarda os arquivos em {t}, que o app não consegue achar daqui")),
        }
    };
    let root = value(ini, "base_directory").map(real).transpose()?.unwrap_or(base.into());
    match value(ini, key) {
        Some(t) => match t.strip_prefix("%BASE_DIR%") {
            Some(rest) => Ok(root.join(rest.trim_start_matches(['/', '\\']))),
            None => real(t),
        },
        None => Ok(root.join(usual)),
    }
}

pub fn read(p: &Path) -> Result<Setup> {
    let base = base(p).with_context(|| tr!("there is no {SETTINGS} in this folder", "não há um {SETTINGS} nesta pasta"))?;
    let ini = String::from_utf8_lossy(&fs::read(base.join(SETTINGS))?).to_string();
    let mods_dir = folder(base, &ini, "mod_directory", "mods")?;
    let dir = match p.join("modlist.txt").is_file() {
        true => p.to_path_buf(),
        false => folder(base, &ini, "profiles_directory", "profiles")?.join(value(&ini, "selected_profile").unwrap_or("Default".into())),
    };
    let list = fs::read(dir.join("modlist.txt")).with_context(|| dir.join("modlist.txt").display().to_string())?;
    let (mut mods, mut off, mut group) = (Vec::new(), 0, None);
    // The last line is the one that the others win over. A separator is the title of what comes after it.
    for l in String::from_utf8_lossy(&list).lines().rev() {
        let Some((on, name)) = l.trim_end().split_at_checked(1).filter(|(m, n)| ["+", "-"].contains(m) && install::is_plain_name(n)) else { continue };
        match name.strip_suffix("_separator") {
            Some(title) => group = Some(title.to_string()),
            None if on == "+" => mods.push((name.to_string(), mods_dir.join(name), group.clone())),
            None => off += 1,
        }
    }
    let over = folder(base, &ini, "overwrite_directory", "overwrite")?;
    if !files_of(&over).is_empty() {
        mods.push((OVERWRITE.into(), over, None));
    }
    if mods.is_empty() {
        bail!("{}", tr!("no mod is on in this profile", "nenhum mod está ligado neste perfil"));
    }
    let size = mods.iter().flat_map(|(_, d, _)| files_of(d)).filter_map(|f| Some(f.metadata().ok()?.len())).sum();
    let name = dir.file_name().unwrap_or_default().to_string_lossy().to_string();
    Ok(Setup { name: format!("{name} (MO2)"), game: value(&ini, "gameName").unwrap_or_default(), dir, mods, off, size })
}

/// The files of a mod that the game sees.
fn files_of(dir: &Path) -> Vec<PathBuf> {
    let mut all = Vec::new();
    install::walk(dir, &mut all);
    all.retain(|f| {
        let rel = f.strip_prefix(dir).unwrap_or(f);
        let hidden = rel.iter().any(|c| c.to_string_lossy().to_lowercase().ends_with(".mohidden"));
        !hidden && !rel.as_os_str().eq_ignore_ascii_case("meta.ini")
    });
    all.sort();
    all
}

impl Setup {
    pub fn describe(&self) -> String {
        let mut t = tr!("{} mods that are on, {}. They are copied to a new profile, and nothing changes in Mod Organizer's folder.", "{} mods ligados, {}. Eles são copiados para um perfil novo, e nada muda na pasta do Mod Organizer.", self.mods.len(), wabbajack::size_text(self.size));
        if self.off > 0 {
            t += &tr!(" The {} that are off stay out.", " Os {} desligados ficam de fora.", self.off);
        }
        if self.dir.join("saves").is_dir() {
            t += "\n\n";
            t += &tr!("The saves of this profile aren't copied. They are in {}", "Os saves deste perfil não são copiados. Eles estão em {}", self.dir.join("saves").display());
        }
        t
    }
}

pub fn check(g: &Game, s: &Setup) -> Result<()> {
    let name = s.game.replace(' ', "").to_lowercase();
    // "New Vegas" and "FalloutNV" are the same game.
    let domain = wabbajack::domain_of(&name);
    // The name of one can be the start of another's: "Skyrim" isn't "Skyrim Special Edition".
    let same = g.matches_nexus(&domain) || !crate::defs::is_domain(&domain) && crate::browse::normalize(&g.steam.name).contains(&crate::browse::normalize(&s.game));
    if g.loader != crate::games::Loader::Files || !same {
        bail!("{}", tr!("this folder of Mod Organizer is for another game ({})", "esta pasta do Mod Organizer é de outro jogo ({})", s.game));
    }
    if install::free_space(g.dir()).is_some_and(|free| free < s.size) {
        bail!("{}", tr!("there is no room for a copy of these mods ({}) in the disk of the game", "não há espaço para uma cópia destes mods ({}) no disco do jogo", wabbajack::size_text(s.size)));
    }
    Ok(())
}

/// Where each file goes in the game folder: `Root` is the game folder, for those who use Root Builder.
fn places(g: &Game, dir: &Path) -> Vec<(PathBuf, PathBuf)> {
    let roots = g.def.map(|d| d.roots.as_slice()).unwrap_or_default();
    let bethesda = plugins::kind(g).is_some();
    let place = |f: PathBuf| {
        let rel = f.strip_prefix(dir).ok()?.to_path_buf();
        let first = rel.iter().next()?.to_os_string();
        let to = match rel.strip_prefix(&first).ok().filter(|r| !r.as_os_str().is_empty()) {
            Some(rest) if first.eq_ignore_ascii_case("root") => rest.to_path_buf(),
            Some(_) if !bethesda && roots.iter().any(|r| first.eq_ignore_ascii_case(r)) => rel,
            _ => Path::new(g.mods_rel()).join(rel),
        };
        Some((f, to))
    };
    files_of(dir).into_iter().filter_map(place).collect()
}

fn source(g: &Game, dir: &Path) -> Option<NexusSource> {
    let ini = String::from_utf8_lossy(&fs::read(dir.join("meta.ini")).ok()?).to_string();
    let number = |k: &str| value(&ini, k)?.parse::<u64>().ok().filter(|n| *n > 0);
    if value(&ini, "repository").is_some_and(|r| !r.eq_ignore_ascii_case("nexus")) {
        return None;
    }
    let domain = match value(&ini, "gameName") {
        Some(n) if !g.matches_nexus(&wabbajack::domain_of(&n)) => match n.to_lowercase().as_str() {
            "skyrimse" => "skyrimspecialedition".into(),
            "falloutnv" => "newvegas".into(),
            "skyrim" | "oblivion" | "morrowind" | "fallout3" | "fallout4" => n.to_lowercase(),
            _ => g.nexus_domain(),
        },
        _ => g.nexus_domain(),
    };
    Some(NexusSource { domain, mod_id: number("modid")?, file_id: number("1\\fileid").unwrap_or(0), version: value(&ini, "version") })
}

/// Copies them to a new profile. Returns what the user should know.
pub fn import(g: &Game, s: &Setup, step: &dyn Fn(String)) -> Result<Vec<String>> {
    check(g, s)?;
    let mut notes = Vec::new();
    profiles::create(g, &profiles::free_name(g, &s.name), true)?;
    for (n, (name, dir, group)) in s.mods.iter().enumerate() {
        step(tr!("Copying {name} ({}/{})…", "Copiando {name} ({}/{})…", n + 1, s.mods.len()));
        let files = places(g, dir);
        if files.is_empty() {
            if !dir.is_dir() {
                notes.push(tr!("{name}: its folder isn't there", "{name}: a pasta dele não está lá"));
            }
            continue;
        }
        let rec = Record { name: name.clone(), archive: SETTINGS.into(), nexus: source(g, dir), installed_at: records::now(), ..Default::default() };
        let rec = install::install_ready(g, rec, files).with_context(|| name.clone())?;
        if let Some(t) = group {
            let _ = labels::set_group(g, &[mods::id_of(&rec)], Some(t));
        }
    }
    let text = |name: &str| fs::read(s.dir.join(name)).ok().map(|b| String::from_utf8_lossy(&b).to_string());
    let mut note = |r: Result<()>| {
        if let Err(e) = r {
            notes.push(format!("{e:#}"));
        }
    };
    if plugins::kind(g).is_some() {
        note(wabbajack::set_plugins(g, &text("plugins.txt").unwrap_or_default(), &text("loadorder.txt").unwrap_or_default()));
    }
    // Only with this on are the settings the profile's own.
    if text("settings.ini").and_then(|t| value(&t, "LocalSettings")).is_some_and(|v| v == "true") {
        let inis = fs::read_dir(&s.dir)?.flatten().map(|e| e.file_name().to_string_lossy().to_string());
        let own: BTreeMap<String, String> = inis.filter(|n| n.to_lowercase().ends_with(".ini") && !["settings.ini", "initweaks.ini"].contains(&n.to_lowercase().as_str())).filter_map(|n| Some((n.clone(), text(&n)?))).collect();
        note(sets::replace(g, &own));
    }
    note(crate::bethesda::prepare(g));
    Ok(notes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_settings_of_qt() {
        let ini = "[General]\ngameName=Skyrim Special Edition\nselected_profile=@ByteArray(My list)\n[Settings]\nbase_directory=Z:/data/MO2\nmod_directory=%BASE_DIR%/my mods\noverwrite_directory=D:\\\\over\n";
        assert_eq!(value(ini, "selected_profile").as_deref(), Some("My list"));
        let at = |k: &str| folder(Path::new("/x"), ini, k, "usual");
        assert_eq!(at("mod_directory").unwrap(), Path::new("/data/MO2/my mods"));
        assert_eq!(at("profiles_directory").unwrap(), Path::new("/data/MO2/usual"));
        assert!(at("overwrite_directory").is_err());
    }
}
