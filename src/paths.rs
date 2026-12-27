//! Where Spotifast keeps its files.
//!
//! Configuration, durable non-secret state, and disposable caches live in the
//! platform's conventional directories, or, for a copy started from the
//! portable Windows zip, in `spotifast-data` next to the executable (#703).
//! Spotify grants use the platform store; the token paths below are retained
//! only for migration and sign-out cleanup.

use std::path::{Path, PathBuf};

/// Where Spotifast's folders are: the per-user folders, or a portable copy's
/// own. A new portable folder copies the per-user settings and state, except
/// the single-instance files a running installed copy holds locked and the
/// logs of its runs.
const FOLDERS: fastframe_dirs::App = fastframe_dirs::App {
    not_copied: &[
        "instance",
        "spotifyamped.log",
        "spotifyamped.1.log",
        "spotifyamped.previous.log",
        "panic.log",
    ],
    ..fastframe_dirs::App::new(crate::APP_ID, "me", "scoobydouche", crate::APP_ID)
};

/// The original Spotifast's per-user folders. This build's own start as a
/// copy of them the first time, so settings and sign-in carry over; after
/// that each keeps its own.
const ORIGINAL: fastframe_dirs::App = fastframe_dirs::App {
    not_copied: &[
        "instance",
        "spotifast.log",
        "spotifast.1.log",
        "spotifast.previous.log",
        "panic.log",
    ],
    ..fastframe_dirs::App::new("spotifast", "me", "paolino", "spotifast")
};

#[derive(Clone, Debug)]
pub struct AppDirs {
    pub config: PathBuf,
    pub state: PathBuf,
    pub cache: PathBuf,
}

impl From<fastframe_dirs::Dirs> for AppDirs {
    fn from(dirs: fastframe_dirs::Dirs) -> Self {
        Self {
            config: dirs.config,
            state: dirs.state,
            cache: dirs.cache,
        }
    }
}

/// The folders [`AppDirs::discover`] chose, and what to log about them once
/// logging has started.
pub struct Found {
    pub dirs: AppDirs,
    /// Whether `dirs` is a portable copy's own folder.
    portable: bool,
    lines: Vec<(log::Level, String)>,
}

impl Found {
    /// Folders chosen elsewhere, such as a demo's, with nothing to log.
    pub fn given(dirs: AppDirs) -> Self {
        Self {
            dirs,
            portable: false,
            lines: Vec::new(),
        }
    }

    /// Where eframe remembers the main window: in a portable copy's own
    /// folder, or in eframe's per-user one (#1144).
    pub fn window_file(&self) -> Option<PathBuf> {
        if self.portable {
            Some(self.dirs.portable_window_file())
        } else {
            installed_window_file()
        }
    }

    pub fn log(&self) {
        for (level, line) in &self.lines {
            log::log!(*level, "{line}");
        }
    }
}

impl AppDirs {
    /// The folders this copy uses: a portable copy's own, made the first
    /// time from the per-user ones, or the per-user ones. Call it once this
    /// process is the running copy, before the window opens.
    pub fn discover() -> Found {
        let mut lines = Vec::new();
        if FOLDERS.portable().folder().is_none()
            && let (Some(own), Some(original)) = (FOLDERS.installed(), ORIGINAL.installed())
        {
            match adopt_original(&own, &original) {
                Ok(true) => lines.push((
                    log::Level::Info,
                    format!(
                        "first start: copied the settings in {} and the state in {} from the original Spotifast",
                        original.config.display(),
                        original.state.display()
                    ),
                )),
                Ok(false) => {}
                Err(error) => lines.push((
                    log::Level::Warn,
                    format!("unable to copy the original Spotifast's settings: {error}"),
                )),
            }
        }
        let found = FOLDERS.discover(|copy, from| {
            // The copy starts with the sign-in it was made from, under
            // credential entries of its own.
            crate::credentials::adopt_profile(&copy.state, &from.state)
        });
        let dirs = found.dirs.map_or_else(Self::fallback, Self::from);
        lines.extend(describe(&dirs, &found.mode));
        let portable = matches!(found.mode, fastframe_dirs::Mode::Portable { .. });
        if portable {
            // The per-user file may be an installed copy's, so it stays.
            if let Some(from) = installed_window_file()
                && let Err(error) = adopt_window_file(&from, &dirs.portable_window_file())
            {
                lines.push((
                    log::Level::Warn,
                    format!("unable to copy {}: {error}", from.display()),
                ));
            }
            // Its sign-in follows the folder when it moves to another drive.
            if let Err(error) = crate::credentials::keep_profile(&dirs.state) {
                lines.push((
                    log::Level::Warn,
                    format!("unable to record the portable credential profile: {error}"),
                ));
            }
        }
        Found {
            dirs,
            portable,
            lines,
        }
    }

    /// The per-user folders, which an installed copy uses whether or not
    /// this copy is portable.
    pub fn installed() -> Self {
        FOLDERS.installed().map_or_else(Self::fallback, Self::from)
    }

    /// The single-instance slot's scope for a portable copy, so it never
    /// hands its launches to an installed copy, or to a portable copy in
    /// another folder, which keep other settings.
    pub fn instance_scope() -> Option<String> {
        FOLDERS.portable().instance_scope()
    }

    /// No home folder at all: the current directory.
    fn fallback() -> Self {
        let fallback = std::env::current_dir().unwrap_or_default();
        Self {
            config: fallback.join("spotifyamped-config"),
            state: fallback.join("spotifyamped-state"),
            cache: fallback.join("spotifyamped-cache"),
        }
    }

    /// What eframe remembers about a portable copy's main window.
    fn portable_window_file(&self) -> PathBuf {
        self.state.join("app.ron")
    }

    pub fn settings_file(&self) -> PathBuf {
        self.config.join("settings.json")
    }

    /// Winamp skins the listener has added, as `.wsz` files or folders.
    pub fn skins_dir(&self) -> PathBuf {
        self.config.join("skins")
    }

    /// MilkDrop presets, as `.milk` files, in folders or not, with any
    /// textures they use in a `textures` folder inside.
    pub fn milkdrop_dir(&self) -> PathBuf {
        self.config.join("milkdrop")
    }

    pub fn session_file(&self) -> PathBuf {
        self.state.join("session.json")
    }

    /// What was played here, which Spotify never hears about and so
    /// cannot tell us later. See [`crate::history`].
    pub fn history_file(&self) -> PathBuf {
        self.state.join("history.json")
    }

    pub fn shared_web_token_file(&self) -> PathBuf {
        self.state.join("shared_web_api_token.json")
    }

    pub fn personal_web_token_file(&self) -> PathBuf {
        self.state.join("personal_web_api_token.json")
    }

    pub fn legacy_web_token_file(&self) -> PathBuf {
        self.state.join("web_api_token.json")
    }

    /// The log of the current run, replaced at every start.
    pub fn log_file(&self) -> PathBuf {
        self.state.join("spotifyamped.log")
    }

    /// Where a panic is recorded before the process dies of it.
    pub fn panic_log(&self) -> PathBuf {
        self.state.join("panic.log")
    }

    pub fn credentials_dir(&self) -> PathBuf {
        self.state.join("credentials")
    }

    /// Optional proxy password, owner-only, never written to settings.json.
    pub fn proxy_secret_file(&self) -> PathBuf {
        self.state.join("proxy_password")
    }

    pub fn volume_dir(&self) -> PathBuf {
        self.state.join("volume")
    }

    pub fn audio_cache_dir(&self) -> PathBuf {
        self.cache.join("audio")
    }

    pub fn art_cache_dir(&self) -> PathBuf {
        self.cache.join("art")
    }

    /// Pictures of the installed skins, for their cards in Settings.
    pub fn skin_preview_dir(&self) -> PathBuf {
        self.cache.join("skin-previews")
    }

    pub fn lyrics_cache_dir(&self) -> PathBuf {
        self.cache.join("lyrics")
    }

    pub fn playlist_cache_dir(&self) -> PathBuf {
        self.cache.join("playlists")
    }

    pub fn account_playlist_cache_dir(&self, account_id: &str) -> PathBuf {
        self.playlist_cache_dir().join(path_component(account_id))
    }

    /// Where one playlist's pages are kept for an account.
    pub fn playlist_cache_file(&self, account_id: &str, playlist_id: &str) -> PathBuf {
        self.account_playlist_cache_dir(account_id)
            .join(format!("{}.json", path_component(playlist_id)))
    }

    pub fn liked_songs_cache_file(&self, account_id: &str) -> PathBuf {
        self.cache
            .join("liked-songs")
            .join(account_file_name(account_id))
    }

    /// The account's last playlist list, shown while it is read again.
    pub fn library_cache_file(&self, account_id: &str) -> PathBuf {
        self.cache
            .join("library")
            .join(account_file_name(account_id))
    }

    /// The account's last Home shelves, shown while Home is read again.
    pub fn home_cache_file(&self, account_id: &str) -> PathBuf {
        self.cache.join("home").join(account_file_name(account_id))
    }

    /// The account snapshots the backend writes as it goes: the playlist
    /// list, Home and Liked Songs.
    pub fn account_snapshot_dirs(&self) -> [PathBuf; 3] {
        [
            self.cache.join("library"),
            self.cache.join("home"),
            self.cache.join("liked-songs"),
        ]
    }

    /// Every cache that holds an account's library: the playlist pages and
    /// the snapshots. Signing out removes them all.
    pub fn account_cache_dirs(&self) -> [PathBuf; 4] {
        let [library, home, liked] = self.account_snapshot_dirs();
        [self.playlist_cache_dir(), library, home, liked]
    }

    pub fn ensure(&self) -> std::io::Result<()> {
        for dir in [&self.config, &self.state, &self.cache] {
            std::fs::create_dir_all(dir)?;
        }
        Ok(())
    }
}

/// A Spotify id as one file or folder name. Playlist ids and most account
/// ids are plain letters and digits and keep their name, so caches written
/// before stay found; anything else, such as the `|-|shadow|-|` username
/// Windows refuses as a folder (#1233), is hex encoded behind a `~`, which
/// no plain id contains.
fn path_component(id: &str) -> String {
    let plain = !id.is_empty()
        && !id.starts_with('.')
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'));
    if plain {
        return id.to_string();
    }
    let hex: String = id.bytes().map(|byte| format!("{byte:02x}")).collect();
    format!("~{hex}")
}

/// One account's JSON file name. Hex encoding also keeps unusual account
/// IDs within the cache root.
fn account_file_name(account_id: &str) -> String {
    let account: String = account_id
        .bytes()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    format!("{account}.json")
}

/// What eframe remembers about the main window, in the folder it picks
/// itself, which on Windows is `%APPDATA%\spotifyamped\data`.
pub fn installed_window_file() -> Option<PathBuf> {
    eframe::storage_dir(crate::APP_ID).map(|dir| dir.join("app.ron"))
}

/// Fills this build's per-user folders, `own`, from the original Spotifast's,
/// `original`, when this build has none yet and the original has settings.
/// Each folder is copied beside its place and moved in whole, so a copy cut
/// short is tried again at the next start. The copied state signs in under
/// credential entries of its own, as a portable copy's does. `true` when it
/// copied.
fn adopt_original(
    own: &fastframe_dirs::Dirs,
    original: &fastframe_dirs::Dirs,
) -> std::io::Result<bool> {
    if own.config.exists()
        || own.state.exists()
        || own.config == original.config
        || !original.config.join("settings.json").is_file()
    {
        return Ok(false);
    }
    let mut moves = Vec::new();
    let mut folders = vec![(&original.config, &own.config, &[][..])];
    if own.state != own.config {
        folders.push((&original.state, &own.state, ORIGINAL.not_copied));
    }
    for (from, to, skipped) in folders {
        let partial = to.with_extension("partial");
        if partial.exists() {
            std::fs::remove_dir_all(&partial)?;
        }
        if from.is_dir() {
            copy_tree(from, &partial, skipped)?;
        } else {
            std::fs::create_dir_all(&partial)?;
        }
        moves.push((partial, to.clone()));
    }
    rename_device(&moves[0].0.join("settings.json"))?;
    crate::credentials::adopt_profile(
        &moves.last().expect("one folder at least").0,
        &original.state,
    )?;
    for (partial, to) in moves {
        if let Some(parent) = to.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::rename(partial, to)?;
    }
    if let (Some(from), Some(to)) = (eframe::storage_dir("spotifast"), installed_window_file()) {
        adopt_window_file(&from.join("app.ron"), &to)?;
    }
    Ok(true)
}

/// Gives copied settings this build's name on Spotify Connect when they still
/// have the original's default, so the two can be told apart. A name the
/// person chose stays.
fn rename_device(settings: &Path) -> std::io::Result<()> {
    let text = std::fs::read_to_string(settings)?;
    // Unreadable settings are for `Settings::load` to report.
    let Ok(mut value) =
        serde_json::from_str::<serde_json::Value>(text.trim_start_matches('\u{feff}'))
    else {
        return Ok(());
    };
    if value.get("device_name").and_then(|name| name.as_str()) == Some("Spotifast") {
        value["device_name"] = crate::APP_NAME.into();
        fastframe_file::write(settings, serde_json::to_string_pretty(&value)?)?;
    }
    Ok(())
}

/// Copies the folder `from` to `to`, files and links alike, leaving out the
/// names in `skipped` directly inside it.
fn copy_tree(from: &Path, to: &Path, skipped: &[&str]) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let name = entry.file_name();
        if name.to_str().is_some_and(|name| skipped.contains(&name)) {
            continue;
        }
        let kind = entry.file_type()?;
        let target = to.join(&name);
        if kind.is_dir() {
            copy_tree(&entry.path(), &target, &[])?;
        } else if kind.is_symlink() {
            #[cfg(unix)]
            std::os::unix::fs::symlink(std::fs::read_link(entry.path())?, &target)?;
            #[cfg(not(unix))]
            std::fs::copy(entry.path(), &target).map(drop)?;
        } else {
            std::fs::copy(entry.path(), &target)?;
        }
    }
    Ok(())
}

/// Gives a portable copy that has no window file yet a copy of `from`, so
/// the window opens as it was left. Later runs keep their own.
fn adopt_window_file(from: &Path, to: &Path) -> std::io::Result<()> {
    if to.exists() {
        return Ok(());
    }
    match std::fs::read(from) {
        Ok(contents) => fastframe_file::write(to, contents),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

/// The log line for the folders a copy uses, `dirs`, chosen for `mode`. An
/// installed copy says nothing.
fn describe(dirs: &AppDirs, mode: &fastframe_dirs::Mode) -> Option<(log::Level, String)> {
    Some(match mode {
        fastframe_dirs::Mode::Installed => return None,
        fastframe_dirs::Mode::Portable {
            folder,
            copied_from: None,
        } => (
            log::Level::Info,
            format!("portable copy: keeping files in {}", folder.display()),
        ),
        fastframe_dirs::Mode::Portable {
            folder,
            copied_from: Some(from),
        } => (
            log::Level::Info,
            format!(
                "portable copy: keeping files in {}, starting from a copy of the settings in {} and the state in {}",
                folder.display(),
                from.config.display(),
                from.state.display()
            ),
        ),
        fastframe_dirs::Mode::Fallback { folder, error } => (
            log::Level::Warn,
            format!(
                "portable copy, but {} is not usable ({error}); keeping files in {} and {}",
                folder.display(),
                dirs.config.display(),
                dirs.state.display()
            ),
        ),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("spotifast-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// #1233: a username Windows refuses as a folder name gets a name it
    /// accepts, and ordinary ids keep the names their caches already have.
    #[test]
    fn playlist_cache_files_have_names_every_system_accepts() {
        let dirs = AppDirs::from(fastframe_dirs::Dirs::inside(Path::new("/data")));
        let playlists = dirs.playlist_cache_dir();
        assert_eq!(
            dirs.playlist_cache_file("alice", "37i9dQZF1E8LT4nAANitx8"),
            playlists.join("alice").join("37i9dQZF1E8LT4nAANitx8.json")
        );
        assert_eq!(
            dirs.playlist_cache_file("|-|shadow|-|", "37i9dQZF1E8LT4nAANitx8"),
            playlists
                .join("~7c2d7c736861646f777c2d7c")
                .join("37i9dQZF1E8LT4nAANitx8.json")
        );
        for id in ["..", ".", "", "a/b", "a\\b", "con:"] {
            let name = path_component(id);
            assert!(name.starts_with('~'), "{id:?} kept as {name:?}");
        }
    }

    /// #1144: a portable copy remembers its window in its own folder.
    #[test]
    fn a_portable_copy_keeps_its_window_file_in_its_folder() {
        let dirs = AppDirs::from(fastframe_dirs::Dirs::inside(Path::new(
            "/usb/spotifast-data",
        )));
        let portable = Found {
            dirs: dirs.clone(),
            portable: true,
            lines: Vec::new(),
        };
        assert_eq!(
            portable.window_file(),
            Some(PathBuf::from("/usb/spotifast-data/state/app.ron"))
        );
        assert_eq!(Found::given(dirs).window_file(), installed_window_file());
    }

    /// #1144: the first run after the file moved opens the window as it was
    /// left, the per-user file stays for an installed copy, and later runs
    /// keep what the portable copy saved.
    #[test]
    fn a_portable_copy_starts_from_a_copy_of_the_window_file() {
        let dir = folder("window-file");
        let from = dir.join("roaming").join("app.ron");
        let to = dir.join("spotifast-data").join("state").join("app.ron");

        adopt_window_file(&from, &to).unwrap();
        assert!(!to.exists(), "nothing to copy");

        std::fs::create_dir_all(from.parent().unwrap()).unwrap();
        std::fs::write(&from, "installed").unwrap();
        adopt_window_file(&from, &to).unwrap();
        assert_eq!(std::fs::read_to_string(&to).unwrap(), "installed");
        assert!(from.exists(), "copied, never moved");

        std::fs::write(&to, "portable").unwrap();
        adopt_window_file(&from, &to).unwrap();
        assert_eq!(std::fs::read_to_string(&to).unwrap(), "portable");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_log_says_which_folders_a_portable_copy_uses_and_why() {
        let installed = AppDirs::from(fastframe_dirs::Dirs::inside(Path::new("/user")));
        assert!(describe(&installed, &fastframe_dirs::Mode::Installed).is_none());
        let folder = PathBuf::from("/usb/Spotifast/spotifast-data");
        let portable = AppDirs::from(fastframe_dirs::Dirs::inside(&folder));
        let (level, line) = describe(
            &portable,
            &fastframe_dirs::Mode::Portable {
                folder: folder.clone(),
                copied_from: Some(fastframe_dirs::Dirs::inside(Path::new("/user"))),
            },
        )
        .unwrap();
        assert_eq!(level, log::Level::Info);
        assert!(
            line.contains("spotifast-data") && line.contains("/user"),
            "{line}"
        );
        let (level, line) = describe(
            &installed,
            &fastframe_dirs::Mode::Fallback {
                folder,
                error: std::io::Error::from(std::io::ErrorKind::PermissionDenied),
            },
        )
        .unwrap();
        assert_eq!(level, log::Level::Warn);
        assert!(
            line.contains("not usable") && line.contains("/user"),
            "{line}"
        );
    }

    fn dirs_in(root: &Path) -> fastframe_dirs::Dirs {
        fastframe_dirs::Dirs::inside(root)
    }

    /// The first start carries the original's settings and state over under
    /// this build's name, and leaves the original as it was.
    #[test]
    fn the_first_start_copies_the_original_and_later_ones_do_not() {
        let root = folder("adopt-original");
        let (own, original) = (dirs_in(&root.join("own")), dirs_in(&root.join("original")));

        assert!(!adopt_original(&own, &original).unwrap(), "nothing to copy");
        assert!(!own.config.exists() && !own.state.exists());

        std::fs::create_dir_all(original.config.join("skins")).unwrap();
        std::fs::create_dir_all(original.state.join("soloist")).unwrap();
        let settings = r#"{"device_name":"Spotifast","bitrate":160}"#;
        std::fs::write(original.config.join("settings.json"), settings).unwrap();
        std::fs::write(original.config.join("skins/a.wsz"), "skin").unwrap();
        std::fs::write(original.state.join("soloist/key"), "paired").unwrap();
        std::fs::write(original.state.join("spotifast.log"), "old run").unwrap();

        assert!(adopt_original(&own, &original).unwrap());
        let copied: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(own.config.join("settings.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(copied["device_name"], crate::APP_NAME);
        assert_eq!(copied["bitrate"], 160);
        assert!(own.config.join("skins/a.wsz").is_file());
        assert!(own.state.join("soloist/key").is_file());
        assert!(!own.state.join("spotifast.log").exists());
        assert_eq!(
            std::fs::read_to_string(original.config.join("settings.json")).unwrap(),
            settings,
            "the original is only read"
        );

        std::fs::write(own.config.join("settings.json"), "mine").unwrap();
        assert!(!adopt_original(&own, &original).unwrap());
        assert_eq!(
            std::fs::read_to_string(own.config.join("settings.json")).unwrap(),
            "mine"
        );
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_device_name_someone_chose_is_kept() {
        let root = folder("adopt-device-name");
        let file = root.join("settings.json");
        std::fs::write(&file, r#"{"device_name":"Desk"}"#).unwrap();
        rename_device(&file).unwrap();
        assert_eq!(
            std::fs::read_to_string(&file).unwrap(),
            r#"{"device_name":"Desk"}"#
        );
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// This build never shares folders with the original Spotifast.
    #[test]
    fn the_per_user_folders_are_this_builds_own() {
        let Some(project) = directories::ProjectDirs::from("me", "scoobydouche", crate::APP_ID)
        else {
            return;
        };
        assert_ne!(
            FOLDERS.installed().unwrap().config,
            ORIGINAL.installed().unwrap().config
        );
        let dirs = AppDirs::installed();
        assert_eq!(dirs.config, project.config_dir());
        assert_eq!(
            dirs.state,
            project.state_dir().unwrap_or(project.data_local_dir())
        );
        assert_eq!(dirs.cache, project.cache_dir());
    }
}
