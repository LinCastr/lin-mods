# linmods in the Steam Deck's game mode

A plugin for [Decky](https://github.com/SteamDeckHomebrew/decky-loader). In the quick access menu (`…`) it changes the profile of a
game and turns its mods on and off. It opens on the game that is running, and the changes are for the next time it starts.

It only talks to linmods, which has to be installed and to have been opened once in Desktop Mode. Installing mods is still done
there.

## Installing

The plugin isn't in Decky's store. In Decky's settings turn on the developer mode, then in **Developer** choose
**Install Plugin from URL** and write:

```
https://github.com/LinCastr/linmods/releases/latest/download/linmods-decky.zip
```

or download that file and use **Install Plugin from ZIP File**.

## How it is made

- `main.py` runs `linmods --json …` and the commands that change something, as your user.
- `dist/index.js` is the menu. It is written by hand and needs no build.
- `packaging/decky.sh` makes the `.zip`, with the version of the app.
