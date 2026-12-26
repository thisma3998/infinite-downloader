//! File d'attente et historique, dans une base SQLite du dossier de données de l'app.

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};

use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};

use crate::{
    playlist::Entry,
    rules::Rule,
    subtitles::{Chapter, Clip, Track},
};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Waiting,
    Running,
    Paused,
    Done,
    Error,
}

impl Status {
    fn name(self) -> &'static str {
        match self {
            Self::Waiting => "waiting",
            Self::Running => "running",
            Self::Paused => "paused",
            Self::Done => "done",
            Self::Error => "error",
        }
    }
    /// Un téléchargement interrompu par la fermeture de l'app repart tout seul.
    fn after_restart(name: &str) -> Self {
        match name {
            "paused" => Self::Paused,
            "done" => Self::Done,
            "error" => Self::Error,
            _ => Self::Waiting,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// Vidéo et audio.
    Both,
    Audio,
    /// Vidéo sans le son.
    Video,
}

/// Où en est un téléchargement en cours. Ne vit qu'en mémoire.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    #[default]
    Preparing,
    Downloading,
    /// Téléchargé, attend la fin d'une autre conversion.
    Queued,
    Converting,
    Finishing,
}

/// Ce que l'interface demande de télécharger.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Request {
    pub url: String,
    pub source: String,
    pub title: String,
    pub author: Option<String>,
    pub thumbnail: Option<String>,
    pub upload_date: Option<String>,
    pub kind: Kind,
    pub video_format: Option<String>,
    pub audio_format: Option<String>,
    pub video_size: Option<u64>,
    pub audio_size: Option<u64>,
    #[serde(default)]
    pub duration: Option<f64>,
    pub ext: String,
    /// « MKV, 1080p, AV1 et Opus »
    pub label: String,
    pub dir: PathBuf,
    // Ajoutés en 0.3.0 : absents des téléchargements plus anciens.
    /// Codec vidéo d'arrivée. Absent : codec d'origine, sans conversion.
    #[serde(default)]
    pub convert_video: Option<String>,
    #[serde(default)]
    pub convert_audio: Option<String>,
    #[serde(default)]
    pub clip: Option<Clip>,
    #[serde(default)]
    pub subtitles: Option<Track>,
    /// Miniature et infos rangées dans le fichier.
    #[serde(default)]
    pub embed: bool,
    // Ajoutés en 1.1.0.
    /// Tous les chapitres de la vidéo, gardés comme repères dans le fichier.
    #[serde(default)]
    pub chapters: Vec<Chapter>,
    /// Numéros des chapitres à enregistrer chacun dans son fichier. Vide : pas de découpage.
    #[serde(default)]
    pub split: Vec<usize>,
    /// Fichier du PC : qualité maximale et débit de l'image, en bits par seconde.
    #[serde(default)]
    pub max_quality: Option<u32>,
    #[serde(default)]
    pub video_bitrate: Option<u64>,
    // Ajoutés en 1.2.0.
    /// Vidéo d'une playlist : le format est choisi d'après cette règle au moment de télécharger.
    #[serde(default)]
    pub rule: Option<Rule>,
    #[serde(default)]
    pub playlist: Option<Member>,
}

/// Place d'une vidéo dans sa playlist.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Member {
    pub id: i64,
    /// Vidéos mises en file ensemble : l'interface les montre sur une seule ligne.
    pub batch: i64,
    pub title: String,
    pub number: usize,
    /// Nombre de chiffres du numéro.
    pub width: usize,
    /// Vidéos du lot.
    pub count: usize,
    #[serde(default)]
    pub song: Option<Song>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Song {
    pub title: String,
    pub artist: Option<String>,
}

/// Playlist déjà téléchargée, suivie ou non.
#[derive(Debug, Clone, PartialEq)]
pub struct Record {
    /// Zéro : pas encore enregistrée.
    pub id: i64,
    pub url: String,
    pub title: String,
    pub author: Option<String>,
    pub thumbnail: Option<String>,
    pub dir: PathBuf,
    pub rule: Rule,
    pub width: usize,
    pub followed: bool,
    pub auto: bool,
    /// En secondes depuis 1970.
    pub checked_at: Option<u64>,
    pub error: Option<String>,
    pub news: Vec<Entry>,
}

/// Vidéo déjà vue dans une playlist.
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub number: usize,
    /// Faux : l'utilisateur l'a laissée de côté.
    pub taken: bool,
    pub path: Option<PathBuf>,
}

/// Valeur de `source` pour un fichier du PC. `url` contient alors son emplacement.
pub const LOCAL: &str = "local";

impl Request {
    pub fn is_local(&self) -> bool {
        self.source == LOCAL
    }
    /// Vrai tant que le format d'une vidéo de playlist n'est pas choisi.
    pub fn is_open(&self) -> bool {
        self.rule.is_some() && self.video_format.is_none() && self.audio_format.is_none()
    }
    pub fn converts(&self) -> bool {
        self.convert_video.is_some() || self.convert_audio.is_some()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Job {
    pub id: i64,
    #[serde(flatten)]
    pub request: Request,
    pub status: Status,
    /// Avancement du téléchargement, puis de la conversion.
    pub percent: f32,
    pub converted: f32,
    pub error: Option<String>,
    pub needs_account: bool,
    pub path: Option<PathBuf>,
    pub size: Option<u64>,
    /// Précision sur un téléchargement réussi : « sans sous-titres »…
    pub note: Option<String>,
    // Ces trois valeurs ne vivent que pendant le téléchargement.
    pub speed: Option<f64>,
    pub left: Option<u64>,
    pub phase: Phase,
}

pub struct Store(Connection);

impl Store {
    pub fn open(file: &Path) -> rusqlite::Result<Self> {
        Self::prepare(Connection::open(file)?)
    }

    fn prepare(db: Connection) -> rusqlite::Result<Self> {
        db.pragma_update(None, "journal_mode", "WAL")?;
        db.pragma_update(None, "synchronous", "NORMAL")?;
        // Chaque évolution future de la table ajoute un palier ici.
        let version: i64 = db.pragma_query_value(None, "user_version", |r| r.get(0))?;
        if version < 1 {
            db.execute_batch(
                "BEGIN;
                 CREATE TABLE downloads (
                     id INTEGER PRIMARY KEY AUTOINCREMENT,
                     request TEXT NOT NULL,
                     status TEXT NOT NULL,
                     percent REAL NOT NULL DEFAULT 0,
                     error TEXT,
                     needs_account INTEGER NOT NULL DEFAULT 0,
                     path TEXT,
                     size INTEGER,
                     created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
                     finished_at TEXT
                 );
                 PRAGMA user_version = 1;
                 COMMIT;",
            )?;
        }
        if version < 2 {
            db.execute_batch(
                "BEGIN;
                 ALTER TABLE downloads ADD COLUMN converted REAL NOT NULL DEFAULT 0;
                 ALTER TABLE downloads ADD COLUMN note TEXT;
                 PRAGMA user_version = 2;
                 COMMIT;",
            )?;
        }
        if version < 3 {
            db.execute_batch(
                "BEGIN;
                 CREATE TABLE playlists (
                     id INTEGER PRIMARY KEY AUTOINCREMENT,
                     url TEXT NOT NULL UNIQUE,
                     title TEXT NOT NULL,
                     author TEXT,
                     thumbnail TEXT,
                     dir TEXT NOT NULL,
                     rule TEXT NOT NULL,
                     width INTEGER NOT NULL,
                     followed INTEGER NOT NULL,
                     auto INTEGER NOT NULL,
                     checked_at INTEGER,
                     error TEXT,
                     news TEXT NOT NULL DEFAULT '[]'
                 );
                 CREATE TABLE playlist_items (
                     playlist INTEGER NOT NULL REFERENCES playlists(id) ON DELETE CASCADE,
                     video TEXT NOT NULL,
                     number INTEGER NOT NULL,
                     taken INTEGER NOT NULL,
                     path TEXT,
                     PRIMARY KEY (playlist, video)
                 ) WITHOUT ROWID;
                 PRAGMA user_version = 3;
                 COMMIT;",
            )?;
        }
        Ok(Self(db))
    }

    pub fn all(&self) -> rusqlite::Result<Vec<Job>> {
        let mut query = self
            .0
            .prepare("SELECT id, request, status, percent, error, needs_account, path, size, converted, note FROM downloads ORDER BY id")?;
        let rows = query.query_map([], read)?;
        // Une ligne illisible est ignorée, elle ne bloque pas le reste de la liste.
        Ok(rows.filter_map(Result::ok).collect())
    }

    pub fn add(&self, request: Request) -> rusqlite::Result<Job> {
        self.0.execute("INSERT INTO downloads (request, status) VALUES (?1, 'waiting')", params![json(&request)?])?;
        Ok(Job {
            id: self.0.last_insert_rowid(),
            request,
            status: Status::Waiting,
            percent: 0.0,
            converted: 0.0,
            error: None,
            needs_account: false,
            path: None,
            size: None,
            note: None,
            speed: None,
            left: None,
            phase: Phase::default(),
        })
    }

    /// Plusieurs écritures d'un coup : tout est enregistré, ou rien.
    pub fn together<T>(&self, run: impl FnOnce(&Self) -> rusqlite::Result<T>) -> rusqlite::Result<T> {
        let whole = self.0.unchecked_transaction()?;
        let result = run(self)?;
        whole.commit()?;
        Ok(result)
    }

    pub fn add_all(&self, requests: Vec<Request>) -> rusqlite::Result<Vec<Job>> {
        self.together(|store| requests.into_iter().map(|r| store.add(r)).collect())
    }

    /// Le format d'une vidéo de playlist vient d'être choisi.
    pub fn save_request(&self, id: i64, request: &Request) -> rusqlite::Result<()> {
        self.0.execute("UPDATE downloads SET request = ?2 WHERE id = ?1", params![id, json(request)?])?;
        Ok(())
    }

    pub fn playlist(&self, url: &str) -> rusqlite::Result<Option<Record>> {
        self.0.query_row(&format!("SELECT {PLAYLIST} FROM playlists WHERE url = ?1"), [url], read_playlist).optional()
    }

    pub fn playlist_by_id(&self, id: i64) -> rusqlite::Result<Option<Record>> {
        self.0.query_row(&format!("SELECT {PLAYLIST} FROM playlists WHERE id = ?1"), [id], read_playlist).optional()
    }

    /// Playlists suivies, avec leur nombre de fichiers.
    pub fn followed(&self) -> rusqlite::Result<Vec<(Record, usize)>> {
        let count = "(SELECT COUNT(*) FROM playlist_items WHERE playlist = playlists.id AND taken = 1 AND path IS NOT NULL)";
        let mut query =
            self.0.prepare(&format!("SELECT {PLAYLIST}, {count} FROM playlists WHERE followed = 1 ORDER BY title COLLATE NOCASE"))?;
        let rows = query.query_map([], |row| Ok((read_playlist(row)?, row.get::<_, i64>(13)? as usize)))?;
        Ok(rows.filter_map(Result::ok).collect())
    }

    /// Crée ou met à jour une playlist, et rend son numéro.
    pub fn save_playlist(&self, mut record: Record) -> rusqlite::Result<Record> {
        self.0.execute(
            "INSERT INTO playlists (url, title, author, thumbnail, dir, rule, width, followed, auto, checked_at, error, news)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
             ON CONFLICT(url) DO UPDATE SET title = ?2, author = ?3, thumbnail = ?4, dir = ?5, rule = ?6, width = ?7, followed = ?8, auto = ?9,
                 checked_at = ?10, error = ?11, news = ?12",
            params![
                record.url,
                record.title,
                record.author,
                record.thumbnail,
                record.dir.to_string_lossy(),
                json(&record.rule)?,
                record.width as i64,
                record.followed,
                record.auto,
                record.checked_at.map(|t| t as i64),
                record.error,
                json(&record.news)?,
            ],
        )?;
        record.id = self.0.query_row("SELECT id FROM playlists WHERE url = ?1", [&record.url], |r| r.get(0))?;
        Ok(record)
    }

    /// Résultat d'une recherche de nouveautés, sans toucher aux réglages.
    pub fn save_check(&self, record: &Record) -> rusqlite::Result<()> {
        self.0.execute(
            "UPDATE playlists SET title = ?2, checked_at = ?3, error = ?4, news = ?5 WHERE id = ?1",
            params![record.id, record.title, record.checked_at.map(|t| t as i64), record.error, json(&record.news)?],
        )?;
        Ok(())
    }

    pub fn follow(&self, id: i64, followed: bool, auto: bool) -> rusqlite::Result<()> {
        self.0.execute("UPDATE playlists SET followed = ?2, auto = ?3 WHERE id = ?1", params![id, followed, auto])?;
        Ok(())
    }

    pub fn items(&self, playlist: i64) -> rusqlite::Result<HashMap<String, Item>> {
        let mut query = self.0.prepare("SELECT video, number, taken, path FROM playlist_items WHERE playlist = ?1")?;
        let rows = query.query_map([playlist], |row| {
            let path = row.get::<_, Option<String>>(3)?.map(PathBuf::from);
            Ok((row.get(0)?, Item { number: row.get::<_, i64>(1)? as usize, taken: row.get(2)?, path }))
        })?;
        rows.collect()
    }

    /// Note les vidéos vues : adresse, numéro, et si elles sont téléchargées. Une vidéo déjà prise le reste.
    pub fn see(&self, playlist: i64, videos: &[(String, usize, bool)]) -> rusqlite::Result<()> {
        let whole = self.0.unchecked_transaction()?;
        {
            let mut insert = self.0.prepare(
                "INSERT INTO playlist_items (playlist, video, number, taken) VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT DO UPDATE SET taken = MAX(taken, ?4)",
            )?;
            for (video, number, taken) in videos {
                insert.execute(params![playlist, video, *number as i64, taken])?;
            }
        }
        whole.commit()
    }

    /// Où en est une vidéo : son fichier, ou plus rien si son téléchargement est annulé.
    pub fn settle(&self, playlist: i64, video: &str, path: Option<&Path>) -> rusqlite::Result<()> {
        self.0.execute(
            "UPDATE playlist_items SET taken = ?3, path = ?4 WHERE playlist = ?1 AND video = ?2",
            params![playlist, video, path.is_some(), path.map(|p| p.to_string_lossy())],
        )?;
        Ok(())
    }

    pub fn save(&self, job: &Job) -> rusqlite::Result<()> {
        self.0.execute(
            "UPDATE downloads SET status = ?2, percent = ?3, error = ?4, needs_account = ?5, path = ?6, size = ?7, converted = ?8, note = ?9,
                 finished_at = CASE WHEN ?2 = 'done' THEN CURRENT_TIMESTAMP END
             WHERE id = ?1",
            params![
                job.id,
                job.status.name(),
                f64::from(job.percent),
                job.error,
                job.needs_account,
                job.path.as_ref().map(|p| p.to_string_lossy()),
                job.size.map(|s| s as i64),
                f64::from(job.converted),
                job.note,
            ],
        )?;
        Ok(())
    }

    pub fn remove(&self, id: i64) -> rusqlite::Result<()> {
        self.0.execute("DELETE FROM downloads WHERE id = ?1", [id])?;
        Ok(())
    }
}

const PLAYLIST: &str = "id, url, title, author, thumbnail, dir, rule, width, followed, auto, checked_at, error, news";

fn read_playlist(row: &Row) -> rusqlite::Result<Record> {
    Ok(Record {
        id: row.get(0)?,
        url: row.get(1)?,
        title: row.get(2)?,
        author: row.get(3)?,
        thumbnail: row.get(4)?,
        dir: row.get::<_, String>(5)?.into(),
        rule: from_json(&row.get::<_, String>(6)?)?,
        width: row.get::<_, i64>(7)? as usize,
        followed: row.get(8)?,
        auto: row.get(9)?,
        checked_at: row.get::<_, Option<i64>>(10)?.map(|t| t as u64),
        error: row.get(11)?,
        news: from_json(&row.get::<_, String>(12)?)?,
    })
}

fn from_json<T: serde::de::DeserializeOwned>(text: &str) -> rusqlite::Result<T> {
    serde_json::from_str(text).map_err(|e| rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Text, e.into()))
}

fn json(value: &impl Serialize) -> rusqlite::Result<String> {
    serde_json::to_string(value).map_err(|e| rusqlite::Error::ToSqlConversionFailure(e.into()))
}

fn read(row: &Row) -> rusqlite::Result<Job> {
    let request: String = row.get(1)?;
    let request =
        serde_json::from_str(&request).map_err(|e| rusqlite::Error::FromSqlConversionFailure(1, rusqlite::types::Type::Text, e.into()))?;
    Ok(Job {
        id: row.get(0)?,
        request,
        status: Status::after_restart(&row.get::<_, String>(2)?),
        percent: row.get::<_, f64>(3)? as f32,
        converted: row.get::<_, f64>(8)? as f32,
        note: row.get(9)?,
        error: row.get(4)?,
        needs_account: row.get(5)?,
        path: row.get::<_, Option<String>>(6)?.map(PathBuf::from),
        size: row.get::<_, Option<i64>>(7)?.map(|s| s as u64),
        speed: None,
        left: None,
        phase: Phase::default(),
    })
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn request() -> Request {
        Request {
            url: "https://www.youtube.com/watch?v=jNQXAC9IVRw".into(),
            source: "page".into(),
            title: "Titre".into(),
            author: None,
            thumbnail: None,
            upload_date: None,
            kind: Kind::Both,
            video_format: Some("395".into()),
            audio_format: Some("251".into()),
            video_size: Some(900),
            audio_size: Some(100),
            duration: Some(19.0),
            ext: "mkv".into(),
            label: "MKV, 240p".into(),
            dir: "C:\\Vidéos".into(),
            convert_video: None,
            convert_audio: None,
            clip: None,
            subtitles: None,
            embed: false,
            chapters: Vec::new(),
            split: Vec::new(),
            max_quality: None,
            video_bitrate: None,
            rule: None,
            playlist: None,
        }
    }

    #[test]
    fn jobs_survive_a_restart() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("test.db");
        let store = Store::open(&file).unwrap();
        let mut running = store.add(request()).unwrap();
        running.status = Status::Running;
        running.percent = 42.0;
        store.save(&running).unwrap();
        let mut done = store.add(request()).unwrap();
        done.status = Status::Done;
        done.path = Some("C:\\Vidéos\\Titre.mkv".into());
        done.size = Some(1000);
        done.converted = 100.0;
        done.note = Some("sans sous-titres".into());
        store.save(&done).unwrap();
        let removed = store.add(request()).unwrap();
        store.remove(removed.id).unwrap();
        drop(store);

        let jobs = Store::open(&file).unwrap().all().unwrap();
        assert_eq!(jobs.len(), 2);
        assert_eq!((jobs[0].status, jobs[0].percent), (Status::Waiting, 42.0));
        assert_eq!(jobs[1], done);
    }

    fn record() -> Record {
        Record {
            id: 0,
            url: "https://www.youtube.com/playlist?list=PL1".into(),
            title: "Route".into(),
            author: None,
            thumbnail: None,
            dir: "C:\\Musique\\Route".into(),
            rule: Rule {
                kind: Kind::Audio,
                max_quality: None,
                video_codec: None,
                audio_codec: Some("MP3".into()),
                embed: true,
                number: true,
            },
            width: 3,
            followed: true,
            auto: false,
            checked_at: Some(5),
            error: None,
            news: Vec::new(),
        }
    }

    #[test]
    fn playlists_are_remembered() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(&dir.path().join("test.db")).unwrap();
        let saved = store.save_playlist(record()).unwrap();
        assert_eq!(store.playlist(&saved.url).unwrap().unwrap(), saved);
        // Une seconde fois : même numéro, réglages mis à jour.
        let again = store.save_playlist(Record { title: "Route 2".into(), ..record() }).unwrap();
        assert_eq!((again.id, store.playlist_by_id(saved.id).unwrap().unwrap().title), (saved.id, "Route 2".into()));

        store.see(saved.id, &[("a".into(), 1, true), ("b".into(), 2, false)]).unwrap();
        store.settle(saved.id, "a", Some(Path::new("C:\\a.mp3"))).unwrap();
        // Revoir la playlist ne fait pas oublier ce qui est pris, ni changer les numéros.
        store.see(saved.id, &[("a".into(), 9, false), ("c".into(), 3, true)]).unwrap();
        let items = store.items(saved.id).unwrap();
        assert_eq!(items["a"], Item { number: 1, taken: true, path: Some("C:\\a.mp3".into()) });
        assert_eq!((items["b"].taken, items["c"].number), (false, 3));
        assert_eq!(store.followed().unwrap()[0].1, 1);
        store.settle(saved.id, "c", None).unwrap();
        assert!(!store.items(saved.id).unwrap()["c"].taken);
        store.follow(saved.id, false, false).unwrap();
        assert!(store.followed().unwrap().is_empty());
    }

    #[test]
    fn a_batch_is_added_at_once() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(&dir.path().join("test.db")).unwrap();
        let jobs = store.add_all(vec![request(); 3]).unwrap();
        assert_eq!(jobs.iter().map(|j| j.id).collect::<Vec<_>>(), [1, 2, 3]);
        store.save_request(2, &Request { title: "Choisi".into(), ..request() }).unwrap();
        assert_eq!(store.all().unwrap()[1].request.title, "Choisi");
    }

    #[test]
    fn history_from_0_2_0_is_kept() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("test.db");
        let old = Connection::open(&file).unwrap();
        old.execute_batch(
            r#"CREATE TABLE downloads (id INTEGER PRIMARY KEY AUTOINCREMENT, request TEXT NOT NULL, status TEXT NOT NULL, percent REAL NOT NULL DEFAULT 0,
                 error TEXT, needs_account INTEGER NOT NULL DEFAULT 0, path TEXT, size INTEGER, created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP, finished_at TEXT);
               PRAGMA user_version = 1;
               INSERT INTO downloads (request, status, percent) VALUES ('{"url":"https://vimeo.com/123456","source":"player","title":"Ancien","author":null,"thumbnail":null,"uploadDate":null,"kind":"both","videoFormat":"1","audioFormat":"2","videoSize":null,"audioSize":null,"ext":"mp4","label":"MP4","dir":"C:\\\\V"}', 'done', 100);"#,
        )
        .unwrap();
        drop(old);
        let jobs = Store::open(&file).unwrap().all().unwrap();
        assert_eq!((jobs.len(), jobs[0].request.title.as_str(), jobs[0].status), (1, "Ancien", Status::Done));
        assert!(!jobs[0].request.converts() && jobs[0].note.is_none());
    }
}
