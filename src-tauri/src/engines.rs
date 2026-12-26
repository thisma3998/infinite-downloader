//! Moteurs embarqués : yt-dlp, Deno et FFmpeg, rangés dans les ressources de l'app.

use std::{
    path::{Path, PathBuf},
    process::Command,
};

use serde::Serialize;
use tauri::{path::BaseDirectory, AppHandle, Manager};

use crate::{
    locales::{t, Messages},
    process::hidden,
    settings::{Account, Settings},
    update,
};

const YTDLP: &str = "yt-dlp/yt-dlp.exe";
/// Options communes à tous les appels. Une mise à jour qui ne les connaît plus est refusée.
const COMMON: [&str; 7] = ["--ignore-config", "--no-playlist", "--no-update", "--encoding", "utf-8", "--socket-timeout", "20"];

struct Engine {
    name: &'static str,
    role: fn(&Messages) -> &'static str,
    exe: &'static str,
    version_arg: &'static str,
    /// Position du numéro de version sur la première ligne affichée.
    word: usize,
}

const ENGINES: [Engine; 3] = [
    Engine { name: "yt-dlp", role: |t| t.role_ytdlp, exe: YTDLP, version_arg: "--version", word: 0 },
    Engine { name: "Deno", role: |t| t.role_deno, exe: "deno.exe", version_arg: "--version", word: 1 },
    Engine { name: "FFmpeg", role: |t| t.role_ffmpeg, exe: "ffmpeg.exe", version_arg: "-version", word: 2 },
];

#[derive(Serialize)]
pub struct EngineStatus {
    name: &'static str,
    role: &'static str,
    version: Option<String>,
    error: Option<String>,
}

fn dir(app: &AppHandle) -> Result<PathBuf, String> {
    app.path().resolve("engines", BaseDirectory::Resource).map_err(|e| e.to_string())
}

fn parse_version(output: &str, word: usize) -> Option<String> {
    let raw = output.lines().next()?.split_whitespace().nth(word)?;
    // FFmpeg : « n9.1-7-gb19b76de55-20261130 » devient « 9.1 ».
    let short = raw.strip_prefix('n').map_or(raw, |v| v.split('-').next().unwrap_or(v));
    Some(short.to_owned())
}

fn version(exe: &Path, engine: &Engine) -> Result<String, String> {
    let output = hidden(Command::new(exe).arg(engine.version_arg)).output().map_err(|e| (t().wont_start)(&e.to_string()))?;
    if !output.status.success() {
        return Err((t().wont_work)(&output.status.to_string()));
    }
    parse_version(&String::from_utf8_lossy(&output.stdout), engine.word).ok_or_else(|| t().version_unreadable.to_owned())
}

/// Version de yt-dlp fournie par l'installateur, d'après la liste écrite par fetch-engines.mjs.
fn bundled_ytdlp(dir: &Path) -> Option<update::Version> {
    let list: Vec<(String, String, String)> = serde_json::from_slice(&std::fs::read(dir.join("versions.json")).ok()?).ok()?;
    let (_, version, _) = list.into_iter().find(|(name, ..)| name == "yt-dlp")?;
    update::Version::parse(version.split_whitespace().next()?)
}

/// yt-dlp le plus récent : celui de l'installateur, ou une mise à jour téléchargée depuis.
pub fn ytdlp_exe(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = dir(app)?;
    let bundled = bundled_ytdlp(&dir);
    Ok(match update::installed(app) {
        Some((version, folder)) if Some(version) > bundled => folder.join("yt-dlp.exe"),
        _ => dir.join(YTDLP),
    })
}

pub fn ytdlp_version(app: &AppHandle) -> Result<Option<update::Version>, String> {
    Ok(bundled_ytdlp(&dir(app)?).max(update::installed(app).map(|(version, _)| version)))
}

/// Vérifie qu'un yt-dlp fraîchement téléchargé démarre et comprend nos options.
pub fn try_ytdlp(exe: &Path) -> Option<String> {
    let output = hidden(Command::new(exe).args(COMMON).args(crate::task::FETCH).arg("--version")).output().ok()?;
    let text = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    output.status.success().then_some(text)
}

pub fn ffmpeg(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(dir(app)?.join("ffmpeg.exe"))
}

pub fn ffprobe(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(dir(app)?.join("ffprobe.exe"))
}

/// yt-dlp prêt à l'emploi : réglages personnels ignorés, Deno, FFmpeg et cache de l'app.
pub fn ytdlp(app: &AppHandle) -> Result<Command, String> {
    let dir = dir(app)?;
    let cache = app.path().app_cache_dir().map_err(|e| e.to_string())?;
    let mut js = std::ffi::OsString::from("deno:");
    js.push(dir.join("deno.exe"));
    let mut command = Command::new(ytdlp_exe(app)?);
    command.args(COMMON).arg("--js-runtimes").arg(js).arg("--ffmpeg-location").arg(dir).arg("--cache-dir").arg(cache.join("yt-dlp"));
    Ok(command)
}

/// Copie temporaire du fichier de cookies, supprimée dès que le moteur a fini.
pub struct CookieCopy(PathBuf);

impl Drop for CookieCopy {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// Filet de sécurité : une fermeture en plein téléchargement ne doit laisser aucune copie.
pub fn purge_cookies(app: &AppHandle) {
    let Ok(cache) = app.path().app_cache_dir() else { return };
    let Ok(entries) = std::fs::read_dir(cache) else { return };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.starts_with("cookies-") && name.ends_with(".txt") {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

/// Donne au moteur l'accès au compte, seulement si l'utilisateur l'a activé.
/// yt-dlp réécrit le fichier qu'on lui donne : il ne reçoit donc qu'une copie.
pub fn add_account(app: &AppHandle, command: &mut Command, settings: &Settings, tag: &str) -> Result<Option<CookieCopy>, String> {
    match (settings.account, &settings.cookies_file) {
        (Account::Firefox, _) => {
            command.args(["--cookies-from-browser", "firefox"]);
            Ok(None)
        }
        (Account::File, Some(file)) => {
            let cache = app.path().app_cache_dir().map_err(|e| e.to_string())?;
            std::fs::create_dir_all(&cache).map_err(|e| e.to_string())?;
            let copy = CookieCopy(cache.join(format!("cookies-{tag}.txt")));
            std::fs::copy(file, &copy.0).map_err(|_| t().missing_cookies.to_owned())?;
            command.arg("--cookies").arg(&copy.0);
            Ok(Some(copy))
        }
        _ => Ok(None),
    }
}

/// Lance chaque moteur pour de vrai, en parallèle et hors du fil de l'interface.
#[tauri::command]
pub async fn engine_status(app: AppHandle) -> Result<Vec<EngineStatus>, String> {
    let dir = dir(&app)?;
    let tasks: Vec<_> = ENGINES
        .iter()
        .map(|engine| {
            let exe = if engine.exe == YTDLP { ytdlp_exe(&app) } else { Ok(dir.join(engine.exe)) };
            tauri::async_runtime::spawn_blocking(move || {
                let result = exe.and_then(|exe| version(&exe, engine));
                EngineStatus { name: engine.name, role: (engine.role)(t()), error: result.as_ref().err().cloned(), version: result.ok() }
            })
        })
        .collect();
    let mut statuses = Vec::with_capacity(tasks.len());
    for task in tasks {
        statuses.push(task.await.map_err(|e| e.to_string())?);
    }
    Ok(statuses)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_each_version_format() {
        assert_eq!(parse_version("2026.12.12\r\n", 0).unwrap(), "2026.12.12");
        assert_eq!(parse_version("deno 2.9.10 (stable, release)\nv8 1", 1).unwrap(), "2.9.10");
        assert_eq!(parse_version("ffmpeg version n9.1-7-gb19b76de55-20261130 Copyright", 2).unwrap(), "9.1");
        assert_eq!(parse_version("", 0), None);
    }

    #[test]
    fn reads_the_bundled_version() {
        let dir = tempfile::tempdir().unwrap();
        assert!(bundled_ytdlp(dir.path()).is_none());
        std::fs::write(dir.path().join("versions.json"), r#"[["yt-dlp","2026.12.12 win","ab"],["Deno","2.9.10","cd"]]"#).unwrap();
        assert_eq!(bundled_ytdlp(dir.path()), update::Version::parse("2026.12.12"));
    }

    #[test]
    fn missing_engine_is_an_error() {
        assert!(version(Path::new("Z:\\absent.exe"), &ENGINES[0]).is_err());
    }
}
