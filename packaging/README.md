# Packages

## AppImage and binary

`.github/workflows/release.yml` builds both for each tag `vX.Y.Z` and publishes them.

The AppImage says where its next version is (`gh-releases-zsync`), and the release carries its `.zsync`: Gear Lever and
AppImageUpdate can update it. The app also updates itself.

## Plugin for the Steam Deck

`decky.sh` makes `linmods-decky.zip` from [`decky/`](../decky/README.md), and the release carries it. It isn't in Decky's store:
that takes a request to [their database](https://github.com/SteamDeckHomebrew/decky-plugin-database), from the owner of the
repository.

## AUR

`aur/PKGBUILD` builds the tag of its `pkgver`. After a release:

```sh
git clone ssh://aur@aur.archlinux.org/linmods.git aur-linmods
cp packaging/aur/PKGBUILD aur-linmods/
cd aur-linmods
makepkg -f
makepkg --printsrcinfo > .SRCINFO
git add PKGBUILD .SRCINFO
git commit -m "Update to X.Y.Z"
git push
```

It needs an account on aur.archlinux.org with an SSH key. A copy from the AUR doesn't update itself:
pacman does.

The repository of CachyOS takes packages by [request](https://github.com/CachyOS/CachyOS-PKGBUILDS/issues), and the ones there are usually
on the AUR first.

## Nix

`flake.nix`, at the top of the repository, with `package.nix`. `nix run github:LinCastr/linmods` starts it, and
`nix profile install github:LinCastr/linmods` keeps it. `.github/workflows/nix.yml` builds it when what it is made of changes. A copy
from Nix doesn't update itself.

## Flatpak

Looked at in December 2026, and left out for now. Inside the sandbox:

- The app can't see the processes of the system. It relies on them to refuse changes while a game is
  open, and to notice the files that mods create while it runs.
- Proton, Wine, protontricks and the other launchers are outside. Reaching them takes
  `flatpak-spawn --host`, whose permission (`org.freedesktop.Flatpak`) lets the app run anything: the
  sandbox would protect nothing, and Flathub asks for a strong reason to allow it.
- Steam libraries can be on any disk, so it would need access to all of them.

Without those permissions it would be a lesser app: only installing files, in games that need no
fixing. The AppImage already runs on the distributions that a Flatpak would add, the Steam Deck
included. It is worth another look if there is a portal to see and start programs of the system.
