//! Finding classic Winamp skins to wear without leaving the app.
//!
//! The Internet Archive keeps the Winamp Skin Museum's collection, more than
//! a hundred thousand skins, each an item with a picture and its `.wsz`. Its
//! search is public and needs no account. Only the words typed here are sent.
//! Searches and downloads run on their own threads; a later search makes the
//! answer to an earlier one unwanted.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::Duration;

use crate::settings::ProxyConfig;
use crate::skin::Skin;

const ARCHIVE: &str = "https://archive.org";
/// Skins asked for at a time.
pub const PAGE_SIZE: usize = 60;
/// Far above any classic skin, which is a few hundred kilobytes.
const MAX_SKIN_BYTES: u64 = 32 * 1024 * 1024;
const MAX_ANSWER_BYTES: u64 = 4 * 1024 * 1024;
const TIMEOUT: Duration = Duration::from_secs(30);
/// Words taken from the search field; more would only narrow it to nothing.
const MAX_WORDS: usize = 8;

/// A skin in the collection.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    pub id: String,
    pub title: String,
}

impl Found {
    /// The collection's picture of it: the whole player, taller than wide.
    pub fn picture(&self) -> String {
        format!("{ARCHIVE}/services/img/{}", self.id)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Problem {
    /// The archive could not be reached or gave no usable answer.
    Unreachable,
    /// The item holds no classic skin this app can draw.
    NotASkin,
    /// The skin could not be written to the skins folder.
    NotSaved,
}

#[derive(Debug, PartialEq, Eq)]
struct Answer {
    total: usize,
    found: Vec<Found>,
}

struct Searching {
    more: bool,
    answer: mpsc::Receiver<Result<Answer, Problem>>,
}

struct Fetching {
    id: String,
    file: mpsc::Receiver<Result<PathBuf, Problem>>,
}

/// The skin search: what is typed, what came back, and what is on its way.
#[derive(Default)]
pub struct SkinSearch {
    pub query: String,
    /// What the results answer; `None` before the first search.
    asked: Option<String>,
    pub found: Vec<Found>,
    pub total: usize,
    /// How many pages of results came in. Not told from `found`, which leaves
    /// out repeats.
    pages: usize,
    pub problem: Option<Problem>,
    searching: Option<Searching>,
    fetching: Option<Fetching>,
    /// The skin last put on from here, and the file it became.
    pub worn: Option<(String, String)>,
}

impl SkinSearch {
    pub fn searching(&self) -> bool {
        self.searching.is_some()
    }

    /// The skin being downloaded, by its id.
    pub fn fetching(&self) -> Option<&str> {
        self.fetching.as_ref().map(|fetching| fetching.id.as_str())
    }

    /// Whether what is typed has yet to be asked for.
    pub fn stale(&self) -> bool {
        self.asked.as_deref() != Some(self.query.trim())
    }

    pub fn has_more(&self) -> bool {
        !self.stale() && self.pages * PAGE_SIZE < self.total
    }

    /// Searches for what is typed, or the most popular skins for nothing.
    pub fn search(&mut self, proxy: ProxyConfig, ctx: &egui::Context) {
        self.asked = Some(self.query.trim().to_owned());
        self.found.clear();
        self.total = 0;
        self.pages = 0;
        self.ask(1, false, proxy, ctx);
    }

    /// Asks for the next results of the same search.
    pub fn more(&mut self, proxy: ProxyConfig, ctx: &egui::Context) {
        if self.searching.is_none() && self.has_more() {
            self.ask(self.next_page(), true, proxy, ctx);
        }
    }

    fn next_page(&self) -> usize {
        self.pages + 1
    }

    fn ask(&mut self, page: usize, more: bool, proxy: ProxyConfig, ctx: &egui::Context) {
        self.problem = None;
        let query = self.asked.clone().unwrap_or_default();
        let answer = spawn("skin-search", ctx, move || {
            ask(ARCHIVE, &query, page, &proxy)
        });
        self.searching = answer.map(|answer| Searching { more, answer });
    }

    /// Downloads a skin into the skins folder. One at a time: a second click
    /// is a change of mind, and the first download is left to finish unheard.
    pub fn fetch(&mut self, id: String, folder: PathBuf, proxy: ProxyConfig, ctx: &egui::Context) {
        self.problem = None;
        let wanted = id.clone();
        let file = spawn("skin-download", ctx, move || {
            fetch(ARCHIVE, &wanted, &folder, &proxy)
        });
        self.fetching = file.map(|file| Fetching { id, file });
    }

    /// Takes finished answers. Returns a skin that arrived, ready to wear.
    pub fn poll(&mut self) -> Option<PathBuf> {
        if let Some(searching) = &self.searching
            && let Some(answer) = taken(&searching.answer)
        {
            let more = searching.more;
            self.searching = None;
            match answer {
                Ok(answer) => {
                    if !more {
                        self.found.clear();
                        self.pages = 0;
                    }
                    self.pages += 1;
                    for found in answer.found {
                        // The order can shift between two pages.
                        if !self.found.iter().any(|kept| kept.id == found.id) {
                            self.found.push(found);
                        }
                    }
                    self.total = answer.total;
                }
                Err(problem) => self.problem = Some(problem),
            }
        }
        let fetching = self.fetching.as_ref()?;
        let result = taken(&fetching.file)?;
        let id = self.fetching.take()?.id;
        match result {
            Ok(file) => {
                let name = file.file_name()?.to_string_lossy().into_owned();
                self.worn = Some((id, name));
                Some(file)
            }
            Err(problem) => {
                self.problem = Some(problem);
                None
            }
        }
    }

    #[cfg(any(test, feature = "demo"))]
    pub fn show_results(&mut self, query: &str, found: Vec<Found>, total: usize) {
        self.query = query.to_owned();
        self.asked = Some(query.to_owned());
        self.pages = found.len().div_ceil(PAGE_SIZE);
        self.found = found;
        self.total = total;
        self.searching = None;
    }
}

/// What a thread has sent, or that it died without a word.
fn taken<T>(receiver: &mpsc::Receiver<Result<T, Problem>>) -> Option<Result<T, Problem>> {
    match receiver.try_recv() {
        Ok(result) => Some(result),
        Err(mpsc::TryRecvError::Empty) => None,
        Err(mpsc::TryRecvError::Disconnected) => Some(Err(Problem::Unreachable)),
    }
}

fn spawn<T: Send + 'static>(
    name: &str,
    ctx: &egui::Context,
    job: impl FnOnce() -> T + Send + 'static,
) -> Option<mpsc::Receiver<T>> {
    let (sender, receiver) = mpsc::channel();
    let ctx = ctx.clone();
    std::thread::Builder::new()
        .name(name.into())
        .spawn(move || {
            let _ = sender.send(job());
            ctx.request_repaint();
        })
        .map_err(|error| log::warn!("could not start {name}: {error}"))
        .ok()?;
    Some(receiver)
}

/// The archive's query for what was typed. Only letters and digits are kept,
/// so nothing typed can be read as its query language, and each word may be
/// the start of a longer one, as while typing.
fn archive_query(typed: &str) -> String {
    let words: Vec<String> = typed
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .take(MAX_WORDS)
        .map(|word| format!("{word}*"))
        .collect();
    let all = "collection:winampskins AND skintype:wsz";
    if words.is_empty() {
        all.to_owned()
    } else {
        format!("{all} AND title:({})", words.join(" AND "))
    }
}

/// "Winamp Skin: Legend_of_Zelda.wsz" is Legend of Zelda.
fn clean_title(title: &str) -> String {
    let title = title.trim();
    let title = title.strip_prefix("Winamp Skin:").unwrap_or(title);
    let title = title.strip_suffix(".wsz").unwrap_or(title);
    let words: Vec<&str> = title
        .split(|c: char| c == '_' || c.is_whitespace())
        .filter(|word| !word.is_empty())
        .collect();
    words.join(" ")
}

/// Whether an id is one the archive could have made, safe in a URL's path.
fn is_id(id: &str) -> bool {
    !id.is_empty()
        && !id.starts_with('.')
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

fn read_answer(body: &[u8]) -> Option<Answer> {
    let body: serde_json::Value = serde_json::from_slice(body).ok()?;
    let response = body.get("response")?;
    let found = response
        .get("docs")?
        .as_array()?
        .iter()
        .filter_map(|doc| {
            let id = doc.get("identifier")?.as_str()?;
            if !is_id(id) {
                return None;
            }
            // A field given twice comes as a list.
            let title = match doc.get("title") {
                Some(serde_json::Value::Array(titles)) => titles.first()?.as_str(),
                Some(title) => title.as_str(),
                None => None,
            };
            let title = clean_title(title.unwrap_or(id));
            Some(Found {
                id: id.to_owned(),
                title,
            })
        })
        .collect();
    Some(Answer {
        total: response.get("numFound")?.as_u64()? as usize,
        found,
    })
}

/// The skin's file among an item's files.
fn skin_file(body: &[u8]) -> Option<String> {
    let body: serde_json::Value = serde_json::from_slice(body).ok()?;
    let names: Vec<&str> = body
        .get("result")?
        .as_array()?
        .iter()
        .filter_map(|file| file.get("name")?.as_str())
        .collect();
    [".wsz", ".zip"].iter().find_map(|ending| {
        names
            .iter()
            .find(|name| name.to_lowercase().ends_with(ending))
            .map(|name| (*name).to_owned())
    })
}

/// A name for the skins folder, whatever the archive calls the file.
fn file_name(name: &str) -> String {
    let base = name.rsplit(['/', '\\']).next().unwrap_or(name);
    let stem = base.rsplit_once('.').map_or(base, |(stem, _)| stem);
    let stem: String = stem
        .chars()
        .map(|c| {
            if c.is_control() || r#"<>:"|?*"#.contains(c) {
                '_'
            } else {
                c
            }
        })
        .take(100)
        .collect();
    let stem = stem.trim_matches(['.', ' ']);
    let stem = if stem.is_empty() { "skin" } else { stem };
    format!("{stem}.wsz")
}

fn get(client: &reqwest::blocking::Client, url: &str, most: u64) -> Result<Vec<u8>, Problem> {
    let failed = |error: &dyn std::fmt::Display| {
        log::warn!("skin search: {error}");
        Problem::Unreachable
    };
    let answer = client
        .get(url)
        .send()
        .and_then(|answer| answer.error_for_status())
        .map_err(|error| failed(&error.without_url()))?;
    let mut bytes = Vec::new();
    answer
        .take(most + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| failed(&error))?;
    if bytes.len() as u64 > most {
        return Err(failed(&"the answer is too large"));
    }
    Ok(bytes)
}

fn client(proxy: &ProxyConfig) -> Result<reqwest::blocking::Client, Problem> {
    crate::http::build_blocking(proxy, TIMEOUT).map_err(|error| {
        log::warn!("skin search: {error}");
        Problem::Unreachable
    })
}

fn ask(base: &str, typed: &str, page: usize, proxy: &ProxyConfig) -> Result<Answer, Problem> {
    let query = urlencoding::encode(&archive_query(typed)).into_owned();
    let url = format!(
        "{base}/advancedsearch.php?q={query}&fl%5B%5D=identifier&fl%5B%5D=title\
         &sort%5B%5D=downloads+desc&rows={PAGE_SIZE}&page={page}&output=json"
    );
    let body = get(&client(proxy)?, &url, MAX_ANSWER_BYTES)?;
    read_answer(&body).ok_or(Problem::Unreachable)
}

/// Downloads a skin, checks that it is one, and keeps it in `folder`.
fn fetch(base: &str, id: &str, folder: &Path, proxy: &ProxyConfig) -> Result<PathBuf, Problem> {
    if !is_id(id) {
        return Err(Problem::NotASkin);
    }
    let client = client(proxy)?;
    let files = get(
        &client,
        &format!("{base}/metadata/{id}/files"),
        MAX_ANSWER_BYTES,
    )?;
    let name = skin_file(&files).ok_or(Problem::NotASkin)?;
    let path: Vec<_> = name.split('/').map(urlencoding::encode).collect();
    let url = format!("{base}/download/{id}/{}", path.join("/"));
    let bytes = get(&client, &url, MAX_SKIN_BYTES)?;
    classic(&bytes)?;
    keep(folder, &file_name(&name), &bytes).map_err(|error| {
        log::warn!("could not keep the skin: {error}");
        Problem::NotSaved
    })
}

/// Whether these bytes are a classic skin. A Windows Media Player skin shows
/// in the names of its files, before anything is unpacked.
fn classic(bytes: &[u8]) -> Result<(), Problem> {
    let archive = crate::skin::zip::Archive::parse(bytes).map_err(|_| Problem::NotASkin)?;
    let names: Vec<String> = archive.entries().iter().map(|e| e.file_name()).collect();
    if crate::skin::is_media_player_skin(names.iter().map(String::as_str)) {
        return Err(Problem::NotASkin);
    }
    Skin::from_archive("downloaded", bytes)
        .map(drop)
        .map_err(|_| Problem::NotASkin)
}

/// Writes the skin under `name`, or a numbered one where another skin has
/// it: a skin the user already has is never replaced.
fn keep(folder: &Path, name: &str, bytes: &[u8]) -> std::io::Result<PathBuf> {
    use std::io::Write;
    std::fs::create_dir_all(folder)?;
    let stem = name.strip_suffix(".wsz").unwrap_or(name);
    for number in 1..1000 {
        let path = if number == 1 {
            folder.join(name)
        } else {
            folder.join(format!("{stem} ({number}).wsz"))
        };
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
        {
            Ok(mut file) => {
                if let Err(error) = file.write_all(bytes) {
                    // Half a skin is ours to take away again.
                    let _ = std::fs::remove_file(&path);
                    return Err(error);
                }
                return Ok(path);
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
                if std::fs::read(&path).is_ok_and(|kept| kept == bytes) {
                    return Ok(path);
                }
            }
            Err(error) => return Err(error),
        }
    }
    Err(std::io::ErrorKind::AlreadyExists.into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Write};

    /// Answers each request in turn from `answers`, and gives back the paths.
    fn server(
        answers: Vec<(&'static str, Vec<u8>)>,
    ) -> (String, std::thread::JoinHandle<Vec<String>>) {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let thread = std::thread::spawn(move || {
            answers
                .into_iter()
                .map(|(status, body)| {
                    let (mut stream, _) = listener.accept().unwrap();
                    let mut lines = BufReader::new(stream.try_clone().unwrap()).lines();
                    let first = lines.next().unwrap().unwrap();
                    while !lines.next().unwrap().unwrap().is_empty() {}
                    write!(
                        stream,
                        "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        body.len()
                    )
                    .unwrap();
                    stream.write_all(&body).unwrap();
                    first.split(' ').nth(1).unwrap().to_owned()
                })
                .collect()
        });
        (base, thread)
    }

    fn skin_bytes() -> Vec<u8> {
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        zip.start_file("main.bmp", zip::write::SimpleFileOptions::default())
            .unwrap();
        let mut bmp = std::io::Cursor::new(Vec::new());
        image::RgbImage::new(275, 116)
            .write_to(&mut bmp, image::ImageFormat::Bmp)
            .unwrap();
        zip.write_all(bmp.get_ref()).unwrap();
        zip.finish().unwrap().into_inner()
    }

    #[test]
    fn typed_words_cannot_change_the_query() {
        let all = "collection:winampskins AND skintype:wsz";
        assert_eq!(archive_query("  "), all);
        assert_eq!(
            archive_query("Kingdom Hearts"),
            format!("{all} AND title:(kingdom* AND hearts*)")
        );
        assert_eq!(
            archive_query("a) OR collection:(movies"),
            format!("{all} AND title:(a* AND or* AND collection* AND movies*)")
        );
        assert_eq!(archive_query("*:\"~"), all);
    }

    #[test]
    fn titles_lose_the_collections_wrapping() {
        assert_eq!(
            clean_title("Winamp Skin: Legend_of_Zelda"),
            "Legend of Zelda"
        );
        assert_eq!(clean_title("Winamp Skin: Link.wsz"), "Link");
        assert_eq!(
            clean_title("zelda theme by someone"),
            "zelda theme by someone"
        );
    }

    #[test]
    fn a_search_reads_the_results_and_the_total() {
        let body = br#"{"response":{"numFound":85,"docs":[
            {"identifier":"winampskin_zelda","title":"Winamp Skin: zelda"},
            {"identifier":"two","title":["First_title","Second"]},
            {"identifier":"../bad","title":"no"},
            {"identifier":"untitled_one"}]}}"#;
        let (base, asked) = server(vec![("200 OK", body.to_vec())]);
        let answer = ask(&base, "zelda", 2, &ProxyConfig::Off).unwrap();
        let titles: Vec<_> = answer.found.iter().map(|found| &*found.title).collect();
        assert_eq!(titles, ["zelda", "First title", "untitled one"]);
        assert_eq!(answer.total, 85);
        let asked = asked.join().unwrap();
        assert!(asked[0].contains("page=2"), "{asked:?}");
        assert!(asked[0].contains("title%3A%28zelda%2A%29"), "{asked:?}");
    }

    #[test]
    fn a_broken_answer_is_a_problem_and_not_an_empty_list() {
        for (status, body) in [("503 Busy", "{}"), ("200 OK", "<html>")] {
            let (base, server) = server(vec![(status, body.into())]);
            assert_eq!(
                ask(&base, "x", 1, &ProxyConfig::Off),
                Err(Problem::Unreachable)
            );
            server.join().unwrap();
        }
    }

    #[test]
    fn a_skin_is_downloaded_checked_and_never_replaces_another() {
        let folder =
            std::env::temp_dir().join(format!("spotifast-skin-search-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let files = br#"{"result":[{"name":"cover.png"},{"name":"My Skin.WSZ"}]}"#;
        let fetched = |skin: Vec<u8>| {
            let (base, asked) = server(vec![("200 OK", files.to_vec()), ("200 OK", skin)]);
            let result = fetch(&base, "winampskin_mine", &folder, &ProxyConfig::Off);
            (result, asked.join().unwrap())
        };
        let (first, asked) = fetched(skin_bytes());
        let path = folder.join("My Skin.wsz");
        assert_eq!(first, Ok(path.clone()));
        assert_eq!(asked[0], "/metadata/winampskin_mine/files");
        assert_eq!(asked[1], "/download/winampskin_mine/My%20Skin.WSZ");
        // The same skin again is the one already there.
        assert_eq!(fetched(skin_bytes()).0, Ok(path.clone()));
        // Another skin of that name stays as it is.
        std::fs::write(&path, "someone's own").unwrap();
        assert_eq!(fetched(skin_bytes()).0, Ok(folder.join("My Skin (2).wsz")));
        assert_eq!(std::fs::read(&path).unwrap(), b"someone's own");
        // Nor is a Media Player skin, turned away by its file names alone.
        let player = crate::skin::zip::write(&[("a.wms", b"<theme/>".as_slice(), true)]);
        assert_eq!(classic(&player), Err(Problem::NotASkin));
        assert_eq!(fetched(player).0, Err(Problem::NotASkin));
        // What is no skin is not kept.
        assert_eq!(fetched(b"hello".to_vec()).0, Err(Problem::NotASkin));
        assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 2);
        std::fs::remove_dir_all(&folder).unwrap();
    }

    /// The real archive, with the app's own requests.
    #[test]
    #[ignore = "asks archive.org for a search and one skin"]
    fn the_archive_answers_as_expected() {
        let answer = ask(ARCHIVE, "legend zeld", 1, &ProxyConfig::Off).unwrap();
        assert!(answer.total > 5, "{}", answer.total);
        let folder =
            std::env::temp_dir().join(format!("spotifast-skin-live-{}", std::process::id()));
        let file = fetch(ARCHIVE, &answer.found[0].id, &folder, &ProxyConfig::Off).unwrap();
        println!(
            "{} of {}: {}",
            answer.found.len(),
            answer.total,
            file.display()
        );
        assert!(Skin::load(&file).is_ok());
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_files_name_stays_inside_the_folder() {
        assert_eq!(file_name("../../etc/pass.wsz"), "pass.wsz");
        assert_eq!(file_name(r"a\b:c.zip"), "b_c.wsz");
        assert_eq!(file_name("...wsz"), "skin.wsz");
        assert_eq!(file_name(".hidden.wsz"), "hidden.wsz");
    }

    /// Results left out of a page, as repeats or with odd ids, do not make
    /// the search ask for that page again.
    #[test]
    fn a_short_page_is_followed_by_the_next_one() {
        let mut search = SkinSearch::default();
        let ctx = egui::Context::default();
        search.asked = Some(String::new());
        let page = |search: &mut SkinSearch, more: bool, ids: std::ops::Range<usize>| {
            let (sender, answer) = mpsc::channel();
            let found = ids
                .map(|id| Found {
                    id: format!("skin{id}"),
                    title: String::new(),
                })
                .collect();
            sender.send(Ok(Answer { total: 130, found })).unwrap();
            search.searching = Some(Searching { more, answer });
            search.poll();
        };
        page(&mut search, false, 0..59);
        assert_eq!((search.next_page(), search.has_more()), (2, true));
        page(&mut search, true, 57..117);
        assert_eq!(search.found.len(), 117);
        assert_eq!((search.next_page(), search.has_more()), (3, true));
        page(&mut search, true, 117..125);
        assert!(!search.has_more(), "that was the last page");
        search.more(ProxyConfig::Off, &ctx);
        assert!(!search.searching());
    }

    #[test]
    fn a_dead_search_reports_instead_of_spinning() {
        let (_, receiver) = mpsc::channel::<Result<Answer, Problem>>();
        let mut search = SkinSearch {
            searching: Some(Searching {
                more: false,
                answer: receiver,
            }),
            ..Default::default()
        };
        assert_eq!(search.poll(), None);
        assert!(!search.searching());
        assert_eq!(search.problem, Some(Problem::Unreachable));
    }
}
