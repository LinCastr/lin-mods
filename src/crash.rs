//! Which mod was behind the last crash: reads what the crash loggers of Skyrim and Fallout, the Unreal Engine and
//! Reloaded-II wrote about it, and looks for the mods that own the files named there.

use crate::games::Game;
use crate::problems::{Problem, Why};
use crate::records::{self, Records};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// An older one says little about the mods there are now.
const RECENT: Duration = Duration::from_secs(2 * 24 * 3600);

/// The parts of Windows, of the game and of Wine that are in every crash.
const OF_NOBODY: [&str; 9] = ["ntdll", "kernel32", "kernelbase", "ucrtbase", "vcruntime140", "vcruntime140_1", "msvcp140", "d3d11", "dxgi"];

#[derive(Debug, PartialEq)]
struct Crash {
    /// "EXCEPTION_ACCESS_VIOLATION".
    what: String,
    /// Programs and libraries that were running, where it stopped first.
    modules: Vec<String>,
    /// Plugins of the things that the game was handling.
    plugins: Vec<String>,
}

fn stem(file: &str) -> String {
    let f = file.to_lowercase();
    [".dll", ".exe", ".asi"].iter().find_map(|e| f.strip_suffix(e)).unwrap_or(&f).to_string()
}

/// "0x7FF844102210 CombatMusicFix.dll+0012210 -> …" → "CombatMusicFix.dll".
fn module(text: &str) -> Option<&str> {
    let after = text[text.find("0x")?..].trim_start_matches(|c: char| c.is_ascii_alphanumeric()).trim_start_matches([' ', '\t', '(']);
    let end = after.match_indices('+').find(|(i, _)| after[i + 1..].starts_with(|c: char| c.is_ascii_hexdigit()))?.0;
    Some(after[..end].trim()).filter(|n| n.contains('.') && n.len() < 100)
}

/// Crash Logger and Trainwreck (Skyrim), Buffout (Fallout 4) and the ones made from them.
fn of_a_logger(text: &str) -> Option<Crash> {
    let head = text.lines().find(|l| l.starts_with("Unhandled "))?;
    let what = head.split('"').nth(1).unwrap_or("").to_string();
    let mut modules: Vec<String> = module(head).into_iter().map(String::from).collect();
    let stack = text.lines().skip_while(|l| !l.contains("CALL STACK")).skip(1).take_while(|l| l.trim_start().starts_with('['));
    modules.extend(stack.filter_map(module).map(String::from));
    let mut plugins: Vec<String> = Vec::new();
    // The list of all the plugins comes last.
    for l in text.lines().take_while(|l| !l.starts_with("PLUGINS") && !l.starts_with("MODULES")) {
        if let Some(name) = l.split_once("File: \"").and_then(|(_, r)| r.split('"').next())
            && !plugins.iter().any(|p| p == name)
        {
            plugins.push(name.into());
        }
    }
    Some(Crash { what, modules, plugins })
}

/// `CrashContext.runtime-xml` of the Unreal Engine: "UE4SS  0x00006ffffaf10000 + 88eb50".
fn of_unreal(text: &str) -> Option<Crash> {
    let tag = |n: &str| text.split_once(&format!("<{n}>")).and_then(|(_, r)| r.split_once(&format!("</{n}>"))).map(|(t, _)| t.trim());
    // The game went on after these.
    if tag("IsEnsure") == Some("true") {
        return None;
    }
    let what = tag("ErrorMessage").unwrap_or("").lines().next().unwrap_or("").to_string();
    let modules = tag("PCallStack").unwrap_or("").lines().filter_map(|l| Some(l.split_once(" 0x")?.0.trim().to_string())).filter(|m| !m.is_empty()).collect();
    Some(Crash { what, modules, plugins: Vec::new() })
}

/// Files of a crash that are there, the newest first.
fn newest(files: impl Iterator<Item = PathBuf>) -> Option<(SystemTime, PathBuf)> {
    files.filter_map(|p| Some((fs::metadata(&p).ok()?.modified().ok()?, p))).max_by_key(|(t, _)| *t)
}

fn entries(dir: &Path) -> impl Iterator<Item = PathBuf> + use<> {
    fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path())
}

/// The report of the last crash. `None` when the game has opened again since then, as far as that is known.
fn report(g: &Game) -> Option<(SystemTime, PathBuf)> {
    if let Some(dir) = crate::bethesda::extender_logs(g) {
        let name = |p: &Path| p.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
        let crash = newest(entries(&dir).filter(|p| name(p).starts_with("crash-") && name(p).ends_with(".log")))?;
        // The extender writes its log as the game opens.
        let opened = newest(entries(&dir).filter(|p| name(p).ends_with("se64.log") || name(p).ends_with("se.log")));
        return Some(crash).filter(|(t, _)| opened.is_none_or(|(s, _)| s <= *t + Duration::from_secs(5)));
    }
    g.def.filter(|d| d.configs.is_some())?;
    newest(entries(&g.user_dir()?.join("Saved/Crashes")).map(|d| d.join("CrashContext.runtime-xml")))
}

/// The report to open, when there is a recent one.
pub fn file(g: &Game) -> Option<PathBuf> {
    recent(report(g)?).map(|(_, p)| p)
}

fn recent(r: (SystemTime, PathBuf)) -> Option<(SystemTime, PathBuf)> {
    Some(r).filter(|(t, _)| t.elapsed().map_or(true, |e| e < RECENT))
}

pub fn last(g: &Game) -> Option<(SystemTime, Vec<Problem>)> {
    let (when, at) = recent(report(g)?)?;
    let mut bytes = Vec::new();
    fs::File::open(&at).ok()?.take(4 << 20).read_to_end(&mut bytes).ok()?;
    let text = crate::fomod::decode(&bytes);
    let crash = if at.extension().is_some_and(|e| e == "log") { of_a_logger(&text) } else { of_unreal(&text) }?;
    Some((when, blame(&crash, &records::load(g.steam.appid), &g.steam.name)))
}

fn blame(c: &Crash, recs: &Records, game: &str) -> Vec<Problem> {
    let file = |f: &str| f.rsplit('/').next().unwrap_or(f).to_lowercase();
    let on = || recs.mods.iter().filter(|r| r.off.is_none());
    let is_code = |f: &str| [".dll", ".exe", ".asi"].iter().any(|e| f.ends_with(e));
    let mut out: Vec<Problem> = Vec::new();
    let mut add = |name: &str, why: Why| {
        if !out.iter().any(|p| p.name == name) {
            out.push(Problem { name: name.into(), why });
        }
    };
    for m in c.modules.iter().filter(|m| !OF_NOBODY.contains(&stem(m).as_str())) {
        if let Some(r) = on().find(|r| r.files.iter().map(|f| file(f)).any(|f| is_code(&f) && stem(&f) == stem(m))) {
            add(&r.name, Why::Crashed(m.clone()));
        }
    }
    for p in &c.plugins {
        if let Some(r) = on().find(|r| r.files.iter().any(|f| file(f) == p.to_lowercase())) {
            add(&r.name, Why::InUse(p.clone()));
        }
    }
    // The ones further down only called the first.
    out.truncate(4);
    if out.is_empty() {
        out.push(Problem { name: game.into(), why: Why::Unknown(c.what.clone()) });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::records::Record;

    const SKYRIM: &str = "SkyrimSE.exe v1.6.1170\nTrainwreck v1.4.0\n\nUnhandled exception \"EXCEPTION_INT_DIVIDE_BY_ZERO\" at 0x7FF844102210 CombatMusicFix.dll+0012210\tcli\n\nPROBABLE CALL STACK:\n\t[ 0] 0x7FF844102210 CombatMusicFix.dll+0012210 -> 36547+0xEB3\n\t[ 1] 0x7FF849001A20 po3 Tweaks.dll+0021A20\n\t[ 2] 0x7FFA55667788    ntdll.dll+0056788\n\nREGISTERS:\n\tRBX 0x22014400800 (BGSMusicTrackFormWrapper*)\n\t\tFile: \"Northern Roads.esp\"\n\nPLUGINS:\n\t[00] File: \"Other.esp\"\n";

    fn mods(list: &[(&str, &str)]) -> Records {
        Records { mods: list.iter().map(|(n, f)| Record { name: n.to_string(), files: vec![f.to_string()], ..Default::default() }).collect(), ..Default::default() }
    }

    #[test]
    fn reads_the_crash_loggers() {
        let c = of_a_logger(SKYRIM).unwrap();
        assert_eq!((c.what.as_str(), c.plugins.join(",").as_str()), ("EXCEPTION_INT_DIVIDE_BY_ZERO", "Northern Roads.esp"));
        assert_eq!(c.modules, ["CombatMusicFix.dll", "CombatMusicFix.dll", "po3 Tweaks.dll", "ntdll.dll"]);
        let new = of_a_logger("Unhandled native exception occurred at 0x7FF7 (Mod.dll+0640FD3) on thread 3\n").unwrap();
        assert_eq!(new.modules, ["Mod.dll"]);
        assert_eq!(of_a_logger("nothing"), None);
    }

    #[test]
    fn says_whose_file_it_was() {
        let c = of_a_logger(SKYRIM).unwrap();
        let recs = mods(&[("Roads", "Data/northern roads.esp"), ("Music", "Data/SKSE/Plugins/combatmusicfix.dll"), ("Text", "Data/CombatMusicFix.txt"), ("Other", "Data/Other.esp")]);
        let got = blame(&c, &recs, "Skyrim");
        assert_eq!(got.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["Music", "Roads"]);
        assert_eq!((&got[0].why, &got[1].why), (&Why::Crashed("CombatMusicFix.dll".into()), &Why::InUse("Northern Roads.esp".into())));
        assert_eq!(blame(&c, &mods(&[]), "Skyrim"), [Problem { name: "Skyrim".into(), why: Why::Unknown("EXCEPTION_INT_DIVIDE_BY_ZERO".into()) }]);
    }

    #[test]
    fn reads_unreals_report() {
        let xml = |ensure: &str| format!("<IsEnsure>{ensure}</IsEnsure>\n<ErrorMessage>Unhandled Exception: EXCEPTION_ACCESS_VIOLATION reading address 0x0</ErrorMessage>\n<PCallStack>\nUE4SS  0x00006ffffaf10000 + 88eb50          \nGame-Win64-Shipping  0x01 + 884839 \n</PCallStack>");
        let c = of_unreal(&xml("false")).unwrap();
        assert_eq!(c.modules, ["UE4SS", "Game-Win64-Shipping"]);
        assert_eq!(blame(&c, &mods(&[("Scripts", "P/Binaries/Win64/ue4ss/UE4SS.dll")]), "G")[0].name, "Scripts");
        assert_eq!(of_unreal(&xml("true")), None);
    }
}
