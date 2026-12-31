# Changelog

## Unreleased

- Signing in to the Nexus with the browser follows the site's guide. Once it is on, a key saved before is deleted, and the app asks
  you to sign in.
- Lists of Wabbajack: the app says before the download which files of the game are missing, such as the ones of the Creation Club, and
  checks the game's own files before it downloads anything. It also says when a list was made for another version of the game, and
  what a free account of the Nexus means for it. Lists with an old address in the gallery download again.
- Lists of Wabbajack that give another name to their copy of the game had files left out, or put in the wrong folder. Lists for
  Skyrim VR no longer show up for the common Skyrim. When a site only gives a file to browsers, the app says where to get it, instead
  of stopping.
- A long list of mods from Thunderstore no longer fails halfway when the site asks to wait, and a package that only brings another one
  no longer stops the installation in games with MelonLoader.
- Mods zipped by some programs for Windows had their folders lost, and may not have loaded. Install again the ones that didn't work.
- Balatro: Lovely from Thunderstore came with a file that stopped all the mods. If you installed it with the app, install it again. Updating a mod of
  Balatro also left the patches of the version before.
- Packages of Thunderstore whose author has a hyphen in the name, such as UnityExplorer's, can be installed.
- Mods whose author publishes only a .dll on GitHub, such as Jotunn, can be installed.
- Notifications show the app's own icon.

## 0.2.7

- The mods of Thunderstore for Lethal Company show up again: its list passed the limit that the app had. The lists are now read
  in pieces, with a fraction of the memory.
- RimWorld and Baldur's Gate 3: the app says when a mod needs another that isn't there or is off, and when two that are on
  don't work together, by what the mods themselves say. Also for the ones that the app didn't install.
- RimWorld: the mods of the Steam Workshop go on and off in the app, with the ones they need, and each profile has a list
  of its own. **Put the mods in order** sorts the whole list by the rules of the mods and of the community.
- RimWorld and Baldur's Gate 3: the **Order** tab has everything that the game loads, also what the app didn't install, to drag. In
  RimWorld, what you move stays where you put it, even against the rules, until you ask to forget it.
- Baldur's Gate 3: the order can come from a save, a `modsettings.lsx` or a list of BG3 Mod Manager. Not tried with a real save.
- The first time that the app opens, Thunderstore is there from the start, in the games that it has. An empty list of mods leads to
  **Browse**, and **Add game** says which loader the mods of each game use.
- Signing in to the Nexus with the browser is ready on our side, in the way that the site asks for (OAuth). It is off until the
  Nexus registers linmods, and until then the key goes on being pasted. Only tried with a server of our own.
- Every request to the Nexus says that it comes from linmods, also the searches.
- "Start without mods" and new empty profiles leave the mods of the Workshop off too, in RimWorld.

## 0.2.6

- When the app is killed in the middle of an install, or of any other change to the mods, the next start puts the game's
  folder back as it was before it. Until now the files that were already copied stayed there, and the app took them for the
  game's own. After a power cut this can still miss the last steps, which the system may not have written to the disk.
- With hundreds of mods: changing profiles and "Restore to vanilla" no longer read every kept folder again for each mod, and
  the window and "Check" find much faster who each file belongs to.

## 0.2.5

- **The app is now called linmods** (it was lin-mods). Settings, mods, profiles and downloads move
  over the first time it opens.
- **0.2.4 and older can't update themselves to this version**: they say that it can't be verified, because the address of the
  downloads changed with the name. Download it by hand this time, from the
  [releases page](https://github.com/LinCastr/linmods/releases).
- More than 150 new games, among them GTA IV and V, Helldivers 2, Armored Core VI, Fallout 76, DOOM Eternal, PAYDAY 2,
  Silent Hill 2, Far Cry, God of War, STAR WARS Jedi, XCOM 2, Civilization VI, Kenshi, Factorio and Celeste. The list is in
  the README. Not tried in the games themselves.
- The versions for Linux of Baldur's Gate 3 (the Steam Deck's), XCOM 2, Civilization VI, Total War: WARHAMMER III and THREE
  KINGDOMS: the mods go to the folders that they read, which aren't the Windows ones. Not tried in the games themselves.
- Persona 5 Royal and Persona 4 Golden, with Reloaded-II, which the app gets by itself as in Persona 3 Reload. Tried in
  Persona 5 Royal, up to the menu.
- Skyrim and Fallout: installing a mod with a plugin of the script extender says when Visual C++ is missing, and "Install
  Visual C++" only shows in games with a mod that uses it. The preloader of SSE Engine Fixes loads in Proton.
- "Problems" says why the game closed by itself, first of all which mod the file named in the report is from. It reads Crash
  Logger and Trainwreck (Skyrim), Buffout (Fallout 4), the Unreal Engine and Reloaded-II.
- Mods that are known not to work on Linux are pointed out when installed and in "Problems", with the version that fixed them.
  So are .dll mods in the versions of games made for Linux.
- Titanfall 2 (Northstar), WEBFISHING (GDWeave), Resonite (BepisLoader), Voices of the Void, Astroneer, Goat Simulator 3 and other
  Unreal Engine games: mods from Thunderstore, with the loader that each one needs. Not tried in the games themselves.
- Broforce, A Dance of Fire and Ice (Unity Mod Manager), Scrap Mechanic (Rivet) and MIO: Memories in Orbit: mods from Thunderstore, with
  their loaders. Not tried in the games themselves.
- Beat Saber: the mods of BeatMods for the version of the game that is installed, with what each one needs and the loader (BSIPA),
  whose `IPA.exe` doesn't have to run. Songs and sabers go to their folders too. Not tried in the game.
- Fields of Mistria: "Play" runs Mods of Mistria Installer, which the app downloads, when the mods or the game changed. Without
  mods, the game's own archive comes back. The first Mass Effect and the third one too. Not tried in the games themselves.
- Diablo II: Resurrected: a mod goes to the folder with its name, and the app shows the launch option that starts the game with it.
  The ones for D2RMM go to its folder, and it shows in the Tools tab. The same for Forger in Assassin's Creed Origins, Odyssey and
  Valhalla. Also XCOM: Enemy Unknown and the three Final Fantasy XIII. When a mod only goes in with a program (Nova Chrysalia,
  PatcherGUI, TexMod, Mass Effect Modder), the app says which. Not tried in the games themselves.
- Divinity: Original Sin 2: mods for its first edition are refused, with the reason, and "Mod Manager Download" works from both pages.
- A package for Nix (`nix run github:LinCastr/linmods`), and the AppImage says where its next version is, for Gear Lever and
  AppImageUpdate.
- "Mod Manager Download" works for the mods of Fallout: London, which go in Fallout 4.
- A profile can follow the list of a friend: import it by the address of its file (`.r2z`), or by the code of a profile that Gale
  keeps in sync, and the app says when it changes. "Update from the list…", in the menu of the profile, shows what is new and brings it.
- "Play once without mods", in the menu of the profile and as `linmods play <game> --without-mods`: the mods and their loader go
  off for that start, and come back as they were when the game closes.
- Skyrim, Fallout and the others of the same engine, in Proton: links with the other spellings of the folders of `Data`, so that
  Wine finds a file at once and not by reading the whole folder. In a test outside the game, with 2000 files in `Data`, that
  went from 385 µs to 6 for each file.
- [Hexium](https://hexium.gg), a site with mods for Valheim, Risk of Rain 2 and a dozen other games, in the Browse tab: search, install
  with what each mod needs (also from Thunderstore), updates, versions and what changed.
- Thunderstore's list of Valheim opens again in the Browse tab: it had grown past what the app could read.
- 207 more games have their mods from Thunderstore in the Browse tab, among them Blue Prince, Cairn and Among Us 3D: the site keeps
  the number of these games in another place of its list.
- "When the game starts", in the Tools tab and as `linmods start`: GameMode, MangoHud and Gamescope for each game. The app makes the
  launch option, which you paste in Steam.
- "Only its own files", in the same list: a mod is a program, and this starts the game where it and its mods don't see your
  documents, the browser or your keys, and can't change the system. For games in Proton, with bubblewrap. Tried with Proton itself
  (four versions of it, inside Steam's container), and not yet with games.
- "Play with the log", in the same tab and as `linmods play <game> --log`: one start with Proton's log, which opens when the game closes.
- `linmods --json <command>` answers for other programs, and `linmods open <game> [profile]` opens the window on it.
- "Compare with another…", in the menu of the profile and as `linmods profiles <game> compare`: what is missing, what is extra and what
  has another version, against a profile, a code or a file.
- Groups of mods can be inside others: `Looks/Hats`.
- "Installer options…", in the menu of a mod: its installer (FOMOD) opens again with what you chose, also when it is updated.
- A limit of speed, and how many downloads go at once, in the Downloads page.
- Skyrim, Fallout 4 and Starfield: "Problems" says when the script extender, or a plugin of it, is for another version of the game.
  Not tried in the games themselves.
- What LOOT says about each plugin is beside it in the Plugins tab, and "Clean" opens xEdit on the ones that need it. Not tried with
  the real xEdit.
- A mod whose page was removed or hidden on the Nexus is pointed out in the list, with one notice. So is one whose file the
  Nexus put in quarantine, because its antivirus found something in it.
- Installing a mod of the Nexus says before the download which files of other mods it would replace, and which DLC its page asks for
  and isn't installed. It needs no key, and `linmods conflicts <game> <address of the file>` does the same. Not for mods with an
  installer of their own, which ask what goes in, nor for several at once. The DLC is known in 12 games, among them Skyrim, Fallout, The
  Witcher 3 and Cyberpunk 2077.
- "Update the game only when it is opened", in the Tools tab and as `linmods steam-updates`: Steam's own setting for each game, so
  that an update doesn't stop the mods from one day to the next. With Steam open, the app opens the page of Steam that has it.
- Cyberpunk 2077: mods made for REDmod go whole to `mods/`, sounds included. Before, one that came without that folder lost
  everything but its archive. "Play" has REDmod prepare them when they change, and the app says when the free DLC or the launch
  option `-modded` is missing. Tried with a program that stands for REDmod, not in the game itself.
- The Yakuza series: 16 more games, from Yakuza 3 to Kiwami 3, with Judgment, Lost Judgment and Infinite Wealth. "Play" runs Shin Ryu Mod
  Manager, which the app downloads, when the mods or their order changed, and puts its loader in the game. Tried with the real manager
  and made-up mods, not in the games themselves.
- tModLoader (Terraria): the mods that Steam keeps from the Workshop have a switch in the list of mods, and `linmods workshop <game> <mod> on|off`.
  One goes on with what it needs, and off with what needs it, and each profile has its own list. Tried with
  tModLoader's own server, which loaded Calamity and an addon from it, and not in the game itself.
- Geometry Dash: the mods of Geode for the version of the game that is installed, with what each one needs and the loader. Not tried in
  the game.
- The games that Heroic 3.0 installs from Zoom, Humble and itch.io. Not tried with the real Heroic 3.0.
- The Order and Conflicts tabs, and `linmods conflicts`, also show the conflicts inside `.bsa` and `.ba2`, and inside the `.pak` and
  `.utoc` of the Unreal Engine, with the reason why one wins.
- "Files of the mods", in the Tools tab, and `linmods check <game>`: which files are gone, or changed since they were installed.
  Those of mods installed before this version have nothing to be compared with.
- Mods from the releases of a repository on GitHub: paste its address in "Import a list", or `linmods gh install`. New versions show up
  as the others do.
- RimWorld: the app turns the mods on in the game's own list, each after what it needs. Not tried in the game itself.
- OptiScaler and newer versions of DLSS, FSR 4 and XeSS, in the Tools tab, when the game's Proton knows them. Never in online games.
- ReShade in the Tools tab, in games without a mod loader, with packs of effects to download. Not tried in a real game.
- "In the Steam library", in the menu of the profile: a game of its own that opens with that profile, with its pictures. Steam has to
  be closed. Not tried with the real Steam.
- "Off" in the list of mods shows since when each one is, and filters by it. The settings have a search, "author:" in the Browse tab shows
  the other mods of an author, and the file of a profile can carry its own saves.
- Endorse and track a mod of the Nexus, from its menu or with `linmods endorse` and `linmods track`, and the mods you track as a list in the
  Browse tab. Not tried with a real account.
- With a key of the Nexus, the app knows what each file needs, with versions, and not only what the page says. When the Nexus doesn't
  answer that, it goes by the page as before. Not tried with a real key.
- "It worked" and "It didn't", in the Tools tab: a form on GitHub with the game filled in. The games that somebody confirmed are in
  [docs/tested-games.md](docs/tested-games.md).
- DynDOLOD, BodySlide and Synthesis in the Tools tab: Synthesis is downloaded, with the .NET it needs, and the other two open on their page of
  the Nexus. What they make becomes a mod. Not tried with the real ones.
- Packages with numbered folders (BAIN), as the ones for Wrye Bash: choose several of them.
- ReShade also in games with a mod loader. Not tried in a real game.
- Stellaris, Crusader Kings III, Hearts of Iron IV, Europa Universalis IV, Victoria 3 and Imperator: Rome: the app writes the list of mods
  that the game loads. It needs a launch option, because Paradox's launcher writes over that list. Not tried in the games themselves.
- RimWorld: the app says which mod took the place of one that was abandoned.
- The mods that Steam keeps for a game (Steam Workshop), only to look, in the list of mods and as `linmods workshop`.
- OpenMW: the plugins and archives of Morrowind's mods that are on go to its `openmw.cfg`. Not tried in the game itself.
- Resident Evil, Monster Hunter and the other games of the RE Engine: mods made of loose files work without REFramework, because the app
  makes a `.pak` of them. Not tried in the games themselves.
- Conflicts inside the `.pak` of Baldur's Gate 3, Kingdom Come: Deliverance and the RE Engine.
- Kerbal Space Program: mods from CKAN's list in the Browse tab, with what each one needs, what it clashes with, and updates. Not tried
  in the game itself.
- Satisfactory (ficsit.app) and Hollow Knight (Modlinks, with the Modding API), from the Browse tab. Hollow Knight's mods are for its version
  1.5.78, which Steam has as a beta. Not tried in the games themselves.
- theHunter: Call of the Wild, Neverwinter Nights 2, X Rebirth, Nioh 2, Avatar: Frontiers of Pandora, Horizon Forbidden West, Mass Effect 2
  and Zoo Tycoon 2. Not tried in the games themselves.
- Mod Organizer 2: drop its folder on the window, or paste its path in "Import a list", and the mods that are on in its profile are copied to a
  new one here, in the same order. Its folder isn't changed. Tried only with a folder made for the test.
- Nightreign and Armored Core VI: the tables, texts and events that several mods change are joined, as in ELDEN RING. Sekiro and Dark Souls
  III start with me3, so they don't need Mod Engine. Experimental: not tried in the games.
- A plugin for the Steam Deck's game mode ([Decky](decky/README.md)): change profile and turn mods on and off from the quick access menu. Not
  tried on a real Deck.
- French and German. No native speaker has read the texts yet: [corrections](docs/translating.md) are welcome.
- [A tutorial with pictures](docs/tutorials.md) for some common games.
- Hades II, Balatro and Risk of Rain Returns: mods from Thunderstore, with what they need (Hell2Modding included).
- Fallout 76: the app writes the archives of the mods that are on to `Fallout76Custom.ini`.
- Helldivers 2: the app numbers the patches of the mods, so that several work together, and asks for the options that
  the author gives.
- Mods that only a tool of their own can install (OpenIV, Frosty, Overstrike and others) say which tool it is.
- The Witcher 3: the app says when a mod was made for another version of the game, or changes the same script as
  another mod, as soon as it is installed and on the game's page. The game only said so when it opened.
- The Witcher 3: when two mods change different parts of the same script, the app makes one with the changes of both,
  so there is no need for Script Merger. In the same place, the mod higher in the Order tab wins, and the app says so.
  The Order tab shows what was joined and turns it off; `linmods scripts` does the same. A mod that the game itself
  turned off is pointed out, and a new version of it starts turned on.
- "Show adult mods" and "Show deprecated" are two buttons in the Browse tab.
- The button that starts the downloads of the mods you marked is "Download selected" for everyone. It was "Finish"
  without Premium.
- "Manual Download" works in linmods' window for the pages of the Nexus: the file downloads, installs, and the next page
  opens. Nothing happened before, and some files have no other button. Files that don't come from the Nexus are refused.
- In the Order tab, and in `linmods order`, the mod at the top of the list wins. It was the one at the bottom.
  Nothing changes in the game: the lists you already have are shown the other way around.
- The Order tab now also decides in The Witcher 3 and Kingdom Come: Deliverance, whose mods have a folder each: the app
  writes the order to the list that the game reads.
- And in Red Dead Redemption 2, for the mods of Lenny's Mod Loader (`lml/mods.xml`).
- The saves are copied when the mods change, and the last 5 copies are kept: profile menu › "Copies of the saves…" goes
  back to one, or makes one now. `linmods saves <game>` does the same.
- The app knows where almost 10,000 games of Steam keep their saves, from the list of Ludusavi: it copies them, and
  profiles can have their own.
- An update of the game, or "Verify integrity" in Steam, puts the game's files back over the ones of the mods and says
  nothing. The game's page now says which mods lost files, with a link to install them again.
- "Keep this version", in the menu of a mod: no notice of a new one, and "Update all" skips it.
- "What changed…", in the menu of a mod with an update: what its author wrote about the versions that came after yours
  (Nexus and Thunderstore).
- Turning off or removing a mod that others need says which ones stop working, and can turn them off too. Removing one
  also says which mods no other needs any more, and can remove them.
- "In the applications menu", in the profile menu: an entry that opens the game with that profile, going to it first.
  `linmods play <game> [profile]` does the same.
- "Copy the list of mods", in the profile menu: names, versions and pages, to paste somewhere.
- Mods that their authors marked as deprecated on Thunderstore show it in the list.
- Clicking the name of a mod in the list opens its page in linmods' window, also for Thunderstore and GameBanana.
- "Hide", in the results of Browse, for mods you don't want to see again; "Show hidden" brings them back.
- "Undo the sorting", in the Plugins tab: the order from before LOOT.
- A download whose connection drops, or whose server is busy, tries again by itself, from where it was.
- Unreal games: mods that are an `Engine.ini`, or another file of settings, go to the game's folder in the prefix. Yours
  comes back when the mod is removed.
- Big mods are extracted on a disk with room for them, not in `/tmp`, which is in memory. An archive that can't be
  extracted says why.
- Mods for Reloaded-II (Persona 3 Reload and others): linmods installs them, and offers to download the loader, .NET for
  the game's prefix, the mods that they need, and the last version of the mod itself when your file is an older one.
  `linmods install --get` does the same. Only 64-bit games. A problem of Reloaded-II that made the games crash in
  Proton is fixed as it is installed.
- More games: Balatro, Project Zomboid, Slay the Spire 2, Pathfinder: Kingmaker and Wrath of the Righteous, Warhammer
  40,000: Rogue Trader and Darktide, Jagged Alliance 3, Daggerfall Unity, Skyrim VR, Fallout 4 VR and Enderal (both
  editions). In Darktide the app writes the list of mods that the loader reads, and makes the game load them again after
  its updates.
- Hades and Hades II: the app installs the mods and makes the changes that they ask for in the game's files, without Mod
  Importer. Every change is undone when no mod needs it.
- ELDEN RING, experimental: "Play" starts the game with me3, which the app downloads when you ask, instead of ModEngine 2 and
  Elden Mod Loader. When several mods change the tables (`regulation.bin`), the texts or the events, the app makes files
  with the changes of all of them, and says which values two mods change. Tables made for an older version of the game are
  brought to yours with only what the mod changed. The game with mods has a save of its own. Tried with two
  small mods up to the first room, and not with joined events: tell us if something is wrong.
- ELDEN RING NIGHTREIGN, in the same way. Not tried in the game itself.
- "Include dependencies", next to the button of each mod of the Nexus in Browse: downloads what its page says that it
  needs too, and what those need. It is off, and can't be marked when the page lists nothing that you don't have. The
  Nexus doesn't say which ones are optional: the app goes by the notes of the author, also when it asks after an install.
- Fixed: Persona 3 Reload with FEMC closed in the first scenes of a new game. The problem is in P3R.CostumeFramework, which
  FEMC needs: linmods corrects the version that has it.
- Fixed: games whose program isn't in the first folder of the game, like Persona 3 Reload, weren't seen as Proton games.
- Fixed: long notices were cut, and went under the scrollbar.
- Fixed: SMAPI downloaded from the Nexus said that it had no manifest.json. Now it installs SMAPI.
- Fixed: removing a mod after an update of the game brought back the old version of the game's files.
- Fixed: the menu of a mod could close by itself right after a change, and the click did nothing.
- Fixed: in Kingdom Come: Deliverance, RimWorld, Bannerlord, 7 Days to Die and others, a mod with an installer (FOMOD) that lays
  out only its inside went loose to the folder of the mods, where the game didn't load it. Install these mods again.
- Fixed: Kingdom Come: Deliverance puts the folder of the mods aside the first time it opens. Mods installed before that now load.
- Fixed: in Kingdom Come: Deliverance, the Order tab changed nothing when the folder of a mod had a space in its name. Install
  these mods again.
- `linmods enable`, `disable`, `remove`, `files` and `order` take the name that `linmods mods` shows, not only the one in
  parentheses.
- Fixed: in The Witcher 3, with three or more mods that change the same script, the notice about the one that stays out could
  name the wrong mod.
- A new icon.

## 0.2.4

- The download pages of the Nexus open in a window of linmods. You click the site's button; the window goes on
  to the next mod and closes after the last one. It needs WebKitGTK (`webkit2gtk-4.1`). Without it, or if you
  choose so in Settings ("Website links"), they open in the browser as before.
- Without Premium, "Download" and "Update" on mods of the Nexus gather them instead of opening each page at once.
  "Finish", at the bottom of the Mods and Browse tabs, opens the pages one after the other.
- The first time it opens, the app helps to get the API key of the Nexus and to save it, in three steps. A download
  without the key opens the same help.
- Mods whose page wasn't clicked yet stay in a list, also after closing the window or the app: "Continue", at the
  bottom of the Mods and Browse tabs, goes on with them. In linmods' window, the next two pages load ahead.
- Updates of the Nexus go by the file you have, not by the number on the page: no more notices when only the page
  changed, and each file of a page with several is looked at by itself.
- The Browse tab filters the Nexus as the site does: when a mod was added, category, language and tags, and nine ways
  to sort.
- Updates of mods from the Nexus are found without an API key, and "Update all" is in the Browse tab too.
- The page where the key is made opens in linmods' window too.
- Fixed: in Hyprland and other tiling window managers the window opened floating, in a corner of the screen,
  instead of taking its place.
- Fixed: pages of the Nexus didn't open when the browser is a Flatpak and Flatpak's documents folder had
  stopped working. When no browser opens, the app now says so.

## 0.2.3

- **The app is now called linmods** (it was lincast-mods). Settings, mods, profiles, downloads, the
  Nexus key and the menu entry move over by themselves the first time it opens. The command is
  `linmods`.
- Fixed: the app closed when a mod came back from the site while the Browse tab was open.
- Red Dead Redemption 2. Each part of an archive goes to its place: scripts (.asi) beside the game,
  Lenny's Mod Loader folders in `lml`, loose textures in `lml/stream`. When the same file comes in several
  versions the app asks which, and it says when ScriptHookRDR2 or Lenny's Mod Loader is missing.
- The app reads what SMAPI, BepInEx and MelonLoader wrote about the last run, and says on the game's page
  which mods didn't load and why.
- "Find a broken mod" turns half of the mods off at a time until the one behind a problem is left, and then
  puts everything back.
- With a Premium account, mods of the Nexus download and update without opening the site: in the search, in
  "Update all" and when a mod needs another. With a free account the page opens on the right file, and
  "Update all" opens the next page when a mod arrives.
- Select several mods in the Browse tab, across searches and sites, and download them together. With a free
  Nexus account their pages open one after another.
- GameBanana, in the Browse tab of the games that have mods there: search, install, updates and versions,
  without an account.
- Wabbajack's gallery: "Import a list" shows the lists that exist for the game, with their size, and
  downloads the one you choose.
- The Tools tab downloads xEdit and Pandora.
- Games from Faugus Launcher show up too, next to the ones from Heroic, Lutris and Bottles.
- SMAPI installs with one click, like the other loaders, and "Restore to vanilla" takes it out.
- More games: Morrowind (with its plugins), Mount & Blade II: Bannerlord, Blade and Sorcery, 7 Days to Die,
  No Man's Sky, Dragon Age: Origins (.dazip add-ins too), Sekiro, Dark Souls III, Stellar Blade, and Final
  Fantasy VII Remake and Rebirth.
- Resident Evil, Monster Hunter and the other RE Engine games take mods that are a .pak file. The app
  gives them the right numbers, and again when the game updates.
- Games now say which loader their mods still need (REFramework, UE4SS, SKSE, Elden Mod Loader, Cyber
  Engine Tweaks…), with a link to its page.
- Mods packed in unusual ways go to the right place: Witcher 3 mods that also change the game's settings,
  Elden Ring's Seamless Co-op (with its own way to start the game), ENB and ReShade, old .pak mods of
  Kingdom Come, an archive inside another, and archives with one folder per version. Saved games and
  .omod files are refused with the reason.
- A [guide](docs/guide.md) with pictures, from the first mod to profiles, lists and the Steam Deck.
- Spanish. Adding a language is now a matter of two files: see `docs/translating.md`.
- On a Steam Deck: full screen in the game mode, bigger text, and holding a finger on a mod opens its
  menu. "Size" in Settings makes everything bigger on any screen.
- Everything works without a mouse: Tab and the arrows walk, Enter or Space presses, Shift+F10 opens a
  mod's menu, Ctrl+F searches, Ctrl+Page Up and Down change the tab, Escape goes back. In Order and
  Plugins, Enter takes a row and the arrows move it. A controller does the same, and screen readers say
  what everything is.
- Lists of Wabbajack for Skyrim and Fallout: drop the `.wabbajack` file on the window. It becomes a new
  profile with the list's mods, order, plugins and settings, without Mod Organizer. Plugins that the author merged
  with zEdit are made too. What the app can't make is said before anything is downloaded.
- A "Tools" tab: run xEdit, DynDOLOD, Pandora, BodySlide and others in the game's own prefix, with its
  Proton. What they create becomes a mod you can turn off.
- Collections of the Nexus come whole: the author's options in the installers, which mod wins, patches,
  their own files and the plugin order. "Collections…" in the profile menu updates or finishes one.
- The game page fits in a narrow window: "Play" and the profile menu no longer leave the screen.
- Downloads are checked before they are used (size, SHA-256 when the site gives it, and the zip itself),
  and one that stops halfway continues from where it was.
- "Copy report" in Settings, and `diagnose`: a text about the system, the game and its mods for bug reports.
- Signing in to the Nexus through the browser is ready, and shows up once the Nexus registers the app.
- Downloads page: a queue you can pause, resume and cancel. The files are kept (you choose where, or
  turn it off), so a mod can be installed again without downloading it.
- "Versions…" in a mod's menu: go to another version from its page or from the files kept. `versions` on
  the command line; `install --clean` does it with a file of yours.
- Select several mods (Ctrl or Shift + click, or "Select" in the menu) and enable, disable or remove them
  together.
- The list of games the app knows updates by itself, once a day.
- BepInEx in Unity games made for Linux.
- Oblivion Remastered, with its plugins, .pak mods, UE4SS and OBSE64.
- Unreal Engine games: Hogwarts Legacy, Palworld, S.T.A.L.K.E.R. 2, Clair Obscur: Expedition 33,
  Black Myth: Wukong, TEKKEN 8 and Ready or Not; any other can be added in "Add game".
- The Sims 4: mods go to its folder in Documents.
- RimWorld (the game's own Mods menu turns them on).
- Resident Evil 2, 3, 4, 7, Village and Requiem, Monster Hunter Rise, Wilds and World, Devil May
  Cry 5, Dragon's Dogma 2 and Street Fighter 6. An archive with several versions of a mod asks which.
- Elden Ring, with Elden Mod Loader or ModEngine 2.
- Baldur's Gate 3: mods go to its folder and to its list, in the order you choose.
- The mods of a profile can be added to another.
- "Share…" in the profile menu: a code that also works in r2modman, or a file.
- Lists and collections can go straight into a new profile. Profile files (.r2z) are read too.
- A profile can have settings and saves of its own.
- A "Mod settings" tab: change the settings of BepInEx, MelonLoader and SMAPI mods, and the .ini
  files of others, without opening the files.
- An "Order" tab for games whose mods share a folder: drag to say which mod wins. Plugins can be
  dragged too.
- "Files…" in a mod's menu shows its files, whose copy is in use, and turns single files off.
- Groups that fold, and notes, in the list of mods (right click).

## 0.2.2

- Profiles: several lists of mods for one game, changed in the menu above "Play" or with `profiles`.
  Each keeps which mods are on, whose copy of a shared file is used, and the plugin order.

## 0.2.1

The AppImage and the binary of 0.2.0 update to this version by themselves.

- SKSE, SKSE64, F4SE, NVSE, FOSE and OBSE start with the game, from Steam too: the extender's loader
  takes the place of the game's launcher, which comes back when the extender is turned off or removed.
  Starfield has no launcher, so the app shows the launch option SFSE needs.
- Fallout 3, New Vegas and 4, Oblivion and Starfield now use the loose files of mods (textures, meshes).
  The app sets it in the game's .ini and puts back what was there when no mod needs it.
- Script extenders without a Data folder, like SFSE, install in the right place.

Tested with made-up copies of these games, not yet with the real ones.

## 0.2.0

The first release. It runs on x86_64 systems with glibc 2.35 or newer (Ubuntu 22.04, Debian 12,
Fedora 36, Arch and so on).

- `lincast-mods-x86_64.AppImage`: allow it to run and open it.
- `lincast-mods-x86_64`: the program alone.

Both update themselves; there is a switch in Settings.

**Games**
- Steam, Heroic, Lutris and Bottles games, with SMAPI, MelonLoader or BepInEx.
- Games without a loader: The Witcher 3, Kingdom Come: Deliverance I and II, Cyberpunk 2077, Skyrim,
  Fallout 3, New Vegas and 4, Oblivion and Starfield. Others can be added with a few lines of TOML.
- Proton: the loader's DLL override is set in one click, and Visual C++ installed through protontricks.

**Mods**
- Installs from the Nexus and Thunderstore buttons, from the Browse tab and from files.
- FOMOD installers, Nexus collections, Thunderstore profile codes and r2modman profiles.
- Conflicts tab: which mod wins when two have the same files.
- Plugins tab: load order, missing masters and sorting with LOOT's library and lists.

**Safety**
- Failed installs are undone, replaced files are kept and come back, and "Restore to vanilla" also
  takes the files that mods created while you played.

Known limits: the Bethesda games, FOMOD, collections with a Premium account and profile codes were
tested with made-up files, not yet with the real thing. If something goes wrong,
[open an issue](https://github.com/LinCastr/linmods/issues).
