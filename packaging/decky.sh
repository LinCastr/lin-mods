#!/bin/sh
# Makes the plugin for the Steam Deck's game mode: packaging/decky.sh <file.zip>
set -eu
out=$(realpath "$1")
cd "$(dirname "$0")/.."
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir -p "$work/linmods"
cp -r decky/dist decky/main.py decky/plugin.json decky/README.md LICENSE "$work/linmods/"
sed "s/\"version\": \"0.0.0\"/\"version\": \"$version\"/" decky/package.json > "$work/linmods/package.json"
rm -f "$out"
(cd "$work" && python3 -m zipfile -c "$out" linmods)
