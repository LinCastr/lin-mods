// First, so `tr!` is visible in every module below.
#[macro_use]
mod i18n;
mod aliases;
mod archive;
mod backups;
mod before;
mod bethesda;
mod bnd;
mod bsa;
mod broken;
mod browse;
mod catalog;
mod collections;
mod compare;
mod config;
mod crash;
mod curated;
mod darktide;
mod dcx;
mod defs;
mod deploy;
mod deps;
mod desktop;
mod diagnose;
mod downloads;
mod dragonage;
mod events;
mod extender;
mod fetch;
mod files;
mod folders;
mod follow;
mod fomod;
mod gallery;
mod gamebanana;
mod games;
mod generated;
mod github;
mod gui;
mod hades;
mod health;
mod hunt;
mod install;
mod ipc;
mod join;
mod json;
mod labels;
mod larian;
mod launchers;
mod load_order;
mod loaders;
mod log;
mod lsf;
mod me3;
mod meta;
mod migrate;
mod mod_settings;
mod mistria;
mod mods;
mod news;
mod needs;
mod nexus;
mod nexus_account;
mod nexus_login;
mod openmw;
mod order;
mod partners;
mod organizer;
mod paradox;
mod packs;
mod patches;
mod pe;
mod play;
mod plugins;
mod problems;
mod profile_code;
mod profiles;
mod proton;
mod r2modman;
mod rdr2;
mod records;
mod redmod;
mod regulation;
mod reloaded;
mod repak;
mod reshade;
mod rimworld;
mod sets;
mod shinryu;
mod shortcuts;
mod start;
mod steam;
mod sums;
mod texts;
mod theme;
mod thunderstore;
mod tmod;
mod tools;
mod update;
mod vdf;
mod versions;
mod wabbajack;
mod web;
mod without;
mod witcher;
mod worked;
mod workshop;

use anyhow::{Context, Result, bail};
use std::path::Path;

const USAGE: &str = "usage:
  linmods                        open the window
  open <game> [profile]           open the window on a game, going to a profile first
  --json <command>                the answer for other programs: games, mods, conflicts, profiles,
                                  plugins and search
  update                          update the app itself (the builds from the releases page)
  --version                       show the version

Mods
  mods <game>                     list a game's mods
  install [--replace] [--clean] [--get] [--option <group>=<option>]... <game> <file.zip|.7z|.rar>...
                                  --replace: go ahead when it replaces another mod's files
                                  (they come back when this mod is removed)
                                  --clean: another version of a mod that is installed; the
                                  files that only the installed one has go away
                                  --get: also download what the mod needs (Reloaded-II)
                                  --option: answer a mod's installer (FOMOD); the options
                                  you don't name are the ones it suggests
  enable|disable <game> <mod>
  remove <game> <mod>             send it to the trash
  conflicts <game>                files that more than one mod has, and whose is in use
  conflicts <game> <address>      what a file of the Nexus would replace, before downloading it,
                                  and the DLC that it needs
  prefer <game> <mod> <other>     use the first mod's copies instead of the other's
  config <game> [<file> [<setting> <value>]]
                                  list or change the mods' settings
  order <game> [<mod> <place>]    list who wins (the first one), or move a mod. In RimWorld, the order
                                  that the game loads them in
  order <game> reset              RimWorld: forget what was moved by hand
  order <game> from <file>        Baldur's Gate 3: the order of a save (.lsv), a modsettings.lsx or a
                                  .json of BG3 Mod Manager
  scripts <game> [join|apart]     The Witcher 3 (scripts), ELDEN RING, Nightreign and
                                  Armored Core VI: list what was joined
                                  from several mods, or say if it should be
  files <game> <mod>              list a mod's files
  files <game> <mod> on|off <file>
                                  turn a single file on or off
  versions <game> <mod> [version] list a mod's versions, or change to one of them
  profiles <game>                 list the profiles; * is the one in use
  profiles <game> new [--empty] <name>
                                  start a profile with the mods that are on (or none)
  profiles <game> use|delete <name>
  profiles <game> menu on|off     an entry in the applications menu that opens the game with the
                                  profile in use
  profiles <game> steam on|off    the same in the Steam library, as a game of its own
  profiles <game> compare <name>|<code>|<file.r2z>
                                  what is on here and not there, and the other way around
  profiles <game> follow [update|off]
                                  what changed in the list that the profile was imported from,
                                  when it came from an address; bring it, or stop following it
  play <game> [profile]           open the game, going to the profile first
  play <game> --without-mods      open it once without mods, which come back when it closes
  play <game> --log               open it once with Proton's log on, and say where the log is
  start <game> [<name> on|off]    what goes along when the game starts (GameMode, MangoHud,
                                  Gamescope), and the launch option for Steam with it
  steam-updates <game> [on-launch|default]
                                  whether Steam only updates the game when it is opened
  profiles <game> rename <name> <new name>
  saves <game> [copy | use <n>]   list the copies of the saves, make one, or go back to one
  plugins <game>                  list the plugins (.esp, .esm, .esl) in load order
  plugins <game> on|off <plugin>  turn a plugin on or off
  plugins <game> sort|undo        put them in the order LOOT suggests, or as they were before it
  plugins <game> notes            what LOOT says about the plugins that are on
  plugins <game> clean <plugin>   take the leftovers out of a plugin with xEdit
  generated <game>                list the files that mods created while you played
  check <game>                    find the files of the mods that are gone, or changed since
  restore <game>                  send everything the app installed to the trash
  deps <game>                     list missing dependencies (SMAPI, and the Nexus with a key)
  workshop <game>                 what Steam keeps for a game, from the Steam Workshop
  workshop <game> <mod> on|off    turn a mod of the Workshop on or off (tModLoader, RimWorld)
  workshop <game> sort            put the mods in the order that they ask for (RimWorld)
  worked <game> yes|no            print the address of a form to say that mods work in a game, or not
  updates <game>                  check the game's mods for new versions
  news <game> <mod>               what its author says that changed since the installed version
  keep <game> <mod> on|off        leave a mod in the version it is, without notices of new ones
  endorse <game> <mod> on|off     endorse a mod of the Nexus with your account
  track <game> <mod> on|off       track a mod of the Nexus with your account
  search <game> <site> [words]    search mods on a site: nexus, ts (Thunderstore), gb (GameBanana), hexium,
                                  or list (CKAN, ficsit.app, Modlinks, BeatMods or Geode, by the game)
  ts install <game> <package>     install a Thunderstore package and its dependencies
                                  (Owner-Name[-1.2.3], a thunderstore.io page or ror2mm:// link;
                                  hexium:Owner-Name or its page for the ones of Hexium)
  gb install <game> <mod> [file]  install a mod from GameBanana (its address or number)
  gh install <game> <repository> [file]
                                  install a mod from the releases of a repository on GitHub
  list install <game> <name>      install a mod of the game's own list and what it needs
  tools <game> [get <name> | add <file> [options] | run <name> | remove <name>]
                                  programs that run in the game's Windows (xEdit, DynDOLOD...)
  collection <game> <address> [install]
                                  list what is missing of a Nexus collection, or install it (Premium)
  lists <game> [<name> get]       lists of Wabbajack's gallery for this game, or download one
  wabbajack <game> <file.wabbajack> [install]
                                  say what a list of Wabbajack has, or install it in a new profile
  share <game> <file.r2z> [--saves]
                                  save the profile in use to a file, for somebody else or, with
                                  your saves, for another computer
  profile <game> <code> [--new]   install the mods of a profile code, file or address (.r2z), here or in a
                                  new profile
  mo2 <game> <folder> [import]    say what a folder of Mod Organizer 2 has on, or copy it to a new
                                  profile (of the profile in use there, or of the folder of another)
  r2modman                        list r2modman profiles of installed games
  r2modman import <game> [profile]
                                  copy an r2modman profile (with BepInEx) into the game

Games
  games                           list games with a mod loader
  games update                    download the list of games the app knows
  others                          list Heroic, Lutris, Bottles and Faugus games
  unity                           list Unity games without a loader
  add <game>                      add an Unreal Engine game that the app doesn't know
  loader <game> melonloader|bepinex|smapi
                                  install a mod loader
  problems <game>                 mods that did not load in the last run, and why, and files of
                                  mods that are gone
  hunt <game> [yes|no|stop]       find the mod that breaks the game, half of them at a time
  diagnose [game]                 text about the system and a game, for bug reports
  fix <game>                      make Proton load the game's mod loader
  vcrun <game>                    install the Visual C++ runtime in the game's prefix

<game> is the number shown in the lists (the Steam AppID) or part of the name.";

fn game(q: &str) -> Result<games::Game> {
    games::find(q).with_context(|| format!("game not found (or it has no mod loader): {q}"))
}

/// The ID of the mod that somebody wrote, which may be the name that `mods` shows.
fn mod_id(g: &games::Game, q: &str) -> String {
    let all = mods::list(g);
    let mut named = all.iter().filter(|m| m.name.eq_ignore_ascii_case(q));
    match (all.iter().any(|m| m.id == q), named.next(), named.next()) {
        (false, Some(m), None) => m.id.clone(),
        _ => q.into(),
    }
}

/// Without a launcher every list is empty; say why instead of printing nothing.
fn require_launcher() -> Result<()> {
    if steam::steam_roots().is_empty() && launchers::installed_games().is_empty() {
        bail!("{}", tr!("Steam not found (looked in ~/.local/share/Steam, ~/.steam and the Flatpak folder)", "Steam não encontrada (procurei em ~/.local/share/Steam, ~/.steam e na pasta do Flatpak)"));
    }
    Ok(())
}

fn run(args: &[String]) -> Result<()> {
    // The Portuguese command names from the first versions still work.
    let cmd = match args[0].as_str() {
        "jogos" => "games",
        "instalar" => "install",
        "ligar" => "enable",
        "desligar" => "disable",
        "remover" => "remove",
        other => other,
    };
    let rest: Vec<&str> = args[1..].iter().map(String::as_str).collect();
    match (cmd, rest.as_slice()) {
        ("help" | "-h" | "--help", _) => println!("{USAGE}"),
        ("update", []) => match update::run()? {
            Some(v) => println!("{}", tr!("linmods {v} was installed.", "O linmods {v} foi instalado.")),
            None => println!("{}", tr!("This is the latest version.", "Esta é a versão mais recente.")),
        },
        ("games", ["update"]) => defs::update()?,
        ("games", []) => {
            require_launcher()?;
            for p in defs::problems() {
                eprintln!("{p}");
            }
            let list = games::moddable_games();
            if list.is_empty() {
                println!("{}", tr!("No game with a mod loader. `linmods unity` lists Unity games that can get one.", "Nenhum jogo com loader de mods. `linmods unity` lista os jogos Unity que podem receber um."));
            }
            for g in list {
                let state = match g.installed_loader {
                    Some(_) => g.kind(),
                    None => format!("{} not installed", g.loader.label()),
                };
                let proton = if g.steam.uses_proton() { " · Proton" } else { "" };
                let from = g.steam.other.as_ref().map(|o| format!(" · {}", o.name)).unwrap_or_default();
                println!("{:>10}  {}  [{state}{proton}{from}]", g.steam.appid, g.steam.name);
            }
        }
        ("mods", [q]) => {
            let g = game(q)?;
            let list = mods::list(&g);
            if list.is_empty() {
                println!("{}", tr!("No mods installed.", "Nenhum mod instalado."));
            }
            if me3::missing(&g) {
                println!("{}", tr!("me3 is missing, and the mods need it: linmods loader {} me3", "Falta o me3, e os mods precisam dele: linmods loader {} me3", g.steam.appid));
            }
            for n in g.missing() {
                println!("{}", tr!("{} is missing, and some mods need it: {}", "Falta o {}, e alguns mods precisam dele: {}", n.name, n.page));
            }
            for m in list {
                let on = if m.enabled { "on " } else { "off" };
                let ver = m.version.map(|v| format!(" {v}")).unwrap_or_default();
                let by = m.author.map(|a| format!(" — {a}")).unwrap_or_default();
                println!("{on}  {}{ver}{by}   ({})", m.name, m.id);
            }
        }
        ("mods", [q, "--text"]) => print!("{}", mods::as_text(&game(q)?)),
        ("play", [q, "--without-mods"]) => without::play(&game(q)?, || {})?,
        ("play", [q, "--log"]) => println!("{}", start::with_log(&game(q)?)?.display()),
        ("start", [q]) => {
            let g = game(q)?;
            for e in start::extras(&g, &start::line(&g)) {
                let there = if e.there { String::new() } else { tr!(" (not installed on this system)", " (não está instalado neste sistema)") };
                println!("{}  {:<10} {}{there}", if e.on { "on " } else { "off" }, e.key, e.what);
            }
        }
        ("start", [q, key, on @ ("on" | "off")]) => {
            let g = game(q)?;
            let line = start::with(&g, &start::line(&g), key, *on == "on")?;
            if start::ours(&g) {
                start::save(&g, &line)?;
            } else {
                println!("{}", tr!("Put this in the game's launch options on Steam:", "Coloque isto nas opções de inicialização do jogo na Steam:"));
                println!("{line}");
            }
        }
        ("steam-updates", [q]) => match game(q)?.steam.waits_to_update() {
            Some(true) => println!("{}", tr!("Steam only updates it when it is opened.", "A Steam só atualiza quando ele é aberto.")),
            Some(false) => println!("{}", tr!("Steam updates it by itself.", "A Steam atualiza ele sozinha.")),
            None => println!("{}", tr!("Steam doesn't say when it updates it.", "A Steam não diz quando atualiza ele.")),
        },
        ("steam-updates", [q, how @ ("on-launch" | "default")]) => start::wait_to_update(&game(q)?, *how == "on-launch")?,
        ("play", [q, name @ ..]) if name.len() < 2 => {
            let g = game(q)?;
            let done = play::with_profile(&g, name.first().copied().unwrap_or(&profiles::names(&g)[0]));
            // The entries of the applications menu have no terminal.
            done.inspect_err(|e| gui::tell(&format!("{}: {e:#}", g.steam.name)))?;
        }
        ("profiles", [q, "menu", on @ ("on" | "off")]) => profiles::set_in_menu(&game(q)?, *on == "on")?,
        ("profiles", [q, "steam", on @ ("on" | "off")]) => profiles::set_in_steam(&game(q)?, *on == "on")?,
        ("install", [_, _, ..]) => {
            let mut how = install::How::default();
            let mut options = Vec::new();
            let mut args = rest.as_slice();
            loop {
                match args {
                    ["--replace", more @ ..] => (how.replace, args) = (true, more),
                    ["--clean", more @ ..] => (how.fresh, args) = (true, more),
                    ["--get", more @ ..] => (how.get, args) = (true, more),
                    ["--option", o, more @ ..] => {
                        let (g, o) = o.split_once('=').context("--option <group>=<option>")?;
                        options.push((g.trim().to_string(), o.trim().to_string()));
                        args = more;
                    }
                    _ => break,
                }
            }
            let [q, files @ ..] = args else { bail!("{USAGE}") };
            if files.is_empty() {
                bail!("{USAGE}");
            }
            let g = game(q)?;
            for f in files {
                let install = |how: &install::How| install::install_archive(&g, Path::new(f), None, None, how);
                let mut result = install(&how);
                if let Some(c) = result.as_ref().err().and_then(|e| e.downcast_ref::<fomod::Choose>()) {
                    let choices = c.module.choose(&c.before, &options, &|f| install::has_file(&g, f))?;
                    println!("{}", tr!("Options: {}", "Opções: {}", c.module.describe(&choices).join(", ")));
                    result = install(&install::How { choices: Some(choices), ..how.clone() });
                }
                let rec = match result {
                    Err(e) if e.is::<install::Conflict>() => bail!("{f}: {e:#}\n{}", tr!("Nothing was installed. To replace them, use `install --replace`; they come back when this mod is removed.", "Nada foi instalado. Para substituir, use `install --replace`; eles voltam quando este mod for removido.")),
                    r => r.with_context(|| format!("installing {f}"))?,
                };
                if how.get {
                    eprintln!();
                }
                println!("{}:", rec.name);
                for n in rec.files {
                    println!("  → {n}");
                }
                if let Some(w) = rec.warning {
                    println!("  warning: {w}");
                }
            }
            copy_saves(&g);
        }
        ("enable" | "disable", [q, id]) => {
            let g = game(q)?;
            let id = &mod_id(&g, id);
            let around = if cmd == "disable" { around(&g, id) } else { Default::default() };
            if let Some(w) = mods::set_enabled(&g, id, cmd == "enable")? {
                println!("{}", tr!("Warning: {w}", "Aviso: {w}"));
            }
            tell_around(&deps::Around { left_over: Vec::new(), ..around });
            copy_saves(&g);
        }
        ("remove", [q, id]) => {
            let g = game(q)?;
            let id = &mod_id(&g, id);
            let others = profiles::with_mod(&g, id);
            let around = around(&g, id);
            println!("{} was moved to the trash", mods::uninstall(&g, id)?);
            tell_around(&around);
            if !others.is_empty() {
                println!("{}", tr!("It also left these profiles: {}", "Ele também saiu destes perfis: {}", others.join(", ")));
            }
            copy_saves(&g);
        }
        ("saves", [q]) => {
            for c in backups::list(&game(q)?) {
                println!("{:3}  {}  {}", c.n, gui::date(c.at), c.text());
            }
        }
        ("saves", [q, "copy"]) => match backups::now(&game(q)?, backups::Why::Asked)? {
            Some(c) => println!("{:3}  {}", c.n, c.text()),
            None => println!("{}", tr!("The saves are the same as in the last copy.", "Os saves são os mesmos da última cópia.")),
        },
        ("saves", [q, "use", n]) => backups::restore(&game(q)?, n.parse().context("the number of the copy")?)?,
        ("files", [q, id]) => {
            let g = game(q)?;
            for (f, used) in files::list(&g, &mod_id(&g, id))?.list {
                match used {
                    files::Use::Here => println!("on   {f}"),
                    files::Use::Off => println!("off  {f}"),
                    files::Use::Covered(by) => println!("{}", tr!("--   {f}  (the copy of {by} is in use)", "--   {f}  (a cópia de {by} está em uso)")),
                }
            }
        }
        ("files", [q, id, on @ ("on" | "off"), rel]) => {
            let g = game(q)?;
            if let Some(w) = files::set(&g, &mod_id(&g, id), rel, *on == "on")? {
                println!("{}", tr!("Warning: {w}", "Aviso: {w}"));
            }
        }
        ("versions", [q, id]) => {
            let (_, list) = versions_of(q, id)?;
            for v in list {
                let mark = if v.installed { "*" } else { " " };
                let kept = if v.kept.is_some() { tr!("  (already downloaded)", "  (já baixado)") } else { String::new() };
                println!("{mark} {:<14} {}{kept}", v.number, v.name);
            }
        }
        ("versions", [q, id, number]) => {
            let (g, list) = versions_of(q, id)?;
            let v = list.into_iter().find(|v| v.number == *number).with_context(|| tr!("{id} has no version {number}", "{id} não tem a versão {number}"))?;
            let rec = match v.from {
                versions::From::Package(p) => thunderstore::install(&g, &p, false, |_| {})?.pop(),
                versions::From::Nexus { source, whole } => {
                    let how = install::How { fresh: whole, ..Default::default() };
                    let link = nexus::NxmLink { domain: source.domain, mod_id: source.mod_id, file_id: source.file_id, key: None, expires: None };
                    let dl = downloads::run(downloads::add(g.steam.appid, &g.steam.name, link), &|| {})?;
                    let rec = install::install_archive(&g, &dl.path, Some(dl.mod_name), Some(dl.source), &how)?;
                    downloads::installed(&dl.path);
                    Some(rec)
                }
            };
            if let Some(r) = rec {
                println!("{}", tr!("Installed: {} {number}", "Instalado: {} {number}", r.name));
            }
        }
        // The app starts this one itself.
        ("web", [page]) => web::run(page)?,
        ("diagnose", []) => print!("{}", diagnose::report(None)),
        ("diagnose", [q]) => print!("{}", diagnose::report(Some(&game(q)?))),
        ("fix", [q]) => {
            let g = game(q)?;
            proton::fix(&g)?;
            bethesda::prepare(&g)?;
            println!("{}", tr!("{} will load its mods now ({}).", "{} vai carregar os mods agora ({}).", g.steam.name, g.kind()));
        }
        ("vcrun", [q]) => {
            let g = game(q)?;
            println!("{}", tr!("Installing the Visual C++ runtime; this takes a few minutes…", "Instalando o Visual C++; leva alguns minutos…"));
            proton::install_vcrun(&g.steam)?;
            println!("{}", tr!("Visual C++ installed.", "Visual C++ instalado."));
        }
        ("conflicts", [q]) => {
            let g = game(q)?;
            let (list, inside) = (mods::contests(&g), packs::contests(&g));
            if list.is_empty() && inside.is_empty() {
                println!("{}", tr!("No conflicts.", "Nenhum conflito."));
            }
            for i in &inside {
                println!("{} {}", tr!("{} wins over {}:", "{} vence {}:", i.contest.winner, i.contest.loser), i.why);
                i.contest.files.iter().for_each(|f| println!("  {f}"));
            }
            for c in list {
                println!("{}", tr!("{} wins over {}:", "{} vence {}:", c.winner, c.loser));
                for f in c.files {
                    println!("  {f}");
                }
            }
        }
        ("conflicts", [q, page]) => {
            let g = game(q)?;
            let file = nexus::page_of(page).filter(|(domain, ..)| g.matches_nexus(domain));
            let Some((domain, mod_id, Some(file_id))) = file else {
                bail!("{}", tr!("it has to be the address of a file of this game on the Nexus, with \"file_id=\"", "tem que ser o endereço de um arquivo deste jogo no Nexus, com \"file_id=\""));
            };
            let found = before::look(&g, "", &records::NexusSource { domain, mod_id, file_id, version: None })?;
            if found.taken.is_empty() {
                println!("{}", tr!("No conflicts.", "Nenhum conflito."));
            }
            found.taken.iter().for_each(|(f, owner)| println!("{f}  ({owner})"));
            found.about_dlc().into_iter().for_each(|t| println!("{t}"));
        }
        ("config", [q]) => mod_settings::files(&game(q)?).iter().for_each(|f| println!("{}  ({})", f.path, f.name)),
        ("config", [q, file]) => {
            for e in mod_settings::read(&game(q)?, file)? {
                let at = if e.section.is_empty() { e.key.clone() } else { format!("[{}] {}", e.section, e.key) };
                println!("{at} = {}", e.value);
            }
        }
        ("config", [q, file, key, value]) => {
            let g = game(q)?;
            let all = mod_settings::read(&g, file)?;
            let found: Vec<_> = all.iter().enumerate().filter(|(_, e)| e.key == *key || format!("[{}] {}", e.section, e.key) == *key).collect();
            let [(i, e)] = found[..] else { bail!("{}", tr!("{} settings match {key}; write [section] key", "{} ajustes batem com {key}; escreva [seção] chave", found.len())) };
            mod_settings::set(&g, file, i, &e.section, &e.key, value)?;
        }
        ("order", [q]) => {
            let g = game(q)?;
            let all = load_order::rows(&g).map(|rows| rows.into_iter().map(|r| if r.note.is_empty() { r.name } else { format!("{} ({})", r.name, r.note) }).collect()).unwrap_or_else(|| order::list(&g));
            all.iter().enumerate().for_each(|(i, n)| println!("{:3} {n}", i + 1));
        }
        ("order", [q, "reset"]) => {
            let g = game(q)?;
            if !rimworld::applies(&g) {
                bail!("{}", tr!("only for RimWorld", "só para o RimWorld"));
            }
            rimworld::forget(&g)?;
        }
        ("order", [q, "from", file]) => {
            let (n, missing) = larian::order_from(&game(q)?, Path::new(file))?;
            println!("{}", larian::ordered(n, &missing));
        }
        ("scripts", [q, rest @ ..]) => {
            let g = game(q)?;
            match rest {
                [] => {}
                [w @ ("join" | "apart")] => join::set(&g, *w == "join")?,
                _ => bail!("{}", tr!("choose join or apart", "escolha join ou apart")),
            }
            let list = if me3::joins(&g) { me3::list(&g) } else { join::list(&g) };
            list.iter().for_each(|l| println!("{l}"));
            if list.is_empty() {
                println!("{}", tr!("Nothing is joined.", "Nada está juntado."));
            }
        }
        ("order", [q, id, place]) => {
            let place: usize = place.parse().context("the place is a number")?;
            let g = game(q)?;
            let named = load_order::rows(&g).into_iter().flatten().find(|r| r.name.eq_ignore_ascii_case(id) || r.id.eq_ignore_ascii_case(id));
            load_order::move_to(&g, &named.map_or_else(|| mod_id(&g, id), |r| r.id), place.saturating_sub(1))?;
        }
        ("prefer", [q, name, over]) => {
            let n = mods::prefer(&game(q)?, name, over)?;
            println!("{}", tr!("{name} now wins over {over} ({n} files).", "{name} agora vence {over} ({n} arquivos)."));
        }
        ("profiles", [q]) => {
            for (i, n) in profiles::names(&game(q)?).into_iter().enumerate() {
                println!("{} {n}", if i == 0 { "*" } else { " " });
            }
        }
        ("profiles", [q, "own", what @ ("settings" | "saves"), on @ ("on" | "off")]) => {
            let what = if *what == "saves" { sets::What::Saves } else { sets::What::Settings };
            sets::set_own(&game(q)?, what, *on == "on")?;
        }
        ("profiles", [q, "compare", with]) => {
            let g = game(q)?;
            let list = if profile_code::is_code(with) { Some(profile_code::fetch(with)?) } else if let Some(a) = follow::address(with) { Some(follow::fetch(&a)?) } else if Path::new(with).is_file() { Some(profile_code::read_file(Path::new(with))?) } else { None };
            let (d, whose) = match &list {
                Some(p) => (compare::with_list(&g, p), p.name.as_str()),
                None => (compare::with_profile(&g, with)?, *with),
            };
            println!("{}", d.text(whose));
        }
        ("profiles", [q, "follow", rest @ ..]) if rest.is_empty() || matches!(rest, ["update" | "off"]) => {
            let g = game(q)?;
            let f = follow::of(&g).with_context(|| tr!("this profile follows no list; import one by its address first", "este perfil não segue nenhuma lista; importe uma pelo endereço antes"))?;
            println!("{}  {}", f.name, f.address);
            if *rest == ["off"] {
                follow::stop(&g)?;
            } else if let Some(p) = follow::news(&g)? {
                println!("{}", follow::describe(&g, &p));
                if !rest.is_empty() {
                    let r = profile_code::install(&g, &p, false, |step| println!("{}", tr!("installing {step}…", "instalando {step}…")))?;
                    println!("{}", profile_code::report_text(&p, &r));
                }
            } else {
                println!("{}", tr!("The list didn't change.", "A lista não mudou."));
            }
        }
        ("profiles", [q, "rename", name, new]) => profiles::rename(&game(q)?, name, new)?,
        ("profiles", [q, what @ ("new" | "use" | "delete" | "merge"), rest @ ..]) => {
            let g = game(q)?;
            let warning = match (*what, rest) {
                ("new", ["--empty", name]) => profiles::create(&g, name, true)?,
                ("merge", [name]) => profiles::merge(&g, name)?,
                ("new", [name]) => profiles::create(&g, name, false)?,
                ("use", [name]) => profiles::switch_to(&g, name)?,
                ("delete", [name]) => profiles::delete(&g, name)?,
                _ => bail!("{USAGE}"),
            };
            if let Some(w) = warning {
                println!("{}", tr!("Warning: {w}", "Aviso: {w}"));
            }
            println!("{}", tr!("Profile in use: {}", "Perfil em uso: {}", profiles::names(&g)[0]));
        }
        ("plugins", [q]) => {
            for p in plugins::list(&game(q)?)? {
                let mark = if p.active { "x" } else { " " };
                let needs = if p.active && !p.missing.is_empty() { tr!("  (needs {})", "  (precisa de {})", p.missing.join(", ")) } else { String::new() };
                println!("[{mark}] {}{needs}", p.name);
            }
        }
        ("plugins", [q, "sort"]) => match plugins::sort(&game(q)?)? {
            0 => println!("{}", tr!("Already in LOOT's order.", "Já está na ordem do LOOT.")),
            n => println!("{}", tr!("{n} plugins changed place.", "{n} plugins mudaram de lugar.")),
        },
        ("plugins", [q, "notes"]) => {
            let g = game(q)?;
            let notes = plugins::notes(&g)?;
            for p in plugins::list(&g)? {
                let Some(n) = notes.get(&p.name.to_lowercase()) else { continue };
                println!("{}{}", p.name, if n.dirty { tr!("  (can be cleaned)", "  (dá para limpar)") } else { String::new() });
                for (level, text) in &n.list {
                    println!("  {} {text}", ["-", "!", "!!"][*level as usize]);
                }
            }
        }
        ("plugins", [q, "clean", name]) => {
            println!("{}", if plugins::clean(&game(q)?, name)? { tr!("{name} is clean.", "{name} está limpo.") } else { tr!("xEdit closed without changing {name}.", "O xEdit fechou sem mudar {name}.") });
        }
        ("plugins", [q, "undo"]) => plugins::undo_sort(&game(q)?)?,
        ("plugins", [q, on @ ("on" | "off"), name]) => plugins::set_active(&game(q)?, name, *on == "on")?,
        ("plugins", [q, "move", name, place]) => {
            let place: usize = place.parse().context("the place is a number")?;
            plugins::move_to(&game(q)?, name, place.saturating_sub(1))?;
        }
        ("generated", [q]) => {
            for f in generated::list(&game(q)?) {
                println!("{f}");
            }
        }
        ("tools", [q]) => {
            let g = game(q)?;
            for t in tools::list(&g) {
                println!("{}  {} {}", t.name, t.path.display(), tools::join(&t.args));
            }
            for name in tools::offers(&g).iter().map(|o| o.name).chain(reshade::offers(&g).iter().map(|o| o.name)) {
                println!("{}", tr!("{}  (not here yet: tools <game> get {})", "{}  (ainda não está aqui: tools <jogo> get {})", name, name));
            }
        }
        ("tools", [q, "get", name]) => {
            let g = game(q)?;
            if let Some(o) = reshade::offers(&g).into_iter().find(|o| o.name.eq_ignore_ascii_case(name)) {
                println!("{}", reshade::get(&g, o.name, &mut |_, _| ())?);
                return Ok(());
            }
            let o = tools::offers(&g).into_iter().find(|o| o.name.eq_ignore_ascii_case(name));
            let o = o.with_context(|| tr!("the app can't get this program for this game: {name}", "o app não sabe baixar este programa para este jogo: {name}"))?;
            println!("{}", tools::get(&g, &o, &mut |_, _| ())?.path.display());
        }
        ("tools", [q, "add", file, args @ ..]) => {
            let args = (!args.is_empty()).then(|| args.iter().map(|a| a.to_string()).collect());
            println!("{}", tr!("added: {}", "adicionado: {}", tools::add(&game(q)?, Path::new(file), args)?.name));
        }
        ("tools", [q, "remove", name]) => {
            let g = game(q)?;
            tools::remove(&g, &tools::find(&g, name)?.path)?;
        }
        ("tools", [q, "run", name]) => {
            let g = game(q)?;
            for f in tools::run(&g, &tools::find(&g, name)?)? {
                println!("  → {f}");
            }
        }
        ("restore", [q]) => {
            let g = game(q)?;
            println!("{}", restored_text(&mods::restore(&g)?));
        }
        ("unity", []) => {
            require_launcher()?;
            let list = loaders::unity_games_without_loader();
            if list.is_empty() {
                println!("{}", tr!("No Unity game without a loader.", "Nenhum jogo Unity sem loader."));
            }
            for u in list {
                println!("{:>10}  {}  [{}{}]", u.steam.appid, u.steam.name, if u.il2cpp { "IL2CPP" } else { "Mono" }, if u.native { ", Linux" } else { "" });
            }
        }
        ("loader", [q, which]) => {
            let q = q.to_lowercase();
            let g = games::installed()
                .into_iter()
                .find(|g| g.appid.to_string() == q || g.name.to_lowercase().contains(&q))
                .with_context(|| format!("game not found: {q}"))?;
            if which.eq_ignore_ascii_case(me3::NAME)
                && let Some(g) = games::find(&g.appid.to_string()).filter(me3::is_for)
            {
                println!("me3 {}", me3::install(|_, _| {})?);
                return bethesda::prepare(&g);
            }
            let loader = match which.to_lowercase().as_str() {
                "melonloader" => games::Loader::MelonLoader,
                "bepinex" => games::Loader::BepInEx,
                "smapi" if defs::find(&g).is_some_and(|d| d.loader == games::Loader::Smapi) => games::Loader::Smapi,
                _ => bail!("loader: melonloader, bepinex, (Stardew Valley) smapi or (games of FromSoftware) me3"),
            };
            let file = loaders::install(&g, loader, |_, _| {})?;
            println!("{file} installed in {}", g.dir.display());
            // The first run creates the prefix: until then, `fix` has nothing to change.
            if let Some(g) = games::find(&g.appid.to_string())
                && loader != games::Loader::Smapi
                && loaders::linux_unity(g.dir()).is_none()
                && let Err(e) = proton::fix(&g)
            {
                println!("{}", tr!("Proton still has to be told to load it: {e:#}. Then run `linmods fix`.", "Falta avisar o Proton para carregar ele: {e:#}. Depois rode `linmods fix`."));
            }
        }
        ("check", [q]) => {
            let (damage, note) = health::verify(&game(q)?);
            for d in &damage {
                println!("{}: {}", d.name, d.text());
            }
            println!("{note}");
        }
        ("problems", [q]) => {
            let g = game(q)?;
            if health::after_update(&g)? {
                println!("{}", tr!("{} was updated: its mods may need a new version.", "{} foi atualizado: os mods dele podem precisar de uma versão nova.", g.steam.name));
            }
            let damage = health::check(&g);
            for d in &damage {
                println!("{}: {}", d.name, d.text());
            }
            if !damage.is_empty() {
                println!("{}", tr!("Install these again to put their files back.", "Instale estes de novo para colocar os arquivos de volta."));
            }
            let broken = broken::check(&g);
            for p in &broken {
                println!("{}: {}", p.name, p.text());
            }
            if witcher::applies(&g) {
                let found = witcher::check(&g);
                for p in &found {
                    println!("{}: {}", p.name, p.text());
                }
                if found.is_empty() {
                    println!("{}", tr!("The scripts of the mods match the game's.", "Os scripts dos mods batem com os do jogo."));
                }
                return Ok(());
            }
            let changes: Vec<(String, String)> = hades::problems(&g).into_iter().chain(me3::problems(&g)).collect();
            for (name, what) in &changes {
                println!("{name}: {what}");
            }
            let run = problems::last_run(&g);
            if g.loader == games::Loader::Files {
                let found = run.map(|(_, f)| f).unwrap_or_default();
                for p in &found {
                    println!("{}: {}", p.name, p.text());
                }
                if damage.is_empty() && changes.is_empty() && broken.is_empty() && found.is_empty() {
                    println!("{}", tr!("The files of the mods are all there.", "Os arquivos dos mods estão todos lá."));
                }
                return Ok(());
            }
            let Some((_, found)) = run else {
                bail!("{}", tr!("{} wrote no log yet: play once with the mods", "o {} ainda não escreveu um log: jogue uma vez com os mods", g.loader.label()));
            };
            for p in &found {
                println!("{}: {}", p.name, p.text());
            }
            if found.is_empty() {
                println!("{}", tr!("No mod had problems in the last run.", "Nenhum mod teve problemas na última vez que o jogo abriu."));
            }
        }
        ("hunt", [q, rest @ ..]) => {
            let g = game(q)?;
            let step = match rest {
                [] => match hunt::status(&g) {
                    Some(s) => s,
                    None => hunt::start(&g)?,
                },
                ["yes"] => hunt::answer(&g, true)?,
                ["no"] => hunt::answer(&g, false)?,
                ["stop"] => {
                    hunt::stop(&g)?;
                    println!("{}", tr!("The mods are as they were.", "Os mods estão como antes."));
                    return Ok(());
                }
                _ => bail!("hunt <game> [yes|no|stop]"),
            };
            match step {
                hunt::Step::Try { off, left } => {
                    println!("{}", tr!("Off now: {}", "Desligados agora: {}", off.join(", ")));
                    println!("{}", tr!("Suspects: {left}. Open the game. Is the problem still there? `linmods hunt <game> yes`, `no` or `stop`", "Suspeitos: {left}. Abra o jogo. O problema continua? `linmods hunt <jogo> yes` (sim), `no` (não) ou `stop` (parar)"));
                }
                hunt::Step::Found(_, name) => println!("{}", tr!("The problem goes away without {name}. The mods are as they were.", "O problema some sem {name}. Os mods estão como antes.")),
                hunt::Step::NotOne => println!("{}", tr!("No mod alone causes it: it may be two together, or the game itself. The mods are as they were.", "Nenhum mod sozinho causa isso: podem ser dois juntos, ou o próprio jogo. Os mods estão como antes.")),
            }
        }
        ("workshop", [q]) => {
            let g = game(q)?;
            // Without the names, the numbers.
            if workshop::is_due(&g)
                && let Err(e) = workshop::learn(&g)
            {
                eprintln!("{e:#}");
            }
            let all = workshop::list(&g);
            if all.is_empty() {
                println!("{}", tr!("Steam has nothing from the Workshop for {}.", "A Steam não tem nada da Oficina para {}.", g.steam.name));
            }
            for i in all {
                let old = if i.old { tr!(" (there is a newer version, which Steam didn't download yet)", " (há uma versão mais nova, que a Steam ainda não baixou)") } else { String::new() };
                let on = match i.switch {
                    Some((_, on)) => if on { "on   " } else { "off  " },
                    None => "",
                };
                println!("{on}{}{old}  {}", i.name, workshop::page(i.id));
            }
        }
        ("workshop", [q, "sort"]) => {
            let g = game(q)?;
            if !rimworld::applies(&g) {
                bail!("{}", tr!("only for RimWorld", "só para o RimWorld"));
            }
            println!("{}", workshop::sorted(rimworld::sort(&g)?));
        }
        ("workshop", [q, id, on @ ("on" | "off")]) => {
            let g = game(q)?;
            let same = |t: &str| t.to_lowercase() == id.to_lowercase();
            let i = workshop::list(&g).into_iter().find(|i| same(&i.name) || same(&i.id.to_string()) || i.switch.as_ref().is_some_and(|(n, _)| same(n)));
            let i = i.with_context(|| tr!("mod not found: {id}", "mod não encontrado: {id}"))?;
            let (name, _) = i.switch.with_context(|| if rimworld::applies(&g) { rimworld::never_open(&g) } else { tr!("only the mods of tModLoader and RimWorld are turned on and off here: in the other games it is in the game itself", "só os mods do tModLoader e do RimWorld são ligados e desligados por aqui: nos outros jogos é no próprio jogo") })?;
            println!("{}", workshop::said(&workshop::switch(&g, &name, *on == "on")?, *on == "on"));
        }
        ("worked", [q, how @ ("yes" | "no")]) => {
            let g = game(q)?;
            println!("{}", worked::form(&g, *how == "yes"));
        }
        ("updates", [q]) => updates(&game(q)?)?,
        ("news", [q, id]) => {
            let m = mods::list(&game(q)?).into_iter().find(|m| m.id == *id || m.name == *id);
            let m = m.with_context(|| tr!("mod not found: {id}", "mod não encontrado: {id}"))?;
            let lines = news::since(&m, None)?;
            if lines.is_empty() {
                println!("{}", tr!("The author wrote nothing about a newer version.", "O autor não escreveu nada sobre uma versão mais nova."));
            }
            lines.iter().for_each(|l| println!("{l}"));
        }
        ("keep", [q, id, on @ ("on" | "off")]) => {
            let g = game(q)?;
            let m = mods::list(&g).into_iter().find(|m| m.id == *id || m.name == *id);
            let m = m.with_context(|| tr!("mod not found: {id}", "mod não encontrado: {id}"))?;
            labels::pin(&g, &[m.id], *on == "on")?;
        }
        (cmd @ ("endorse" | "track"), [q, id, on @ ("on" | "off")]) => {
            let m = mods::list(&game(q)?).into_iter().find(|m| m.id == *id || m.name == *id);
            let m = m.with_context(|| tr!("mod not found: {id}", "mod não encontrado: {id}"))?;
            let (domain, page) = m.nexus_key.filter(|(d, _)| nexus::is(d)).with_context(|| tr!("this mod isn't from the Nexus", "este mod não é do Nexus"))?;
            match cmd {
                "endorse" => nexus_account::endorse(&domain, page, &m.version.unwrap_or_default(), *on == "on")?,
                _ => nexus_account::track(&domain, page, *on == "on")?,
            }
        }
        ("search", [q, site, words @ ..]) => {
            let g = game(q)?;
            let query = words.join(" ");
            let installed = mods::list(&g);
            for l in search(&g, site, &query)?.iter().take(15) {
                let state = match browse::match_installed(l, &installed) {
                    browse::Match::Installed { newer: true } => " [update]".to_string(),
                    browse::Match::Installed { .. } => " [installed]".to_string(),
                    browse::Match::Similar { name, from } => format!(" [similar: {name} ({from:?})]"),
                    browse::Match::None => String::new(),
                };
                println!("{:>9}  {} {} — {}{state}", l.downloads, l.name, l.version, l.author);
            }
        }
        ("list", ["install", q, name @ ..]) if !name.is_empty() => {
            let g = game(q)?;
            let site = catalog::of(&g).with_context(|| tr!("{} has no list of mods that the app reads", "{} não tem uma lista de mods que o app leia", g.steam.name))?.domain();
            let name = name.join(" ");
            let found = catalog::search(&g, &name, browse::Sort::Popular)?;
            let l = found.iter().find(|l| l.name.eq_ignore_ascii_case(&name)).or(found.first().filter(|_| found.len() == 1));
            let Some(l) = l else {
                found.iter().for_each(|l| println!("{} {}", l.name, l.version));
                bail!("{}", tr!("no mod has this name: {name}", "nenhum mod tem este nome: {name}"));
            };
            let id: u64 = l.id.parse()?;
            for id in catalog::all_needed(&g, site, &[id])?.into_iter().map(|(id, _)| id).chain([id]) {
                for v in catalog::to_get(&g, site, id)? {
                    let versions::From::Nexus { source, .. } = v.from else { continue };
                    let link = nexus::NxmLink { domain: source.domain, mod_id: id, file_id: source.file_id, key: None, expires: None };
                    let d = downloads::run(downloads::add(g.steam.appid, &g.steam.name, link), &|| ())?;
                    let rec = install::install_archive(&g, &d.path, Some(d.mod_name), Some(d.source), &Default::default())?;
                    downloads::installed(&d.path);
                    println!("{}", tr!("Installed: {}", "Instalado: {}", rec.name));
                    if let Some(w) = rec.warning {
                        println!("{w}");
                    }
                }
            }
        }
        (site @ ("gb" | "gh"), ["install", q, link, file @ ..]) if file.len() < 2 => {
            let g = game(q)?;
            let on_github = site == "gh";
            let id = if on_github {
                github::find(&github::parse(link, true).context(tr!("not the address of a repository on GitHub", "não é o endereço de um repositório no GitHub"))?)?.0
            } else {
                gamebanana::parse_id(link).context(tr!("not the address of a mod on GameBanana", "não é o endereço de um mod no GameBanana"))?
            };
            let of = |v: &versions::Version| if let versions::From::Nexus { source, .. } = &v.from { source.file_id } else { 0 };
            let mut files = match (file.is_empty(), on_github) {
                (true, true) => github::to_get(id, None)?,
                (true, false) => gamebanana::to_get(id, None)?,
                (false, true) => github::versions(id, None)?,
                (false, false) => gamebanana::versions(id, None)?,
            };
            files.retain(|v| file.first().is_none_or(|f| of(v).to_string() == *f));
            let [v] = files.as_slice() else {
                files.iter().for_each(|v| println!("{:>9}  {} {}", of(v), v.number, v.name));
                bail!("{}", tr!("choose the file by its number", "escolha o arquivo pelo número"));
            };
            let domain = if on_github { github::DOMAIN } else { gamebanana::DOMAIN };
            let link = nexus::NxmLink { domain: domain.into(), mod_id: id, file_id: of(v), key: None, expires: None };
            let d = downloads::run(downloads::add(g.steam.appid, &g.steam.name, link), &|| ())?;
            let rec = install::install_archive(&g, &d.path, Some(d.mod_name), Some(d.source), &Default::default())?;
            downloads::installed(&d.path);
            println!("{}", tr!("Installed: {}", "Instalado: {}", rec.name));
        }
        ("deps", [q]) => {
            let g = game(q)?;
            let mut list: Vec<_> = deps::missing(&g).into_iter().collect();
            list.sort_by(|a, b| a.0.cmp(&b.0));
            if list.is_empty() {
                println!("{}", tr!("No missing dependencies.", "Nenhuma dependência faltando."));
            }
            let domain = g.nexus_domain();
            for (m, missing) in list {
                let names: Vec<String> = missing
                    .iter()
                    .map(|d| match d.nexus_id {
                        Some(id) => format!("{} ({})", d.name, nexus::mod_page(if d.site.is_empty() { &domain } else { &d.site }, id)),
                        None => d.name.clone(),
                    })
                    .collect();
                println!("{m}: {}", names.join(", "));
            }
        }
        ("r2modman", []) => {
            let list = r2modman::profiles();
            if list.is_empty() {
                println!("{}", tr!("No r2modman profiles found.", "Nenhum perfil do r2modman encontrado."));
            }
            for p in list {
                println!("{:>10}  {}  [{}]  {} mods", p.game.appid, p.game.name, p.name, p.mods);
            }
        }
        ("r2modman", ["import", q, rest @ ..]) => {
            let q = q.to_lowercase();
            let profile = rest.first().map(|s| s.to_lowercase());
            let p = r2modman::profiles()
                .into_iter()
                .filter(|p| p.game.appid.to_string() == q || p.game.name.to_lowercase().contains(&q))
                .find(|p| profile.as_ref().is_none_or(|n| p.name.to_lowercase() == *n))
                .with_context(|| tr!("no r2modman profile for {q}", "nenhum perfil do r2modman para {q}"))?;
            let r = r2modman::import(&p)?;
            println!("{}", tr!("{} mods imported into {} from the \"{}\" profile.", "{} mods importados para o {} do perfil \"{}\".", r.mods, p.game.name, p.name));
            if r.loader_installed {
                println!("{}", tr!("BepInEx was installed too.", "O BepInEx também foi instalado."));
            }
        }
        ("others", []) => {
            let list = launchers::installed_games();
            if list.is_empty() {
                println!("{}", tr!("No Heroic, Lutris, Bottles or Faugus games found.", "Nenhum jogo do Heroic, do Lutris, do Bottles ou do Faugus encontrado."));
            }
            for g in list {
                let kind = match (games::detect_loader(&g.dir), loaders::unity_kind(&g.dir)) {
                    (Some(l), _) => l.label().to_string(),
                    (None, Some(true)) => "Unity IL2CPP".into(),
                    (None, Some(false)) => "Unity Mono".into(),
                    (None, None) => "-".into(),
                };
                let launcher = g.other.map(|o| o.name).unwrap_or_default();
                println!("{:>10}  {launcher:<7} {}  [{kind}]  {}", g.appid, g.name, g.dir.display());
            }
        }
        ("add", [q]) => {
            let low = q.to_lowercase();
            let g = games::installed().into_iter().find(|g| g.appid.to_string() == *q || g.name.to_lowercase().contains(&low));
            let g = g.with_context(|| tr!("game not found: {q}", "jogo não encontrado: {q}"))?;
            defs::add_unreal(&g)?;
            println!("{}", tr!("{} is in the list now.", "{} já está na lista.", g.name));
        }
        ("share", [q, file, rest @ ..]) if rest.is_empty() || *rest == ["--saves"] => {
            let (list, data) = profile_code::export(&game(q)?, profile_code::With { settings: true, saves: !rest.is_empty() })?;
            std::fs::write(file, data).with_context(|| file.to_string())?;
            if !list.others.is_empty() {
                println!("{}", tr!("Left out, no site known: {}", "Ficaram de fora, sem site conhecido: {}", list.others.join(", ")));
            }
        }
        ("profile", [q, code, rest @ ..]) if rest.is_empty() || *rest == ["--new"] => {
            let g = game(q)?;
            let p = if profile_code::is_code(code) { profile_code::fetch(code)? } else if let Some(a) = follow::address(code) { follow::fetch(&a)? } else { profile_code::read_file(Path::new(code))? };
            if !rest.is_empty() {
                profile_code::start(&g, &p)?;
            }
            let r = profile_code::install(&g, &p, !rest.is_empty(), |step| println!("{}", tr!("installing {step}…", "instalando {step}…")))?;
            println!("{}", profile_code::report_text(&p, &r));
            if !r.failed.is_empty() {
                bail!("{}", tr!("some mods weren't installed", "alguns mods não foram instalados"));
            }
        }
        ("wabbajack", [q, file, rest @ ..]) if rest.is_empty() || *rest == ["install"] => {
            let g = game(q)?;
            let l = wabbajack::read(Path::new(file))?;
            wabbajack::check(&g, &l)?;
            println!("{} {} ({})\n{}", l.name, l.version, l.author, l.describe());
            if !rest.is_empty() {
                wabbajack::install(&g, &l, &|s| println!("{s}"))?.iter().for_each(|n| println!("{n}"));
            }
        }
        ("mo2", [q, folder, rest @ ..]) if rest.is_empty() || *rest == ["import"] => {
            let g = game(q)?;
            let s = organizer::read(Path::new(folder))?;
            organizer::check(&g, &s)?;
            println!("{}\n{}", s.name, s.describe());
            if !rest.is_empty() {
                organizer::import(&g, &s, &|s| println!("{s}"))?.iter().for_each(|n| println!("{n}"));
            }
        }
        ("lists", [q]) => {
            for e in gallery::lists(&game(q)?, false)? {
                println!("{}  ({})", e.title, e.describe());
            }
        }
        ("lists", [q, title @ .., "get"]) if !title.is_empty() => {
            let (g, title) = (game(q)?, title.join(" "));
            let e = gallery::lists(&g, true)?.into_iter().find(|e| e.title.eq_ignore_ascii_case(&title));
            let e = e.with_context(|| tr!("no list has this name: {title}", "nenhuma lista tem este nome: {title}"))?;
            println!("{}", e.download(&|_| ())?.display());
        }
        ("collection", [q, link, rest @ ..]) if rest.is_empty() || *rest == ["install"] => {
            let slug = collections::parse(link).map(|l| l.slug).unwrap_or_default();
            let g = game(q)?;
            let link = collections::parse(link).context(tr!("not the address of a Nexus collection", "não é o endereço de uma coleção do Nexus"))?;
            if !g.matches_nexus(&link.domain) {
                bail!("{}", tr!("this collection is for another game ({})", "esta coleção é de outro jogo ({})", link.domain));
            }
            let c = collections::fetch(&link)?;
            let missing = collections::missing(&g, &c);
            println!("{}", tr!("{} (revision {}): {} mods, {} missing", "{} (revisão {}): {} mods, faltam {}", c.name, c.revision, c.items.len(), missing.len()));
            if rest.is_empty() {
                for i in &missing {
                    println!("  {}  {}", i.name, collections::page(i));
                }
                return Ok(());
            }
            let key = nexus::load_key().context(tr!("the Nexus API key is missing: see Settings", "falta a chave da API do Nexus: veja em Configurações"))?;
            let m = curated::fetch(&g, &c, &slug, &key)?;
            println!("{}", m.describe());
            let mut missing = missing;
            m.arrange(&mut missing);
            let (fresh, gone) = (curated::replaced(&g, &slug, &c, &missing), curated::dropped(&g, &slug, &c));
            for id in &gone {
                mods::set_enabled(&g, id, false)?;
                println!("{}", tr!("not in the collection any more, turned off: {id}", "não está mais na coleção, desligado: {id}"));
            }
            curated::begin(&g, curated::Installed::new(&link.domain, &slug, &c, &missing))?;
            let r = curated::download_all(&g, &missing, Some((&m, &slug)), &fresh, &|t| println!("{t}"), &|| {});
            r.problems.iter().for_each(|p| println!("{p}"));
            let failed: Vec<String> = r.failed.into_iter().chain(r.stopped.into_iter().map(|(d, e)| format!("{}: {e:#}", d.mod_name))).collect();
            if !failed.is_empty() {
                bail!("{}", failed.join("\n"));
            }
        }
        ("ts" | "thunderstore", ["install", q, pkg]) => {
            let g = game(q)?;
            let r = thunderstore::PackageRef::parse(pkg)?;
            let recs = thunderstore::install(&g, &r, false, |step| println!("{}", tr!("installing {step}…", "instalando {step}…")))?;
            if recs.is_empty() {
                println!("{}", tr!("Nothing to install: only loader packs.", "Nada para instalar: só pacotes do loader."));
            }
            for rec in recs {
                println!("{}:", rec.name);
                for n in rec.files {
                    println!("  → {n}");
                }
                if let Some(w) = rec.warning {
                    println!("  warning: {w}");
                }
            }
        }
        _ => bail!("{}\n\n{USAGE}", tr!("unknown command or wrong arguments", "comando desconhecido ou argumentos errados")),
    }
    Ok(())
}

fn search(g: &games::Game, site: &str, query: &str) -> Result<Vec<browse::Listing>> {
    Ok(match site {
        "nexus" => browse::nexus_search(&g.nexus_domain(), query, &Default::default(), false)?.0,
        "ts" | "thunderstore" | "hexium" => {
            let store = if site == "hexium" { thunderstore::Store::Hexium } else { thunderstore::Store::Thunderstore };
            browse::ts_search(store, &thunderstore::community_of(store, &g.steam)?, query, browse::Sort::Popular, false, false)?
        }
        "gb" | "gamebanana" => gamebanana::search(g, query, browse::Sort::Popular, false, false)?,
        "list" => catalog::search(g, query, browse::Sort::Popular)?,
        _ => bail!("search: nexus, ts, gb, hexium or list"),
    })
}

/// `open <game> [profile]`: in the window that is open, or in a new one.
fn open_on(q: &str, profile: Option<&str>) -> Result<()> {
    let g = game(q)?;
    if let Some(p) = profile
        && let Some(w) = profiles::switch_to(&g, p)?
    {
        eprintln!("{w}");
    }
    let msg = format!("{}{}", gui::OPEN, g.steam.appid);
    if ipc::send(&msg) { Ok(()) } else { gui::run(Some(msg)) }
}

fn versions_of(q: &str, id: &str) -> Result<(games::Game, Vec<versions::Version>)> {
    let g = game(q)?;
    let m = mods::list(&g).into_iter().find(|m| m.id == id || m.name.eq_ignore_ascii_case(id));
    let m = m.with_context(|| tr!("mod not found: {id}", "mod não encontrado: {id}"))?;
    let list = versions::list(&g, &m)?;
    Ok((g, list))
}

/// Result of "Restore to vanilla", for the command line and the window.
pub fn restored_text(r: &mods::Restored) -> String {
    let mods = if r.mods == 1 { "1 mod".to_string() } else { format!("{} mods", r.mods) };
    let mut out = match (r.mods, &r.loader) {
        (0, None) if r.generated > 0 => String::new(),
        (0, None) => tr!("There was nothing of the app's to remove.", "Não havia nada do app para remover."),
        (_, None) => tr!("Moved to the trash: {mods}.", "Foram para a Lixeira: {mods}."),
        (_, Some(l)) => tr!("Moved to the trash: {mods} and the loader ({l}).", "Foram para a Lixeira: {mods} e o loader ({l})."),
    };
    if r.generated > 0 {
        out += &tr!(" Files the mods had created, also in the trash: {}.", " Arquivos que os mods tinham criado, também na Lixeira: {}.", r.generated);
    }
    if !r.left.is_empty() {
        out += &tr!(" Not installed by the app, so still there: {}.", " Não foram instalados pelo app, então continuam lá: {}.", r.left.join(", "));
    }
    out
}

/// Nexus versions of the game's mods (cached for 6 h, like the window) against the
/// installed ones.
/// The saves are copied when the mods change; failing at it doesn't undo the change.
fn copy_saves(g: &games::Game) {
    if let Err(e) = backups::after_change(g) {
        eprintln!("{}", tr!("The saves were not copied: {e:#}", "Os saves não foram copiados: {e:#}"));
    }
}

fn around(g: &games::Game, id: &str) -> deps::Around {
    let list = mods::list(g);
    deps::around(&[id.to_string()], &deps::links(g), |id| list.iter().any(|m| m.id == id && m.enabled))
}

fn tell_around(a: &deps::Around) {
    if !a.need_them.is_empty() {
        println!("{}", tr!("These need it and stop working: {}", "Estes precisam dele e param de funcionar: {}", a.need_them.join(", ")));
    }
    if !a.left_over.is_empty() {
        println!("{}", tr!("No other mod needs these now: {}", "Nenhum outro mod precisa destes agora: {}", a.left_over.join(", ")));
    }
}

fn updates(g: &games::Game) -> Result<()> {
    let pinned = records::load(g.steam.appid).labels.pinned;
    let all = mods::list(g).into_iter().filter(|m| m.nexus_key.is_some() && !pinned.contains(&m.id));
    let (others, list): (Vec<_>, Vec<_>) = all.partition(|m| m.source != mods::Source::Nexus);
    if list.is_empty() && others.is_empty() {
        println!("{}", tr!("None of these mods has a link to a site to check.", "Nenhum destes mods tem link de um site para conferir."));
        return Ok(());
    }
    let id = |m: &mods::Mod| m.nexus_key.as_ref().map_or(0, |k| k.1);
    let pages = gamebanana::pages(&others.iter().filter(|m| m.source == mods::Source::GameBanana).map(id).collect::<Vec<_>>())?;
    let mut old = 0;
    for m in &others {
        let (version, file) = (m.version.as_deref(), m.nexus.as_ref().map(|n| n.file_id));
        let new = match m.source {
            mods::Source::GitHub => github::newer(id(m), version, file)?,
            mods::Source::Catalog => match &m.nexus_key {
                Some((domain, id)) => catalog::newer(g, domain, *id, file)?,
                None => None,
            },
            _ => pages.iter().find(|p| p.id == id(m)).and_then(|p| p.newer(version, file)),
        };
        if let Some(v) = new {
            old += 1;
            println!("{}  {} → {v}", m.name, version.unwrap_or("?"));
        }
    }
    if list.is_empty() {
        if old == 0 {
            println!("{}", tr!("All {} mods with a site link are up to date.", "Os {} mods com link de site estão atualizados.", others.len()));
        }
        return Ok(());
    }
    let mut info = meta::load_info();
    nexus::refresh_info(&mut info, &list, false)?;
    let mut newer = 0;
    for (m, what) in list.iter().filter_map(|m| Some((m, meta::of(&info, m)?.mark(m)?))) {
        println!("{}: {what}", m.name);
    }
    for m in &list {
        let Some(v) = meta::of(&info, m).and_then(|i| i.newer(m)) else { continue };
        newer += 1;
        let page = m.nexus_key.as_ref().map(|(d, id)| nexus::mod_page(d, *id)).unwrap_or_default();
        println!("{}  {} → {v}   {page}", m.name, m.version.as_deref().unwrap_or("?"));
    }
    meta::save_info(&info);
    if newer == 0 {
        let total = list.len();
        println!("{}", tr!("All {total} mods linked to the Nexus are up to date.", "Os {total} mods ligados ao Nexus estão atualizados."));
    }
    Ok(())
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    // The updater asks this of a copy that isn't installed yet: nothing is written.
    if args.first().is_some_and(|a| a == "--version") {
        return println!("{}", update::name_and_version());
    }
    // For what goes wrong before the settings can be read.
    i18n::apply_without_ui("");
    if let Err(e) = migrate::run() {
        gui::tell(&e.to_string());
        eprintln!("error: {e:#}");
        std::process::exit(1);
    }
    let is_link = |a: &str| a.starts_with("nxm://") || a.starts_with("ror2mm://");
    if args.is_empty() || is_link(&args[0]) || args[0] == "open" {
        gui::prefer_x11();
    } else {
        // Error texts from the core follow the language too.
        i18n::apply_without_ui(&config::load().lang);
        if records::recover() {
            eprintln!("{}", records::recovered());
        }
    }
    let result = match args.as_slice() {
        [] => gui::run(None),
        [open, game, profile @ ..] if open == "open" && profile.len() < 2 => open_on(game, profile.first().map(String::as_str)),
        [json, rest @ ..] if json == "--json" => json::of(&rest.iter().map(String::as_str).collect::<Vec<_>>()).map(|v| println!("{v:#}")),
        // "Mod Manager Download" click: hand the link to the open window, or open one.
        [url] if is_link(url) => {
            let shown = match url.starts_with("nxm://") {
                true => nexus::NxmLink::parse(url).map(|l| l.redacted()).unwrap_or_else(|_| "invalid nxm://".into()),
                false => thunderstore::PackageRef::parse(url).map(|r| format!("ror2mm {}", r.full_name())).unwrap_or_else(|_| "invalid ror2mm://".into()),
            };
            log::line(&format!("opened by the browser with {shown}"));
            if ipc::send(url) { Ok(()) } else { gui::run(Some(url.clone())) }
        }
        _ => run(&args),
    };
    if let Err(e) = result {
        eprintln!("error: {e:#}");
        std::process::exit(1);
    }
}
