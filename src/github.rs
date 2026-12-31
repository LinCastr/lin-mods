//! Mods whose author publishes them on GitHub: the files of the releases. In the records they are pages of a "github"
//! domain, as GameBanana's are: the number is the repository's, which stays when it is renamed.

use crate::records::{NexusSource, data_dir};
use crate::versions::{From, Version};
use anyhow::{Context, Result, anyhow, bail};
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

pub const DOMAIN: &str = "github";

pub fn is(domain: &str) -> bool {
    domain.eq_ignore_ascii_case(DOMAIN)
}

/// "owner/name", from the address of any page of a repository. `short`: also when it is only that.
pub fn parse(text: &str, short: bool) -> Option<String> {
    let text = text.trim();
    let rest = text.split_once("://").map_or(text, |(_, r)| r).trim_start_matches("www.");
    let rest = match rest.strip_prefix("github.com/") {
        Some(r) => r,
        None if short && !text.contains("://") => text,
        None => return None,
    };
    let mut parts = rest.split(['/', '?', '#']);
    let (owner, name) = (parts.next()?, parts.next()?.trim_end_matches(".git"));
    let plain = |s: &str| !s.is_empty() && !s.starts_with('.') && s.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c));
    let whole = !text.contains("github.com") && parts.next().is_some();
    (plain(owner) && plain(name) && !whole).then(|| format!("{owner}/{name}"))
}

fn get(path: &str) -> Result<Value> {
    match crate::fetch::agent().get(&format!("{}/{path}", crate::loaders::github_api())).set("Accept", "application/vnd.github+json").call() {
        Ok(r) => Ok(r.into_json()?),
        Err(ureq::Error::Status(404, _)) => bail!("{}", tr!("this repository is no longer on GitHub", "este repositório não está mais no GitHub")),
        // Without an account it answers 60 questions an hour.
        Err(ureq::Error::Status(403 | 429, _)) => bail!("{}", tr!("GitHub answers only some questions an hour: try again later", "o GitHub só responde algumas perguntas por hora: tente de novo mais tarde")),
        Err(e) => Err(anyhow!(e.to_string())).context(tr!("couldn't reach GitHub", "falha ao consultar o GitHub")),
    }
}

// ---- The names of the repositories -------------------------------------------------

fn names_file() -> PathBuf {
    data_dir().join("github.json")
}

fn names() -> BTreeMap<u64, String> {
    fs::read_to_string(names_file()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

fn keep_name(id: u64, name: &str) -> Result<()> {
    let mut all = names();
    if all.insert(id, name.into()).as_deref() != Some(name) {
        fs::create_dir_all(data_dir())?;
        fs::write(names_file(), serde_json::to_string(&all)?)?;
    }
    Ok(())
}

pub fn page(id: u64) -> String {
    match names().get(&id) {
        Some(n) => format!("https://github.com/{n}/releases"),
        // Of a list from somebody else: the site has no address by number.
        None => "https://github.com".into(),
    }
}

/// The number and the name of a repository.
pub fn find(repo: &str) -> Result<(u64, String)> {
    let v = get(&format!("repos/{repo}"))?;
    let id = v["id"].as_u64().context("GitHub")?;
    let full = v["full_name"].as_str().and_then(|n| parse(n, true)).context("GitHub")?;
    keep_name(id, &full)?;
    let icon = crate::meta::nexus_icon(DOMAIN, id);
    if let Some(url) = v["owner"]["avatar_url"].as_str().filter(|_| !icon.is_file()) {
        let _ = crate::meta::fetch_nexus_icon(url, &icon);
    }
    Ok((id, full))
}

// ---- Releases ----------------------------------------------------------------------

struct File {
    id: u64,
    name: String,
    size: Option<u64>,
    sha256: Option<String>,
    url: String,
}

struct Release {
    version: String,
    date: u64,
    /// The author says that it is for testing.
    early: bool,
    notes: String,
    files: Vec<File>,
}

/// The files that can be mods; sources, signatures and programs are left out.
fn is_archive(name: &str) -> bool {
    let l = name.to_lowercase();
    [".zip", ".7z", ".rar"].iter().any(|e| l.ends_with(e)) && crate::install::is_plain_name(name)
}

/// A mod that is a single file, as its author publishes it.
fn is_loose(name: &str) -> bool {
    let l = name.to_lowercase();
    [".dll", ".tmod", ".geode"].iter().any(|e| l.ends_with(e)) && crate::install::is_plain_name(name)
}

fn read(v: &Value) -> Vec<Release> {
    let text = |v: &Value, k: &str| v[k].as_str().unwrap_or_default().to_string();
    let file = |a: &Value| {
        Some(File {
            id: a["id"].as_u64()?,
            name: a["name"].as_str().filter(|n| is_archive(n) || is_loose(n))?.into(),
            size: a["size"].as_u64(),
            sha256: a["digest"].as_str().and_then(|d| d.strip_prefix("sha256:")).map(String::from),
            url: a["browser_download_url"].as_str()?.into(),
        })
    };
    let release = |r: &Value| {
        let tag = text(r, "tag_name");
        let mut files: Vec<File> = r["assets"].as_array().into_iter().flatten().filter_map(file).collect();
        // Next to an archive, a loose file is a part of it.
        if files.iter().any(|f| is_archive(&f.name)) {
            files.retain(|f| is_archive(&f.name));
        }
        let number = tag.strip_prefix(['v', 'V']).filter(|t| t.starts_with(|c: char| c.is_ascii_digit()));
        Release {
            version: number.unwrap_or(&tag).to_string(),
            date: crate::browse::unix_time(&text(r, "published_at")),
            early: r["prerelease"].as_bool() == Some(true),
            notes: text(r, "body"),
            files,
        }
    };
    v.as_array().into_iter().flatten().filter(|r| r["draft"].as_bool() != Some(true)).map(release).filter(|r| !r.files.is_empty()).collect()
}

fn releases(id: u64) -> Result<Vec<Release>> {
    let list = read(&get(&format!("repositories/{id}/releases?per_page=30"))?);
    if list.is_empty() {
        bail!("{}", tr!("its releases have no file to install", "os lançamentos dele não têm arquivo para instalar"));
    }
    Ok(list)
}

/// The one to use: the newest that isn't for testing.
fn best(list: &[Release]) -> usize {
    list.iter().position(|r| !r.early).unwrap_or(0)
}

/// The same file of another version: its name without the numbers.
fn kind(name: &str) -> String {
    name.to_lowercase().chars().filter(|c| c.is_ascii_alphabetic()).collect()
}

fn newer_in(list: &[Release], version: Option<&str>, file_id: Option<u64>) -> Option<String> {
    let new = best(list);
    let r = list.get(new)?;
    let has = |r: &Release| r.files.iter().any(|f| Some(f.id) == file_id);
    match list.iter().position(has) {
        Some(i) => (i > new).then(|| r.version.clone()),
        None if version == Some(&r.version) => file_id.map(|_| tr!("new file", "arquivo novo")),
        // Older than the list, or its author took it out.
        None => version.filter(|v| crate::nexus::is_newer(&r.version, v)).map(|_| r.version.clone()),
    }
}

/// What to show when there is something newer than this file.
pub fn newer(id: u64, version: Option<&str>, file_id: Option<u64>) -> Result<Option<String>> {
    Ok(newer_in(&releases(id)?, version, file_id))
}

fn versions_in(id: u64, list: &[Release], have: Option<u64>) -> Vec<Version> {
    let mut out = Vec::new();
    for r in list {
        let here = r.files.iter().any(|f| Some(f.id) == have);
        for f in &r.files {
            out.push(Version {
                number: r.version.clone(),
                name: f.name.clone(),
                date: r.date,
                // Next to the installed file, the others of the same release are its extras.
                from: From::Nexus { source: NexusSource { domain: DOMAIN.into(), mod_id: id, file_id: f.id, version: Some(r.version.clone()) }, whole: !here || Some(f.id) == have },
                installed: Some(f.id) == have,
                kept: None,
            });
        }
    }
    out
}

pub fn versions(id: u64, have: Option<u64>) -> Result<Vec<Version>> {
    Ok(versions_in(id, &releases(id)?, have))
}

/// The files to choose from when getting the mod, or a new version of the installed one.
pub fn to_get(id: u64, have: Option<u64>) -> Result<Vec<Version>> {
    let list = releases(id)?;
    let new = &list[best(&list)..=best(&list)];
    let mut all = versions_in(id, new, have);
    let old = list.iter().flat_map(|r| &r.files).find(|f| Some(f.id) == have).map(|f| kind(&f.name));
    if all.iter().any(|v| Some(kind(&v.name)) == old) {
        all.retain(|v| Some(kind(&v.name)) == old);
    }
    Ok(all)
}

/// What the author wrote about each version after this one, the newest first.
pub fn changes(id: u64, file_id: u64) -> Result<Vec<String>> {
    let list = releases(id)?;
    let after = list.iter().skip(best(&list)).take_while(|r| r.files.iter().all(|f| f.id != file_id));
    Ok(after.filter(|r| !r.notes.trim().is_empty()).flat_map(|r| std::iter::once(r.version.clone()).chain(r.notes.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()))).collect())
}

pub fn download(id: u64, file_id: u64) -> Result<crate::gamebanana::Download> {
    let name = match names().remove(&id) {
        Some(n) => n,
        None => {
            let v = get(&format!("repositories/{id}"))?;
            let n = v["full_name"].as_str().and_then(|n| parse(n, true)).context("GitHub")?;
            keep_name(id, &n)?;
            n
        }
    };
    let found = releases(id)?.into_iter().find_map(|r| Some((r.version, r.files.into_iter().find(|f| f.id == file_id)?)));
    let (version, f) = found.with_context(|| tr!("this file is no longer on GitHub", "este arquivo não está mais no GitHub"))?;
    let mod_name = name.rsplit('/').next().unwrap_or(&name).to_string();
    Ok(crate::gamebanana::Download { mod_name, file_name: f.name, size: f.size, md5: None, sha256: f.sha256, url: f.url, version: Some(version) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_address_of_a_repository() {
        for t in ["https://github.com/Ann/Cool.Mod", "github.com/Ann/Cool.Mod/releases/tag/v1", "https://www.github.com/Ann/Cool.Mod.git", "https://github.com/Ann/Cool.Mod?tab=readme#x"] {
            assert_eq!(parse(t, false).as_deref(), Some("Ann/Cool.Mod"), "{t}");
        }
        assert_eq!(parse("Ann/Cool.Mod", true).as_deref(), Some("Ann/Cool.Mod"));
        for t in ["Ann/Cool.Mod", "https://github.com/Ann", "https://github.com/../x", "https://a.test/Ann/Cool", "https://github.com/a b/c"] {
            assert_eq!(parse(t, false), None, "{t}");
        }
        assert!(parse("a/b/c", true).is_none() && parse("https://a.test/b", true).is_none());
    }

    #[test]
    fn knows_the_new_release() {
        let release = |tag: &str, early: bool, files: &[(u64, &str)]| {
            let files: Vec<Value> = files.iter().map(|(id, n)| serde_json::json!({"id": id, "name": n, "size": 1, "browser_download_url": "x"})).collect();
            serde_json::json!({"tag_name": tag, "prerelease": early, "assets": files, "published_at": "2026-01-02T00:00:00Z"})
        };
        let list = read(&serde_json::json!([release("v2.1-beta", true, &[(5, "m.zip")]), release("v2.0", false, &[(3, "Mod-2.0.zip"), (4, "Extra-2.0.zip"), (9, "sources.txt")]), release("v1.9", false, &[]), release("v1.0", false, &[(1, "Mod-1.0.zip")])]));
        assert_eq!(list.iter().map(|r| r.version.as_str()).collect::<Vec<_>>(), ["2.1-beta", "2.0", "1.0"]);
        let new = |v, f| newer_in(&list, v, f);
        assert_eq!(new(Some("1.0"), Some(1)).as_deref(), Some("2.0"));
        assert_eq!((new(Some("2.0"), Some(3)), new(Some("2.1-beta"), Some(5))), (None, None), "who chose the early one stays");
        assert_eq!(new(Some("0.9"), Some(77)).as_deref(), Some("2.0"));
        assert!(new(Some("2.0"), Some(77)).is_some(), "the file was put again");
        assert_eq!(kind("Mod-1.0.zip"), kind("Mod-2.0.zip"));
        let loose = read(&serde_json::json!([release("v2", false, &[(1, "Mod.dll"), (2, "Mod.pdb")]), release("v1", false, &[(3, "Mod.zip"), (4, "Mod.dll")])]));
        let names: Vec<Vec<&str>> = loose.iter().map(|r| r.files.iter().map(|f| f.name.as_str()).collect()).collect();
        assert_eq!(names, [vec!["Mod.dll"], vec!["Mod.zip"]]);
        let whole: Vec<bool> = versions_in(7, &list, Some(3)).iter().map(|v| matches!(v.from, From::Nexus { whole: true, .. })).collect();
        assert_eq!(whole, [true, true, false, true]);
    }
}
