# Tutorials

From a clean game to one that runs with mods, for four common ones. Each is of a different kind, so the closest one is a
good start for a game that isn't here:

- [Stardew Valley](#stardew-valley): a loader that the app installs.
- [Skyrim Special Edition](#skyrim-special-edition): plugins, and an order for them.
- [Cyberpunk 2077](#cyberpunk-2077): mods that need other mods.
- [Lethal Company](#lethal-company): BepInEx through Proton, and the same mods as your friends.

[Install the app and connect the Nexus](guide.md#install-the-app) first, and open the game once without mods.

## Stardew Valley

![Stardew Valley without SMAPI](screenshots/stardew.png)

1. Pick the game on the left. While SMAPI isn't there, the page says so: press **Install SMAPI**.
2. Open **Browse** and search for **Content Patcher**, which many of the others need. Press **Download**.
3. Get the mods you want the same way. When one needs another that isn't installed, the app says which, and
   **Download missing dependencies** gets them.
4. Press **Play**. Starting the game from Steam works too.

When mods didn't load or had errors, the top of the game's page says how many, and a click shows what SMAPI wrote about each.

## Skyrim Special Edition

![Skyrim's list of mods](screenshots/skyrim.png)

1. In **Browse**, get **SKSE64**. Its page has a file for each version of the game; if you get another one's, the app says so.
   The game then starts through it, from Steam too.
2. Get **Address Library for SKSE Plugins**, the "All in one" file for the same version. Most plugins of SKSE need it.
3. Get the mods you want. The ones with an installer ask what to install, in the window.
4. Open the **Plugins** tab and press **Sort with LOOT**. What LOOT knows about a plugin is beside its name.
5. If two mods have the same texture, the **Order** tab says which one the game uses. The one higher in the list wins.
6. Press **Play**.

![The order of the plugins](screenshots/plugins.png)

An update of the game can leave SKSE and its plugins behind. The app says which ones, and they need a new version.

Fallout 4, Fallout: New Vegas, Oblivion and Starfield go the same way, with their own script extender.

## Cyberpunk 2077

![Cyberpunk's list of mods, with what they need](screenshots/cyberpunk.png)

1. Most mods stand on a few others: **Cyber Engine Tweaks**, **redscript** and **RED4ext**, and then **ArchiveXL** and **TweakXL**.
   Mark them in **Browse** and press **Download selected**, with **Include dependencies** on.
2. Get the mods you want. When one of these is missing, the game's page says which: **Get it** opens its page.
3. Cyber Engine Tweaks and RED4ext start through files that Proton ignores until it is told not to. If the page says so, press
   **Fix**, with the game closed.
4. Press **Play**. Cyber Engine Tweaks asks for a key the first time: that key opens its menu.

A few mods, mostly the ones with new sounds, are made for **REDmod**, a free DLC of the game: get it on the game's page in the
store. **Play** prepares these mods when they change, which can take some minutes, and the game only loads them with the launch
option that the app shows (`-modded`).

After an update of the game, these few are the first to need a new version. **Check for updates** says when there is one.

## Lethal Company

![Lethal Company in the page of games to add](screenshots/lethal.png)

1. Unity games are only on the left once they have a loader. Open **Add game** and press **BepInEx** beside the game. If the
   game's page then says that Proton will ignore it, press **Fix**, with the game closed.
2. In **Browse**, choose **Thunderstore** and press **Install** on the mods. What they need comes along.
3. Press **Play** and wait at the menu once: the mods write their settings, which are then in **Mod settings**.

Most mods only work when everybody has the same ones, in the same versions:

- to give yours, open the menu of the profile, above **Play**, and choose **Share…**. The code also works in r2modman;
- to use a friend's, press **Import a list** and paste the code. It goes to a profile of its own, and yours stays as it was.

R.E.P.O., Valheim, PEAK, Content Warning and the others of Thunderstore go the same way.

## Something didn't work

[The game opens without mods](guide.md#the-game-opens-without-mods) has what to look at first, and **Find a broken mod**, at the
top of the game's page, finds the mod behind a problem by turning halves of them off.
