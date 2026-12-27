//! ReShade: effects over the picture of a game. Its .dll comes from inside the installer of reshade.me, which is a
//! program with a .zip at its end: the program never runs. The shaders come from the pages of their authors on GitHub.
//! Each part is a mod of the list, so that it goes off and away like the others.

use crate::deploy::{Names, exists};
use crate::games::{Game, Loader};
use crate::install::{self, TempDir, walk};
use crate::pe::Pe;
use crate::{fetch, proton, records};
use anyhow::{Context, Result, bail};
use std::fs;
use std::path::{Path, PathBuf};

pub const NAME: &str = "ReShade";
/// It compiles the effects when the game opens, and Wine's own can't read all of them.
const COMPILER: &str = "d3dcompiler_47";

/// Name, repository and what comes after it in the address of its .zip.
const PACKS: &[(&str, &str, &str)] = &[
    ("ReShade: SweetFX", "CeeJayDK/SweetFX", "HEAD"),
    ("ReShade: prod80", "prod80/prod80-ReShade-Repository", "HEAD"),
    ("ReShade: qUINT", "martymcmodding/qUINT", "HEAD"),
    ("ReShade: AstrayFX", "BlueSkyDefender/AstrayFX", "HEAD"),
];
/// The ones that most of the others need.
const STANDARD: (&str, &str) = ("crosire/reshade-shaders", "refs/heads/slim");
/// The folder of the effects, beside the game.
pub const SHADERS: &str = "reshade-shaders";

pub struct Offer {
    pub name: &'static str,
    pub what: String,
}

/// Is it one of the mods made here? In games with a loader, they are the only ones that aren't in its folders.
pub fn is_ours(r: &records::Record) -> bool {
    r.nexus.is_none() && r.thunderstore.is_none() && (r.name == NAME || PACKS.iter().any(|(n, ..)| *n == r.name))
}

/// Only where Windows' .dll files work, and Steam's Proton is what runs it.
pub fn offers(g: &Game) -> Vec<Offer> {
    if !g.steam.uses_proton() || g.steam.other.is_some() {
        return Vec::new();
    }
    let recs = records::load(g.steam.appid);
    let have = |n: &str| recs.mods.iter().any(|r| r.name == n);
    if !have(NAME) {
        return vec![Offer { name: NAME, what: tr!("Effects over the picture of the game. The game's servers may ban who uses it online", "Efeitos por cima da imagem do jogo. Os servidores do jogo podem banir quem usa online") }];
    }
    PACKS.iter().filter(|(n, ..)| !have(n)).map(|(name, repo, _)| Offer { name, what: tr!("More effects, by {}", "Mais efeitos, de {}", repo.split('/').next().unwrap_or(repo)) }).collect()
}

/// The program of the game, from its folder: the biggest one that isn't of something else.
fn program(g: &Game) -> Option<PathBuf> {
    let mut files = Vec::new();
    walk(g.dir(), &mut files);
    let other = |p: &Path| {
        let l = p.strip_prefix(g.dir()).unwrap_or(p).to_string_lossy().to_lowercase();
        ["redist", "anticheat", "battleye", "crash", "setup", "unins", "directx", "engine/extras", crate::deploy::DISABLED, crate::deploy::KEPT].iter().any(|w| l.contains(w))
    };
    let ours = records::load(g.steam.appid).mods.into_iter().flat_map(|r| r.files).map(|f| g.dir().join(f)).collect::<std::collections::HashSet<_>>();
    files.retain(|f| f.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe")) && !other(f) && !ours.contains(f));
    let biggest = files.into_iter().max_by_key(|f| f.metadata().map_or(0, |m| m.len()))?;
    Some(biggest.strip_prefix(g.dir()).ok()?.to_path_buf())
}

/// The name that the .dll takes, by what the program draws with. Many load it only when they need it, and most of
/// those are of Direct3D 11 or 12.
fn dll_for(imports: &[String]) -> Result<&'static str> {
    let has = |n: &str| imports.iter().any(|i| i == n);
    match () {
        _ if ["dxgi.dll", "d3d11.dll", "d3d12.dll", "d3d10.dll"].iter().any(|n| has(n)) => Ok("dxgi"),
        _ if has("d3d9.dll") => Ok("d3d9"),
        _ if has("vulkan-1.dll") => bail!("{}", tr!("this game uses Vulkan, where ReShade doesn't work through Proton", "este jogo usa Vulkan, e nele o ReShade não funciona pelo Proton")),
        _ if has("opengl32.dll") => Ok("opengl32"),
        _ => Ok("dxgi"),
    }
}

/// Tests answer in the place of all the sites.
fn site(real: &str) -> String {
    let test = if cfg!(debug_assertions) { std::env::var("LINMODS_GITHUB").ok() } else { None };
    test.unwrap_or_else(|| real.into())
}

fn version() -> Result<String> {
    let tags: serde_json::Value = fetch::agent().get(&format!("{}/repos/crosire/reshade/tags", crate::loaders::github_api())).call().context(tr!("couldn't reach GitHub", "falha ao consultar o GitHub"))?.into_json()?;
    let number = tags.as_array().into_iter().flatten().filter_map(|t| t["name"].as_str()?.strip_prefix('v')).find(|v| v.split('.').all(|n| n.parse::<u32>().is_ok()));
    Ok(number.context("ReShade")?.to_string())
}

/// The .zip at the end of the installer: from its first file to the end of its list.
fn zip_in(setup: &[u8]) -> Option<&[u8]> {
    let end = setup.windows(4).rposition(|w| w == b"PK\x05\x06")?;
    let list = u32::from_le_bytes(setup.get(end + 12..end + 16)?.try_into().ok()?) as usize;
    let start = u32::from_le_bytes(setup.get(end + 16..end + 20)?.try_into().ok()?) as usize;
    // The places in the list count from the start of the .zip, or of the whole program.
    let zip = end.checked_sub(list)?.checked_sub(start)?;
    let all = setup.get(zip..end + 22)?;
    (all.starts_with(b"PK") || zip == 0).then_some(all)
}

/// Every file of a pack goes to the folder of its kind.
fn place_of(rel: &Path) -> Option<PathBuf> {
    let parts: Vec<String> = rel.iter().map(|p| p.to_string_lossy().to_string()).collect();
    let i = parts.iter().position(|p| ["shaders", "textures"].iter().any(|k| p.eq_ignore_ascii_case(k)))?;
    let kind = if parts[i].eq_ignore_ascii_case("shaders") { "Shaders" } else { "Textures" };
    (i + 1 < parts.len()).then(|| Path::new(SHADERS).join(kind).join(parts[i + 1..].iter().collect::<PathBuf>()))
}

/// The files of a pack, each with its place beside the program.
fn shaders(repo: &str, at: &str, tmp: &Path, beside: &Path, progress: &mut dyn FnMut(u64, u64)) -> Result<Vec<(PathBuf, PathBuf)>> {
    let name = repo.replace('/', "-");
    let (zip, out) = (tmp.join(format!("{name}.zip")), tmp.join(&name));
    fetch::file(&format!("{}/{repo}/archive/{at}.zip", site("https://github.com")), &zip, &Default::default(), &|| true, progress).with_context(|| tr!("couldn't download {}", "falha ao baixar {}", repo))?;
    fs::create_dir(&out)?;
    install::extract(&zip, &out)?;
    let mut files = Vec::new();
    walk(&out, &mut files);
    let files: Vec<_> = files.into_iter().filter_map(|f| Some((f.clone(), beside.join(place_of(f.strip_prefix(&out).ok()?)?)))).collect();
    if files.is_empty() {
        bail!("{}", tr!("{} isn't in the file its author published", "o {} não está no arquivo que o autor publicou", repo));
    }
    Ok(files)
}

/// Downloads and installs one of the offers. Returns what to tell the user.
pub fn get(g: &Game, name: &str, progress: &mut dyn FnMut(u64, u64)) -> Result<String> {
    let exe = program(g).with_context(|| tr!("the program of {} wasn't found in its folder", "o programa de {} não foi encontrado na pasta dele", g.steam.name))?;
    let beside = exe.parent().unwrap_or(Path::new("")).to_path_buf();
    let tmp = TempDir::new()?;
    if let Some((name, repo, at)) = PACKS.iter().find(|(n, ..)| *n == name) {
        let files = shaders(repo, at, &tmp.0, &beside, progress)?;
        install::install_files(g, name, repo, files)?;
        return Ok(tr!("{} is installed.", "{} está instalado.", name));
    }
    if proton::prefix(&g.steam).is_none_or(|p| !p.is_dir()) {
        bail!("{}", tr!("open {} once so its Windows folder is created, then try again", "abra {} uma vez para a pasta do Windows dele ser criada e tente de novo", g.steam.name));
    }
    let mut pe = Pe::open(&g.dir().join(&exe)).with_context(|| exe.display().to_string())?;
    // Stardew Valley only loads what it draws with once it is open, and that is OpenGL.
    let dll = if g.loader == Loader::Smapi { "opengl32" } else { dll_for(&pe.imports())? };
    let to = beside.join(format!("{dll}.dll"));
    if exists(&g.dir().join(Names::new(g.dir()).fit(&to))) {
        bail!("{}", tr!("there is already a {} in the folder of the game, from another mod: ReShade needs its place", "já existe um {} na pasta do jogo, de outro mod: o ReShade precisa do lugar dele", format!("{dll}.dll")));
    }
    let setup = format!("ReShade_Setup_{}.exe", version()?);
    let file = tmp.0.join("setup");
    fetch::file(&format!("{}/downloads/{setup}", site("https://reshade.me")), &file, &Default::default(), &|| true, progress).with_context(|| tr!("couldn't download {}", "falha ao baixar {}", setup))?;
    let all = fs::read(&file)?;
    let zip = zip_in(&all).with_context(|| tr!("{} isn't as the app expects it", "o {} não é como o app espera", setup))?;
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(zip))?;
    let inside = if pe.x64 { "ReShade64.dll" } else { "ReShade32.dll" };
    let own = tmp.0.join(inside);
    std::io::copy(&mut zip.by_name(inside).context(inside)?, &mut fs::File::create(&own)?)?;
    let mut files = shaders(STANDARD.0, STANDARD.1, &tmp.0, &beside, progress)?;
    files.push((own, to));
    let ini = beside.join("ReShade.ini");
    if !exists(&g.dir().join(&ini)) {
        let at = tmp.0.join("ReShade.ini");
        fs::write(&at, "[GENERAL]\r\nEffectSearchPaths=.\\reshade-shaders\\Shaders\\**\r\nTextureSearchPaths=.\\reshade-shaders\\Textures\\**\r\nPresetPath=.\\ReShadePreset.ini\r\n")?;
        files.push((at, ini));
    }
    install::install_files(g, NAME, &setup, files)?;
    proton::set_dll(&g.steam, dll, true)?;
    let done = tr!("ReShade is beside {}. In the game, the Home key opens it.", "O ReShade está ao lado do {}. No jogo, a tecla Home abre ele.", exe.display());
    Ok(match proton::install_verb(&g.steam, COMPILER) {
        Ok(()) => done,
        Err(e) => format!("{done} {}", tr!("Some effects will fail, because {COMPILER} isn't in the game's Windows folder: {e:#}", "Alguns efeitos vão falhar, porque o {COMPILER} não está na pasta do Windows do jogo: {e:#}")),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn finds_the_zip_of_the_installer() {
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        z.start_file("ReShade64.dll", zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(b"code").unwrap();
        let zip = z.finish().unwrap().into_inner();
        // A signature can come after it.
        let setup = [b"MZ program PK\x03\x04 not yet", &zip[..], b"signature"].concat();
        assert_eq!(zip_in(&setup).unwrap(), zip);
        assert!(zip_in(b"MZ nothing").is_none() && zip_in(b"PK\x05\x06").is_none());
    }

    #[test]
    fn takes_the_place_of_what_the_game_draws_with() {
        let dll = |l: &[&str]| dll_for(&l.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert_eq!(dll(&["kernel32.dll", "d3d11.dll", "d3d9.dll"]).unwrap(), "dxgi");
        assert_eq!((dll(&["d3d9.dll", "opengl32.dll"]).unwrap(), dll(&["opengl32.dll"]).unwrap(), dll(&[]).unwrap()), ("d3d9", "opengl32", "dxgi"));
        assert!(dll(&["vulkan-1.dll"]).is_err());
        let place = |p: &str| place_of(Path::new(p)).map(|p| p.display().to_string());
        assert_eq!(place("SweetFX-HEAD/Shaders/SweetFX/a.fx").unwrap(), "reshade-shaders/Shaders/SweetFX/a.fx");
        assert_eq!(place("x/textures/a.png").unwrap(), "reshade-shaders/Textures/a.png");
        assert!(place("x/README.md").is_none() && place("x/Shaders").is_none());
    }
}
