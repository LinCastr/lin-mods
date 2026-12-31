//! Plugins (.esp, .esm, .esl) of the Elder Scrolls and Fallout games: which ones the game
//! loads and in what order. The order files are read and written by libloadorder and sorted by
//! libloot, the libraries of LOOT itself, with LOOT's own lists.

use crate::deploy::exists;
use crate::games::Game;
use anyhow::{Context, Result, anyhow, bail};
use loadorder::{GameId, GameSettings, WritableLoadOrder};
use libloot::GameType;
use serde::Deserialize;
use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::path::{Path, PathBuf};

/// Games with plugins, named as LOOT names its lists.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Morrowind,
    Oblivion,
    Skyrim,
    SkyrimSe,
    SkyrimVr,
    Enderal,
    EnderalSe,
    Fallout3,
    FalloutNv,
    Fallout4,
    Fallout4Vr,
    Starfield,
    OblivionRemastered,
}

impl Kind {
    fn ids(self) -> (GameId, GameType, &'static str) {
        match self {
            Kind::Morrowind => (GameId::Morrowind, GameType::Morrowind, "morrowind"),
            Kind::Oblivion => (GameId::Oblivion, GameType::Oblivion, "oblivion"),
            Kind::Skyrim => (GameId::Skyrim, GameType::Skyrim, "skyrim"),
            Kind::SkyrimSe => (GameId::SkyrimSE, GameType::SkyrimSE, "skyrimse"),
            Kind::SkyrimVr => (GameId::SkyrimVR, GameType::SkyrimVR, "skyrimvr"),
            Kind::Enderal => (GameId::Skyrim, GameType::Skyrim, "enderal"),
            Kind::EnderalSe => (GameId::SkyrimSE, GameType::SkyrimSE, "enderal"),
            Kind::Fallout4Vr => (GameId::Fallout4VR, GameType::Fallout4VR, "fallout4vr"),
            Kind::Fallout3 => (GameId::Fallout3, GameType::Fallout3, "fallout3"),
            Kind::FalloutNv => (GameId::FalloutNV, GameType::FalloutNV, "falloutnv"),
            Kind::Fallout4 => (GameId::Fallout4, GameType::Fallout4, "fallout4"),
            Kind::Starfield => (GameId::Starfield, GameType::Starfield, "starfield"),
            Kind::OblivionRemastered => (GameId::OblivionRemastered, GameType::OblivionRemastered, "oblivion-remastered"),
        }
    }

    /// Key of the game in the registry, inside "Software", with the name of the value that has its folder.
    pub fn registry(self) -> Option<(&'static str, &'static str)> {
        const FOLDER: &str = "Installed Path";
        Some(match self {
            Kind::Oblivion => (r"Bethesda Softworks\\Oblivion", FOLDER),
            Kind::Skyrim => (r"Bethesda Softworks\\Skyrim", FOLDER),
            Kind::SkyrimSe => (r"Bethesda Softworks\\Skyrim Special Edition", FOLDER),
            Kind::SkyrimVr => (r"Bethesda Softworks\\Skyrim VR", FOLDER),
            Kind::Enderal => (r"SureAI\\Enderal", "Install_Path"),
            Kind::EnderalSe => (r"SureAI\\EnderalSE", "Install_Path"),
            Kind::Fallout3 => (r"Bethesda Softworks\\Fallout3", FOLDER),
            Kind::FalloutNv => (r"Bethesda Softworks\\FalloutNV", FOLDER),
            Kind::Fallout4 => (r"Bethesda Softworks\\Fallout4", FOLDER),
            Kind::Fallout4Vr => (r"Bethesda Softworks\\Fallout 4 VR", FOLDER),
            Kind::Morrowind | Kind::Starfield | Kind::OblivionRemastered => return None,
        })
    }

    /// Folder in AppData/Local. The GOG and Epic versions of some games have their own.
    fn local_dirs(self) -> &'static [&'static str] {
        match self {
            Kind::Oblivion => &["Oblivion"],
            Kind::Skyrim => &["Skyrim"],
            Kind::SkyrimSe => &["Skyrim Special Edition", "Skyrim Special Edition GOG", "Skyrim Special Edition EPIC"],
            Kind::SkyrimVr => &["Skyrim VR"],
            Kind::Enderal => &["enderal", "enderal GOG"],
            Kind::EnderalSe => &["Enderal Special Edition", "Enderal Special Edition GOG"],
            Kind::Fallout4Vr => &["Fallout4VR"],
            Kind::Fallout3 => &["Fallout3"],
            Kind::FalloutNv => &["FalloutNV", "FalloutNV_Epic"],
            Kind::Fallout4 => &["Fallout4", "Fallout4 EPIC"],
            Kind::Starfield => &["Starfield"],
            // It keeps the order beside the plugins.
            Kind::OblivionRemastered => &["Oblivion Remastered"],
            Kind::Morrowind => &[],
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Plugin {
    pub name: String,
    pub active: bool,
    /// The game always loads it (its own files): can't be turned off.
    pub fixed: bool,
    /// Plugins it needs that aren't on. The game closes at the start without them.
    pub missing: Vec<String>,
}

pub fn kind(g: &Game) -> Option<Kind> {
    g.def.filter(|_| g.loader == crate::games::Loader::Files)?.plugins
}

pub fn is_vr(g: &Game) -> bool {
    matches!(kind(g), Some(Kind::SkyrimVr | Kind::Fallout4Vr))
}

/// Plugins in the game's folder now, in lower case.
pub fn present(g: &Game) -> BTreeSet<String> {
    let is_plugin = |n: &String| [".esp", ".esm", ".esl"].iter().any(|e| n.ends_with(e));
    kind(g).into_iter().flat_map(|_| fs::read_dir(g.mods_dir())).flatten().flatten().map(|e| e.file_name().to_string_lossy().to_lowercase()).filter(is_plugin).collect()
}

/// The Windows user's folder in the game's prefix, once the game was opened.
pub fn user_dir(g: &Game) -> Option<PathBuf> {
    let users = crate::proton::prefix(&g.steam)?.join("drive_c/users");
    // Proton's user is always "steamuser"; Wine uses the login name.
    let mut names: Vec<PathBuf> = fs::read_dir(&users).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.file_name().is_some_and(|n| n != "Public") && p.is_dir()).collect();
    names.sort_by_key(|p| p.file_name().is_some_and(|n| n != "steamuser"));
    Some(names.into_iter().next().unwrap_or_else(|| users.join("steamuser")))
}

/// Where the game keeps its order: AppData/Local/<game> in the prefix.
fn local_dir(g: &Game, kind: Kind) -> Result<PathBuf> {
    // The list is in the game's own settings, and without them there is nothing to write it in.
    if kind == Kind::Morrowind {
        if !exists(&g.dir().join("Morrowind.ini")) {
            bail!("{}", tr!("open {} once so it writes its settings, then try again", "abra {} uma vez para ele criar as configurações e tente de novo", g.steam.name));
        }
        return Ok(g.dir().to_path_buf());
    }
    let Some(user) = user_dir(g) else {
        bail!("{}", tr!("open {} once so its Windows folder is created, then try again", "abra {} uma vez para a pasta do Windows dele ser criada e tente de novo", g.steam.name));
    };
    let local = user.join("AppData/Local");
    let dirs = kind.local_dirs();
    Ok(local.join(dirs.iter().find(|d| local.join(d).is_dir()).unwrap_or(&dirs[0])))
}

fn open(g: &Game) -> Result<Box<dyn WritableLoadOrder + Send + Sync>> {
    let kind = kind(g).with_context(|| tr!("{} has no plugins", "{} não tem plugins", g.steam.name))?;
    let local = local_dir(g, kind)?;
    // Windows doesn't tell plugins.txt from Plugins.txt; the library does.
    for e in fs::read_dir(&local).into_iter().flatten().flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        if name != "Plugins.txt" && name.eq_ignore_ascii_case("Plugins.txt") && !local.join("Plugins.txt").exists() {
            fs::rename(e.path(), local.join("Plugins.txt"))?;
        }
    }
    let mut order = GameSettings::with_local_path(kind.ids().0, g.dir(), &local)?.into_load_order();
    order.load()?;
    // The older games only load what is in the file, their own masters included, and it is the
    // launcher that writes it. Without it, start as the launcher does.
    if !order.game_settings().active_plugins_file().exists() {
        let masters: Vec<String> = order.plugin_names().into_iter().filter(|n| n.to_lowercase().ends_with(".esm")).map(String::from).collect();
        for m in masters.iter().filter(|m| !order.is_active(m)).cloned().collect::<Vec<_>>() {
            order.activate(&m)?;
        }
    }
    Ok(order)
}

/// Every plugin in the game, in load order.
pub fn list(g: &Game) -> Result<Vec<Plugin>> {
    let order = open(g)?;
    let kind = kind(g).context("plugins")?;
    let names = order.plugin_names();
    let mut game = libloot::Game::with_local_path(kind.ids().1, g.dir(), &local_dir(g, kind)?)?;
    game.load_plugin_headers(&names.iter().map(Path::new).collect::<Vec<_>>())?;
    let missing = |n: &str| -> Vec<String> {
        let masters = game.plugin(n).and_then(|p| p.masters().ok()).unwrap_or_default();
        masters.into_iter().filter(|m| !order.is_active(m)).collect()
    };
    Ok(names
        .iter()
        .map(|n| Plugin { name: n.to_string(), active: order.is_active(n), fixed: order.game_settings().is_implicitly_active(n), missing: missing(n) })
        .collect())
}

/// A mod and one whose plugin its own plugins need. Empty when the game has no plugins.
pub fn links(g: &Game) -> Vec<(String, String)> {
    let run = || -> Result<Vec<(String, String)>> {
        let Some(k) = kind(g) else { return Ok(Vec::new()) };
        let recs = crate::records::load(g.steam.appid);
        let owner: HashMap<String, String> = recs
            .mods
            .iter()
            .filter(|r| r.off.is_none())
            .flat_map(|r| r.files.iter().filter_map(|f| Some((Path::new(f).file_name()?.to_string_lossy().to_lowercase(), crate::mods::id_of(r)))))
            .collect();
        let order = open(g)?;
        let names = order.plugin_names();
        let mut game = libloot::Game::with_local_path(k.ids().1, g.dir(), &local_dir(g, k)?)?;
        game.load_plugin_headers(&names.iter().map(Path::new).collect::<Vec<_>>())?;
        let mut out = Vec::new();
        for n in names {
            let Some(id) = owner.get(&n.to_lowercase()) else { continue };
            for m in game.plugin(n).and_then(|p| p.masters().ok()).unwrap_or_default() {
                out.extend(owner.get(&m.to_lowercase()).map(|needs| (id.clone(), needs.clone())));
            }
        }
        Ok(out)
    };
    // Before the first run there is no list of plugins yet: they are taken as independent.
    run().unwrap_or_default()
}

pub fn set_active(g: &Game, name: &str, on: bool) -> Result<()> {
    let mut order = open(g)?;
    let real = order.plugin_names().into_iter().find(|n| n.eq_ignore_ascii_case(name)).map(String::from);
    let name = real.with_context(|| tr!("plugin not found: {name}", "plugin não encontrado: {name}"))?;
    if on { order.activate(&name)? } else { order.deactivate(&name)? }
    Ok(order.save()?)
}

/// After a mod was installed or turned on: its plugins, the ones that weren't `before`, are
/// turned on too. One that was already there stays as the user left it.
pub fn turn_on_new(g: &Game, before: &BTreeSet<String>) -> Result<()> {
    let new: Vec<String> = present(g).difference(before).cloned().collect();
    if new.is_empty() {
        return Ok(());
    }
    let mut order = open(g)?;
    let names: Vec<String> = order.plugin_names().into_iter().filter(|n| new.contains(&n.to_lowercase())).map(String::from).collect();
    for n in names {
        order.activate(&n)?;
    }
    Ok(order.save()?)
}

/// The load order and which plugins are on, for a profile. None before the game was opened.
pub fn order(g: &Game) -> Option<Vec<(String, bool)>> {
    let k = kind(g)?;
    if !local_dir(g, k).is_ok_and(|d| d.is_dir()) {
        return None;
    }
    match open(g) {
        Ok(o) => Some(o.plugin_names().into_iter().map(|n| (n.to_string(), o.is_active(n))).collect()),
        Err(e) => {
            crate::log::line(&format!("plugins of {}: {e:#}", g.steam.name));
            None
        }
    }
}

/// Puts back what `order` had returned. A plugin it didn't have goes after the ones it follows
/// now (a master) or to the end.
pub fn set_order(g: &Game, saved: &[(String, bool)]) -> Result<()> {
    let mut order = open(g)?;
    let now: Vec<String> = order.plugin_names().into_iter().map(String::from).collect();
    let real = |name: &str| now.iter().find(|n| n.eq_ignore_ascii_case(name)).cloned();
    let saved: Vec<(String, bool)> = saved.iter().filter_map(|(n, on)| Some((real(n)?, *on))).collect();
    // Off first: the game has a limit of plugins that are on.
    for on in [false, true] {
        for (n, _) in saved.iter().filter(|(n, s)| *s == on && order.is_active(n) != on && !order.game_settings().is_implicitly_active(n)).collect::<Vec<_>>() {
            if on { order.activate(n)? } else { order.deactivate(n)? }
        }
    }
    order.save()?;
    let mut names: Vec<String> = saved.into_iter().map(|(n, _)| n).collect();
    let new: Vec<&String> = now.iter().filter(|n| !names.contains(n)).collect();
    if !new.is_empty() {
        let kind = kind(g).context("plugins")?;
        let mut game = libloot::Game::with_local_path(kind.ids().1, g.dir(), &local_dir(g, kind)?)?;
        game.load_plugin_headers(&new.iter().map(Path::new).collect::<Vec<_>>())?;
        for n in new {
            let before = now.iter().take_while(|p| *p != n).last();
            let at = match before.and_then(|b| names.iter().position(|p| p == b)) {
                _ if !game.plugin(n).is_some_and(|p| p.is_master()) => names.len(),
                Some(i) => i + 1,
                None => 0,
            };
            names.insert(at, n.clone());
        }
    }
    if names != now {
        order.set_load_order(&names.iter().map(String::as_str).collect::<Vec<_>>())?;
        order.save()?;
    }
    Ok(())
}

/// Moves a plugin to the place `to` (from 0) of the load order.
pub fn move_to(g: &Game, name: &str, to: usize) -> Result<()> {
    let mut order = open(g)?;
    let mut names: Vec<String> = order.plugin_names().into_iter().map(String::from).collect();
    let i = names.iter().position(|n| n.eq_ignore_ascii_case(name)).with_context(|| tr!("plugin not found: {name}", "plugin não encontrado: {name}"))?;
    let moved = names.remove(i);
    names.insert(to.min(names.len()), moved);
    order.set_load_order(&names.iter().map(String::as_str).collect::<Vec<_>>())?;
    Ok(order.save()?)
}

/// After a mod left: its plugins leave the game's list.
pub fn tidy(g: &Game) {
    let run = || -> Result<()> {
        if let Some(k) = kind(g)
            && local_dir(g, k)?.is_dir()
        {
            open(g)?.save()?;
        }
        Ok(())
    };
    if let Err(e) = run() {
        crate::log::line(&format!("plugins of {}: {e:#}", g.steam.name));
    }
}

/// Version of the lists that this version of libloot reads.
const LISTS: &str = "v0.29";
/// The last ones that the lists of the VR games have.
const OLD_LISTS: &str = "v0.21";

/// LOOT's list for the game, downloaded at most once a day. Without network, the last one.
fn download(repo: &str, file: &str) -> Result<PathBuf> {
    let path = crate::meta::cache_root().join("loot").join(repo).join(file);
    let fresh = fs::metadata(&path).and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|e| e.as_secs() < 24 * 3600));
    if fresh {
        return Ok(path);
    }
    let lists = if repo.ends_with("vr") { OLD_LISTS } else { LISTS };
    let url = format!("https://raw.githubusercontent.com/loot/{repo}/{lists}/{file}");
    let get = || -> Result<()> {
        let text = crate::loaders::agent().get(&url).timeout(std::time::Duration::from_secs(30)).call()?.into_string()?;
        fs::create_dir_all(path.parent().unwrap())?;
        let tmp = path.with_extension("part");
        fs::write(&tmp, text)?;
        Ok(fs::rename(&tmp, &path)?)
    };
    match get() {
        Err(e) if !path.is_file() => Err(e.context(tr!("couldn't download LOOT's list", "não deu para baixar a lista do LOOT"))),
        _ => Ok(path),
    }
}

/// Puts the plugins in the order LOOT suggests. Returns how many moved.
pub fn sort(g: &Game) -> Result<usize> {
    let kind = kind(g).with_context(|| tr!("{} has no plugins", "{} não tem plugins", g.steam.name))?;
    let (_, game_type, repo) = kind.ids();
    let list = download(repo, "masterlist.yaml")?;
    let prelude = download("prelude", "prelude.yaml")?;
    let before = self::list(g)?.into_iter().map(|p| (p.name, p.active)).collect();
    let moved = sort_with(g, game_type, &local_dir(g, kind)?, &list, &prelude)?;
    if moved > 0 {
        keep_order(g, Some(before))?;
    }
    Ok(moved)
}

fn keep_order(g: &Game, order: Option<Vec<(String, bool)>>) -> Result<()> {
    let _lock = crate::records::lock(g.steam.appid)?;
    let mut recs = crate::records::load(g.steam.appid);
    recs.before_sort = order;
    crate::records::save(g.steam.appid, &recs)
}

pub fn can_undo(g: &Game) -> bool {
    crate::records::load(g.steam.appid).before_sort.is_some()
}

/// Puts the plugins as they were before LOOT sorted them.
pub fn undo_sort(g: &Game) -> Result<()> {
    let before = crate::records::load(g.steam.appid).before_sort.with_context(|| tr!("there is no order to go back to", "não há uma ordem para voltar"))?;
    // One that was turned on or off since then stays so.
    let now: HashMap<String, bool> = list(g)?.into_iter().map(|p| (p.name, p.active)).collect();
    set_order(g, &before.into_iter().filter_map(|(n, _)| now.get(&n).copied().map(|on| (n, on))).collect::<Vec<_>>())?;
    keep_order(g, None)
}

fn sort_with(g: &Game, game_type: GameType, local: &Path, list: &Path, prelude: &Path) -> Result<usize> {
    let mut game = libloot::Game::with_local_path(game_type, g.dir(), local)?;
    game.database().write().map_err(|_| anyhow!("database"))?.load_masterlist_with_prelude(list, prelude)?;
    game.load_current_load_order_state()?;
    let before: Vec<String> = game.load_order().into_iter().map(String::from).collect();
    let names: Vec<&str> = before.iter().map(String::as_str).collect();
    let paths: Vec<&Path> = names.iter().map(Path::new).collect();
    game.load_plugins(&paths)?;
    let after = game.sort_plugins(&names)?;
    let moved = before.iter().zip(&after).filter(|(a, b)| a != b).count();
    if moved > 0 {
        game.set_load_order(&after.iter().map(String::as_str).collect::<Vec<_>>())?;
    }
    Ok(moved)
}
/// What LOOT says about a plugin.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Notes {
    /// How much it matters (0: to know, 1: a warning, 2: an error), and the text. The worst ones first.
    pub list: Vec<(u8, String)>,
    /// It has leftovers that xEdit takes out by itself.
    pub dirty: bool,
}

/// LOOT's notes on the plugins that are on, by their name in lower case. Downloads its list at most once a day.
pub fn notes(g: &Game) -> Result<HashMap<String, Notes>> {
    use libloot::metadata::{File, MessageContent, MessageType, select_message_content};
    use libloot::{EvalMode, MergeMode};
    let kind = kind(g).with_context(|| tr!("{} has no plugins", "{} não tem plugins", g.steam.name))?;
    let (_, game_type, repo) = kind.ids();
    let (list, prelude) = (download(repo, "masterlist.yaml")?, download("prelude", "prelude.yaml")?);
    let mut game = libloot::Game::with_local_path(game_type, g.dir(), &local_dir(g, kind)?)?;
    game.database().write().map_err(|_| anyhow!("database"))?.load_masterlist_with_prelude(&list, &prelude)?;
    game.load_current_load_order_state()?;
    let names: Vec<String> = game.load_order().into_iter().map(String::from).collect();
    // Whole: what is dirty is known by the sum of the file.
    game.load_plugins(&names.iter().map(Path::new).collect::<Vec<_>>())?;
    let database = game.database();
    let database = database.read().map_err(|_| anyhow!("database"))?;
    let language = crate::i18n::LANGS[crate::i18n::index() as usize].1;
    let say = |c: &[MessageContent]| select_message_content(c, language).map(|c| plain(c.text())).unwrap_or_default();
    let mut fit = crate::deploy::Names::new(&g.mods_dir());
    let mut out = HashMap::new();
    for n in names.iter().filter(|n| game.is_plugin_active(n)) {
        let Some(m) = database.plugin_metadata(n, MergeMode::WithoutUserMetadata, EvalMode::Evaluate)? else { continue };
        let mut notes = Notes::default();
        let mut is_there = |f: &File| {
            let name = f.name().as_str();
            match names.iter().find(|n| n.eq_ignore_ascii_case(name)) {
                Some(n) => game.is_plugin_active(n),
                // Some are files beside the folder of the mods ("../skse64_loader.exe").
                None => exists(&g.mods_dir().join(fit.fit(Path::new(name)))),
            }
        };
        let with = |text: String, f: &File| match say(f.detail()) {
            d if d.is_empty() => text,
            d => format!("{text}. {d}"),
        };
        let name = |f: &File| plain(f.display_name().unwrap_or(f.name().as_str()));
        for f in m.requirements() {
            if !is_there(f) {
                notes.list.push((2, with(tr!("It needs {}", "Precisa de {}", name(f)), f)));
            }
        }
        for f in m.incompatibilities() {
            if is_there(f) {
                notes.list.push((2, with(tr!("It doesn't work together with {}", "Não funciona junto com {}", name(f)), f)));
            }
        }
        for d in m.dirty_info() {
            let (same, gone, meshes) = (d.itm_count(), d.deleted_reference_count(), d.deleted_navmesh_count());
            let mut what = Vec::new();
            if same > 0 {
                what.push(tr!("{same} records equal to the game's", "{same} registros iguais aos do jogo"));
            }
            if gone > 0 {
                what.push(tr!("{gone} deleted references", "{gone} referências apagadas"));
            }
            if meshes > 0 {
                what.push(tr!("{meshes} deleted navigation meshes, which only its author can fix", "{meshes} malhas de navegação apagadas, que só o autor pode corrigir"));
            }
            notes.dirty |= same + gone > 0;
            let text = tr!("It has leftovers of its making: {}", "Tem sobras de quando foi feito: {}", what.join(", "));
            let detail = say(d.detail());
            notes.list.push((1, if detail.is_empty() { text } else { format!("{text}. {detail}") }));
        }
        for t in m.messages() {
            let level = match t.message_type() {
                MessageType::Error => 2,
                MessageType::Warn => 1,
                MessageType::Say => 0,
            };
            notes.list.push((level, say(t.content())));
        }
        notes.list.retain(|(_, t)| !t.is_empty());
        notes.list.sort_by_key(|(level, _)| std::cmp::Reverse(*level));
        if !notes.list.is_empty() {
            out.insert(n.to_lowercase(), notes);
        }
    }
    Ok(out)
}

/// The texts of the lists have marks of Markdown: only the words, with the addresses after them.
fn plain(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(i) = rest.find('[') {
        let link = || {
            let (name, after) = rest[i + 1..].split_once("](")?;
            let (address, after) = after.split_once(')')?;
            (!name.contains('[')).then_some((name, address, after))
        };
        out += &rest[..i];
        match link() {
            Some((name, address, after)) => {
                out += &if address.starts_with("http") && name != address { format!("{name} ({address})") } else { name.to_string() };
                rest = after;
            }
            None => {
                out.push('[');
                rest = &rest[i + 1..];
            }
        }
    }
    (out + rest).replace(['`', '*'], "").replace("\\_", "_").trim().to_string()
}

/// Takes the leftovers out of a plugin with xEdit, which works by itself and closes. It keeps a copy of the plugin.
pub fn clean(g: &Game, name: &str) -> Result<bool> {
    let list = list(g)?;
    let p = list.iter().find(|p| p.name.eq_ignore_ascii_case(name)).with_context(|| tr!("no such plugin: {name}", "não existe esse plugin: {name}"))?;
    let edit = crate::tools::list(g).into_iter().find(|t| t.name.ends_with("Edit"));
    let mut edit = edit.with_context(|| tr!("xEdit isn't here yet: get it in the Tools tab", "o xEdit ainda não está aqui: baixe ele na aba Ferramentas"))?;
    edit.args.extend(["-QAC", "-autoexit", "-autoload", &p.name].map(String::from));
    let at = g.mods_dir().join(&p.name);
    let before = fs::read(&at)?;
    crate::tools::run(g, &edit)?;
    let changed = fs::read(&at)? != before;
    if changed {
        let _lock = crate::records::lock(g.steam.appid)?;
        crate::sums::refresh(g, &format!("{}/{}", g.mods_rel(), p.name))?;
    }
    Ok(changed)
}

