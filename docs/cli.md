# Command line

Without a command, `linmods` opens the window. The commands go after the name, as in `linmods games`:

```
update                          update the app itself (the builds from the releases page)
--version                       show the version

Mods
mods <game>                     list a game's mods
install [--replace] [--clean] [--option <group>=<option>]... <game> <file.zip|.7z|.rar>...
                                --replace: go ahead when it replaces another mod's files
                                (they come back when this mod is removed)
                                --clean: another version of a mod that is installed; the
                                files that only the installed one has go away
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
order <game> [<mod> <place>]    list who wins (the first one), or move a mod. In RimWorld, the order that the game loads them in
order <game> reset              forget what was moved by hand (RimWorld)
order <game> from <file>        the order of a save (.lsv), a modsettings.lsx or a .json of BG3 Mod Manager (Baldur's Gate 3)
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
profiles <game> rename <name> <new name>
profiles <game> follow [update|off]
                                what changed in the list that the profile was imported from,
                                when it came from an address; bring it, or stop following it
steam-updates <game> [on-launch|default]
                                whether Steam only updates the game when it is opened
plugins <game>                  list the plugins (.esp, .esm, .esl) in load order
plugins <game> on|off <plugin>  turn a plugin on or off
plugins <game> sort             put them in the order LOOT suggests
generated <game>                list the files that mods created while you played
restore <game>                  send everything the app installed to the trash
deps <game>                     list missing dependencies (SMAPI, and the Nexus with a key)
workshop <game>                 what Steam keeps for a game, from the Steam Workshop
workshop <game> <mod> on|off    turn a mod of the Workshop on or off (tModLoader, RimWorld)
workshop <game> sort            put the mods in the order that they ask for (RimWorld)
worked <game> yes|no            print the address of a form to say that mods work in a game, or not
updates <game>                  check the game's mods for new versions
endorse <game> <mod> on|off     endorse a mod of the Nexus with your account
track <game> <mod> on|off       track a mod of the Nexus with your account
search <game> <site> [words]    search mods on a site: nexus, ts (Thunderstore), gb (GameBanana), hexium,
                                or list (CKAN, ficsit.app, Modlinks, BeatMods or Geode, by the game)
list install <game> <name>      install a mod of the game's own list and what it needs
gb install <game> <mod> [file]  install a mod from GameBanana (its address or number)
ts install <game> <package>     install a Thunderstore package and its dependencies
                                (Owner-Name[-1.2.3], a thunderstore.io page or ror2mm:// link)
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
problems <game>                 mods that did not load in the last run, and why (The Witcher 3: mods that won't)
hunt <game> [yes|no|stop]       find the mod that breaks the game, half of them at a time
diagnose [game]                 text about the system and a game, for bug reports
fix <game>                      make Proton load the game's mod loader
vcrun <game>                    install the Visual C++ runtime in the game's prefix
```

`<game>` is the number shown in the lists (the Steam AppID) or part of the name.
