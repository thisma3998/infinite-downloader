//! Fichiers du PC : lecture avant conversion. Les originaux ne sont jamais modifiés.

use std::{
    collections::{HashSet, VecDeque},
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::Mutex,
    thread,
};

use base64::{engine::general_purpose::STANDARD, Engine};
use serde::Serialize;
use tauri::AppHandle;

use crate::{engines, media, probe, process::hidden};

/// Contenu d'un dossier déposé : seulement ce qui ressemble à une vidéo ou à une musique.
const EXTENSIONS: [&str; 34] = [
    "mp4", "mkv", "mov", "avi", "webm", "m4v", "wmv", "flv", "mpg", "mpeg", "ts", "mts", "m2ts", "vob", "3gp", "ogv", "mxf", "mp3", "m4a",
    "aac", "flac", "wav", "ogg", "oga", "opus", "wma", "aiff", "aif", "ac3", "dts", "mka", "alac", "m4b", "amr",
];
const MAX_FILES: usize = 200;
const READERS: usize = 4;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalFile {
    path: String,
    name: String,
    dir: String,
    size: u64,
    duration: f64,
    /// Petite image, directement utilisable par l'interface.
    thumbnail: Option<String>,
    video: Option<LocalVideo>,
    audio: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct LocalVideo {
    codec: String,
    quality: u32,
    pixels: u64,
    fps: f64,
    /// En bits par seconde.
    bitrate: f64,
}

#[derive(Serialize)]
pub struct Reading {
    files: Vec<LocalFile>,
    /// Noms des fichiers illisibles.
    ignored: Vec<String>,
}

fn name(path: &Path) -> String {
    path.file_name().map_or_else(|| path.to_string_lossy().into_owned(), |n| n.to_string_lossy().into_owned())
}

/// Remplace chaque dossier par les fichiers qu'il contient, sans descendre plus bas.
fn expand(paths: Vec<String>) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for path in paths.into_iter().map(PathBuf::from).filter(|p| p.is_absolute()) {
        if path.is_dir() {
            let is_media = |p: &PathBuf| {
                let ext = p.extension().map(|e| e.to_string_lossy().to_lowercase());
                p.is_file() && ext.is_some_and(|e| EXTENSIONS.contains(&e.as_str()))
            };
            let mut inside: Vec<PathBuf> = fs::read_dir(&path).into_iter().flatten().flatten().map(|e| e.path()).filter(is_media).collect();
            inside.sort();
            found.extend(inside);
        } else {
            found.push(path);
        }
    }
    let mut seen = HashSet::new();
    found.into_iter().filter(|p| seen.insert(p.clone())).take(MAX_FILES).collect()
}

fn read(ffmpeg: &Path, ffprobe: &Path, path: &Path) -> Option<LocalFile> {
    let found = probe::read(ffprobe, path)?;
    let size = fs::metadata(path).ok()?.len();
    let video = found.video.as_ref().map(|v| {
        let sound = found.audio.as_ref().and_then(|a| a.bitrate).unwrap_or(0.0);
        let whole = if found.duration > 0.0 { (size as f64 * 8.0 / found.duration - sound).max(0.0) } else { 0.0 };
        LocalVideo {
            codec: v.codec.clone(),
            quality: media::quality(v.width, v.height),
            pixels: u64::from(v.width) * u64::from(v.height),
            fps: v.fps,
            bitrate: v.bitrate.unwrap_or(whole),
        }
    });
    let stream = if video.is_some() { Some("0:V:0".to_owned()) } else { found.picture.map(|i| format!("0:{i}")) };
    let at = if video.is_some() { (found.duration / 10.0).min(10.0) } else { 0.0 };
    Some(LocalFile {
        name: name(path),
        dir: path.parent()?.to_string_lossy().into_owned(),
        path: path.to_string_lossy().into_owned(),
        size,
        duration: found.duration,
        thumbnail: stream.and_then(|stream| thumbnail(ffmpeg, path, &stream, at)),
        video,
        audio: found.audio.map(|a| a.codec),
    })
}

fn thumbnail(ffmpeg: &Path, path: &Path, stream: &str, at: f64) -> Option<String> {
    let output = hidden(Command::new(ffmpeg).args(["-v", "error", "-ss", &format!("{at:.2}"), "-i"]).arg(path).args([
        "-map",
        stream,
        "-frames:v",
        "1",
        "-vf",
        "scale=256:-2",
        "-q:v",
        "5",
        "-f",
        "mjpeg",
        "pipe:1",
    ]))
    .output()
    .ok()?;
    (output.stdout.len() > 100).then(|| format!("data:image/jpeg;base64,{}", STANDARD.encode(output.stdout)))
}

#[tauri::command]
pub async fn read_files(app: AppHandle, paths: Vec<String>) -> Result<Reading, String> {
    let (ffmpeg, ffprobe) = (engines::ffmpeg(&app)?, engines::ffprobe(&app)?);
    tauri::async_runtime::spawn_blocking(move || {
        let paths = expand(paths);
        let results: Vec<Mutex<Option<LocalFile>>> = paths.iter().map(|_| Mutex::new(None)).collect();
        let todo = Mutex::new((0..paths.len()).collect::<VecDeque<_>>());
        thread::scope(|scope| {
            for _ in 0..READERS.min(paths.len()) {
                scope.spawn(|| loop {
                    let next = todo.lock().unwrap_or_else(|e| e.into_inner()).pop_front();
                    let Some(i) = next else { break };
                    *results[i].lock().unwrap_or_else(|e| e.into_inner()) = read(&ffmpeg, &ffprobe, &paths[i]);
                });
            }
        });
        let mut reading = Reading { files: Vec::new(), ignored: Vec::new() };
        for (path, result) in paths.iter().zip(results) {
            match result.into_inner().unwrap_or_else(|e| e.into_inner()) {
                Some(file) => reading.files.push(file),
                None => reading.ignored.push(name(path)),
            }
        }
        reading
    })
    .await
    .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folders_are_opened_once() {
        let dir = tempfile::tempdir().unwrap();
        for file in ["b.MP4", "a.mkv", "notes.txt"] {
            fs::write(dir.path().join(file), "").unwrap();
        }
        fs::create_dir(dir.path().join("sous.mp4")).unwrap();
        let folder = dir.path().to_string_lossy().into_owned();
        let again = dir.path().join("a.mkv").to_string_lossy().into_owned();
        let names: Vec<String> = expand(vec![folder, again, "relatif.mp4".into()]).iter().map(|p| name(p)).collect();
        assert_eq!(names, ["a.mkv", "b.MP4"]);
    }
}
