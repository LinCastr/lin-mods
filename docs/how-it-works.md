# What the app does to your game folder

Mods go straight into the game folder, so the game runs modded from Steam, from its launcher or
from the app, with nothing mounted and nothing running in the background. In exchange, the app
keeps a record of every file it puts there, and this page says what that record is good for.

## Installing

- An install is one operation: if anything fails halfway, what was already copied is undone.
- The same goes for the app being closed halfway: each step is written down before it is made, in
  `~/.local/share/linmods/undo/`, and the next start undoes them. A power cut can lose the last steps, if the system hadn't
  written them to the disk yet.
- An archive can only write inside the game folder. Paths that leave it, symbolic links and special
  files are refused.
- Some games read mods from the Windows user's folder (Documents, AppData). There is a link to it in the
  game folder, `.linmods-user`, and the same rules apply to it.
- When a file is already there and belongs to another mod, the app asks. The other mod's copy is
  moved to `.linmods-replaced/`, not deleted, and comes back when the newer mod is removed.
- In games without a mod loader, the game's own files that a mod replaces are kept the same way.
- Settings you edited stay when a mod is reinstalled or updated.
- What you choose in a mod's installer (FOMOD) is kept in the record, so that the installer opens with it the next time.
- A script extender (SKSE and its siblings) has to start the game, so its loader takes the place of the
  game's launcher. The launcher is kept, and comes back when the extender is turned off or removed. To
  change the graphics settings in it, turn the extender off for a moment.

- Reloaded-II and its mods go to `Reloaded-II/` in the game folder. A DLL with the name of one that the game loads
  (`winmm.dll`) starts it, from beside the game's program. Turning "Reloaded-II" off in the list gives the plain game.
- What these mods need comes in its last version, which their authors only try with the last version of the mod. When
  something has to be downloaded and the author has a newer version of the mod on GitHub, the app offers that one
  instead of your file.
- `Reloaded.Hooks`, which most of these mods need, has a problem that makes games crash in Proton. Until its author
  releases the fix ([Reloaded.Hooks#32](https://github.com/Reloaded-Project/Reloaded.Hooks/pull/32)), the app makes the
  same change in the copy it installs (`x64/Reloaded.Hooks.dll`). It only does so in the version that it knows.
- `P3R.CostumeFramework` 1.12.1, which FEMC needs in Persona 3 Reload, writes to tables that the game already threw away
  when a character changes clothes, and the game crashes, often in the first scenes of a new one. The app changes its
  DLL to write them only when the game loads them, also in what was installed before. Its other versions stay as they are.
- A mod for Reloaded-II that needs something which isn't there doesn't load, nor do the ones that need it: Reloaded-II
  itself would load none.

- D2RMM (Diablo II: Resurrected) and Forger (Assassin's Creed) are the ones that put their mods in the game, when you open them
  in the Tools tab. The app only puts the mods where they read them. Forger changes the game's archives and keeps copies: take
  a patch off in Forger before you turn it off or remove it here, or its changes stay in the game.

- SMAPI takes the place of the script that starts Stardew Valley on Linux, as its own installer does. The
  game's script is kept, and "Restore to vanilla" brings it back.

## Turning off and removing

- A mod that is off is out of the folders that the game reads (`.linmods-disabled/`), with its files
  intact.
- A single file that is off waits in the same folder, and stays off when the mod is updated.
- Removing sends the files to the system's trash. Files that another mod also installed stay.
- **Restore to vanilla** removes every mod the app installed, the loader if the app installed it, the
  settings and caches that the mods created in games started from the app, and puts the game's files
  back. It never takes mods you copied by hand, and it names them.
- Saves are never touched. A mod can still write things into a save that the game doesn't like without
  the mod: back them up before removing mods from a game in progress.

## Finding a broken mod

- The mods are turned off and on as in a change of profile, and the list as it was is saved before
  the first one goes off. Closing the app halfway loses nothing: the game's page has a link to go on or
  to stop, and stopping puts everything back.
- A mod only goes off together with the ones that need it, when the app knows about them (SMAPI,
  Thunderstore and plugins).
- What a mod wrote in a save isn't undone by turning it off. Use a new game, or a copy of the save.

## Playing once without mods

- "Play once without mods" turns the mods of the profile off, moves the loader's DLL (`winhttp.dll` or `version.dll`) to
  `.linmods-disabled/.loader/`, and starts the game. When it closes, the mods that were on come back.
- If linmods is closed meanwhile, they come back the next time it opens and sees that the game isn't running.
- A script extender that Steam's launch option starts in the place of the game stays: without it nothing would open.

## Profiles

- A profile is a list, not a copy: which mods are on, whose copy is used when several have the same
  file, and the order of the plugins. Changing profile turns mods on and off, as you would by hand.
- The change is one operation: if a file can't be moved, the ones already moved go back and the profile
  stays the same. It is refused while the game is open.
- Installing, turning on and turning off only change the profile in use. Removing a mod takes it out of
  all of them, and the app asks first.
- The mods' versions are the same in every profile, and so are their settings and your saves, until you
  give a profile its own in the menu. Those start as a copy, and wait in `.linmods-profiles/` (settings)
  and `~/.local/share/linmods/saves/` while another profile is in use. Turn off the Steam Cloud for a
  game whose profiles have their own saves: it would mix them.
- Sharing a profile sends the list of mods and, if you leave it on, their settings. Thunderstore keeps
  the codes, and whoever has one can read it. Your saves only go in a file, when you choose it, and the profile
  that is made from that file has them as its own. Some games keep the saves in a folder with your Steam number:
  those only work with the same account.
- "In the applications menu" writes `linmods-<game>-<number>.desktop` in `~/.local/share/applications/`. It changes
  when the profile gets another name, and goes away with the profile.
- "In the Steam library" adds an entry to `userdata/<user>/config/shortcuts.vdf`, with the pictures of the game in `grid/`, for
  whoever opened Steam last. Your other entries stay byte by byte. Steam has to be closed, because it writes over that file while
  it is open.
- "Update the game only when it is opened" changes one line (`AutoUpdateBehavior`) of Steam's file about the game,
  `appmanifest_<game>.acf`: the same choice that is in the properties of the game. With Steam open the app doesn't write there, and opens
  that page instead.

## Lists

- A collection and a Wabbajack list become a new profile. They stay "not finished" until every mod has
  arrived, and **Collections…** goes on from there. What the author chose is kept in
  `~/.local/share/linmods/collections/`.
- When a new revision of a collection leaves a mod out, that mod is turned off, not removed.
- The mods of Mod Organizer 2 are copied, each with its files, and what was in its `overwrite` folder as one more mod. Nothing is
  written in its folder. The mods that were off and the saves stay out, and the app says where the saves are.
- A Wabbajack list is made from the original archives, which stay in
  `~/.local/share/linmods/downloads/wabbajack/`. Every file has to match the list. Textures keep their
  original size. If one archive is missing, nothing is installed.

## Tools

- xEdit, Pandora and Synthesis, downloaded from the Tools tab, go to `~/.local/share/linmods/tools/`, one copy for every
  game. DynDOLOD and BodySlide come from their pages of the Nexus: DynDOLOD goes to the same folder, and BodySlide is a mod.
- Synthesis and DynDOLOD need Microsoft's .NET, which goes to the prefix the first time they open and stays there.
- A tool runs in the game's prefix with the game's Proton. In Skyrim, Fallout and Oblivion the app writes in
  the prefix's registry where the game is, because the tools look there. The files it creates in the game folder
  become a mod called "Output of …".
- "Clean", in the Plugins tab, opens xEdit on that plugin, which takes out what LOOT says is left over and closes. xEdit keeps a
  copy of the plugin in its own folder of backups, in `Data`.
- ReShade, from the Tools tab, is taken out of the installer of [reshade.me](https://reshade.me), which never runs. It goes beside the
  program of the game with the name of the DLL that draws it (`dxgi.dll`, `d3d9.dll` or `opengl32.dll`), and `reshade-shaders/`
  next to it. Each pack of effects is a mod of the list. Microsoft's `d3dcompiler_47`, which the effects need, goes to the
  prefix through protontricks and stays there.

## Outside the game folder

| Where | What |
| --- | --- |
| `~/.local/share/linmods/` | The records, one file per game, and `<game>.sums.json`, with the size and the SHA-256 of what was installed, to find what changed since; the downloads kept (you can choose another folder, or not keep them); collections; saves of profiles; `github.json`, the names of the repositories that mods came from; `pages.json`, the mods you chose whose page is still to be clicked. |
| `~/.local/share/linmods/save-copies/` | Copies of the saves, made when the mods changed and the saves are not the ones of the last copy. The last 5 stay, and the last 5 you asked for. The app only does it by itself up to 1 GB, and in games whose folder of saves it knows: the ones it has a definition of, Unity games, and the ones of the list of Ludusavi (`assets/saves.txt.gz`), which it reads without the internet. Going back to a copy only replaces what that copy has. |
| `~/.config/linmods/` | Preferences, and the games you define. |
| `~/.local/share/linmods/web/` | Cookies of the Nexus, when you use linmods' own window for its pages. Only your user can read them; **Sign out** in Settings deletes them. |
| `~/.cache/linmods/` | Icons, lists and downloads. Can be deleted. |
| System keyring | The Nexus API key, or the session when you sign in with the browser. Without a keyring, a file in `~/.config/linmods/` that only your user can read. |
| The game's Wine prefix | The loader's DLL override (**Fix**) and, in Skyrim, Fallout, Oblivion and Starfield, the plugin list. `user.reg` is backed up first. |
| The prefix's `Reloaded-Mod-Loader-II/ReloadedII.json`, in AppData | Where Reloaded-II and its mods are. One that you had is kept, and comes back when the loader is turned off or removed. |
| The prefix's `Program Files/dotnet` | Microsoft's .NET, for Reloaded-II. It stays when the loader is removed. |
| Dragon Age: Origins' `AddIns.xml` | The add-ins (.dazip) that are on. The other entries stay. |
| `Morrowind.ini` | The plugins that are on, in `[Game Files]`. |
| RimWorld's `ModsConfig.xml`, in the user's folder | The mods that are on, each after the ones it has to come after: by what its `About.xml` says, and by the [rules of the community](https://github.com/RimSort/Community-Rules-Database). The order you gave the others stays, and so do the mods that aren't of the app. What you drag in the **Order** tab is written here at once, and the app remembers it where the rules ask for something else, until **Forget what I moved**. Before the game made the file, nothing is written. The mods of the Workshop are turned on and off here only when you ask. **Put the mods in order** keeps the list of before in `ModsConfig.xml.bak`. A profile has the whole list, with its order. |
| `~/.local/share/linmods/linmods-closed` | Only when you turn on "Only its own files" for a game: the script that goes in its launch option. It uses bubblewrap: the system can only be read, your folder is an empty one with Steam's folder (to read, without who is signed in), and the game writes in its folder, its prefix and the shader caches. What it writes anywhere else is gone when it closes. The network, the screen and the sound stay as they are, so a mod can still use the internet. Only for games in Proton: the ones for Linux keep their saves in your folder. |
| `user_settings.py`, in the folder of the game's Proton | Only while a start with Proton's log lasts: it asks for the log, answers only for this game and for ten minutes, and goes away when the game closes. One of your own is left alone, and the app says what to write in the launch options instead. The log is in `~/.local/state/linmods/proton/`. |
| `re_chunk_000.pak.patch_NNN.pak` in RE Engine games | Links to the `.pak` files of the mods that are on, which are in `.linmods-paks/`. The numbers follow the game's own patches, and are done again when a mod or the game changes. Without REFramework, the loose files of a mod (`natives/`) are packed in one of these too. |
| `data/<name>.patch_N` in Helldivers 2 | The same, for its mods: links to the files in `.linmods-paks/`, numbered after the patches that you put there yourself. |
| Kenshi's `data/mods.cfg` and XCOM 2's `DefaultModOptions.ini` (War of the Chosen) | The mods that are on. The entries that aren't of the app's mods stay. |
| `Fallout76Custom.ini` | The archives (`.ba2`) of the mods that are on, in `sResourceArchive2List`. The ones you wrote there stay while they are in `Data`. |
| Baldur's Gate 3's `modsettings.lsx`, in the prefix or, in the version for Linux, in `~/.local/share/Larian Studios` | The mods that are on. The game uses the last one, so the top of the Order tab goes last. Entries of mods from the game's own manager stay in their places, and you can drag them in the **Order** tab too. |
| The Witcher 3's `mods.settings` | The `Priority` of the mods that are on, when there are two or more: the top of the Order tab gets the lowest number, which wins. A mod that the game turned off stays off, and what other programs wrote stays. |
| The Witcher 3's `Mods/mod0000_LinMods` | Scripts of the game that two or more of your mods change, with the changes of all of them. Made again when the mods, their order or the game change, and removed when nothing needs it. Changes in the same place aren't guessed: the mod lower in the list stays out, and the app says which. Scripts that you joined with Script Merger stay yours. The Order tab turns this off. |
| Kingdom Come: Deliverance's `Mods/mod_order.txt` | The folders of the mods, when the order isn't the alphabetical one that the game uses by itself. The app takes the spaces out of the names of the folders that it installs. With a space, a `#` or an accent in the name of another one it doesn't write the list: the game would leave that mod out. Kingdom Come II isn't covered. |
| Kingdom Come: Deliverance's `mod_status.xml` | What the game itself writes the first time it opens. The app writes it when the game was never opened: without it, the game renames `Mods` to `mods_old` and loads no mod. It stays |
| Red Dead Redemption 2's `lml/mods.xml` | The list of Lenny's Mod Loader, when there are two or more mods for it: it uses the last one, so the top of the Order tab goes last. What you chose in the loader's own program stays. |
| Darktide's `mods/mod_load_order.txt` | The mods that are on: the loader loads only what is there. It uses the last one, so the top of the Order tab goes last. Comments and lines that aren't of the app's mods stay. |
| Darktide's `bundle/bundle_database.data` | The bundle of Darktide Mod Loader. The app runs the program that comes with the loader on a copy, and keeps the game's own as `.bak`. Every update of the game takes the change out: it is done again when you install a mod or press **Play**, and undone without the loader. |
| tModLoader's `Mods/enabled.json`, in its folder in your home | The names of the mods that are on, those of the Steam Workshop too: the switches of the app change it, with what a mod needs or what needs it, and each profile has its own. What you choose in the game's menu stays. |
| Yakuza, Like a Dragon and Judgment: `ModList.ml`, `YakuzaParless.asi`, `YakuzaParless.ini`, `YakuzaParless.mlo` and `version.dll` (`dinput8.dll` up to Yakuza 6), beside the game's program | The mods that are on and their order, and the loader that has the game read them. [Shin Ryu Mod Manager](https://github.com/SRMM-Studio/ShinRyuModManager) makes the list, when you press **Play** and something changed since the last time. The app downloads its newest version to `shinryu/`. What was in the folder before the app stays, and without mods the rest goes away. |
| Fields of Mistria's `assets.zip` | The mods that are on. [Mods of Mistria Installer](https://github.com/Garethp/Mods-of-Mistria-Installer) writes it, when you press **Play** and something changed since the last time, and keeps the game's own. The app downloads its newest version to `mistria/`. Without mods, it puts the game's own back. |
| Cyberpunk 2077's `r6/cache/modded` | What REDmod, CD PROJEKT RED's own tool, makes of the mods in `mods/`. The app runs it, in Proton, when you press **Play** and they changed since the last time, and takes the folder away when no mod for REDmod is left. |
| Files of Hades and Hades II in `Content` | The changes that the `modfile.txt` of the mods asks for, as Mod Importer makes them: Lua imports, texts (SJSON), tables (CSV) and whole files. The game's own are kept in `.linmods-replaced/`; they are changed again when the mods or the game change, and come back when no mod needs it. A mod that asks for something else (XML, maps) is pointed out on the game's page. |
| `OwlcatModificationManagerSettings.json` of Wrath of the Righteous and Rogue Trader | The names of the mods made with the game's own tool, so that the game loads them. One that you turn off in the game stays off. |
| `data`, `DATA`, `Data/textures`, `Data/TEXTURES`… in Skyrim, Fallout and the others of the same engine, in Proton | Links to the folder beside them with the same name. The game asks for them in any case, and Wine would read the whole folder to find each one. They are only there while a mod that is on has files in the folders of `Data`. |
| `dlc_load.json` of Stellaris and the other strategy games of Paradox (`content_load.json` in Victoria 3), in the player's folder, and `mod/<name>.mod` | The mods that are on: the game uses the last one, so the top of the Order tab goes last. The entries that aren't of the app's mods stay. Paradox's launcher writes over the list when it opens, which is why the app asks for a launch option that starts the game without it. |
| OpenMW's `openmw.cfg`, in `~/.config/openmw/` or in the folder of the one from Flathub | When it points at this Morrowind: a `content=` line for each plugin that is on, and a `fallback-archive=` line for each `.bsa`. The other lines stay. |
| The game's `.ini`, in "My Games" | Permission to use loose files, in Fallout, Oblivion and Starfield. The old values are recorded and come back when no mod needs it. |

### ELDEN RING, Nightreign, Armored Core VI, Sekiro and Dark Souls III (experimental)

With mods on, **Play** starts these games with [me3](https://github.com/garyttierney/me3), which the app downloads from its page on
GitHub when you ask. The game folder keeps only the files of the mods, in `Game/mod` and `Game/mods` (in Sekiro, `mods`). The rest is in
`~/.local/share/linmods/me3/`: the program, and for each game

- `linmods.me3`, the list of what to load, written again when the mods change;
- `joined/`, in ELDEN RING, Nightreign and Armored Core VI: the files that two or more mods bring, made again from the game's own with what each mod changes.
  In `regulation.bin` (weapons, enemies, prices) that goes value by value, in `msg/` text by text, and in `event/` event by
  event. For the same one, the mod higher in the Order tab wins, and the app says which ones those are. The Order tab turns
  this off;
- `base/`: the game's own texts and events, taken out of its archives (`Data0.bdt` and the others), which are only read.

A `regulation.bin` made for an older version of the game would undo its updates. The app knows what changed in the tables in each
version since the first one, goes back to the one that the mod was made for, finds what the mod changed there, and brings only that to your
version. It says so on the game's page, with the values that the game changed too. The file stays out when it is for a version
that the app doesn't know, or when the game's own file was changed. Texts and events don't say their version: when they come with
old tables, the app warns that they may be old too.

Good to know:

- Steam has to be open, and the launch options of the game in Steam aren't used. Opened from Steam, the game has no mods.
- The game with mods has a save of its own, `linmods.sl2`, which starts as a copy of yours. With Seamless Co-op the save is the
  one of Seamless.
- me3 keeps the game out of the official servers.
- With ModEngine 2 in the game folder, or the older Mod Engine (`modengine.ini`) in Sekiro and Dark Souls III, the app doesn't use me3, and Elden Mod Loader keeps loading the `.dll` mods when it is there.

## Why no hardlinks, symlinks or overlay

Other managers keep every mod in a folder of their own and link it into the game. Here the installed
copy is the only one, so links would save no space. An overlay would leave the folder untouched, but
the game would only be modded when started by the app, and not from Steam.

## What it asks the internet for

The Nexus, Thunderstore, GameBanana and Hexium, for what you search, install and check (GameBanana is asked once per
game, by its name, if it has mods for it); smapi.io, for SMAPI mods; GitHub, for the app, the mods you install from there, the mod loaders, the
tools and Wabbajack lists you choose to download, the mods that the ones for Reloaded-II need (or Reloaded-II's own site,
when they aren't there), the rules of RimWorld's mods (when you press **Play**, once a day), LOOT's lists and the list of games (once a day, with the
same switch as updates); GitHub, for the programs that put the mods of Fields of Mistria and of the Yakuza series in; Microsoft, for the .NET of Reloaded-II; reshade.me, when you ask for ReShade. The list of what replaces RimWorld's abandoned mods comes from GitHub with its rules. Steam says the names of its Workshop's mods, when you open their list. For Kerbal Space Program, the list of CKAN comes from GitHub once a day. For Satisfactory it comes from ficsit.app, and for Hollow Knight from GitHub. For Beat Saber, BeatMods is told the version of the game. So is Geode (geode-sdk.org), for Geometry Dash, which is also asked what each mod that you install needs. A profile that follows a list asks its address for it when you open the game's page, once an hour at most. There is no telemetry.

## Updates of the app

The AppImage and the binary of the releases page look for a new version once a day, on GitHub. The
new file has to match the checksum GitHub publishes and has to start on your system before it replaces
the old one. Settings has a switch to turn this off. Every file is built by the repository's own
workflow, and you can check that:

```sh
gh attestation verify linmods-x86_64.AppImage --repo LinCastr/linmods
```

Releases up to 0.2.4 were made when the repository was called `LinCastr/lincast-mods`: use that name for them.
