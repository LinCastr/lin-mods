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
| 2 | Red Dead Redemption 2 with real mods: `lml`, `.asi`, loose folders | |
| 3 | Persona 3 Reload with FEMC through Reloaded-II: an All-Out Attack and a boss. The rest was tried on 2026-12-27: a day at the dorm, a social link, Tartarus and a whole battle with Personas | |
| 4 | ELDEN RING through me3, with two mods that change the same tables. Copy the saves first | |
| 6 | Fix what shows up, then publish. Updaters up to 0.2.4 refuse the repository's new address: those people have to download 0.2.5 by hand, and the notes should say so | |

## 2. Decided

| # | What | Notes | Size | Who |
| --- | --- | --- | --- | --- |
| 11 | Nexus sign-in in the browser | The code is there, off until `LINMODS_NEXUS_APP`. Waits for 60 | S | |
| 13 | Create and update Nexus collections | After 11 | L | |

After every update of ELDEN RING, `packaging/eldenring.py` has to run with a new Smithbox.

## 3. New ideas, best ones first

Empty for now: everything that was here is built, or is in sections 4 and 6.

## 4. Needs a person

No code solves these.

| # | What | Who can |
| --- | --- | --- |
| 10 | mod.io for Baldur's Gate 3 | Someone with an account there: nothing answers without a key (`401`), and [the terms](https://mod.io/legal/apiterms) are for who makes the key to accept: one of them is to show their brand. |
| 16 | Dragon Age: Inquisition (and The Veilguard) | Who has the game. `.daimod` and `.fbmod` files are changes to the archives of the Frostbite engine; today they go in with Frosty, from the Tools tab. Writing those archives without a game to check with can leave it broken |
| 60 | Register linmods with the Nexus | The owner of the repository. [Their policy](https://help.nexusmods.com/article/114-api-acceptable-use-policy) asks public apps to contact support when there is a version to test. Until then, everyone pastes their own key, which the policy doesn't see as the way for a public app. It asks for no minimum of users, downloads or age. What to send: a version to test that works with a personal key, then a name, a short description and a logo that shows on a dark background. The code being open helps |
| 61 | Publish to the AUR (`packaging/aur/PKGBUILD`) | Someone with an account there. New accounts are closed for now (seen on 2026-12-27) |
| 73 | CachyOS' repository | Whoever publishes the AUR package (61): theirs usually comes from there, by [request](https://github.com/CachyOS/CachyOS-PKGBUILDS/issues) |
| 62 | Try on the real thing | Anyone with the game: Skyrim, Fallout 4, Baldur's Gate 3, RE Engine, Hades, Balatro, Project Zomboid, Darktide, Owlcat's games, The Sims 4, RimWorld, Helldivers 2; a Nexus collection and a Wabbajack list from start to end; tools; sharing through Thunderstore; protontricks |
| 63 | Controller and Steam Deck | Anyone with one |

## 5. Known small fixes

| # | What | Who |
| --- | --- | --- |
| 67 | Tell the author of [P3R.CostumeFramework](https://github.com/RyoTune/P3R.CostumeFramework) about the crash that the app mends, and about `CostumeFaceAnimService`, which writes to the assets of every character when one loads: the same mistake, by reading, with no crash seen. (`PoseTableServiceBase` is right as it is: its tables are the mod's own and live as long as it needs them) | |
| 74 | The Witcher 3: with three mods that change a script, the warning about the one that stays out names the first of the others, which may not be the one that changes the same place (`witcher::compare`) | |

## 6. Left out, and why

[docs/what-people-ask-for.md](docs/what-people-ask-for.md) has the others: Flatpak, links or an overlay in the place of copies, a version of
the game per profile, a portable version.

| What | Why |
| --- | --- |
| Archipelago (randomizer between games) | Its [launcher](https://github.com/ArchipelagoMW/Archipelago/releases) has an AppImage, and makes and opens the sessions. The mods that connect a game to it are on Thunderstore, the Nexus and GitHub, and install as any other |
| 4 GB patch (Fallout: New Vegas, Oblivion) | It was on the list. Proton does it by itself: `PROTON_FORCE_LARGE_ADDRESS_AWARE` is on by default in [its README](https://github.com/ValveSoftware/Proton) |
| Doing what these programs do: D2RMM (Diablo II: Resurrected), Forger (Assassin's Creed), PatcherGUI (XCOM: Enemy Unknown), Nova Chrysalia (Final Fantasy XIII), Mass Effect Modder | They read or rewrite the game's own archives, and some mods are scripts that only they run. The app puts the mods where the first two read them, and says which program is missing |
| Long War, for XCOM: Enemy Unknown | It is an installer (`.exe`), to be added in the Tools tab |
| Divinity: Original Sin 2 in its first edition (Classic) | Steam has it inside the Definitive Edition, and the mods of one don't work in the other. The app refuses its `.pak` files and says why |
| CurseForge | Keys are for one approved app and can't be in public code, and authors can refuse other apps |
| LoversLab and ModDB | They have no API |
| Downloading from the Workshop without Steam | It depends on `steamcmd` and on each game allowing it. Who has the game subscribes in Steam |
| A window as dense as Mod Organizer 2's | The app is for who never installed a mod |
| DLC unlockers, getting around anti-cheat, clicking the Nexus' button for the person | They break the rules of the stores, and can cost people their accounts |
| Mods for Marvel Rivals, FINAL FANTASY XIV, EA Sports FC and other online games | They have many downloads, and can cost the person their account |
| Brotato, Dome Keeper, Pair A Dice and RAM on Thunderstore | They read mods from the Workshop. What is on Thunderstore is for the Brotato of 2023, is only the loader (Dome Keeper, Pair A Dice), or needs one that rewrites the game's own `.pck` (RAM) |
| Ancient Dungeon VR | Thunderstore doesn't say where its mods go: r2modman leaves it to the player |
| Darktide's `patch.bin` | It isn't ours to hand out |

## Who was looked at

Amethyst, Fluorine, Anvil Organizer, Jackify, Limo, lmm, Mortar, Zephyr, Gale, r2modman, Vortex, NexusMods.App, Mod Organizer 2,
Wabbajack, LOOT, Stardrop, RimSort, Irony, CKAN, BG3 Mod Manager, BSManager, Satisfactory Mod Manager, Prism, Modrinth, Heroic, Lutris, Bottles,
Faugus, Playnite, SteamTinkerLaunch, DLSS Swapper, OptiScaler Client and the Decky plugins for mods: what they say they do, and the most
voted requests of each. They were read about, not run.

Next free number: 75.
