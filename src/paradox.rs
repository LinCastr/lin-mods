//! The strategy games of Paradox (Stellaris, Crusader Kings III, Hearts of Iron IV…). A mod is a folder in `mod/`, in
//! the player's folder, with a file beside it that says where it is, and the game loads the ones of a list: the last
//! one wins. Paradox's launcher writes that list again from its own each time it starts the game, so the option of
//! `launch` starts the game without it.

use crate::defs::GameDef;
use crate::deploy::USER;
use crate::games::{Game, Loader};
use crate::install::walk;
use crate::records::{self, Records};
use anyhow::{Context, Result, bail};
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};

const DESCRIPTOR: &str = "descriptor.mod";
/// What the newer games have in its place, inside the mod.
const METADATA: &str = ".metadata/metadata.json";

/// The name of the list, for the games that have one.
fn list_name(g: &Game) -> Option<&str> {
    g.def.filter(|_| g.loader == Loader::Files)?.paradox.as_deref()
}

pub fn applies(g: &Game) -> bool {
    list_name(g).is_some()
}

/// `key="value"` of a .mod file.
fn field<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    let line = text.lines().find_map(|l| l.trim().strip_prefix(key)?.trim_start().strip_prefix('='))?;
    line.trim().strip_prefix('"')?.split('"').next()
}

/// The file beside the folder: the same as the one inside, and where the mod is.
fn beside(text: &str, key: &str, place: &str) -> String {
    let own = |l: &&str| !["path", "archive"].iter().any(|k| l.trim().strip_prefix(k).is_some_and(|r| r.trim_start().starts_with('=')));
    let mut out: Vec<&str> = text.trim_start_matches('\u{feff}').lines().filter(own).collect();
    let line = format!("{key}=\"{place}\"");
    out.push(&line);
    out.join("\n") + "\n"
}

/// The folders for which `hit` accepts what is inside, without the ones inside another.
fn tops(rels: &[PathBuf], hit: &dyn Fn(&Path) -> bool) -> Vec<PathBuf> {
    let mut all: Vec<PathBuf> = rels.iter().flat_map(|r| r.ancestors().skip(1).filter(|a| hit(r.strip_prefix(a).unwrap_or(r))).map(Path::to_path_buf).collect::<Vec<_>>()).collect();
    all.sort();
    all.dedup();
    let whole = all.clone();
    all.retain(|d| !whole.iter().any(|o| o != d && d.starts_with(o)));
    all
}

/// Where the files of an archive go, or nothing when there is no mod in it. The files beside the folders are made here.
pub fn plan(def: &GameDef, root: &Path, stem: &str) -> Result<Vec<(PathBuf, PathBuf)>> {
    let mut files = Vec::new();
    walk(root, &mut files);
    files.sort();
    let rels: Vec<PathBuf> = files.iter().filter_map(|f| Some(f.strip_prefix(root).ok()?.to_path_buf())).collect();
    let name = |d: &Path| d.file_name().map_or(stem.to_string(), |n| n.to_string_lossy().to_string());
    let to = Path::new(USER).join("mod");
    // Name, folder in the archive and what the file beside it says.
    let mut found: Vec<(String, PathBuf, Option<String>)> = Vec::new();
    let mut out = Vec::new();
    if def.paradox.as_deref() == Some("content_load.json") {
        found.extend(tops(&rels, &|r| r == Path::new(METADATA)).into_iter().map(|d| (name(&d), d, None)));
    } else {
        let is = |r: &Path, n: &str| r.as_os_str().eq_ignore_ascii_case(n);
        let inner = tops(&rels, &|r| is(r, DESCRIPTOR));
        let outer = |r: &&PathBuf| r.extension().is_some_and(|e| e.eq_ignore_ascii_case("mod")) && !is(Path::new(&name(r)), DESCRIPTOR) && !inner.iter().any(|d| !d.as_os_str().is_empty() && r.starts_with(d));
        for r in rels.iter().filter(outer) {
            let text = String::from_utf8_lossy(&fs::read(root.join(r))?).to_string();
            let last = |p: &str| p.rsplit(['/', '\\']).next().unwrap_or(p).to_string();
            if let Some(zip) = field(&text, "archive").map(last) {
                let Some(i) = rels.iter().position(|x| x.file_name().is_some_and(|n| n.eq_ignore_ascii_case(&zip))) else { continue };
                let at = root.join(format!(".linmods-{}.mod", out.len()));
                fs::write(&at, beside(&text, "archive", &format!("mod/{zip}")))?;
                out.push((files[i].clone(), to.join(&zip)));
                out.push((at, to.join(name(r))));
            } else if let Some(folder) = field(&text, "path").map(last).filter(|f| !f.is_empty()) {
                let dir = tops(&rels, &|x| x.components().next().is_some()).into_iter().chain(rels.iter().flat_map(|x| x.ancestors().skip(1).map(Path::to_path_buf))).find(|d| d.file_name().is_some_and(|n| n.eq_ignore_ascii_case(&folder)));
                // The archive can have only what goes in the folder.
                let dir = dir.or_else(|| inner.iter().find(|d| d.as_os_str().is_empty()).cloned());
                if let Some(d) = dir.filter(|d| !found.iter().any(|(_, o, _)| o == d)) {
                    found.push((folder, d, Some(text)));
                }
            }
        }
        for d in inner {
            if !found.iter().any(|(_, o, _)| *o == d) {
                let descriptor = rels.iter().find(|r| r.strip_prefix(&d).is_ok_and(|r| is(r, DESCRIPTOR))).context(DESCRIPTOR)?;
                found.push((name(&d), d.clone(), Some(String::from_utf8_lossy(&fs::read(root.join(descriptor))?).to_string())));
            }
        }
    }
    for (n, d, text) in found {
        if !crate::install::is_plain_name(&n) || n.contains('"') {
            bail!("{}", tr!("invalid mod folder name: {name}", "nome de pasta de mod inválido: {name}", name = n));
        }
        // A .mod beside the folder isn't part of it, when the folder is the whole archive.
        let mine = |r: &&PathBuf| r.starts_with(&d) && !(d.as_os_str().is_empty() && r.components().count() == 1 && r.extension().is_some_and(|e| e.eq_ignore_ascii_case("mod")) && !r.as_os_str().eq_ignore_ascii_case(DESCRIPTOR));
        out.extend(rels.iter().filter(mine).filter_map(|r| Some((root.join(r), to.join(&n).join(r.strip_prefix(&d).ok()?)))));
        if let Some(text) = text {
            let at = root.join(format!(".linmods-{}.mod", out.len()));
            fs::write(&at, beside(&text, "path", &format!("mod/{n}")))?;
            out.push((at, to.join(format!("{n}.mod"))));
        }
    }
    Ok(out)
}

/// What the list has for each mod that is on, the one that wins last.
fn mine(g: &Game, recs: &Records) -> Vec<String> {
    let start = format!("{USER}/mod/");
    let of = |f: &String| {
        let r = f.get(..start.len()).filter(|s| s.eq_ignore_ascii_case(&start)).map(|_| &f[start.len()..])?;
        if let Some(folder) = r.strip_suffix(&format!("/{METADATA}")).filter(|d| !d.contains('/')) {
            return Some(in_windows(&g.user_dir()?.join("mod").join(folder)));
        }
        (!r.contains('/') && r.to_lowercase().ends_with(".mod")).then(|| format!("mod/{r}"))
    };
    recs.mods.iter().filter(|r| r.off.is_none()).flat_map(|r| r.files.iter().filter_map(of)).collect()
}

/// A path as the game sees it: through Proton, inside its own disk.
fn in_windows(p: &Path) -> String {
    let text = p.display().to_string();
    match text.split_once("/drive_c/") {
        Some((_, rest)) => format!("C:\\{}", rest.replace('/', "\\")),
        None => text,
    }
}

/// Is there a mod on that only loads with this list?
pub fn in_use(g: &Game) -> bool {
    applies(g) && !mine(g, &records::load(g.steam.appid)).is_empty()
}

/// Brings the list in line with the mods that are on. The ones the app didn't install stay, before these. The caller
/// holds the game's lock.
pub fn sync(g: &Game) -> Result<()> {
    let Some((at, name)) = list_name(g).and_then(|n| Some((g.user_dir()?.join(n), n))) else { return Ok(()) };
    let mut recs = records::load(g.steam.appid);
    let mine = mine(g, &recs);
    if mine.is_empty() && recs.listed.is_empty() {
        return Ok(());
    }
    let old = match fs::read_to_string(&at) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        r => r.with_context(|| at.display().to_string())?,
    };
    let new = with(&old, name, &recs.listed, &mine).with_context(|| at.display().to_string())?;
    if new != old {
        crate::folders::closed(g)?;
        fs::create_dir_all(at.parent().context("list")?)?;
        let tmp = at.with_extension("json.linmods");
        fs::write(&tmp, new)?;
        fs::rename(&tmp, &at)?;
    }
    recs.listed = mine;
    records::save(g.steam.appid, &recs)
}

fn with(old: &str, name: &str, gone: &[String], mine: &[String]) -> Result<String> {
    let metadata = name == "content_load.json";
    let key = if metadata { "enabledMods" } else { "enabled_mods" };
    let mut v: Value = match old.trim().is_empty() {
        true if metadata => json!({"disabledDLC": [], "enabledMods": []}),
        true => json!({"disabled_dlcs": [], "enabled_mods": []}),
        false => serde_json::from_str(old.trim_start_matches('\u{feff}'))?,
    };
    let list = v.as_object_mut().context("{}")?.entry(key).or_insert_with(|| json!([])).as_array_mut().with_context(|| key.to_string())?;
    let before = list.clone();
    let of = |v: &Value| if metadata { v["path"].as_str() } else { v.as_str() }.unwrap_or_default().to_string();
    list.retain(|v| !gone.iter().chain(mine).any(|m| m.eq_ignore_ascii_case(&of(v))));
    list.extend(mine.iter().map(|m| if metadata { json!({ "path": m }) } else { json!(m) }));
    if *list == before && !old.is_empty() {
        return Ok(old.into());
    }
    Ok(serde_json::to_string(&v)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_what_others_put_in_the_list() {
        let list = |l: &[&str]| l.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let old = r#"{"enabled_mods":["mod/a.mod","mod/ugc_1.mod"],"disabled_dlcs":["dlc/x.dlc"]}"#;
        let new = with(old, "dlc_load.json", &list(&["mod/a.mod"]), &list(&["mod/b.mod", "mod/c.mod"])).unwrap();
        let v: Value = serde_json::from_str(&new).unwrap();
        assert_eq!((v["enabled_mods"].to_string(), v["disabled_dlcs"][0].as_str()), (r#"["mod/ugc_1.mod","mod/b.mod","mod/c.mod"]"#.into(), Some("dlc/x.dlc")));
        assert_eq!(with(&new, "dlc_load.json", &list(&["mod/b.mod", "mod/c.mod"]), &list(&["mod/b.mod", "mod/c.mod"])).unwrap(), new);
        let new = with("", "content_load.json", &[], &list(&["/x/mod/A"])).unwrap();
        assert_eq!(new, r#"{"disabledDLC":[],"enabledMods":[{"path":"/x/mod/A"}]}"#);
        assert!(with("[]", "dlc_load.json", &[], &[]).is_err());
    }

    #[test]
    fn says_where_the_mod_is() {
        let text = "\u{feff}name=\"A\"\npath = \"C:/Users/x/mod/A\"\ntags={\n\t\"Fun\"\n}\npath_of=\"b\"";
        assert_eq!(beside(text, "path", "mod/A"), "name=\"A\"\ntags={\n\t\"Fun\"\n}\npath_of=\"b\"\npath=\"mod/A\"\n");
        assert_eq!((field(text, "path"), field(text, "archive")), (Some("C:/Users/x/mod/A"), None));
        assert_eq!(in_windows(Path::new("/s/pfx/drive_c/users/steamuser/Documents/a b")), r"C:\users\steamuser\Documents\a b");
    }
}
