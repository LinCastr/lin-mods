#!/bin/sh
# Made by linmods. Starts a game of Proton where it can't see your files: <this file> %command%
# The system can only be read. Your folder is an empty one, with only what Steam, Proton and the game need.
# It says nothing about the network, the screen and the sound, which stay as they are.
stop() {
    echo "linmods: $1" >&2
    command -v notify-send >/dev/null && notify-send -a linmods "linmods" "$1"
    exit 1
}
[ $# -gt 0 ] || stop "it goes before %command%, in the launch options"
command -v bwrap >/dev/null || stop "bubblewrap isn't installed, so the game wasn't started. Install it, or take linmods-closed out of the launch options."
# In a game for Linux the saves are in the user's folder: they would be lost.
[ -n "$STEAM_COMPAT_DATA_PATH" ] || stop "this only works in games that run in Proton, so the game wasn't started. Take linmods-closed out of the launch options."
mkdir -p "$STEAM_COMPAT_DATA_PATH" ${STEAM_COMPAT_SHADER_PATH:+"$STEAM_COMPAT_SHADER_PATH"}
run=${XDG_RUNTIME_DIR:-/run/user/$(id -u)}
steam=$(realpath "${STEAM_COMPAT_CLIENT_INSTALL_PATH:-$HOME/.local/share/Steam}")

n=$#
# The arguments of bwrap go after the game's, which then turn around to the end.
set -- "$@" --ro-bind / / --dev-bind /dev /dev --proc /proc --bind /tmp /tmp
for d in "$HOME" "$run" /mnt /media /run/media /root /run/dbus; do
    [ -d "$d" ] && [ ! -L "$d" ] && [ -r "$d" ] && set -- "$@" --tmpfs "$d"
done
[ -d /var/tmp ] && set -- "$@" --tmpfs /var/tmp
# What can only be read.
there() {
    for p in "$@"; do [ -e "$p" ] && printf '%s\n' "$p"; done
}
list=$(there "$HOME/.steam" "$HOME/.steampath" "$HOME/.steampid" "$steam" "$HOME/.Xauthority" "$XAUTHORITY" "$HOME/.config/MangoHud" \
    "$HOME/.config/pulse" "$HOME/.config/pipewire" "$HOME/.config/fontconfig" "$HOME/.config/vkBasalt" "$HOME/.config/vulkan" "$HOME/.local/share/fonts" "$HOME/.fonts" \
    "$HOME/.local/share/vulkan" "$HOME/.drirc" "$HOME/.asoundrc")
IFS='
'
for p in $list; do set -- "$@" --ro-bind "$p" "$p"; done
IFS=:
for p in $STEAM_COMPAT_LIBRARY_PATHS $STEAM_COMPAT_MOUNTS $STEAM_COMPAT_TOOL_PATHS; do
    [ -d "$p" ] && set -- "$@" --ro-bind "$p" "$p"
done
# Proton and the container of Steam write in their own folders: here, that is gone when the game closes.
bwrap --help 2>&1 | grep -q tmp-overlay && over=1
for p in $STEAM_COMPAT_TOOL_PATHS; do
    [ -d "$p" ] || continue
    if [ -n "$over" ]; then set -- "$@" --overlay-src "$p" --tmp-overlay "$p"; else set -- "$@" --bind "$p" "$p"; fi
done
unset IFS
# Steam's folder can be on another disk.
[ -L "$HOME/.local/share/Steam" ] && set -- "$@" --symlink "$steam" "$HOME/.local/share/Steam"
# Who is signed in to Steam, and the saves of the other games.
for f in config/config.vdf local.vdf config/loginusers.vdf; do [ -f "$steam/$f" ] && set -- "$@" --dev-bind /dev/null "$steam/$f"; done
[ -d "$steam/userdata" ] && set -- "$@" --tmpfs "$steam/userdata"
# What the game writes.
for p in "$STEAM_COMPAT_INSTALL_PATH" "$STEAM_COMPAT_DATA_PATH" "$STEAM_COMPAT_SHADER_PATH" "$PROTON_LOG_DIR" "${XDG_STATE_HOME:-$HOME/.local/state}/linmods/proton" \
    "$HOME/.cache/mesa_shader_cache" "$HOME/.cache/mesa_shader_cache_db" "$HOME/.cache/radv_builtin_shaders" "$HOME/.cache/nvidia" "$HOME/.nv"; do
    [ -d "$p" ] && set -- "$@" --bind "$p" "$p"
done
# Screen and sound.
for p in "$run"/wayland-* "$run"/gamescope-* "$run"/pipewire-* "$run/pulse" "$run"/xauth_* "$run"/.mutter-Xwaylandauth*; do
    [ -e "$p" ] && set -- "$@" --bind "$p" "$p"
done
set -- "$@" --setenv DBUS_SESSION_BUS_ADDRESS disabled: --unsetenv SSH_AUTH_SOCK --unsetenv GPG_AGENT_INFO --
while [ "$n" -gt 0 ]; do
    set -- "$@" "$1"
    shift
    n=$((n - 1))
done
exec bwrap "$@"
