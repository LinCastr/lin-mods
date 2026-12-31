# linmods — notes for AI agents

Native Linux mod manager for Steam games (Vortex-like), Rust + Slint. Read this and
`README.md` before the first edit.

**Talk to the user in Brazilian Portuguese.** Code, comments, UI strings, commits and
docs are in English (some old comments are still in Portuguese; translate when touched).
Commit messages: short imperative English subject, no conventional-commit prefix needed.

## How to work here (not optional)

Most bugs come from rushed edits, not hard tasks.

1. **Read before writing.** Open the file you will change and the related ones.
2. **State the diagnosis before editing.** In 3–6 lines: what you understood, where the
   cause is (file and line) and what you will change. If the request can be read two
   ways, **ask** instead of guessing. A question costs one message; a wrong guess costs a
   session of undoing.
3. **Minimal scope.** Touch only what the request covers. No renaming, reordering,
   reformatting or "improving along the way". Unrequested refactors get rejected.
4. **One change at a time.** Edit, verify, then move on.
5. **Verify for real:** `cargo build` (and `cargo clippy`) with no new warnings; run the
   affected CLI path; for UI, a snapshot (see "Testing without clicking") when a display
   exists. Without verification, don't say it's done.
6. **Report honestly:** what changed, what you tested and what you did **not** test.
   Never write "fixed and tested" about something you only read. If a command, test or
   build fails, report every error clearly.
7. **Complex or multi-file task:** present the plan (scope, steps, files) and wait for the
   OK. Trivial isolated fixes can go straight in.

Absolute rules:
- **Pushing:** never push to `main`, force push, open releases or change repo settings
  unless the user asks. Pushing your own work to a `claude/...` branch is allowed and
  expected: in a cloud session, push after every commit so the work survives if the
  container breaks (a session once lost its network and its commits were stranded).
- **Never run a test with a safety guard removed against real paths.** To prove a test
  catches a bug, every path it can touch must be inside its own temporary HOME. Cloud
  containers run as root: a test that trashed `/etc` there killed the session.
- **Privacy:** never commit personal data, tokens, API keys, logs, or paths with a real
  home directory (`/home/<user>`). The repo is public.
- **Never overwrite user state** (`~/.config/linmods/`, `~/.local/share/linmods/`,
  the user's game folders and mods) while testing: use a fake `HOME`.
- Commands for the user to run: one per ```bash block, no leading `$`. The user's shell
  is fish, so bash-only syntax needs `bash -c '...'`.

## Visual: no "AI look"

Screens have been rejected before for looking "made by AI".

- Don't: emoji as icons, mockups of things that exist, "tip" cards with colored circle
  icons, everything in outlined boxes, cards inside cards, loose hex colors (colors come
  from `Theme`), marketing text (adjectives, exclamation marks, promises the app doesn't
  keep), gradients/glow/colored shadows/animations without a purpose.
- Do: one accent per screen (theme color only on what is on/selected), hierarchy through
  text rather than boxes, reuse the existing components in `ui/app.slint`, real controls
  that read state on open and apply immediately. Reference look: Steam, r2modman, the
  Claude app — minimal, dark, usable by anyone.

## Build and run

```sh
cargo build --release          # the installed desktop entry points to target/release/linmods
cargo run -- games             # CLI: games, mods, install, enable, disable, remove, unity, loader
```

Rust edition 2024, Slint 1.18 (`build.rs` compiles `ui/app.slint` with bundled
translations from `lang/`). The release profile uses LTO, so it takes ~2.5 min.

## Layout

| File | What |
| --- | --- |
| `src/main.rs` | CLI + entry. `#[macro_use] mod i18n;` must stay first (the `tr!` macro). |
| `src/gui.rs` | Everything the window does: state, callbacks, notifications, update check, DnD, watchers. |
| `ui/app.slint` | The whole UI. Global `Theme` colors set from Rust (`theme.rs`). |
| `src/steam.rs`, `vdf.rs` | Steam libraries, appmanifests, Proton detection, launch options, library art. |
| `src/games.rs` | `Loader` enum (SMAPI, MelonLoader, BepInEx), known games, loader detection. |
| `src/defs.rs`, `assets/games.toml` | Games the app knows, plus the user's own `games/*.toml` (format: `docs/games.md`). |
| `src/fetch.rs`, `downloads.rs`, `versions.rs` | Checked downloads that resume; the queue and the files kept; changing versions. |
| `src/order.rs`, `files.rs`, `labels.rs` | Who wins in `Loader::Files` games; single files off; groups and notes. |
| `src/mod_settings.rs` | Reads and changes .cfg, .ini, .json and .toml settings in place. |
| `src/backups.rs` | Copies of the saves when the mods change (`save-copies/<appid>/`), and going back to one. |
| `src/sets.rs` | Settings and saves of a profile's own, and where the saves are: the game's definition, Unity's folder, or `assets/saves.txt.gz` (made by `packaging/saves.py` from Ludusavi's manifest). |
| `src/rdr2.rs` | Red Dead Redemption 2: which part of an archive goes where, and versions of the same file. |
| `src/dragonage.rs` | Dragon Age: Origins: override folder, .dazip add-ins and AddIns.xml. |
| `src/witcher.rs` | The Witcher 3: compares the scripts of the mods with the game's, to find the ones of another version and the ones that change the same script. |
| `src/join.rs` | The Witcher 3: joins the scripts that several mods change (three-way merge with the game's), into `Mods/mod0000_LinMods`. |
| `src/patches.rs` | RE Engine and Helldivers 2: links that give the files of mods the next patch numbers. |
| `src/folders.rs` | The order of games whose mods have a folder each: `mods.settings` (The Witcher 3), `Mods/mod_order.txt` (Kingdom Come), `lml/mods.xml` (Red Dead Redemption 2), `mods/mod_load_order.txt` (Darktide), `data/mods.cfg` (Kenshi), `DefaultModOptions.ini` (XCOM 2), and the mods that are on in Owlcat's games. |
| `src/rimworld.rs` | RimWorld: writes the mods that are on, in order, to `ModsConfig.xml`, by what they say and the Community-Rules-Database. Also says what replaces abandoned ones (Use This Instead). Turns the mods of the Workshop on and off, and keeps a list for each profile. |
| `src/partners.rs` | RimWorld and Baldur's Gate 3: what a mod needs or doesn't work with, by its own files, against what is on. |
| `src/load_order.rs`, `lsf.rs` | The whole list that RimWorld and Baldur's Gate 3 load, to move by hand (Order tab). What goes against the rules is in `Records::own_order`. `lsf.rs` reads the mods in a save of Baldur's Gate 3. |
| `src/hades.rs` | Hades: reads `modfile.txt`, changes the game's files (Lua, SJSON, CSV) and keeps the clean ones (`Records::edited`). |
| `src/darktide.rs` | Darktide: has the loader's own program (in Proton) make the game load the mods, after every update of it. |
| `src/mistria.rs` | Fields of Mistria: gets Mods of Mistria Installer (for Linux) and runs it before "Play", when the mods or the game changed. |
| `src/shinryu.rs` | Yakuza, Like a Dragon and Judgment (`srmm` in the definitions): writes the order (`ModList.ml`), puts the loader of Shin Ryu Mod Manager in the game and runs its version for Linux before "Play", when the mods or the game changed. |
| `src/reloaded.rs` | Reloaded-II: its mods in `Reloaded-II/Mods/`, what they need (GitHub, GameBanana, its NuGet site), .NET in the prefix, `ReloadedII.json` and `AppConfig.json`. |
| `src/me3.rs` | ELDEN RING, Nightreign, Armored Core VI, Sekiro and Dark Souls III: downloads me3, writes its profile (`me3/<appid>/`), joins the tables, texts and events of the mods, and starts the game with it. |
| `src/regulation.rs` | Reads, writes and merges `regulation.bin` by row and field, with a `Kit` for each game: `assets/eldenring*`, `nightreign*` and `armoredcore6*` (made by `packaging/eldenring.py` from Smithbox's definitions). |
| `src/regulation/upgrade.rs` | Brings the tables of a mod made for an older version to the game's, with `assets/<game>-versions.zst` (same script). |
| `src/texts.rs`, `events.rs` | ELDEN RING: join the texts (FMG) and the events (EMEVD) of several mods over the game's own. |
| `src/archive.rs`, `bnd.rs`, `dcx.rs` | ELDEN RING's formats: the game's archives (BHD5, with `assets/<game>-keys.txt`), containers and compression. |
| `src/larian.rs` | Baldur's Gate 3: .pak headers and modsettings.lsx. |
| `src/curated.rs`, `wabbajack.rs`, `bsa.rs` | What the author of a collection chose; Wabbajack lists; Bethesda archives. |
| `src/packs.rs` | Conflicts inside archives: `.bsa` and `.ba2` by the order of the plugins, `.pak` and `.utoc` of the Unreal Engine by their names, and the `.pak` of Baldur's Gate 3, Kingdom Come and the RE Engine by the order of the mods. |
| `src/gallery.rs` | The lists of Wabbajack's gallery (one JSON per author, read in parallel, cached). |
| `src/tools.rs` | Programs run in the game's prefix, and the ones it can download (`offers`). |
| `src/reshade.rs` | ReShade from inside its installer, which never runs, and the shaders of its authors, each as a mod. |
| `src/crash.rs` | Whose file the last crash was in: the reports of Crash Logger, Trainwreck, Buffout and the Unreal Engine. |
| `src/broken.rs`, `assets/broken.toml` | Mods that don't work on Linux, by version, and programs for Windows in a game's version for Linux. |
| `src/without.rs` | One start without mods: they go off with the loader's DLL, and come back when the game closes (state in `Records::aside`). |
| `src/problems.rs`, `hunt.rs` | What the loader's log says about the last run; finding the mod behind a problem by halves (state in `Records::hunt`). |
| `src/diagnose.rs`, `nexus_login.rs` | Report for bugs, without personal data; browser sign-in (OAuth with PKCE), off until the Nexus gives a client ID (`LINMODS_NEXUS_APP`); with it, the window no longer takes keys. |
| `src/follow.rs` | Profiles that follow a list at an address (a .r2z, or a synced profile of Gale): sees when it changed, and what left it goes off (`Records::follows`). |
| `src/fomod.rs` | FOMOD installers: reads ModuleConfig.xml, keeps the rules of the groups, stages the chosen files; the normal install does the rest. |
| `src/health.rs` | Files of the mods that are gone, or that Steam put the game's own over; keeps `Records::originals` in line with the updates of the game. |
| `src/sums.rs` | Size and SHA-256 of each file as it was installed (`<appid>.sums.json`), for "Check" in the Tools tab. |
| `src/generated.rs` | Files that mods create while the game runs: folder compared before and after "Play". |
| `src/play.rs` | Starting a game as "Play" does, also from the entries of the applications menu (`desktop::add_profile`). |
| `src/start.rs` | What goes along when a game starts: GameMode, MangoHud, Gamescope (the launch option for Steam), what the game's Proton can do for upscaling, `assets/closed.sh` (bubblewrap: the game only sees its own files), and one start with Proton's log. |
| `src/plugins.rs` | Plugins (.esp/.esm/.esl): libloadorder reads and writes the order in the prefix, libloot sorts it with LOOT's masterlists. |
| `src/extender.rs` | Script extenders and their plugins against the version of the game (SKSE64, F4SE, SFSE). |
| `src/pe.rs` | What a Windows program or .dll says about itself: version, imports, exports. |
| `src/aliases.rs` | Skyrim and the others like it, in Proton: links with the other spellings of the folders of `Data` (`data`, `Data/TEXTURES`), so that Wine doesn't read whole folders. |
| `src/bethesda.rs` | Script extenders (their loader takes the launcher's place) the .ini keys for loose files, and the list of archives of Fallout 76. `sync` runs after every change and before "Play". |
| `src/mods.rs` | Listing mods (SMAPI/Thunderstore manifests, DLLs), enable/disable, uninstall. |
| `src/install.rs` | Archive extraction (zip native; 7z/bsdtar for others) and file placement per loader. |
| `src/deploy.rs` | Every write to a game folder: undo log (also on disk while the lock is held, for when the app is killed), letter case of existing folders. |
| `src/records.rs` | `~/.local/share/linmods/<appid>.json`: which files each mod and the loader installed, and the copies kept in `.linmods-replaced/`. |
| `src/nexus.rs` | Nexus API v1, `nxm://` links, API key in the keyring (file fallback, 0600). |
| `src/thunderstore.rs` | Thunderstore's API, which Hexium answers too (`Store`; a package written `hexium:Owner-Name` is of the second): package refs, dependency resolution, download, install (CLI `ts install`). |
| `src/redmod.rs` | Cyberpunk 2077: finds the mods for REDmod in an archive, has it prepare them before "Play" when they changed, and takes what it made away when there are none. |
| `src/launchers.rs` | Heroic, Lutris, Bottles and Faugus games as `SteamGame`s: an AppID of the app's own (0x4000_0000 up), how to start them, their prefix. |
| `src/proton.rs` | DLL overrides in the prefix's `user.reg`, Visual C++ through protontricks. |
| `src/browse.rs` | Search: Nexus GraphQL (`api.nexusmods.com/v2/graphql`, no key) and Thunderstore lists; "already installed / similar" matching. |
| `src/gamebanana.rs` | GameBanana's API (no key). Its mods are a `NexusSource` with the domain "gamebanana": check `nexus::is` where the Nexus' own rules apply. |
| `src/github.rs` | Mods from the releases of a repository, with updates. A `NexusSource` with the domain "github", the number of the repository and of the file. |
| `src/web.rs` | The app's own window for download pages of the Nexus: another process (`linmods web`), WebKitGTK loaded with dlopen. It never clicks or reads the page. Files of "Manual Download" go to `downloads/manual-*/`, and `nexus_get::by_hand` finds out which file of the mod it is. |
| `src/before.rs` | What is said about a file of the Nexus before the download: the files of other mods that it would replace (`install::would_replace`, from the names of what is inside) and the DLC that is missing (`dlc` in the definitions). |
| `src/deps.rs` | Missing dependencies (SMAPI manifests → smapi.io, Nexus requirements). |
| `src/collections.rs` | Nexus collections: link, list (GraphQL, no key), what is missing. |
| `src/profiles.rs` | Profiles: the one in use is what is on disk, the others are lists in the record. `enter` changes everything in one `Deploy`. |
| `src/profile_code.rs` | Thunderstore profile codes (r2modman): reads the list and settings, installs the exact versions. |
| `src/compare.rs` | What is on in one list of mods and not in another: a profile, a code or a file (.r2z). |
| `src/r2modman.rs` | Import an r2modman profile into the game folder. |
| `src/gui/browse_tab.rs` | The Browse tab and the confirmation dialog. |
| `src/gui/replace_prompt.rs` | Installs that stop to ask (`Stop`), "Replace files of other mods?" and "Restore to vanilla". |
| `src/gui/update_check.rs` | Background update check, the Settings section and "Restart now". |
| `src/gui/import_list.rs` | "Import a list": profile codes and Nexus collections (free accounts: one page at a time). |
| `src/gui/profile_menu.rs` | The profile menu and its dialogs. |
| `src/gui/plugins_tab.rs` | The Plugins tab. |
| `src/gui/fomod_prompt.rs` | The FOMOD dialog. |
| `src/gui/nexus_get.rs` | Getting Nexus mods by ID (search, updates, dependencies): direct for Premium, the file's page for the others, one after another. |
| `src/gui/keys.rs` | Keyboard, controller (evdev, no udev), size of the interface, game mode. |
| `src/gui/{downloads_page,versions_prompt,selection,labels_menu,files_prompt,order_tab,settings_tab,tools_tab,problems_prompt,hunt_prompt}.rs` | One part of the window each. |
| `src/news.rs` | What changed since the installed version: Thunderstore's CHANGELOG, `changelogText` of the Nexus' files. |
| `src/nexus_account.rs`, `src/gui/nexus_mine.rs` | Endorsing and tracking mods of the Nexus, only on the person's click, and the ones that are tracked. |
| `src/needs.rs` | What each file of the Nexus needs, with versions (version 3 of its API, with a key). `deps.rs` goes by the page when it doesn't answer. |
| `src/worked.rs` | "It worked" and "It didn't": the address of a form on GitHub. The games somebody confirmed have `tried` in `assets/games.toml` and a row in `docs/tested-games.md`. |
| `src/paradox.rs` | The strategy games of Paradox: writes the mods that are on, in order, to the list that the game loads. |
| `src/workshop.rs`, `src/gui/workshop_list.rs` | What Steam keeps for a game from the Steam Workshop, to look; those of tModLoader can be turned on and off. |
| `src/tmod.rs` | tModLoader: its list of the mods that are on (`enabled.json`), those of the Workshop too, one for each profile; reads from a `.tmod` what it needs. |
| `src/openmw.rs` | OpenMW: the plugins and archives of Morrowind's mods in its `openmw.cfg`. |
| `src/repak.rs` | The `.pak` of the RE Engine: reads the numbers of the files in one, and makes one of loose files. |
| `src/catalog.rs` | Sites that give their whole list at once: CKAN, ficsit.app, Hollow Knight's Modlinks, BeatMods and Geode. `NexusSource`s with domains of their own. |
| `src/organizer.rs` | Mod Organizer 2: copies the mods of one of its profiles to a new one here. |
| `src/meta.rs` | Mod icons (64px PNG cache) and cached Nexus mod info (6 h TTL). |
| `src/loaders.rs` | Installing MelonLoader / BepInEx (5 for Mono, 6 BE for IL2CPP) into Unity games. |
| `src/desktop.rs` | `.desktop` entry, icon, `x-scheme-handler/nxm` registration. |
| `src/shortcuts.rs` | Profiles as games of the Steam library (`shortcuts.vdf`, binary). |
| `src/update.rs` | Self-update from GitHub releases: only builds compiled with `LINMODS_RELEASE`. Debug builds read `LINMODS_UPDATE_SERVER` (tests). |
| `src/ipc.rs` | Single instance: a second launch with an `nxm://` URL hands it over a Unix socket. |
| `src/json.rs` | `linmods --json <command>`: the answers for other programs. |
| `src/migrate.rs` | Moves data left by the old names (linex-mods, lincastr-mods, lincast-mods, lin-mods), hidden folders in the games included. |
| `src/i18n.rs`, `tr/` | `tr!("English", "Português")` for Rust strings, a proc macro that reads the other languages from `lang/<l>/LC_MESSAGES/messages.po` at compile time; Slint uses `@tr()` + `linmods.po`. See `docs/translating.md`. |
| `src/theme.rs` | Default dark palette or colors from wallust/pywal `colors.json`. |
| `tests/cli.rs` | End-to-end CLI tests against a fake Steam library in a temporary HOME. |
| `docs/how-it-works.md` | For users: what the app writes, keeps and undoes. Keep it true. |
| `decky/` | Plugin for the Steam Deck's game mode: `main.py` runs the command line, `dist/index.js` is written by hand. |
| `packaging/` | AppImage script, desktop entry, PKGBUILD. |
| `docs/amethyst-research.md` | Research notes on Amethyst Mod Manager (how Nexus/loaders behave on Linux). |
| `docs/elden-ring-research.md` | How mods of ELDEN RING work, what can be merged, and the plan for it. |
| `ROADMAP.md` | What is still to do, shared by who works on the app: put your name on an item before starting it, delete its line in the change that finishes it. |
| `docs/what-people-ask-for.md` | Complaints and wishes about other mod managers, with sources: what was built from them, and what was left out. |

## Rules learned the hard way

- Every new visible string: `@tr("...")` in Slint **and** an entry in every `linmods.po`;
  `tr!(en, pt)` in Rust **and** an entry in every `messages.po` (a test checks both). msgids must be unique in the `.po` (a duplicate breaks the build).
- `.desktop` `Exec=` must be unquoted (xdg-mime rejects quoted Exec). `current_exe()` can
  end in " (deleted)" after a rebuild; `desktop::exe_path` strips it. Only rewrite the
  entry when its Exec is stale, or test builds hijack the user's nxm handler.
- The GUI prefers XWayland (`gui::prefer_x11`) because winit has no drag & drop on Wayland;
  `WINIT_X11_SCALE_FACTOR=1` when there is no `Xft.dpi`, or the UI is scaled 1.33x.
- The app was lincast-mods until 0.2.2 and lin-mods until 0.2.4, and those updaters only accept a program that calls itself
  that: the release carries copies under the old names, and `update::name_and_version` answers for them.
- Never log the Nexus one-time download key (`NxmLink::redacted`).
- `records::put` ignores overlaps in shared dirs (`UserLibs/`) and replaced files, otherwise
  installing one mod drops another mod's record.
- Never write to a game folder with `fs` directly: go through `Deploy`, holding
  `records::lock`, and save the record before `commit`.
- Proton games need `WINEDLLOVERRIDES` (`winhttp=n,b` BepInEx, `version=n,b` MelonLoader).
- `Loader::Files` games (Skyrim, Witcher 3) have no mods folder of their own to scan: the record is
  the list, every file is recorded, the game's own files go to `Records::originals`, and a disabled
  mod's files wait in `.linmods-disabled/<n>/` (`Record::off`).
- Anything that can be clicked is a `Focus`/`Press` in `app.slint`, with a `label`: the keyboard, the
  controller and screen readers depend on it. What is inside a dialog also needs `over: true`.
- `records::lock` twice for the same game in one process deadlocks.
- Flickable: use `content-*`, not the deprecated `viewport-*`.

## Testing with clicks (local session)

Never send clicks or keys to the user's display: they may be playing. Start a separate `Xwayland :97`
in a hidden workspace, open the app there with a fake HOME (`DISPLAY=:97`,
`LINMODS_APP_ID=linmods-test`, `DBUS_SESSION_BUS_ADDRESS=unix:path=/nonexistent`), and use XTest and
`import -window root` on that display. Tests of accessibility need a private D-Bus and
`GSETTINGS_BACKEND=memory`: turning it on writes to the user's dconf.

## Testing without clicking

Env vars read by `gui.rs` for headless screenshots (needs a display):
`LINMODS_SNAPSHOT=out.png` (save window and quit), `LINMODS_GAME=<appid>`,
`LINMODS_PAGE=1|2|3` (settings / add game / downloads), `LINMODS_MESSAGE="a|b|c"`, `LINMODS_PANEL=1`,
`LINMODS_PROPS=<mod id>`, `LINMODS_DROP=<archive>` (as if dropped on the window),
`LINMODS_IMPORT=<code>` (import dialog), `LINMODS_TAB=<n>` (tab of the game page), `LINMODS_RESTORE=1`, `LINMODS_PROBLEMS=1`, `LINMODS_HUNT=1`, `LINMODS_SETUP=0|1|2` (step of the first-time help, which snapshots skip otherwise), `LINMODS_ACCEPT=1` (answers the dialog), `LINMODS_SORT_DESC=1`, `LINMODS_SNAPSHOT_DELAY=<ms>`, `LINMODS_APP_ID`.
Debug builds also read `LINMODS_DOTNET`, `LINMODS_RELOADED_PACKAGES`, `LINMODS_NEXUS_API`, `LINMODS_NEXUS_SITE`, `LINMODS_GAMEBANANA`, `LINMODS_WABBAJACK`, `LINMODS_GITHUB`, `LINMODS_NEXUS_OAUTH` ("address id"), `LINMODS_THUNDERSTORE`, `LINMODS_HEXIUM`, `LINMODS_WORKSHOP` and
`LINMODS_UPDATE_SERVER` `LINMODS_CATALOG` (servers of the test's own), `LINMODS_DIE_AT` (stops at that step of a change, as if killed) and `LINMODS_CONTROLLER` (a pipe with evdev events).
A fake Steam library (fake `HOME` with `.local/share/Steam/steamapps/...`) works for
CLI tests. In a cloud session there is no display and no Steam: limit yourself to
`cargo build`, `cargo test`, `cargo clippy` and CLI runs against a fake library.

## Status (2026-12-24)

Done: games/loader detection, install/enable/disable/remove with records, Nexus
"Mod Manager Download" (nxm), notifications + bell, wallust theme, loader installer,
drag & drop, mod icons, English UI + pt_BR, right-click menu, properties, sort, update check.
Code comments are all in English. CI (`.github/workflows/ci.yml`) runs
`cargo clippy --all-targets -- -D warnings` and `cargo test`: keep both clean.

Security audit done (2026-10-11): archive symlinks/FIFOs skipped, archive names and record
paths that escape the game folder rejected, nxm links validated, the one-time key redacted
from error messages, IPC sockets owned and 0600, key file forced to 0600.

Not yet tested by the user with the mouse: right-click menu, real drag & drop, dragging
the scrollbar, loader install on a real game, copying the launch option.

Next / open:
- Done since: Browse tab (Nexus GraphQL search + Thunderstore community list), source marks,
  Thunderstore updates/Update all, missing dependencies (SMAPI manifests + smapi.io, Nexus
  requirements), r2modman profile import, `ror2mm://` handler (the user moved it from
  r2modman on purpose). Free Nexus accounts can't download through the API: the app opens
  the files page and the site's button comes back as nxm://.
- Rewriting the first ~15 Portuguese commit messages needs a force push to the public
  repo: only with the user's explicit OK.
- Releases: a tag `vX.Y.Z` on `main` runs `.github/workflows/release.yml`, which builds the AppImage and
  the binary and publishes them with that version's notes from `CHANGELOG.md`. Bump `Cargo.toml`,
  `Cargo.lock` and `packaging/aur/PKGBUILD` first. Only when the user asks.
- ELDEN RING through me3, with tables, texts and events joined and old tables brought up to date, is there as experimental,
  tried in the game (1.17.3) with joined tables and texts of two small mods, up to the first room. Joined events weren't tried. The game closes by itself when the ZSTD window of
  `regulation.bin` is 2 MB or more (`dcx::zstd` uses 64 KB), and Proton gives `DLC.bhd` a new date at every start (`archive::mark`). After an update of
  the game, run `packaging/eldenring.py` with a new Smithbox (`docs/elden-ring-research.md`).
- Not tried on the real thing yet: every game without a loader (Skyrim, Baldur's Gate 3, RE Engine, Unreal,
  Nightreign, Hades, Balatro, Project Zomboid, Darktide, Owlcat's games, The Sims 4, RimWorld, GTA, Helldivers 2 and the others added with them), a real collection and Wabbajack list, the Nexus sign-in, tools (xEdit cleaning and ReShade included), a profile in the Steam library, a real
  controller and Steam Deck, sharing a profile through Thunderstore, protontricks.
- The GitHub repository is called linmods since 2026-12-26, and GitHub redirects the old addresses: don't create another one
  called lin-mods or lincast-mods, or the redirect ends. Updaters up to 0.2.4 refuse downloads from the new address (nobody
  uses them), so the copies under the old names in the release can go.
- Left out on purpose: hardlinks/symlinks/overlay (`docs/how-it-works.md`) and Flatpak (`packaging/README.md`).
- The AUR package has to be published by the user (`packaging/aur/PKGBUILD`).
