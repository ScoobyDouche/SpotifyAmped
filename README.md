# SpotifyAmped

**Spotify in one Winamp-style window.** SpotifyAmped is an unofficial fork of
[Spotifast](https://github.com/crmne/spotifast) by Carmine Paolino, a native
Spotify client written in Rust. It puts the player, equalizer, playlist,
lyrics and the whole media library into a single window that wears classic
Winamp skins.

> [!NOTE]
> This is a personal fork. It is not made by, or supported by, the Spotifast
> project or Spotify. Please report problems with this build here, not
> upstream. Everything else Spotifast does is described in
> [UPSTREAM-README.md](UPSTREAM-README.md).

![SpotifyAmped with the player, equalizer and playlist beside the Media Library](docs/spotifyamped/home.png)

| | |
|---|---|
| ![A playlist in a classic Winamp skin](docs/spotifyamped/classic-skin.png) | ![Lyrics in the playlist window, beside an artist page](docs/spotifyamped/lyrics.png) |
| The whole window wears the skin | Lyrics in the playlist's second tab |

![The Skins page, with Winamp skins to try](docs/spotifyamped/skins.png)

The screenshots use the app's demo data.

## What it adds

- **One window.** The Winamp player, EQ and playlist sit beside a Media Library
  with Home, Search, your Library, artists, albums and playlists, all drawn in
  the skin's own colours and bevels.
- **Fold either half away.** The X on Media Library, the player's logo or
  **Ctrl+M** leaves just the player; the logo or Ctrl+M brings the library
  back. The library can also stand alone with the controls in a bar under it.
- **Lyrics in the playlist.** The playlist has a second tab for lyrics.
- **Skins search.** **Skins** in the sidebar finds Winamp skins in the
  [Internet Archive's Winamp skin collection](https://archive.org/details/winampskins)
  and puts one on with a click. Downloads are size-limited and checked before
  they are unpacked. Right-click one of your skins to move it to the trash.
- **Skins that are missing pieces still work.** A skin whose equalizer art
  stops short borrows the missing sliders from the built-in skin; a skin
  without a library frame gets the built-in one.
- **No stray shortcuts.** Single-letter shortcuts need Alt here (Alt+B likes the
  playing song), so typing next to the search field does nothing by accident.
- **Small windows.** The top bar leaves some buttons out when the window is
  narrow, and the search field moves to its own line.

## Requirements

- Linux. Upstream Spotifast also runs on macOS and Windows, but this fork's
  changes have only been built and tested on Linux.
- **Spotify Premium** for playback, and a Spotify developer app (Client ID),
  as in upstream's
  [Getting started](https://spotifast.rocks/getting-started/#make-a-spotify-app).

## Install

For 64-bit Intel and AMD Linux from around 2024 on (glibc 2.39 or newer, such
as Ubuntu 24.04 or Linux Mint 22):

1. Download `spotifyamped-v…-x86_64-unknown-linux-gnu.tar.gz` from the
   [latest release](https://github.com/ScoobyDouche/SpotifyAmped/releases/latest)
   and unpack it.
2. Run `./install.sh` in the unpacked folder. It needs no password: the app
   goes in `~/.local/opt/spotifyamped`, with a menu entry and a `spotifyamped`
   command.

`./install.sh --uninstall` removes it again and keeps your settings.

## Build it yourself

You need Rust (the version in `rust-toolchain.toml` is installed for you by
rustup) and, on Debian or Ubuntu:

    sudo apt install libasound2-dev libpipewire-0.3-dev libxkbcommon-dev \
      libwayland-dev libgl1-mesa-dev cmake libclang-dev

Then:

    cargo build --release --locked
    ./target/release/spotifyamped

## Living beside Spotifast

SpotifyAmped keeps its own settings (`~/.config/spotifyamped`), state
(`~/.local/state/spotifyamped`), tray icon, media controls and Spotify Connect
name, so it can be installed next to the original Spotifast without the two
getting in each other's way.

On its first start, if Spotifast is installed and signed in, SpotifyAmped
copies Spotifast's settings and state, so your sign-in, skins and Soloist set-up
carry over. After that each app keeps its own.

## Updates

A copy installed from a release updates itself from this repository's
[releases](https://github.com/ScoobyDouche/SpotifyAmped/releases): it checks
once a day, downloads a new version in the background and installs it the next
time you start the app. **Settings > Updates** turns that off or checks right
away. Every update must carry this project's signature, or it is refused.

A copy you built yourself tells you about new versions but doesn't replace
itself.

## Tests

    cargo fmt --all --check
    cargo clippy --locked --all-targets --all-features -- -D warnings
    cargo test --locked --all-targets --all-features

## License

MIT, like Spotifast. See [LICENSE](LICENSE). Spotifast is © Carmine Paolino;
the one-window changes are © ScoobyDouche. Spotify is a trademark of Spotify
AB, and Winamp is a trademark of its owners; this project is not affiliated
with either.
