//! After an update of the game: is the script extender (SKSE and its siblings) made for the version that is installed,
//! and will it load the .dll of each mod? The rules are the ones of its own code (`PluginManager.cpp`).

use crate::games::Game;
use crate::pe::{Pe, u32_at};
use crate::plugins::{Kind, kind};
use crate::problems::{Problem, Why};
use crate::records;
use std::path::Path;

/// Version of the game, or of one that something is made for: without the last number, which the shops change.
type Version = [u16; 3];

/// The games that are still updated: name of the extender, start of its files, and the game's program.
fn of(k: Kind) -> Option<(&'static str, &'static str, &'static str)> {
    match k {
        Kind::SkyrimSe => Some(("SKSE64", "skse64_", "SkyrimSE.exe")),
        Kind::Fallout4 => Some(("F4SE", "f4se_", "Fallout4.exe")),
        Kind::Starfield => Some(("SFSE", "sfse_", "Starfield.exe")),
        _ => None,
    }
}

fn text(v: Version) -> String {
    v.map(|n| n.to_string()).join(".")
}

/// `skse64_1_6_1170.dll`, or with the name of a shop after the numbers.
fn made_for(file: &str, start: &str) -> Option<Version> {
    let l = file.to_lowercase();
    let mut parts = l.strip_prefix(start)?.strip_suffix(".dll")?.split('_').map(|n| n.parse().ok());
    Some([parts.next()??, parts.next()??, parts.next()??])
}

/// What the .dll of a mod says about the versions it is for.
#[derive(Debug, Default)]
struct Says {
    /// It has the information of now, and the function that the old extenders ask.
    now: Option<Vec<u8>>,
    before: bool,
    built: u32,
}

impl Says {
    /// `None`: it isn't for the extender.
    fn read(p: &Path, extender: &str) -> Option<Says> {
        let mut pe = Pe::open(p)?;
        let name = extender.trim_end_matches("64");
        let at = pe.export(&format!("{name}Plugin_Version"));
        let says = Says { now: at.and_then(|at| pe.read(at, 860)), before: pe.export(&format!("{name}Plugin_Query")).is_some(), built: pe.built };
        (says.now.is_some() || says.before).then_some(says)
    }

    fn fits(&self, k: Kind, game: Version) -> bool {
        // The first versions of the game whose extender asks for the information of now.
        let since = match k {
            Kind::SkyrimSe => [1, 6, 0],
            Kind::Fallout4 => [1, 10, 980],
            _ => [0; 3],
        };
        if game < since {
            return self.before;
        }
        let Some(b) = &self.now else { return false };
        let n = |at: usize| u32_at(b, at).unwrap_or(0);
        let (any, list) = match k {
            Kind::SkyrimSe => {
                let (more, how) = (n(772), n(776));
                // The library of addresses has another format since then, and plugins had to be built again.
                let old_library = game >= [1, 7, 99] && how & 1 != 0 && more & 2 == 0 && (520_128_000..1_748_217_600).contains(&self.built);
                let structs = game < [1, 6, 629] || how & 4 != 0 || more & 1 != 0;
                (how & 3 != 0 && structs && !old_library, 780)
            }
            _ => {
                let (address, structs) = match (k, game) {
                    (Kind::Fallout4, g) if g >= [1, 11, 137] => (0b101, 0b101),
                    (Kind::Fallout4, _) => (0b011, 0b011),
                    (_, g) if g >= [1, 15, 216] => (0b101, 0b1001),
                    (_, g) if g >= [1, 14, 70] => (0b111, 0b1001),
                    (_, g) if g >= [1, 8, 86] => (0b111, 0b101),
                    _ => (0b111, 0b011),
                };
                let broken = n(596) != 0;
                (n(520) & address != 0 && n(524) & structs != 0 && !broken, 528)
            }
        };
        let packed = |v: u32| [(v >> 24) as u16, (v >> 16 & 0xff) as u16, (v >> 4 & 0xfff) as u16];
        any || (0..16).map(|i| n(list + i * 4)).take_while(|v| *v != 0).any(|v| packed(v) == game)
    }
}

/// The game's own program, in the games that have an extender.
pub fn program(g: &Game) -> Option<&'static str> {
    Some(of(kind(g)?)?.2)
}

/// What won't load, before the game is opened.
pub fn check(g: &Game) -> Vec<Problem> {
    let Some((k, (name, start, program))) = kind(g).and_then(|k| Some((k, of(k)?))) else { return Vec::new() };
    let Some([a, b, c, _]) = Pe::open(&g.dir().join(program)).and_then(|mut p| p.version()) else { return Vec::new() };
    let game = [a, b, c];
    let files = std::fs::read_dir(g.dir()).into_iter().flatten().flatten();
    let there: Vec<Version> = files.filter_map(|f| made_for(&f.file_name().to_string_lossy(), start)).collect();
    // Without the extender the plugins do nothing, and something else says so.
    let Some(newest) = there.iter().max() else { return Vec::new() };
    if !there.contains(&game) {
        return vec![Problem { name: name.into(), why: Why::Extender(text(*newest), text(game)) }];
    }
    let mut out = Vec::new();
    let folder = format!("/{}/plugins/", name.trim_end_matches("64").to_lowercase());
    for r in records::load(g.steam.appid).mods.iter().filter(|r| r.off.is_none()) {
        for f in r.files.iter().filter(|f| records::is_safe(f) && !r.replaced.contains_key(*f) && !r.hidden.contains_key(*f)) {
            let l = f.to_lowercase();
            // Only the ones right in the folder are loaded.
            let own = l.ends_with(".dll") && l.split_once(&folder).is_some_and(|(_, rest)| !rest.contains('/'));
            if own && Says::read(&g.dir().join(f), name).is_some_and(|s| !s.fits(k, game)) {
                let file = f.rsplit('/').next().unwrap_or(f).to_string();
                out.push(Problem { name: r.name.clone(), why: Why::OtherVersion(file, text(game)) });
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The information of a plugin: two fields about how it finds things, and the versions it lists.
    fn says(k: Kind, first: u32, second: u32, list: &[u32]) -> Says {
        let at = if k == Kind::SkyrimSe { 772 } else { 520 };
        let mut b = vec![0u8; 860];
        for (i, n) in [first, second].iter().chain(list).enumerate() {
            b[at + i * 4..at + i * 4 + 4].copy_from_slice(&n.to_le_bytes());
        }
        Says { now: Some(b), before: false, built: 1_700_000_000 }
    }

    #[test]
    fn plugins_of_skyrim() {
        let fits = |s: &Says, v: Version| s.fits(Kind::SkyrimSe, v);
        let old = Says { before: true, ..Default::default() };
        assert!(fits(&old, [1, 5, 97]) && !fits(&old, [1, 6, 1170]));
        // The library of addresses, with the structures of 1.6.629 or without them.
        let library = says(Kind::SkyrimSe, 0, 1 | 4, &[]);
        assert!(fits(&library, [1, 6, 1170]) && !fits(&library, [1, 7, 99]) && !fits(&library, [1, 5, 97]));
        let first = says(Kind::SkyrimSe, 0, 1, &[]);
        assert!(fits(&first, [1, 6, 353]) && !fits(&first, [1, 6, 640]));
        assert!(fits(&says(Kind::SkyrimSe, 1, 2, &[]), [1, 7, 99]), "no structures, and it looks for its places");
        let exact = says(Kind::SkyrimSe, 0, 0, &[1 << 24 | 6 << 16 | 640 << 4, 1 << 24 | 6 << 16 | 1170 << 4]);
        assert!(fits(&exact, [1, 6, 1170]) && !fits(&exact, [1, 6, 353]));
    }

    #[test]
    fn plugins_of_the_others() {
        let next = says(Kind::Fallout4, 2, 2, &[]);
        assert!(next.fits(Kind::Fallout4, [1, 10, 984]) && !next.fits(Kind::Fallout4, [1, 11, 191]) && !next.fits(Kind::Fallout4, [1, 10, 163]));
        assert!(says(Kind::Fallout4, 4, 4, &[]).fits(Kind::Fallout4, [1, 11, 191]));
        assert!(says(Kind::Starfield, 4, 8, &[]).fits(Kind::Starfield, [1, 15, 222]) && !says(Kind::Starfield, 2, 4, &[]).fits(Kind::Starfield, [1, 15, 222]));
    }

    #[test]
    fn reads_them_in_the_dll() {
        assert_eq!(["skse64_1_6_1170.dll", "skse64_1_6_1179_gog.dll", "skse64_steam_loader.dll", "SKSE64_1_5_97.DLL"].map(|f| made_for(f, "skse64_")), [Some([1, 6, 1170]), Some([1, 6, 1179]), None, Some([1, 5, 97])]);
        let dir = crate::install::TempDir::new().unwrap();
        let p = dir.0.join("a.dll");
        let data = says(Kind::SkyrimSe, 0, 5, &[]).now.unwrap();
        std::fs::write(&p, crate::pe::make([1, 0, 0, 0], 1_700_000_000, &[("SKSEPlugin_Load", b"x"), ("SKSEPlugin_Version", &data)], &[])).unwrap();
        let read = Says::read(&p, "SKSE64").unwrap();
        assert!(read.fits(Kind::SkyrimSe, [1, 6, 1170]) && !read.before);
        std::fs::write(&p, crate::pe::make([1, 0, 0, 0], 0, &[("Other", b"x")], &[])).unwrap();
        assert!(Says::read(&p, "SKSE64").is_none());
    }
}
