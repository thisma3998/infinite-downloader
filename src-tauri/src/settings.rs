//! Réglages, dans un petit fichier JSON du dossier de configuration de l'app.

use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::Mutex,
};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, State};

use crate::{
    locales::{self, t},
    queue::Queue,
    store::Kind,
};

const FILE: &str = "settings.json";
const FOLDER: &str = "Infinite Downloader";

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    System,
    #[default]
    Dark,
    Light,
}

/// Forme du nom des fichiers enregistrés.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FileName {
    #[default]
    Title,
    Author,
    Date,
}

/// Accès aux vidéos du compte. Désactivé tant que l'utilisateur ne le demande pas.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Account {
    #[default]
    Off,
    Firefox,
    File,
}

pub const MAX_PARALLEL: usize = 6;
const MAX_PRESETS: usize = 20;
const MAX_PRESET_NAME: usize = 40;

/// Choix de format enregistré par l'utilisateur. Appliqué par l'interface (src/core/presets.ts).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Preset {
    pub name: String,
    pub kind: Kind,
    /// Qualité maximale : 1080, 2160…
    pub quality: u32,
    pub video_codec: String,
    pub audio_codec: String,
    pub embed: bool,
    pub subtitles: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub language: locales::Choice,
    pub theme: Theme,
    pub video_dir: PathBuf,
    pub audio_dir: PathBuf,
    pub file_name: FileName,
    pub parallel: usize,
    pub watch_clipboard: bool,
    /// Convertir avec la carte graphique quand elle en est capable.
    pub gpu: bool,
    pub account: Account,
    pub cookies_file: Option<PathBuf>,
    /// Vitesse maximale de chaque téléchargement, en Mo/s. Zéro : sans limite.
    pub speed_limit: u32,
    /// Notification Windows quand un fichier est prêt.
    pub notify: bool,
    /// Chercher chaque jour une nouvelle version de yt-dlp.
    pub auto_update: bool,
    /// Chercher une nouvelle version de l'app à l'ouverture.
    pub app_updates: bool,
    pub presets: Vec<Preset>,
}

/// Contenu du fichier : tout est facultatif, pour rester lisible d'une version à l'autre.
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Stored {
    language: Option<locales::Choice>,
    theme: Option<Theme>,
    video_dir: Option<PathBuf>,
    audio_dir: Option<PathBuf>,
    file_name: Option<FileName>,
    parallel: Option<usize>,
    watch_clipboard: Option<bool>,
    gpu: Option<bool>,
    account: Option<Account>,
    cookies_file: Option<PathBuf>,
    speed_limit: Option<u32>,
    notify: Option<bool>,
    auto_update: Option<bool>,
    app_updates: Option<bool>,
    presets: Option<Vec<Preset>>,
}

/// Réglages en mémoire, partagés avec la file d'attente.
pub struct Current(Mutex<Settings>);

impl Current {
    /// Un fichier illisible ne doit pas empêcher l'app de démarrer.
    pub fn load(app: &AppHandle) -> Result<Self, String> {
        let defaults = defaults(app)?;
        let settings = read(&file(app)?, defaults.clone()).unwrap_or(defaults);
        locales::apply(settings.language);
        Ok(Self(Mutex::new(settings)))
    }
    pub fn get(&self) -> Settings {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
}

fn read(file: &Path, defaults: Settings) -> io::Result<Settings> {
    let text = match fs::read_to_string(file) {
        Ok(text) => text,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(defaults),
        Err(e) => return Err(e),
    };
    let stored: Stored = match serde_json::from_str(&text) {
        Ok(stored) => stored,
        Err(_) => {
            // Fichier abîmé : on le met de côté au lieu de l'écraser.
            fs::rename(file, file.with_extension("bad.json"))?;
            return Ok(defaults);
        }
    };
    Ok(Settings {
        language: stored.language.unwrap_or(defaults.language),
        theme: stored.theme.unwrap_or(defaults.theme),
        video_dir: stored.video_dir.unwrap_or(defaults.video_dir),
        audio_dir: stored.audio_dir.unwrap_or(defaults.audio_dir),
        file_name: stored.file_name.unwrap_or(defaults.file_name),
        parallel: stored.parallel.unwrap_or(defaults.parallel).clamp(1, MAX_PARALLEL),
        watch_clipboard: stored.watch_clipboard.unwrap_or(defaults.watch_clipboard),
        gpu: stored.gpu.unwrap_or(defaults.gpu),
        account: stored.account.unwrap_or(defaults.account),
        cookies_file: stored.cookies_file,
        speed_limit: stored.speed_limit.unwrap_or(defaults.speed_limit),
        notify: stored.notify.unwrap_or(defaults.notify),
        auto_update: stored.auto_update.unwrap_or(defaults.auto_update),
        app_updates: stored.app_updates.unwrap_or(defaults.app_updates),
        presets: stored.presets.unwrap_or(defaults.presets),
    })
}

fn check_presets(presets: &[Preset]) -> Result<(), String> {
    let codec_ok = |c: &str| c.len() <= 12 && !c.chars().any(char::is_control);
    let valid = |p: &Preset| {
        let name = p.name.trim();
        !name.is_empty() && name.chars().count() <= MAX_PRESET_NAME && codec_ok(&p.video_codec) && codec_ok(&p.audio_codec)
    };
    if presets.len() > MAX_PRESETS {
        Err((t().too_many_presets)(MAX_PRESETS))
    } else if !presets.iter().all(valid) {
        Err(t().preset_name.to_owned())
    } else {
        Ok(())
    }
}

/// Écrit à côté puis renomme : une coupure ne laisse jamais un fichier à moitié écrit.
fn write(file: &Path, settings: &Settings) -> io::Result<()> {
    if let Some(dir) = file.parent() {
        fs::create_dir_all(dir)?;
    }
    let temp = file.with_extension("tmp");
    fs::write(&temp, serde_json::to_vec_pretty(settings)?)?;
    fs::rename(temp, file)
}

fn file(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(app.path().app_config_dir().map_err(|e| e.to_string())?.join(FILE))
}

fn defaults(app: &AppHandle) -> Result<Settings, String> {
    let path = app.path();
    Ok(Settings {
        language: locales::Choice::default(),
        theme: Theme::default(),
        video_dir: path.video_dir().map_err(|e| e.to_string())?.join(FOLDER),
        audio_dir: path.audio_dir().map_err(|e| e.to_string())?.join(FOLDER),
        file_name: FileName::default(),
        parallel: 2,
        watch_clipboard: true,
        gpu: true,
        account: Account::default(),
        cookies_file: None,
        speed_limit: 0,
        notify: true,
        auto_update: true,
        app_updates: true,
        presets: Vec::new(),
    })
}

#[tauri::command]
pub fn load_settings(current: State<Current>) -> Settings {
    current.get()
}

#[tauri::command]
pub fn save_settings(app: AppHandle, current: State<Current>, queue: State<Queue>, mut settings: Settings) -> Result<(), String> {
    settings.parallel = settings.parallel.clamp(1, MAX_PARALLEL);
    check_presets(&settings.presets)?;
    write(&file(&app)?, &settings).map_err(|e| e.to_string())?;
    locales::apply(settings.language);
    *current.0.lock().unwrap_or_else(|e| e.into_inner()) = settings;
    // Le nombre de téléchargements simultanés a peut-être augmenté.
    queue.pump(&app);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Settings {
        Settings {
            language: locales::Choice::System,
            theme: Theme::Dark,
            video_dir: "V".into(),
            audio_dir: "A".into(),
            file_name: FileName::Title,
            parallel: 2,
            watch_clipboard: true,
            gpu: true,
            account: Account::Off,
            cookies_file: None,
            speed_limit: 0,
            notify: true,
            auto_update: true,
            app_updates: true,
            presets: Vec::new(),
        }
    }

    #[test]
    fn missing_file_gives_defaults() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(read(&dir.path().join(FILE), sample()).unwrap(), sample());
    }

    #[test]
    fn saved_settings_come_back() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("sub").join(FILE);
        let changed = Settings { theme: Theme::Light, video_dir: "D:\\Vidéos".into(), ..sample() };
        write(&file, &changed).unwrap();
        write(&file, &changed).unwrap();
        assert_eq!(read(&file, sample()).unwrap(), changed);
    }

    #[test]
    fn partial_file_is_completed() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join(FILE);
        fs::write(&file, r#"{"theme":"system","futur":1}"#).unwrap();
        assert_eq!(read(&file, sample()).unwrap(), Settings { theme: Theme::System, ..sample() });
    }

    #[test]
    fn presets_are_checked() {
        let preset = Preset {
            name: "Voiture".into(),
            kind: Kind::Audio,
            quality: 0,
            video_codec: String::new(),
            audio_codec: "MP3".into(),
            embed: true,
            subtitles: false,
        };
        assert!(check_presets(std::slice::from_ref(&preset)).is_ok());
        assert!(check_presets(&[Preset { name: "  ".into(), ..preset.clone() }]).is_err());
        assert!(check_presets(&vec![preset; MAX_PRESETS + 1]).is_err());
    }

    #[test]
    fn broken_file_is_kept_aside() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join(FILE);
        fs::write(&file, "{oups").unwrap();
        assert_eq!(read(&file, sample()).unwrap(), sample());
        assert!(dir.path().join("settings.bad.json").exists());
    }
}
