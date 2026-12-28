//! Profiles in the Steam library, as games that aren't of Steam: `userdata/<user>/config/shortcuts.vdf`, a binary
//! file that Steam only reads when it opens and writes over while it is open.

use crate::games::Game;
use crate::{desktop, steam};
use anyhow::{Context, Result, bail};
use std::fs;
use std::ops::Range;
use std::path::{Path, PathBuf};

/// The entries of the file, each as it is: the ones of the user go back byte by byte.
struct Entries(Vec<Vec<u8>>);

/// A field: name, type and where its value is.
type Field = (String, u8, Range<usize>);

fn text(b: &[u8], at: &mut usize) -> Option<Range<usize>> {
    let end = *at + b.get(*at..)?.iter().position(|c| *c == 0)?;
    let r = *at..end;
    *at = end + 1;
    Some(r)
}

/// The fields of an object, up to its end. The ones of the objects inside are only skipped.
fn fields(b: &[u8], at: &mut usize) -> Option<Vec<Field>> {
    let mut out = Vec::new();
    loop {
        let kind = *b.get(*at)?;
        *at += 1;
        if kind == 8 {
            return Some(out);
        }
        let name = String::from_utf8_lossy(&b[text(b, at)?]).to_string();
        let start = *at;
        let value = match kind {
            0 => {
                fields(b, at)?;
                start..*at
            }
            1 => text(b, at)?,
            2 | 3 | 4 | 6 => start..start + 4,
            7 | 10 => start..start + 8,
            _ => return None,
        };
        if kind > 1 {
            *at = value.end;
            b.get(value.clone())?;
        }
        out.push((name, kind, value));
    }
}

impl Entries {
    fn read(b: &[u8]) -> Option<Entries> {
        if b.is_empty() {
            return Some(Entries(Vec::new()));
        }
        let mut at = 0;
        let all = fields(b, &mut at)?;
        let [(name, 0, inside)] = &all[..] else { return None };
        if !name.eq_ignore_ascii_case("shortcuts") {
            return None;
        }
        let mut at = inside.start;
        let entries = fields(b, &mut at)?;
        entries.into_iter().map(|(_, kind, r)| (kind == 0).then(|| b[r].to_vec())).collect::<Option<_>>().map(Entries)
    }

    fn bytes(&self) -> Vec<u8> {
        let mut out = b"\0shortcuts\0".to_vec();
        for (i, e) in self.0.iter().enumerate() {
            out.extend(format!("\0{i}\0").as_bytes());
            out.extend(e);
        }
        out.extend([8, 8]);
        out
    }

    fn position(&self, id: u32) -> Option<usize> {
        self.0.iter().position(|e| {
            let all = fields(e, &mut 0).unwrap_or_default();
            all.iter().any(|(n, kind, r)| n.eq_ignore_ascii_case("appid") && *kind == 2 && e[r.clone()] == id.to_le_bytes())
        })
    }
}

/// The number of this entry, for Steam. The highest bit says that the game isn't of Steam.
fn id(g: &Game, key: &str) -> u32 {
    let mut crc = flate2::Crc::new();
    crc.update(format!("linmods {} {}", g.steam.appid, key.to_lowercase()).as_bytes());
    crc.sum() | 0x8000_0000
}

fn entry(g: &Game, key: &str, label: &str, exe: &str) -> Vec<u8> {
    let mut out = Vec::new();
    let number = |out: &mut Vec<u8>, name: &str, v: u32| {
        out.extend([&[2], name.as_bytes(), &[0], &v.to_le_bytes()].concat());
    };
    let string = |out: &mut Vec<u8>, name: &str, v: &str| {
        out.extend([&[1], name.as_bytes(), &[0], v.replace('\0', "").as_bytes(), &[0]].concat());
    };
    let quoted = |s: &str| format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""));
    let profile = if key.is_empty() { "" } else { label };
    let icon = steam::icon(g.steam.appid).map(|p| p.display().to_string()).unwrap_or_default();
    number(&mut out, "appid", id(g, key));
    string(&mut out, "AppName", &format!("{} ({label})", g.steam.name));
    string(&mut out, "Exe", &quoted(exe));
    string(&mut out, "StartDir", &quoted(&steam::home().display().to_string()));
    string(&mut out, "icon", &icon);
    string(&mut out, "ShortcutPath", "");
    string(&mut out, "LaunchOptions", &format!("play {} {}", g.steam.appid, quoted(profile)));
    for (name, v) in [("IsHidden", 0), ("AllowDesktopConfig", 1), ("AllowOverlay", 1), ("OpenVR", 0), ("LastPlayTime", 0)] {
        number(&mut out, name, v);
    }
    out.extend(b"\0tags\0\x08\x08");
    out
}

/// The `config` folders of who uses this Steam, from the last one who opened it.
fn users() -> Vec<PathBuf> {
    // The one of Flatpak can't open programs that are outside it.
    let roots = steam::steam_roots().into_iter().filter(|r| !r.starts_with(steam::home().join(".var")));
    let mut all: Vec<PathBuf> = roots.flat_map(|r| fs::read_dir(r.join("userdata")).into_iter().flatten().flatten()).map(|e| e.path().join("config")).collect();
    let when = |p: &PathBuf| fs::metadata(p.join("localconfig.vdf")).and_then(|m| m.modified()).ok();
    all.retain(|p| when(p).is_some());
    all.sort_by_key(|p| std::cmp::Reverse(when(p)));
    all
}

fn load(user: &Path) -> Result<Entries> {
    let file = user.join("shortcuts.vdf");
    let b = if file.exists() { fs::read(&file)? } else { Vec::new() };
    Entries::read(&b).with_context(|| tr!("{} isn't as the app expects it, so it was left as it is", "o {} não é como o app espera, então ficou como está", file.display()))
}

fn save(user: &Path, e: &Entries) -> Result<()> {
    let (file, new) = (user.join("shortcuts.vdf"), user.join("shortcuts.vdf.linmods"));
    fs::write(&new, e.bytes())?;
    Ok(fs::rename(new, file)?)
}

pub fn steam_open() -> bool {
    let roots: Vec<PathBuf> = steam::steam_roots().iter().filter_map(|r| fs::canonicalize(r).ok()).collect();
    fs::read_dir("/proc").into_iter().flatten().flatten().any(|e| {
        fs::read_to_string(e.path().join("comm")).is_ok_and(|c| c.trim() == "steam") && fs::read_link(e.path().join("exe")).is_ok_and(|p| roots.iter().any(|r| p.starts_with(r)))
    })
}

/// Name in Steam's cache of the game, and what comes after the number in the pictures of the user.
const ART: &[(&str, &str)] = &[("library_600x900.jpg", "p.jpg"), ("library_hero.jpg", "_hero.jpg"), ("logo.png", "_logo.png"), ("header.jpg", ".jpg")];

pub fn has(g: &Game, key: &str) -> bool {
    users().iter().any(|u| load(u).is_ok_and(|e| e.position(id(g, key)).is_some()))
}

fn closed() -> Result<()> {
    if steam_open() {
        bail!("{}", tr!("close Steam first: it writes over its list of games while it is open", "feche a Steam antes: ela escreve por cima da lista de jogos dela enquanto está aberta"));
    }
    Ok(())
}

pub fn add(g: &Game, key: &str, label: &str) -> Result<()> {
    let user = users().into_iter().next().with_context(|| tr!("nobody has signed in to Steam here yet, or it is the one from Flatpak, which can't open programs outside it", "ninguém entrou na Steam aqui ainda, ou ela é a do Flatpak, que não abre programas de fora dela"))?;
    closed()?;
    let mut all = load(&user)?;
    let new = entry(g, key, label, &desktop::exe_path()?);
    match all.position(id(g, key)) {
        Some(i) => all.0[i] = new,
        None => all.0.push(new),
    }
    save(&user, &all)?;
    let grid = user.join("grid");
    fs::create_dir_all(&grid)?;
    for (from, to) in ART {
        if let Some(p) = steam::art(g.steam.appid, from) {
            fs::copy(p, grid.join(format!("{}{to}", id(g, key))))?;
        }
    }
    Ok(())
}

pub fn remove(g: &Game, key: &str) -> Result<()> {
    if !has(g, key) {
        return Ok(());
    }
    closed()?;
    for user in users() {
        let mut all = load(&user)?;
        let Some(i) = all.position(id(g, key)) else { continue };
        all.0.remove(i);
        save(&user, &all)?;
        for (_, end) in ART {
            let _ = fs::remove_file(user.join("grid").join(format!("{}{end}", id(g, key))));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_other_entries_stay_as_they_are() {
        let mine: &[u8] = b"\x02appid\0\x01\x02\x03\x80\x01AppName\0A \xff\0\x01Exe\0\"a\"\0\0tags\0\x010\0favorite\0\x08\x07new\0_2345678\x08";
        let file = [b"\0shortcuts\0\x000\0", mine, b"\x001\0", mine, b"\x08\x08"].concat();
        let mut all = Entries::read(&file).unwrap();
        assert_eq!(all.bytes(), file);
        assert_eq!(all.position(0x80030201), Some(0));
        all.0.remove(0);
        assert_eq!(all.bytes(), [b"\0shortcuts\0\x000\0", mine, b"\x08\x08"].concat());
        assert!(Entries::read(&file[..file.len() - 4]).is_none() && Entries::read(b"text").is_none());
        assert_eq!(Entries::read(b"").unwrap().bytes(), b"\0shortcuts\0\x08\x08");
    }
}
