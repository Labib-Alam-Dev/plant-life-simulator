#!/bin/sh
# Installs what the game needs on Ubuntu or Debian: system libraries, Clang and Blood.
# Rust comes from https://rustup.rs and isn't installed here.
set -eu
version=$(sed -n 's/.*toolchain: "\(.*\)".*/\1/p' "$(dirname "$0")/../sim/package.blood")
sudo=$([ "$(id -u)" = 0 ] || echo sudo)
$sudo apt-get update -q
$sudo apt-get install -y -q clang lld pkg-config libwayland-dev libxkbcommon-dev libasound2-dev libudev-dev
installer=$(mktemp)
curl -fsSL --retry 5 -o "$installer" "https://raw.githubusercontent.com/anomalyco/blood/v$version/tools/install/install.sh"
# GitHub sometimes refuses the release download for a moment, and the installer doesn't try again.
tries=1
until sh "$installer" --version "$version"; do
    [ "$tries" -lt 5 ] || exit 1
    sleep $((tries * 15))
    tries=$((tries + 1))
done
rm "$installer"
command -v cargo >/dev/null || echo "Rust is missing: install it from https://rustup.rs"
