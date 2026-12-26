//! Lecture d'un lien : titre, miniature, durée et formats réellement disponibles.

use std::{
    fs,
    io::Read,
    path::PathBuf,
    process::Command,
    sync::Mutex,
    thread,
    time::{Duration, SystemTime},
};

use serde::Serialize;
use tauri::{AppHandle, Manager, State};

use crate::{
    engines,
    failure::{explain, Failure},
    locales::t,
    media::{self, AudioOption, Raw, VideoOption},
    pace::Pace,
    process::{self, JobHandle},
    queue::Queue,
    settings::{Account, Current},
    store::Song,
    subtitles::{Chapter, Track},
    vimeo,
};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Media {
    pub url: String,
    pub provider: &'static str,
    /// « page » : yt-dlp lit la page. « player » : lecteur public de Vimeo. Les formats en dépendent.
    pub source: &'static str,
    pub title: String,
    pub author: Option<String>,
    pub duration: Option<f64>,
    pub thumbnail: Option<String>,
    pub upload_date: Option<String>,
    pub videos: Vec<VideoOption>,
    pub audios: Vec<AudioOption>,
    pub subtitles: Vec<Track>,
    pub chapters: Vec<Chapter>,
    /// Titre et artiste d'une vraie chanson.
    #[serde(skip)]
    pub song: Option<Song>,
}

/// Une seule lecture à la fois : coller un autre lien arrête la précédente.
#[derive(Default)]
pub struct Reading(Mutex<Slot>);

#[derive(Default)]
struct Slot {
    turn: u64,
    job: Option<JobHandle>,
}

impl Reading {
    fn lock(&self) -> std::sync::MutexGuard<'_, Slot> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
    /// Arrête la lecture en cours et donne un nouveau numéro de tour.
    pub fn restart(&self) -> u64 {
        let mut slot = self.lock();
        if let Some(job) = slot.job.take() {
            job.kill();
        }
        slot.turn += 1;
        slot.turn
    }
    /// Libère la place. Faux si un autre lien a été collé entre-temps.
    fn finish(&self, turn: u64) -> bool {
        let mut slot = self.lock();
        let current = slot.turn == turn;
        if current {
            slot.job = None;
        }
        current
    }
}

/// N'accepte que les adresses remises en forme par l'interface (src/core/links.ts).
pub fn provider(url: &str) -> Option<&'static str> {
    let clean = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_/".contains(&b));
    if url.strip_prefix("https://www.youtube.com/watch?v=").is_some_and(clean) {
        Some("youtube")
    } else if url.strip_prefix("https://vimeo.com/").is_some_and(clean) {
        Some("vimeo")
    } else {
        None
    }
}

/// Les adresses de YouTube restent valables plusieurs heures. On garde une bonne marge.
const INFO_AGE: Duration = Duration::from_secs(60 * 60);

fn info_file(app: &AppHandle, url: &str) -> Option<PathBuf> {
    // L'adresse est déjà vérifiée : l'identifiant ne contient que des lettres, chiffres, - et _.
    let id = url.strip_prefix("https://www.youtube.com/watch?v=")?;
    Some(app.path().app_cache_dir().ok()?.join("infos").join(format!("{id}.json")))
}

/// Garde la réponse de yt-dlp pour ne pas interroger le site une seconde fois au téléchargement.
fn keep_info(app: &AppHandle, url: &str, json: &[u8]) {
    // Avec un compte, la réponse contient des cookies : on ne la garde pas.
    if app.state::<Current>().get().account != Account::Off {
        return;
    }
    let Some(file) = info_file(app, url) else { return };
    if let Some(dir) = file.parent() {
        let _ = fs::create_dir_all(dir);
    }
    let _ = fs::write(file, json);
}

/// Rend la réponse gardée si elle est récente, une seule fois.
pub fn take_info(app: &AppHandle, url: &str) -> Option<PathBuf> {
    let file = info_file(app, url)?;
    let used = file.with_extension("used.json");
    let written = fs::metadata(&file).ok()?.modified().ok()?;
    fs::rename(&file, &used).ok()?;
    is_recent(written, SystemTime::now()).then_some(used)
}

/// Vrai si une réponse récente évite d'interroger YouTube.
pub fn has_info(app: &AppHandle, url: &str) -> bool {
    let written = info_file(app, url).and_then(|file| fs::metadata(file).ok()?.modified().ok());
    written.is_some_and(|written| is_recent(written, SystemTime::now()))
}

fn is_recent(written: SystemTime, now: SystemTime) -> bool {
    now.duration_since(written).is_ok_and(|age| age < INFO_AGE)
}

/// Au démarrage et à la fermeture, plus aucune réponse gardée n'est utile.
pub fn purge_infos(app: &AppHandle) {
    if let Ok(cache) = app.path().app_cache_dir() {
        let _ = fs::remove_dir_all(cache.join("infos"));
    }
}

#[tauri::command]
pub fn cancel_reading(reading: State<Reading>) {
    reading.restart();
}

#[tauri::command]
pub async fn read_link(app: AppHandle, url: String) -> Result<Media, Failure> {
    let turn = app.state::<Reading>().restart();
    tauri::async_runtime::spawn_blocking(move || read(&app, &url, turn)).await.map_err(|e| Failure::new(e.to_string()))?
}

fn read(app: &AppHandle, url: &str, turn: u64) -> Result<Media, Failure> {
    let result = describe(app, url, "lecture", |command| run(app, command, turn));
    // Un lien collé à la main renseigne aussi la file d'attente sur l'état de YouTube.
    let pace = app.state::<Pace>();
    match &result {
        Err(failure) if failure.is_blocked() => {
            pace.refused(None);
            pace.tell(app);
        }
        // Sans réponse, on n'a rien appris sur l'état de YouTube.
        Err(failure) if matches!(failure.code, "cancelled" | "offline") => {}
        _ if provider(url) == Some("youtube") => {
            pace.note();
            if pace.answered(None) {
                pace.tell(app);
                app.state::<Queue>().pump(app);
            }
        }
        _ => {}
    }
    result
}

/// Lit une vidéo. `run` lance yt-dlp et rend ce qu'il écrit : la lecture d'un lien et la file d'attente
/// ne l'arrêtent pas de la même façon.
pub fn describe(
    app: &AppHandle,
    url: &str,
    tag: &str,
    run: impl FnOnce(&mut Command) -> Result<Vec<u8>, Failure>,
) -> Result<Media, Failure> {
    let provider = provider(url).ok_or_else(|| Failure::new(t().link_unsupported))?;
    let (source, player) = match provider {
        "vimeo" => match vimeo::player(url) {
            Ok(player) => ("player", Some(player)),
            // L'accès public est refusé : on passe par le compte, s'il est activé.
            Err(_) if app.state::<Current>().get().account != Account::Off => ("page", None),
            Err(failure) => return Err(failure),
        },
        _ => ("page", None),
    };
    let target = player.as_ref().map_or(url, |p| p.stream.as_str());
    let mut command = engines::ytdlp(app).map_err(Failure::new)?;
    let _cookies = if source == "page" {
        engines::add_account(app, &mut command, &app.state::<Current>().get(), tag).map_err(Failure::account)?
    } else {
        None
    };
    command.args(["--retries", "2", "--dump-single-json", "--", target]);
    let json = run(&mut command)?;
    let mut raw: Raw = serde_json::from_slice(&json).map_err(|_| Failure::new(t().engine_unreadable))?;
    match raw.live_status.as_deref() {
        Some("is_live" | "post_live") => return Err(Failure::new(t().live_now)),
        Some("is_upcoming") => return Err(Failure::new(t().not_aired)),
        _ => {}
    }
    if let Some(player) = player {
        raw.title = Some(player.title);
        raw.uploader = player.author;
        raw.channel = None;
        raw.duration = player.duration.or(raw.duration);
        raw.thumbnail = player.thumbnail;
        raw.chapters = Some(player.chapters);
    }
    let (videos, audios) = (media::videos(&raw), media::audios(&raw));
    let (subtitles, chapters) = (media::subtitles(&raw), media::chapters(&raw));
    if videos.is_empty() && audios.is_empty() {
        return Err(Failure::new(t().no_format));
    }
    if source == "page" {
        keep_info(app, url, &json);
    }
    Ok(Media {
        url: url.to_owned(),
        provider,
        source,
        title: raw.title.or(raw.id).unwrap_or_else(|| t().untitled.to_owned()),
        author: raw.channel.or(raw.uploader),
        duration: raw.duration,
        thumbnail: raw.thumbnail.filter(|t| t.starts_with("https://")),
        upload_date: raw.upload_date,
        videos,
        audios,
        subtitles,
        chapters,
        song: raw.track.map(|title| Song { title, artist: raw.artist }),
    })
}

/// Lance yt-dlp à la place réservée aux liens collés : le suivant arrêtera celui-ci.
pub fn run(app: &AppHandle, command: &mut Command, turn: u64) -> Result<Vec<u8>, Failure> {
    let reading = app.state::<Reading>();
    let mut child = {
        let mut slot = reading.lock();
        if slot.turn != turn {
            return Err(Failure::cancelled());
        }
        let (child, job) = process::spawn(command, false).map_err(|e| Failure::new((t().engine_wont_start)(&e.to_string())))?;
        slot.job = Some(job);
        child
    };
    let mut errors = child.stderr.take();
    let errors = thread::spawn(move || {
        let mut bytes = Vec::new();
        if let Some(pipe) = errors.as_mut() {
            let _ = pipe.read_to_end(&mut bytes);
        }
        String::from_utf8_lossy(&bytes).into_owned()
    });
    let mut bytes = Vec::new();
    if let Some(mut pipe) = child.stdout.take() {
        let _ = pipe.read_to_end(&mut bytes);
    }
    let status = child.wait().map_err(|e| Failure::new(e.to_string()))?;
    let errors = errors.join().unwrap_or_default();
    if !reading.finish(turn) {
        return Err(Failure::cancelled());
    }
    if !status.success() {
        return Err(explain(&errors));
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_answers_are_not_reused() {
        let now = SystemTime::now();
        assert!(is_recent(now - Duration::from_secs(60), now));
        assert!(!is_recent(now - Duration::from_secs(2 * 60 * 60), now));
        assert!(!is_recent(now + Duration::from_secs(60), now));
    }

    #[test]
    fn only_clean_links_are_accepted() {
        assert_eq!(provider("https://www.youtube.com/watch?v=jNQXAC9IVRw"), Some("youtube"));
        assert_eq!(provider("https://vimeo.com/123/ab12"), Some("vimeo"));
        for bad in ["--exec=calc", "https://www.youtube.com/watch?v=a&b=c", "https://vimeo.com/", "https://exemple.fr/", "file:///c:/x"] {
            assert_eq!(provider(bad), None, "{bad}");
        }
    }
}
