# Roadmap

What is still to do in linmods: what was already decided, and ideas found by looking at other mod managers and
launchers (last search: 2026-12-26, against `main` at `58fca4e`).

What was built from people's requests, and what they complain about elsewhere, is in
[docs/what-people-ask-for.md](docs/what-people-ask-for.md). This file is only about what is missing.

## How to use this list

- **Taking an item:** write your GitHub name in "Who", commit that alone and push it, so nobody else starts the same one.
- **Finishing it:** delete its line in the same change, and write it in [CHANGELOG.md](CHANGELOG.md).
- **A new idea:** add a line with where it was seen. Numbers are never used again: the next free one is at the end of
  this file.
- **Size:** S is up to a day, M a few days, L more than a week. They are guesses made by reading the code.
- An idea marked with **?** has something to find out before it is worth building.

## 1. Before 0.2.5

Nothing here is new code: it is trying what exists. 0.2.5 comes out after this, and only when the owner of the repository says so.

| # | What | Who |
| --- | --- | --- |
| 1 | The Witcher 3 with the order of the mods, scripts joined | |
| 2 | Red Dead Redemption 2 with real mods: `lml`, `.asi`, loose folders | |
| 3 | Persona 3 Reload with FEMC through Reloaded-II, battles included | |
| 4 | ELDEN RING through me3, with two mods that change the same tables. Copy the saves first | |
| 5 | In the window: click on a mod's name, "Include dependencies", right-click menu, drag and drop | |
| 6 | Fix what shows up, then publish. Updaters up to 0.2.4 refuse the repository's new address: those people have to download 0.2.5 by hand, and the notes should say so | |

## 2. Decided

| # | What | Notes | Size | Who |
| --- | --- | --- | --- | --- |
| 7 | BAIN packages: choose several of the numbered folders | Today the app asks for one folder. Bethesda games | M | |
| 8 | More ready tools: DynDOLOD, BodySlide, Synthesis | `tools::offers` has xEdit and Pandora, both from GitHub. Synthesis fits the same way (`Synthesis.zip`, 316 MB). BodySlide is GPL, but its releases on GitHub have no files, and DynDOLOD isn't there: for both, open the Nexus page | M | |
| 9 | ReShade in a few clicks, for any game | See 30 for how others do it | M | |
| 10 | mod.io for Baldur's Gate 3 | Needs each person's own key (`401` without one); read [the terms](https://mod.io/legal/apiterms) first | M | |
| 11 | Nexus sign-in in the browser | The code is there, off until `LINMODS_NEXUS_APP`. Waits for 60 | S | |
| 12 | Wabbajack: patches of merged files | The lists that use them can't be finished today | L | |
| 13 | Create and update Nexus collections | After 11 | L | |
| 14 | RE Engine: more mods without REFramework | | M | |
| 15 | me3 for Sekiro and Dark Souls III; joining for Nightreign and Armored Core VI | [docs/elden-ring-research.md](docs/elden-ring-research.md) | L | |
| 16 | Dragon Age: Inquisition | Its mods need a tool of their own | L | |
| 17 | More languages, and a tutorial with pictures of the common games | [docs/translating.md](docs/translating.md) | M | |

After every update of ELDEN RING, `packaging/eldenring.py` has to run with a new Smithbox.

## 3. New ideas, best ones first

"Best" is what helps many people for little work. None of them is started.

### Do these first

| # | What | Where it was seen, and why | Size | Who |
| --- | --- | --- | --- | --- |
| 18 | **Baldur's Gate 3, Linux version.** It refuses every mod with "open the game once", even when the game's folder is there | Tried with a fake library: the app looks for `~/AppData/Local/Larian Studios`, and the Linux version uses `~/.local/share/Larian Studios`. `Game::user_dir` (`src/games.rs`) needs a rule for it, and `larian::list_file` only looks inside a prefix. Most wanted request of [BG3 Mod Manager](https://github.com/LaughingLeader/BG3ModManager/issues/451). For scripts there is [bg3le](https://github.com/lenonk/bg3le) | S | guilhermegonwiemes |
| 19 | The same for the other games with a Linux version: XCOM 2, Civilization VI, Total War | `assets/games.toml` only has the Windows folders. Tried with a fake library: XCOM 2 says it installed, but in `XCom2-WarOfTheChosen/`, and [Feral's version reads](https://support.feralinteractive.com/en/mac-linux-games/xcom2/faqs/modding_linux) `share/data/xcomgame/mods`; Civilization VI asks to open the game once, and [Aspyr's version uses](https://support.aspyr.com/hc/en-us/articles/360020392091-Civilization-VI-Linux-FAQ) `~/.local/share/aspyr-media`. Total War: the folder wasn't found. A key in the definition for the Linux folders would serve all of them, and 18 | S | guilhermegonwiemes |
| 20 | **[Hexium](https://hexium.gg)**, a second store that answers like Thunderstore | `/c/<game>/api/v1/package/` has the same format. [Gale](https://github.com/Kesomannen/gale) and Amethyst read it already. Today it matters for **Valheim**: 3138 packages, 1319 of them not on Thunderstore. The others are nearly empty (Risk of Rain 2 has 88, R.E.P.O. 2). A trap: for a game it doesn't have, it answers `200` with the packages of all games, so read its list of games first. Thunderstore's address is written in about six places (`src/thunderstore.rs`, `src/browse.rs`, `src/web.rs`), each package has to keep which store it came from, and the cards need to say it | M | guilhermegonwiemes |
| 21 | **Other loaders of Thunderstore**, following its own rules | [Its schema](https://github.com/thunderstore-io/ecosystem-schema) says, for 424 games, where each folder of a package goes; the app downloads it and only uses the names of the games. Counted on 2026-12-26, four games have nearly all the mods: Titanfall 2 (Northstar, 2185), WEBFISHING (GDWeave, 397), Voices of the Void (shimloader, 227) and Resonite (139). The other 23 have 52 or fewer each: Palworld has 19 there, Brotato 7 | M | guilhermegonwiemes |
| 22 | **Letter case for Bethesda games** | With names in another case, Wine reads whole folders to find a file. [Amethyst measured](https://github.com/ChrisDKN/Amethyst-Mod-Manager/wiki/Case-Alias-Symlinks) a big list starting in 1:35 instead of 2:45. We already match folders that exist; the rest is to write files with the case the game asks for. **?** Measure here first | M | guilhermegonwiemes |
| 23 | Offer Visual C++ to Skyrim and Fallout too | The app only says it is missing in games with BepInEx or MelonLoader (`gui.rs`, `vcrun_missing`). Script extender plugins need it as well: with Wine's own, they fail with "fatal error occurred while loading plugin" | S | guilhermegonwiemes |
| 24 | A list of mods known to break on Linux | Old versions of JContainers [always crash](https://github.com/ChrisDKN/Amethyst-Mod-Manager/issues/774); Persona 3's CostumeFramework did too, until the app mended it. A small file in `assets/` (mod, versions, what to do), read when installing and in "Problems" | S | guilhermegonwiemes |
| 25 | Say why the game crashed | "Problems" reads the logs of SMAPI, BepInEx and MelonLoader, and checks the scripts of The Witcher 3. Missing: Crash Logger (Skyrim), Buffout (Fallout 4), CrashContext (Unreal), Reloaded-II. The first thing to show is which mod owns the file named in the crash | M | guilhermegonwiemes |

### Games and stores

| # | What | Where it was seen, and why | Size | Who |
| --- | --- | --- | --- | --- |
| 69 | Persona 5 Royal and Persona 4 Golden | 77 of GameBanana's 300 most downloaded mods are for these two, and only 18 for Persona 3 Reload. They use Reloaded-II, which the app already installs and starts: what is missing is the definition of each game (with its number on GameBanana, for Browse) and trying it, as `src/reloaded.rs` only ran with Persona 3 Reload | S | guilhermegonwiemes |
| 26 | RimWorld: write the order | Today mods are only copied. The order is `ModsConfig.xml`; [rules](https://github.com/RimSort/Community-Rules-Database) and [Workshop data](https://github.com/RimSort/Steam-Workshop-Database) are CC0, and [Use This Instead](https://github.com/emipa606/UseThisInstead) (MIT) knows what replaces abandoned mods | M | |
| 68 | Popular games without a definition | Of the 240 most downloaded games on the Nexus, 171 have one, and many of the others are Unity games, which work without it. Left, by downloads: Mass Effect 1 to 3 (the originals), Diablo II: Resurrected, Fields of Mistria, XCOM: Enemy Unknown, Assassin's Creed Odyssey and Valhalla, Divinity: Original Sin 2 (the first edition), Nioh 2, Avatar: Frontiers of Pandora, theHunter: Call of the Wild, Neverwinter Nights 2, Fallout: London, Horizon Forbidden West, FINAL FANTASY XIII, X Rebirth, Zoo Tycoon 2. Some need a tool of their own: look at the most downloaded mods before starting. A few lines of TOML each ([docs/games.md](docs/games.md)) for the simple ones | S each | |
| 27 | Paradox games: Stellaris, Crusader Kings III, Hearts of Iron IV, Europa Universalis IV, Victoria 3 | All run on Linux, none is in the app. Mods are listed in `~/.local/share/Paradox Interactive/<game>/dlc_load.json`. [Irony](https://github.com/bcssov/IronyModManager) (MIT) joins the ones that clash, which is close to what we do for The Witcher 3. Start with the list, without joining. **?** The launcher keeps a list of its own | M | |
| 28 | Kerbal Space Program with CKAN's data | [CKAN-meta](https://github.com/KSP-CKAN/CKAN-meta) (CC0) has versions, dependencies and what clashes. The app knows the game, but not its mods | M | |
| 29 | More stores that answer without a key | Tried: Satisfactory (`api.ficsit.app`, 1910 mods), Hollow Knight ([modlinks](https://github.com/hk-modding/modlinks), MIT), Beat Saber (`beatmods.com/api`). None of the three games is in the app | M each | |
| 30 | ReShade as Anvil Organizer does it | Takes the `.dll` out of the installer of reshade.me without running it, and offers the shader packs from GitHub. Needs a real `d3dcompiler_47` in the prefix | M | |
| 31 | OpenMW | [Asked for](https://github.com/ModOrganizer2/modorganizer/issues/1609) in other managers. Each mod is a `data=` line [in openmw.cfg](https://openmw.readthedocs.io/en/stable/reference/modding/mod-install.html), so nothing is copied. `libloadorder` 18.8, which we use, knows OpenMW | M | |
| 32 | Steam Workshop, only to look | Show the subscribed mods in the list, marked as Steam's, so conflicts and the order make sense. [lmm](https://github.com/DonovanMods/linux-mod-manager) reads `appworkshop_<appid>.acf` and asks Valve about updates without a key. Don't change subscriptions: Steam has [an order of its own](https://www.neowin.net/news/steam-workshop-now-supports-load-orders-shows-mod-dependencies-and-more/) for some games | M | |
| 33 | Mods from GitHub releases, with updates | Several managers do it: paste the address, and new versions show up as the others do | M | |
| 34 | [Archipelago](https://archipelago.gg) (randomizer between games) | [Zephyr](https://github.com/Prismo-Studio/Zephyr) has it built in. **?** Find out what is left for the app when the mod is already on Thunderstore | M | |

### Upscaling and starting the game

| # | What | Where it was seen, and why | Size | Who |
| --- | --- | --- | --- | --- |
| 35 | Upscaling: DLSS, FSR and XeSS | [OptiScaler](https://github.com/optiscaler/OptiScaler) has 13.9 thousand stars, and [a client that runs on Linux](https://github.com/Optiscaler-Client/Optiscaler-Client). On Linux, the [request in DLSS Swapper](https://github.com/beeradmoore/dlss-swapper/issues/104) has over 100 votes. [Proton-CachyOS](https://github.com/CachyOS/proton-cachyos) does it with variables (`PROTON_USE_OPTISCALER`, `PROTON_DLSS_UPGRADE`): with that Proton, only offering the switch is enough. Its authors say **never in online games**, and the app has to say it too | M | |
| 36 | GameMode, MangoHud and Gamescope per game | [36 votes in Prism](https://github.com/PrismLauncher/PrismLauncher/issues/1398) for Gamescope. When Steam starts the game they go in its launch option, which the app already suggests for other things; when the app starts it (me3), it can put them in front | S | |
| 37 | Put a profile in Steam as a game, with its art | Heroic and Jackify do it. Makes it show up in game mode; today it goes only to the applications menu. Steam has to be closed: it writes `shortcuts.vdf` again when it exits | M | |
| 38 | "Without mods" for one start | A button to play online or to test, and back to how it was afterwards. The profiles already do the work | S | guilhermegonwiemes |
| 39 | A plugin for the Steam Deck's game mode ([Decky](https://github.com/SteamDeckHomebrew/decky-loader)) | Change profile, turn mods on and off without leaving the game. Better after 41, which gives it something to talk to | L | |
| 40 | A button for Proton's log | Turns `PROTON_LOG` on for one start and opens the file. Useful for the reports people send | S | |
| 41 | Command line: `--json`, and opening on a game or profile | [18 votes in r2modman](https://github.com/ebkr/r2modmanPlus/issues/448) for the second. Amethyst and lmm have the first | S | |

### Mods and profiles

| # | What | Where it was seen, and why | Size | Who |
| --- | --- | --- | --- | --- |
| 42 | A profile that follows a friend's | In Gale, who receives gets the changes of who shares. Today a code is a photo of that day. Gale has [a server for it](https://github.com/Kesomannen/gale-sync). **?** Find out where to keep the list without one of ours. Leave each person their own cosmetic mods: [it is what people ask Gale for](https://github.com/Kesomannen/gale/issues/428) | L | |
| 43 | Compare my list with another | A friend's code, or another profile: what is missing, what is extra, what has another version. Needs no server, and does half of 42 | S | |
| 44 | Merge two profiles | [Most voted request in Gale](https://github.com/Kesomannen/gale/issues/87) | S | |
| 45 | Change the options of a FOMOD later | The installer opens with what was chosen last time. The files kept from downloads are enough; what is missing is to keep the choices in the record | S | |
| 46 | What LOOT says about each plugin | `libloot` already gives the messages, dirty edits and what is incompatible; the app only sorts. Then "Clean" with xEdit, which it downloads | M | |
| 47 | Warn when the game's version and the script extender don't match | After an update of Skyrim or Fallout 4, the game opens without the mods or doesn't open. Compare the version of the `.exe` with the extender's file; then the same for the `.dll` of each mod | M | |
| 48 | Conflicts inside `.bsa`, `.ba2` and `.pak` | [Asked for in MO2](https://github.com/ModOrganizer2/modorganizer/issues/260). `src/bsa.rs` already reads the first two | M | |
| 49 | Check the installed files | `health.rs` sees what is gone; a file changed by something else goes unnoticed. Keep the hash in the record when installing, and compare on request | M | |
| 50 | Warn about mods taken down from the Nexus | The site removes or hides files, for malware too, and who already installed is never told. By its description, the new API (53) refuses links to files in quarantine and says when a mod was removed. Asking about the installed ones once a day is enough | S | |
| 51 | Groups inside groups | [50 votes in Prism](https://github.com/PrismLauncher/PrismLauncher/issues/154) for folders, which we have; Mortar names them `Looks/Hats` | S | |
| 52 | Import from Mod Organizer 2 | Was left out for lack of something to try it on, and Amethyst's author dropped theirs because profiles don't match well: import a copy, never touch the original. [GoodbyeWindows](https://github.com/Marc1326/GoodbyeWindows) shows that `modlist.txt` and each mod's `meta.ini` (which has the Nexus number) are enough. **?** Needs a real folder to test with | L | |

### Nexus, downloads and the rest

| # | What | Where it was seen, and why | Size | Who |
| --- | --- | --- | --- | --- |
| 53 | [Version 3 of the Nexus' API](https://api.nexusmods.com/openapi.yaml) | Gives what each **file** needs, with versions: today `src/deps.rs` guesses what is optional from the author's words. Also many mods in one request, and changelogs. Tried without a key: the trending mods come, the dependencies answer `401`. So who has no key stays with today's way, and it is also the plan B, as part of the API is marked experimental. **?** How many authors fill in the new dependencies wasn't measured | M | |
| 54 | Endorse, and the mods you track | Endorsing without opening the site, and the tracked ones as a filter in Browse. Endorsing is an action on the person's account: only on their click | S | |
| 55 | Limit of speed, and how many downloads at once | [Asked for in Heroic](https://github.com/Heroic-Games-Launcher/HeroicGamesLauncher/issues/2263) and others. It is always two (`AT_ONCE` in `src/downloads.rs`), with no limit. Mortar also stops them while the game runs | S | |
| 56 | "It worked" and "it didn't", by game | The app has definitions for 223 games, and few were tried with real mods. A button that opens a ready issue, and a page with the ones confirmed, as ProtonDB does. Nothing is sent by itself | M | |
| 57 | Run the game in a sandbox | A mod is a program with access to all your files. [Mortar](https://github.com/Rethunk-Tech/mortar) has it with bubblewrap, off by default, and says it isn't proven with real games. **?** See how it gets along with Proton's own container | L | |
| 58 | Other ways to install | CachyOS' repository (Amethyst [asked for a place there](https://github.com/CachyOS/CachyOS-PKGBUILDS/issues/1687)), Nix, and AppImage updates that Gear Lever understands | S each | |
| 59 | Smaller ones | Filter by "turned off", with the date ([Vortex](https://github.com/Nexus-Mods/Vortex/issues/18379)); search in the settings; pictures of the mod and others by its author; separate saves in the profile's export | S each | |

## 4. Needs a person

No code solves these.

| # | What | Who can |
| --- | --- | --- |
| 60 | Register linmods with the Nexus | The owner of the repository. [Their policy](https://help.nexusmods.com/article/114-api-acceptable-use-policy) asks public apps to contact support when there is a version to test. Until then, everyone pastes their own key, which the policy doesn't see as the way for a public app |
| 61 | Publish to the AUR (`packaging/aur/PKGBUILD`) | Someone with an account there |
| 62 | Try on the real thing | Anyone with the game: Skyrim, Fallout 4, Baldur's Gate 3, RE Engine, Hades, Balatro, Project Zomboid, Darktide, Owlcat's games, The Sims 4, RimWorld, Helldivers 2; a Nexus collection and a Wabbajack list from start to end; tools; sharing through Thunderstore; protontricks |
| 63 | Controller and Steam Deck | Anyone with one |
| 64 | ELDEN RING's archives (`Data*.bhd`) | Who has the game: `src/archive.rs` never read the real ones |

## 5. Known small fixes

| # | What | Who |
| --- | --- | --- |
| 65 | `docs/how-it-works.md` says that releases up to 0.2.4 were made as `LinCastr/linmods`. It was `LinCastr/lincast-mods`, and the command there fails with the wrong name | |
| 66 | The unit tests of `fetch` write lines in the user's real log | |
| 67 | P3R.CostumeFramework keeps old addresses in two more places (`PoseTableServiceBase`, `CostumeFaceAnimService`). No crash seen from them. Tell [its author](https://github.com/RyoTune/P3R.CostumeFramework) about the one we mended | |

## 6. Left out, and why

[docs/what-people-ask-for.md](docs/what-people-ask-for.md) has the others: Flatpak, links or an overlay in the place of copies, a version of
the game per profile, a portable version.

| What | Why |
| --- | --- |
| 4 GB patch (Fallout: New Vegas, Oblivion) | It was on the list. Proton does it by itself: `PROTON_FORCE_LARGE_ADDRESS_AWARE` is on by default in [its README](https://github.com/ValveSoftware/Proton) |
| CurseForge | Keys are for one approved app and can't be in public code, and authors can refuse other apps |
| LoversLab and ModDB | They have no API |
| Downloading from the Workshop without Steam | It depends on `steamcmd` and on each game allowing it. Who has the game subscribes in Steam |
| A window as dense as Mod Organizer 2's | The app is for who never installed a mod |
| DLC unlockers, getting around anti-cheat, clicking the Nexus' button for the person | They break the rules of the stores, and can cost people their accounts |
| Mods for Marvel Rivals, FINAL FANTASY XIV, EA Sports FC and other online games | They have many downloads, and can cost the person their account |
| Darktide's `patch.bin` | It isn't ours to hand out |

## Who was looked at

Amethyst, Fluorine, Anvil Organizer, Jackify, Limo, lmm, Mortar, Zephyr, Gale, r2modman, Vortex, NexusMods.App, Mod Organizer 2,
Wabbajack, LOOT, Stardrop, RimSort, Irony, CKAN, BG3 Mod Manager, BSManager, Satisfactory Mod Manager, Prism, Modrinth, Heroic, Lutris, Bottles,
Faugus, Playnite, SteamTinkerLaunch, DLSS Swapper, OptiScaler Client and the Decky plugins for mods: what they say they do, and the most
voted requests of each. They were read about, not run.

Next free number: 70.
