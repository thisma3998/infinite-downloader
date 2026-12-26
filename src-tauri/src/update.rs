//! Mise à jour de yt-dlp, sans attendre une nouvelle version de l'app.
//!
//! YouTube change souvent : yt-dlp publie une correction en quelques jours. La nouvelle version vient
//! du dépôt officiel, son empreinte est vérifiée, puis elle est essayée avant de remplacer l'ancienne.
//! Elle est rangée dans le dossier de données de l'app ; celle de l'installateur reste en secours.

use std::{
    fmt, fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    process::Command,
    sync::Mutex,
    thread,
    time::{Duration, SystemTime},
};

use serde::Serialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use tauri::{AppHandle, Manager};

use crate::{engines, http, locales::t, process::hidden, settings::Current};

const LATEST: &str = "https://api.github.com/repos/yt-dlp/yt-dlp/releases/latest";
const ASSET: &str = "yt-dlp_win.zip";
const MAX_SIZE: u64 = 120_000_000;
const EVERY: Duration = Duration::from_secs(24 * 60 * 60);
/// Laisse l'app démarrer et la file reprendre avant de chercher.
const DELAY: Duration = Duration::from_secs(15);

/// Une seule mise à jour à la fois, automatique ou demandée.
static BUSY: Mutex<()> = Mutex::new(());

/// Version de yt-dlp : une date, avec parfois un numéro de plus. « 2026.12.12 », « 2026.12.12.1 ».
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version([u32; 4]);

impl Version {
    pub fn parse(text: &str) -> Option<Self> {
        let parts: Vec<u32> =
            text.split('.').map(|p| p.bytes().all(|b| b.is_ascii_digit()).then(|| p.parse().ok()).flatten()).collect::<Option<_>>()?;
        match parts[..] {
            [y, m, d] if y > 2000 => Some(Self([y, m, d, 0])),
            [y, m, d, n] if y > 2000 => Some(Self([y, m, d, n])),
            _ => None,
        }
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let [y, m, d, n] = self.0;
        write!(f, "{y:04}.{m:02}.{d:02}")?;
        if n > 0 {
            write!(f, ".{n}")?;
        }
        Ok(())
    }
}

fn root(app: &AppHandle) -> Option<PathBuf> {
    Some(app.path().app_local_data_dir().ok()?.join("engines"))
}

fn folder(version: Version) -> String {
    format!("yt-dlp-{version}")
}

/// Mise à jour la plus récente déjà en place.
pub fn installed(app: &AppHandle) -> Option<(Version, PathBuf)> {
    newest(&root(app)?)
}

fn newest(root: &Path) -> Option<(Version, PathBuf)> {
    fs::read_dir(root)
        .ok()?
        .flatten()
        .filter_map(|entry| {
            let version = Version::parse(entry.file_name().to_str()?.strip_prefix("yt-dlp-")?)?;
            let path = entry.path();
            path.join("yt-dlp.exe").is_file().then_some((version, path))
        })
        .max_by_key(|(version, _)| *version)
}

/// Dernière version publiée et empreinte attendue.
fn read_release(json: &Value) -> Option<(Version, String)> {
    let version = Version::parse(json["tag_name"].as_str()?)?;
    let asset = json["assets"].as_array()?.iter().find(|a| a["name"] == ASSET)?;
    let hash = asset["digest"].as_str()?.strip_prefix("sha256:")?.to_lowercase();
    (hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit())).then_some((version, hash))
}

#[derive(Serialize)]
pub struct Outcome {
    version: String,
    updated: bool,
}

fn update(app: &AppHandle) -> Result<Outcome, String> {
    let _busy = BUSY.lock().unwrap_or_else(|e| e.into_inner());
    let offline = t().update_offline;
    let text = http::agent().get(LATEST).call().map_err(|_| offline)?.body_mut().read_to_string().map_err(|_| offline)?;
    let release = serde_json::from_str(&text).ok().and_then(|json| read_release(&json));
    let (version, hash) = release.ok_or(t().update_unexpected)?;
    let root = root(app).ok_or(t().app_folder_missing)?;
    let checked = fs::create_dir_all(&root).and_then(|()| fs::write(root.join("last-check"), ""));
    checked.map_err(|e| (t().write_failed)(&e.to_string()))?;
    if engines::ytdlp_version(app)? >= Some(version) {
        return Ok(Outcome { version: version.to_string(), updated: false });
    }
    let temp = root.join("nouveau");
    let result = install(&root, &temp, version, &hash);
    let _ = fs::remove_dir_all(&temp);
    result?;
    Ok(Outcome { version: version.to_string(), updated: true })
}

fn install(root: &Path, temp: &Path, version: Version, hash: &str) -> Result<(), String> {
    let failed = |e: std::io::Error| (t().engine_not_installed)(&e.to_string());
    let _ = fs::remove_dir_all(temp);
    let content = temp.join("contenu");
    fs::create_dir_all(&content).map_err(failed)?;
    let zip = temp.join("moteur.zip");
    // L'adresse est construite ici, jamais lue dans la réponse.
    let url = format!("https://github.com/yt-dlp/yt-dlp/releases/download/{version}/{ASSET}");
    if download(&url, &zip)? != hash {
        return Err(t().engine_damaged.to_owned());
    }
    let system = std::env::var_os("SystemRoot").map_or_else(|| PathBuf::from("C:\\Windows"), PathBuf::from);
    let unzipped = hidden(Command::new(system.join("System32").join("tar.exe")).arg("-xf").arg(&zip).arg("-C").arg(&content)).status();
    if !unzipped.map_err(failed)?.success() {
        return Err(t().engine_unopened.to_owned());
    }
    if engines::try_ytdlp(&content.join("yt-dlp.exe")).and_then(|v| Version::parse(&v)) != Some(version) {
        return Err(t().engine_rejected.to_owned());
    }
    // Le dossier ne prend son nom définitif qu'une fois tout vérifié.
    fs::rename(content, root.join(folder(version))).map_err(failed)
}

/// Télécharge vers un fichier et rend son empreinte SHA-256.
fn download(url: &str, file: &Path) -> Result<String, String> {
    let cut = t().engine_cut;
    let mut response = http::patient_agent().get(url).call().map_err(|_| cut)?;
    let mut body = response.body_mut().with_config().limit(MAX_SIZE).reader();
    let mut out = fs::File::create(file).map_err(|e| (t().write_failed)(&e.to_string()))?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0; 64 * 1024];
    loop {
        let read = body.read(&mut buffer).map_err(|_| cut)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
        out.write_all(&buffer[..read]).map_err(|e| (t().write_failed)(&e.to_string()))?;
    }
    Ok(hasher.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// Au démarrage : retire les versions dépassées, puis cherche la suivante une fois par jour.
pub fn start(app: &AppHandle) {
    let app = app.clone();
    thread::spawn(move || {
        clean(&app);
        thread::sleep(DELAY);
        let due = root(&app).is_some_and(|root| is_due(&root.join("last-check"), SystemTime::now()));
        if due && app.state::<Current>().get().auto_update {
            match update(&app) {
                Ok(done) => eprintln!("yt-dlp {} (nouvelle version : {})", done.version, done.updated),
                Err(error) => eprintln!("mise à jour du moteur : {error}"),
            }
        }
    });
}

fn is_due(file: &Path, now: SystemTime) -> bool {
    let last = fs::metadata(file).and_then(|m| m.modified());
    // Horloge reculée : `duration_since` échoue, on vérifie de nouveau.
    last.map_or(true, |last| now.duration_since(last).map_or(true, |age| age >= EVERY))
}

fn clean(app: &AppHandle) {
    let Some(root) = root(app) else { return };
    let Ok(current) = engines::ytdlp_exe(app) else { return };
    for entry in fs::read_dir(&root).into_iter().flatten().flatten() {
        if entry.path().is_dir() && !current.starts_with(entry.path()) {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
}

#[tauri::command]
pub async fn update_engine(app: AppHandle) -> Result<Outcome, String> {
    tauri::async_runtime::spawn_blocking(move || update(&app)).await.map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn v(text: &str) -> Version {
        Version::parse(text).unwrap()
    }

    #[test]
    fn versions_are_ordered() {
        assert!(v("2027.01.02") > v("2026.12.12"));
        assert!(v("2026.12.12.1") > v("2026.12.12"));
        assert_eq!(v("2026.01.02").to_string(), "2026.01.02");
        assert_eq!(v("2026.12.12.1").to_string(), "2026.12.12.1");
        for bad in ["", "nightly", "2026.12", "2026.12.12/..", "1.2.3", "2026.+1.02"] {
            assert_eq!(Version::parse(bad), None, "{bad}");
        }
    }

    #[test]
    fn reads_the_release() {
        let hash = "a".repeat(64);
        let release = |digest: &str| json!({"tag_name":"2027.01.02","assets":[{"name":"autre"},{"name":ASSET,"digest":digest}]});
        assert_eq!(read_release(&release(&format!("sha256:{hash}"))), Some((v("2027.01.02"), hash)));
        assert_eq!(read_release(&release("sha256:court")), None);
        assert_eq!(read_release(&json!({"message":"limite"})), None);
    }

    #[test]
    fn only_complete_folders_count() {
        let dir = tempfile::tempdir().unwrap();
        assert!(newest(dir.path()).is_none());
        for (name, exe) in [("yt-dlp-2026.12.20", true), ("yt-dlp-2027.01.02", true), ("yt-dlp-2027.05.05", false), ("nouveau", true)] {
            fs::create_dir(dir.path().join(name)).unwrap();
            if exe {
                fs::write(dir.path().join(name).join("yt-dlp.exe"), "").unwrap();
            }
        }
        assert_eq!(newest(dir.path()).unwrap().0, v("2027.01.02"));
    }

    #[test]
    fn checked_once_a_day() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("last-check");
        assert!(is_due(&file, SystemTime::now()));
        fs::write(&file, "").unwrap();
        assert!(!is_due(&file, SystemTime::now()));
        assert!(is_due(&file, SystemTime::now() + EVERY + Duration::from_secs(5)));
    }

    /// Vraie installation dans un dossier temporaire : `cargo test -- --ignored`.
    #[test]
    #[ignore = "demande Internet"]
    fn installs_the_official_version() {
        let dir = tempfile::tempdir().unwrap();
        let text = http::agent().get(LATEST).call().unwrap().body_mut().read_to_string().unwrap();
        let (version, hash) = read_release(&serde_json::from_str(&text).unwrap()).unwrap();
        let temp = dir.path().join("nouveau");
        assert!(install(dir.path(), &temp, version, &"0".repeat(64)).unwrap_err().contains("abîmé"));
        assert!(newest(dir.path()).is_none());
        install(dir.path(), &temp, version, &hash).unwrap();
        assert_eq!(newest(dir.path()).unwrap().0, version);
    }
}
