#!/bin/sh
# Installs SpotifyAmped for the current user, from an unpacked release.
# `./install.sh --uninstall` removes it and keeps the settings.
set -eu
data=${XDG_DATA_HOME:-$HOME/.local/share}
app=$HOME/.local/opt/spotifyamped
bin=$HOME/.local/bin/spotifyamped
entry=$data/applications/spotifyamped.desktop
icon=$data/icons/hicolor/scalable/apps/spotifyamped.svg

refresh() {
    if command -v update-desktop-database >/dev/null 2>&1; then
        update-desktop-database "$data/applications" >/dev/null 2>&1 || true
    fi
}

if [ "${1:-}" = --uninstall ]; then
    rm -f "$bin" "$entry" "$icon" "$app/spotifyamped" "$app/spotifyamped-portable.txt" "$app/LICENSE"
    # What the updater staged beside the app.
    rm -rf "$app"/.spotifyamped-update-*
    rmdir "$app" 2>/dev/null || true
    refresh
    echo "SpotifyAmped is removed. Your settings are still in ~/.config/spotifyamped."
    exit 0
fi

here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
mkdir -p "$app" "$(dirname "$bin")" "$(dirname "$entry")" "$(dirname "$icon")"
# Moved into place, so a copy that is running keeps its own file.
cp "$here/spotifyamped" "$app/.new"
chmod 755 "$app/.new"
mv -f "$app/.new" "$app/spotifyamped"
cp "$here/spotifyamped-portable.txt" "$here/LICENSE" "$app/"
ln -sfn "$app/spotifyamped" "$bin"
cp "$here/spotifyamped.svg" "$icon"
sed "s|^Exec=.*|Exec=\"$app/spotifyamped\" %u|" "$here/spotifyamped.desktop" >"$entry"
refresh
echo "SpotifyAmped is installed. Open it from your app menu, or run: spotifyamped"
