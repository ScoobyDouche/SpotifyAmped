#!/bin/sh
# Packs a built binary as dist/spotifyamped-v<version>-<target>.tar.gz, the
# name and layout the app's updater looks for.
# Usage: packaging/release.sh <binary> <version> <target>
set -eu
cd "$(dirname "$0")/.."
name=spotifyamped-v$2-$3
reported=$("$1" --version)
if [ "$reported" != "spotifyamped $2" ]; then
    echo "The binary says '$reported', not 'spotifyamped $2'" >&2
    exit 1
fi
rm -rf "dist/$name"
mkdir -p "dist/$name"
cp "$1" "dist/$name/spotifyamped"
cp README.md LICENSE packaging/spotifyamped-portable.txt packaging/install.sh \
    packaging/applications/spotifyamped.desktop "dist/$name/"
cp packaging/icons/spotifast.svg "dist/$name/spotifyamped.svg"
tar -C dist --owner=0 --group=0 -czf "dist/$name.tar.gz" "$name"
echo "dist/$name.tar.gz"
