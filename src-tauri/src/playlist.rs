//! Playlists : lecture en une seule demande, numéros qui ne changent plus, nouveautés.

use std::{
    collections::{HashMap, HashSet, VecDeque},
    io::Read,
    path::PathBuf,
    sync::Mutex,
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_opener::OpenerExt;

use crate::{
    analyze, engines,
    failure::{explain, Failure},
    locales::t,
    names, notify, process,
    queue::Queue,
    rules::Rule,
    settings::{Account, Current},
    store::{Item, Kind, Member, Record, Request},
    vimeo,
};

/// Taille maximale d'une playlist sur YouTube.
const MAX: usize = 5000;
/// Vimeo ne donne pas les titres d'une vitrine : l'app les demande un par un, jusqu'à ce nombre.
const MAX_TITLES: usize = 60;
/// Laisse l'app démarrer avant de chercher les nouveautés.
const DELAY: Duration = Duration::from_secs(6);

/// N'accepte que les adresses remises en forme par l'interface (src/core/links.ts).
pub fn provider(url: &str) -> Option<&'static str> {
    let clean = |s: &str| s.len() >= 2 && s.len() < 80 && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b));
    if url.strip_prefix("https://www.youtube.com/playlist?list=").is_some_and(clean) {
        Some("youtube")
    } else if url.strip_prefix("https://vimeo.com/showcase/").is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())) {
        Some("vimeo")
    } else {
        None
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Raw {
    title: Option<String>,
    channel: Option<String>,
    uploader: Option<String>,
    thumbnails: Option<Vec<Thumbnail>>,
    entries: Option<Vec<RawEntry>>,
}
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Thumbnail {
    url: Option<String>,
}
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct RawEntry {
    id: Option<String>,
    url: Option<String>,
    title: Option<String>,
    channel: Option<String>,
    uploader: Option<String>,
    duration: Option<f64>,
    live_status: Option<String>,
    availability: Option<String>,
}

/// Une vidéo de la playlist.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub url: String,
    pub title: String,
    pub author: Option<String>,
    pub duration: Option<f64>,
    #[serde(default)]
    pub thumbnail: Option<String>,
    /// Faux : privée, supprimée ou en direct.
    #[serde(default = "yes")]
    pub available: bool,
}
fn yes() -> bool {
    true
}

struct Listing {
    title: String,
    author: Option<String>,
    thumbnail: Option<String>,
    entries: Vec<Entry>,
}

fn parse(json: &[u8], provider: &str) -> Result<Listing, Failure> {
    let raw: Raw = serde_json::from_slice(json).map_err(|_| Failure::new(t().engine_unreadable))?;
    let mut seen = HashSet::new();
    let mut entries = Vec::new();
    for (i, e) in raw.entries.unwrap_or_default().into_iter().enumerate().take(MAX) {
        let url = match provider {
            "youtube" => e.id.as_deref().map(|id| format!("https://www.youtube.com/watch?v={id}")),
            _ => e.url,
        };
        // Une vidéo présente deux fois n'est prise qu'une fois.
        let Some(url) = url.filter(|u| analyze::provider(u) == Some(provider) && seen.insert(u.clone())) else { continue };
        let title = e.title.unwrap_or_default();
        let hidden = matches!(title.as_str(), "[Private video]" | "[Deleted video]" | "[Unavailable video]")
            || matches!(e.availability.as_deref(), Some("private" | "needs_auth" | "premium_only" | "subscriber_only"))
            || matches!(e.live_status.as_deref(), Some("is_live" | "is_upcoming" | "post_live"));
        entries.push(Entry {
            url,
            title: match title.as_str() {
                "[Private video]" => t().private_title.to_owned(),
                "[Deleted video]" | "[Unavailable video]" => t().deleted_title.to_owned(),
                "" => (t().video_number)(i + 1),
                _ => title,
            },
            author: e.channel.or(e.uploader),
            duration: e.duration.filter(|d| *d > 0.0),
            thumbnail: None,
            available: !hidden,
        });
    }
    Ok(Listing {
        title: raw.title.filter(|t| !t.trim().is_empty()).unwrap_or_else(|| "Playlist".to_owned()),
        author: raw.channel.or(raw.uploader),
        thumbnail: raw.thumbnails.unwrap_or_default().into_iter().filter_map(|t| t.url).rfind(|u| u.starts_with("https://")),
        entries,
    })
}

fn command(app: &AppHandle, url: &str, tag: &str) -> Result<(std::process::Command, Option<engines::CookieCopy>), Failure> {
    let mut command = engines::ytdlp(app).map_err(Failure::new)?;
    let cookies = engines::add_account(app, &mut command, &app.state::<Current>().get(), tag).map_err(Failure::account)?;
    command.args(["--flat-playlist", "--retries", "2", "--dump-single-json", "--", url]);
    Ok((command, cookies))
}

/// Va chercher titre, auteur, durée et miniature des vidéos de Vimeo, quatre à la fois.
/// Avec un compte, une vidéo refusée au public reste proposée : le compte peut y avoir droit.
fn add_titles(app: &AppHandle, entries: &mut [Entry]) {
    let public = app.state::<Current>().get().account == Account::Off;
    let todo: Mutex<VecDeque<&mut Entry>> = Mutex::new(entries.iter_mut().take(MAX_TITLES).filter(|e| e.duration.is_none()).collect());
    thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| loop {
                let next = todo.lock().unwrap_or_else(|e| e.into_inner()).pop_front();
                let Some(entry) = next else { break };
                match vimeo::player(&entry.url) {
                    Ok(player) => {
                        entry.title = player.title;
                        entry.author = player.author;
                        entry.duration = player.duration;
                        entry.thumbnail = player.thumbnail;
                    }
                    // Accès limité ou vidéo protégée : elle échouerait plus tard.
                    Err(failure)
                        if (public && failure.code == "account")
                            || failure.message.contains("DRM")
                            || failure.message.contains("introuvable") =>
                    {
                        entry.available = false;
                    }
                    Err(_) => {}
                }
            });
        }
    });
}

/// Ce que l'app sait déjà d'une playlist.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Known {
    id: i64,
    rule: Rule,
    folder: PathBuf,
    width: usize,
    followed: bool,
    auto: bool,
    taken: usize,
    checked_at: Option<u64>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Listed {
    #[serde(flatten)]
    entry: Entry,
    number: usize,
    /// « new », « queued » (dans la liste), « here » (sur le PC), « gone » (téléchargée puis supprimée) ou « skipped » (laissée de côté).
    state: &'static str,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Playlist {
    url: String,
    provider: &'static str,
    title: String,
    author: Option<String>,
    thumbnail: Option<String>,
    entries: Vec<Listed>,
    known: Option<Known>,
}

#[tauri::command]
pub async fn read_playlist(app: AppHandle, url: String) -> Result<Playlist, Failure> {
    let turn = app.state::<analyze::Reading>().restart();
    tauri::async_runtime::spawn_blocking(move || {
        let provider = provider(&url).ok_or_else(|| Failure::new(t().playlist_unsupported))?;
        let (mut command, _cookies) = command(&app, &url, "lecture")?;
        let mut listing = parse(&analyze::run(&app, &mut command, turn)?, provider)?;
        if provider == "vimeo" {
            add_titles(&app, &mut listing.entries);
        }
        if listing.entries.is_empty() {
            return Err(Failure::new(t().playlist_private));
        }
        if !listing.entries.iter().any(|e| e.available) {
            return Err(if provider == "vimeo" {
                Failure::account(t().vimeo_list_restricted)
            } else {
                Failure::new(t().playlist_unavailable)
            });
        }
        let queue = app.state::<Queue>();
        let record = queue.store(|s| s.playlist(&url)).map_err(Failure::new)?;
        let items = record.as_ref().map_or(Ok(HashMap::new()), |r| queue.store(|s| s.items(r.id))).map_err(Failure::new)?;
        let taken = items.values().filter(|i| i.taken).count();
        // Tout avait été annulé la première fois : on repart de zéro.
        let record = record.filter(|_| taken > 0);
        let numbers = numbers(&listing.entries, &items);
        let entries = listing.entries.into_iter().zip(numbers).map(|(entry, number)| {
            let state = if record.is_none() { "new" } else { state(items.get(&entry.url)) };
            Listed { entry, number, state }
        });
        Ok(Playlist {
            url,
            provider,
            title: listing.title,
            author: listing.author,
            thumbnail: listing.thumbnail,
            entries: entries.collect(),
            known: record.map(|r| Known {
                id: r.id,
                rule: r.rule,
                folder: r.dir,
                width: r.width,
                followed: r.followed,
                auto: r.auto,
                taken,
                checked_at: r.checked_at,
            }),
        })
    })
    .await
    .map_err(|e| Failure::new(e.to_string()))?
}

fn state(item: Option<&Item>) -> &'static str {
    match item {
        None => "new",
        Some(item) if !item.taken => "skipped",
        Some(Item { path: None, .. }) => "queued",
        Some(Item { path: Some(path), .. }) if path.exists() => "here",
        Some(_) => "gone",
    }
}

/// Une vidéo garde son numéro pour toujours. La première fois, c'est sa place dans la playlist ;
/// ensuite, les nouvelles prennent la suite. Zéro : vidéo indisponible, qui n'a pas encore de numéro.
fn numbers(entries: &[Entry], items: &HashMap<String, Item>) -> Vec<usize> {
    if items.is_empty() {
        return (1..=entries.len()).collect();
    }
    let mut next = items.values().map(|i| i.number).max().unwrap_or(0);
    let number = |e: &Entry| match items.get(&e.url) {
        Some(item) => item.number,
        None if !e.available => 0,
        None => {
            next += 1;
            next
        }
    };
    entries.iter().map(number).collect()
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Demand {
    url: String,
    title: String,
    author: Option<String>,
    thumbnail: Option<String>,
    /// Dossier où créer celui de la playlist, ou dossier déjà utilisé.
    base: PathBuf,
    folder: Option<PathBuf>,
    rule: Rule,
    followed: bool,
    auto: bool,
    entries: Vec<Entry>,
    /// Adresses des vidéos cochées.
    chosen: HashSet<String>,
}

#[tauri::command]
pub async fn download_playlist(app: AppHandle, demand: Demand) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || launch(&app, demand)).await.map_err(|e| e.to_string())?
}

fn launch(app: &AppHandle, demand: Demand) -> Result<(), String> {
    let provider = provider(&demand.url).ok_or(t().playlist_unsupported)?;
    let valid = demand.rule.is_valid()
        && demand.base.is_absolute()
        && demand.folder.as_ref().is_none_or(|f| f.is_absolute())
        && demand.entries.len() <= MAX
        && demand.entries.iter().all(|e| analyze::provider(&e.url) == Some(provider));
    if !valid {
        return Err(t().invalid_request.to_owned());
    }
    let queue = app.state::<Queue>();
    let known = queue.store(|s| s.playlist(&demand.url))?;
    let items = known.as_ref().map_or(Ok(HashMap::new()), |k| queue.store(|s| s.items(k.id)))?;
    let folder = demand.folder.unwrap_or_else(|| names::free_folder(&demand.base, &names::clean(&demand.title)));
    let record = Record {
        id: known.as_ref().map_or(0, |k| k.id),
        url: demand.url,
        title: demand.title,
        author: demand.author,
        thumbnail: demand.thumbnail,
        dir: folder,
        rule: demand.rule,
        // Trois chiffres dès que la playlist approche de cent : les fichiers restent dans l'ordre partout.
        width: known.as_ref().map_or_else(|| width(demand.entries.len()), |k| k.width),
        followed: demand.followed,
        auto: demand.followed && demand.auto,
        checked_at: Some(now()),
        error: None,
        news: Vec::new(),
    };
    let numbers = numbers(&demand.entries, &items);
    let chosen = |e: &Entry| e.available && demand.chosen.contains(&e.url);
    let list: Vec<(Entry, usize, bool)> = demand.entries.into_iter().zip(numbers).map(|(e, n)| (e.clone(), n, chosen(&e))).collect();
    queue_entries(app, record, &list)
}

fn width(count: usize) -> usize {
    if count >= 90 {
        count.to_string().len().max(3)
    } else {
        2
    }
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Enregistre la playlist et met en file les vidéos choisies.
fn queue_entries(app: &AppHandle, record: Record, list: &[(Entry, usize, bool)]) -> Result<(), String> {
    let queue = app.state::<Queue>();
    let record = queue.store(|s| s.save_playlist(record))?;
    // Une vidéo encore indisponible n'est pas notée : si elle le devient, elle comptera comme nouvelle.
    let seen: Vec<(String, usize, bool)> =
        list.iter().filter(|(e, ..)| e.available).map(|(e, number, taken)| (e.url.clone(), *number, *taken)).collect();
    queue.store(|s| s.see(record.id, &seen))?;
    let chosen: Vec<&(Entry, usize, bool)> = list.iter().filter(|(_, _, taken)| *taken).collect();
    let batch = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64);
    let requests = chosen.iter().map(|(entry, number, _)| request(&record, entry, *number, batch, chosen.len())).collect();
    queue.add_all(app, requests)?;
    let _ = app.emit("playlists", ());
    Ok(())
}

fn request(record: &Record, entry: &Entry, number: usize, batch: i64, count: usize) -> Request {
    Request {
        url: entry.url.clone(),
        source: "page".into(),
        title: entry.title.clone(),
        author: entry.author.clone(),
        thumbnail: entry.thumbnail.clone(),
        upload_date: None,
        kind: record.rule.kind,
        video_format: None,
        audio_format: None,
        video_size: None,
        audio_size: None,
        duration: entry.duration,
        ext: if record.rule.kind == Kind::Audio { "m4a" } else { "mkv" }.into(),
        label: record.rule.label(),
        dir: record.dir.clone(),
        convert_video: None,
        convert_audio: None,
        clip: None,
        subtitles: None,
        embed: record.rule.embed,
        chapters: Vec::new(),
        split: Vec::new(),
        max_quality: None,
        video_bitrate: None,
        rule: Some(record.rule.clone()),
        playlist: Some(Member { id: record.id, batch, title: record.title.clone(), number, width: record.width, count, song: None }),
    }
}

/// Playlist suivie, telle que l'interface l'affiche.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Followed {
    id: i64,
    url: String,
    title: String,
    thumbnail: Option<String>,
    label: String,
    files: usize,
    news: usize,
    auto: bool,
    checked_at: Option<u64>,
    error: Option<String>,
    checking: bool,
}

/// Playlists dont les nouveautés sont en cours de recherche.
#[derive(Default)]
pub struct Checking(Mutex<HashSet<i64>>);

impl Checking {
    fn has(&self, id: i64) -> bool {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).contains(&id)
    }
    /// Faux si la recherche est déjà en cours.
    fn begin(&self, id: i64) -> bool {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).insert(id)
    }
    fn end(&self, id: i64) {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).remove(&id);
    }
}

#[tauri::command]
pub fn followed_playlists(queue: State<Queue>, checking: State<Checking>) -> Result<Vec<Followed>, String> {
    let list = queue.store(|s| s.followed())?;
    Ok(list
        .into_iter()
        .map(|(r, files)| Followed {
            checking: checking.has(r.id),
            id: r.id,
            url: r.url,
            title: r.title,
            thumbnail: r.thumbnail,
            label: r.rule.label(),
            files,
            news: r.news.len(),
            auto: r.auto,
            checked_at: r.checked_at,
            error: r.error,
        })
        .collect())
}

#[tauri::command]
pub fn follow_playlist(app: AppHandle, queue: State<Queue>, id: i64, followed: bool, auto: bool) -> Result<(), String> {
    queue.store(|s| s.follow(id, followed, followed && auto))?;
    let _ = app.emit("playlists", ());
    Ok(())
}

/// Cherche les nouveautés d'une playlist, ou de toutes celles qui sont suivies.
#[tauri::command]
pub async fn check_playlists(app: AppHandle, id: Option<i64>) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let list = app.state::<Queue>().store(|s| s.followed())?;
        check_all(&app, list.into_iter().map(|(r, _)| r).filter(|r| id.is_none_or(|id| r.id == id)).collect(), false);
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?
}

fn check_all(app: &AppHandle, list: Vec<Record>, download: bool) {
    let checking = app.state::<Checking>();
    let list: Vec<Record> = list.into_iter().filter(|r| checking.begin(r.id)).collect();
    let _ = app.emit("playlists", ());
    for (i, record) in list.into_iter().enumerate() {
        if i > 0 {
            thread::sleep(Duration::from_secs(2));
        }
        let id = record.id;
        let (title, news) = check(app, record);
        checking.end(id);
        if download && news > 0 {
            match take_news(app, id) {
                Ok(()) => notify::show(app, &title, &(t().news_started)(news)),
                Err(error) => eprintln!("nouveautés : {error}"),
            }
        }
        let _ = app.emit("playlists", ());
    }
}

/// Relit une playlist et note ce qu'elle a de nouveau.
fn check(app: &AppHandle, mut record: Record) -> (String, usize) {
    let queue = app.state::<Queue>();
    match read_quietly(app, &record.url) {
        Ok(listing) => {
            let items = queue.store(|s| s.items(record.id)).unwrap_or_default();
            let mut news: Vec<Entry> = listing.entries.into_iter().filter(|e| e.available && !items.contains_key(&e.url)).collect();
            if provider(&record.url) == Some("vimeo") {
                add_titles(app, &mut news);
            }
            news.retain(|e| e.available);
            record.news = news;
            record.title = listing.title;
            record.error = None;
            record.checked_at = Some(now());
        }
        Err(failure) => record.error = Some(failure.message),
    }
    let result = (record.title.clone(), record.news.len());
    // Le suivi a pu changer pendant la lecture : on ne touche pas à ces réglages.
    if let Err(error) = queue.store(|s| s.save_check(&record)) {
        eprintln!("playlist : {error}");
    }
    result
}

fn read_quietly(app: &AppHandle, url: &str) -> Result<Listing, Failure> {
    let provider = provider(url).ok_or_else(|| Failure::new(t().playlist_unsupported))?;
    let (mut command, _cookies) = command(app, url, "suivi")?;
    let (mut child, _job) = process::spawn(&mut command, true).map_err(|e| Failure::new((t().engine_wont_start)(&e.to_string())))?;
    let stderr = child.stderr.take();
    let errors = thread::spawn(move || {
        let mut text = String::new();
        if let Some(mut pipe) = stderr {
            let _ = pipe.read_to_string(&mut text);
        }
        text
    });
    let mut bytes = Vec::new();
    if let Some(mut pipe) = child.stdout.take() {
        let _ = pipe.read_to_end(&mut bytes);
    }
    let status = child.wait().map_err(|e| Failure::new(e.to_string()))?;
    let errors = errors.join().unwrap_or_default();
    if !status.success() {
        return Err(explain(&errors));
    }
    parse(&bytes, provider)
}

#[tauri::command]
pub async fn download_news(app: AppHandle, id: i64) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || take_news(&app, id)).await.map_err(|e| e.to_string())?
}

fn take_news(app: &AppHandle, id: i64) -> Result<(), String> {
    let queue = app.state::<Queue>();
    let mut record = queue.store(|s| s.playlist_by_id(id))?.ok_or(t().playlist_missing)?;
    let items = queue.store(|s| s.items(id))?;
    let news: Vec<Entry> = std::mem::take(&mut record.news).into_iter().filter(|e| !items.contains_key(&e.url)).collect();
    let numbers = numbers(&news, &items);
    let list: Vec<_> = news.into_iter().zip(numbers).map(|(e, n)| (e, n, true)).collect();
    queue_entries(app, record, &list)
}

#[tauri::command]
pub fn open_playlist(app: AppHandle, queue: State<Queue>, id: i64) -> Result<(), String> {
    let record = queue.store(|s| s.playlist_by_id(id))?.ok_or(t().playlist_missing)?;
    if !record.dir.is_dir() {
        return Err(t().folder_missing.to_owned());
    }
    app.opener().open_path(record.dir.to_string_lossy(), None::<&str>).map_err(|e| e.to_string())
}

/// À l'ouverture : nouveautés des playlists en mode automatique.
pub fn start(app: &AppHandle) {
    let app = app.clone();
    thread::spawn(move || {
        thread::sleep(DELAY);
        match app.state::<Queue>().store(|s| s.followed()) {
            Ok(list) => check_all(&app, list.into_iter().map(|(r, _)| r).filter(|r| r.auto).collect(), true),
            Err(error) => eprintln!("playlists : {error}"),
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(url: &str) -> Entry {
        Entry { url: url.into(), title: url.into(), author: None, duration: None, thumbnail: None, available: true }
    }

    #[test]
    fn links() {
        assert_eq!(provider("https://www.youtube.com/playlist?list=PLFgquLnL59alCl_2TQvOiD5Vgm1hCaGSI"), Some("youtube"));
        assert_eq!(provider("https://vimeo.com/showcase/2632481"), Some("vimeo"));
        for bad in ["https://www.youtube.com/playlist?list=a&b", "https://vimeo.com/showcase/", "https://vimeo.com/123", "--exec"] {
            assert_eq!(provider(bad), None, "{bad}");
        }
    }

    #[test]
    fn reads_a_youtube_playlist() {
        let json = r#"{"title":"Ma liste","channel":"Moi","thumbnails":[{"url":"https://i.ytimg.com/a"},{"url":"https://i.ytimg.com/b"}],"entries":[
            {"id":"aaaaaaaaaaa","title":"Un","channel":"C","duration":120},
            {"id":"bbbbbbbbbbb","title":"[Private video]","duration":null},
            {"id":"aaaaaaaaaaa","title":"Doublon"},
            {"id":"ccccccccccc","title":"Direct","live_status":"is_live"},
            {"id":"ddd&x","title":"Adresse étrange"}]}"#;
        let list = parse(json.as_bytes(), "youtube").ok().unwrap();
        assert_eq!((list.title.as_str(), list.thumbnail.as_deref()), ("Ma liste", Some("https://i.ytimg.com/b")));
        let got: Vec<_> = list.entries.iter().map(|e| (e.title.as_str(), e.available)).collect();
        assert_eq!(got, [("Un", true), ("Vidéo privée", false), ("Direct", false)]);
        assert_eq!(list.entries[0].url, "https://www.youtube.com/watch?v=aaaaaaaaaaa");
    }

    #[test]
    fn reads_a_vimeo_showcase_without_titles() {
        let json = r#"{"title":"Vitrine","entries":[{"id":"79761619","url":"https://vimeo.com/79761619"},{"id":"1","url":"https://exemple.fr/1"}]}"#;
        let list = parse(json.as_bytes(), "vimeo").ok().unwrap();
        assert_eq!(list.entries.len(), 1);
        assert_eq!(list.entries[0].title, "Vidéo 1");
    }

    #[test]
    fn numbers_never_change() {
        let item = |number| Item { number, taken: true, path: None };
        let items = HashMap::from([("a".to_owned(), item(1)), ("c".to_owned(), item(3))]);
        // La playlist a été réorganisée, et deux vidéos sont apparues.
        let mut list: Vec<_> = ["x", "c", "z", "a", "y"].map(entry).to_vec();
        list[2].available = false;
        assert_eq!(numbers(&list, &items), [4, 3, 0, 1, 5]);
        assert_eq!(numbers(&list, &HashMap::new()), [1, 2, 3, 4, 5]);
        assert_eq!((width(12), width(95), width(318), width(1200)), (2, 3, 3, 4));
    }

    #[test]
    fn states() {
        let dir = tempfile::tempdir().unwrap();
        let item = |taken, path: Option<PathBuf>| Item { number: 1, taken, path };
        assert_eq!(state(None), "new");
        assert_eq!(state(Some(&item(false, None))), "skipped");
        assert_eq!(state(Some(&item(true, None))), "queued");
        assert_eq!(state(Some(&item(true, Some(dir.path().into())))), "here");
        assert_eq!(state(Some(&item(true, Some(dir.path().join("absent"))))), "gone");
    }
}
