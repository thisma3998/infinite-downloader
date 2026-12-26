//! Encodeurs vidéo et audio : lesquels fonctionnent sur ce PC, et avec quels réglages.
//!
//! Les débits ont été étalonnés le 2026-12-25 avec VMAF (voir docs/CONVERSION.md).

use std::{process::Command, sync::OnceLock, thread};

use serde::Serialize;
use tauri::{AppHandle, Manager};

use crate::{engines, process::hidden, settings::Current};

pub struct Encoder {
    pub codec: &'static str,
    pub name: &'static str,
    pub gpu: bool,
    pub pixels: &'static str,
    /// SVT-AV1 refuse un débit maximal dans ce mode.
    pub capped: bool,
    pub args: &'static [&'static str],
}

const NVENC: &[&str] = &["-preset", "p5", "-tune", "hq", "-rc", "vbr"];
// « balanced » : même qualité que « quality » à moins d'un point près, deux à trois fois plus vite.
const AMF: &[&str] = &["-usage", "transcoding", "-quality", "balanced", "-rc", "vbr_peak"];
const QSV: &[&str] = &["-preset", "medium"];

const fn gpu(codec: &'static str, name: &'static str, args: &'static [&'static str]) -> Encoder {
    Encoder { codec, name, gpu: true, pixels: "nv12", capped: true, args }
}

/// Par ordre de préférence. Le dernier de chaque codec est le processeur, toujours disponible.
const ENCODERS: [Encoder; 14] = [
    gpu("H.264", "h264_nvenc", NVENC),
    gpu("H.264", "h264_amf", AMF),
    gpu("H.264", "h264_qsv", QSV),
    cpu("H.264", "libx264", true, &["-preset", "fast"]),
    gpu("H.265", "hevc_nvenc", NVENC),
    gpu("H.265", "hevc_amf", AMF),
    gpu("H.265", "hevc_qsv", QSV),
    cpu("H.265", "libx265", true, &["-preset", "fast", "-x265-params", "log-level=error"]),
    gpu("AV1", "av1_nvenc", NVENC),
    gpu("AV1", "av1_amf", AMF),
    gpu("AV1", "av1_qsv", QSV),
    cpu("AV1", "libsvtav1", false, &["-preset", "8"]),
    gpu("VP9", "vp9_qsv", QSV),
    cpu("VP9", "libvpx-vp9", true, &["-deadline", "good", "-cpu-used", "4", "-row-mt", "1", "-tile-columns", "2"]),
];

const fn cpu(codec: &'static str, name: &'static str, capped: bool, args: &'static [&'static str]) -> Encoder {
    Encoder { codec, name, gpu: false, pixels: "yuv420p", capped, args }
}

/// Poids d'un codec : débit nécessaire pour une même qualité, VP9 valant 1.
pub fn weight(codec: &str) -> f64 {
    match codec {
        "AV1" => 0.6,
        "H.264" => 1.3,
        _ => 1.0,
    }
}

/// Débit à donner au codec d'arrivée, par rapport au débit de la source ramené en VP9.
/// Plus élevé que le poids : il faut de la marge pour ne pas dégrader l'image une seconde fois.
pub fn need(codec: &str) -> f64 {
    match codec {
        "H.264" => 2.2,
        "VP9" => 1.7,
        _ => 1.6,
    }
}

/// Codecs audio proposés à la conversion, avec leur débit habituel en kbit/s.
pub const AUDIO: [(&str, u32); 5] = [("AAC", 256), ("Opus", 160), ("MP3", 245), ("FLAC", 900), ("WAV", 1536)];

/// `deep` : source sans perte en plus de 16 bits, dont on garde toute la finesse.
pub fn audio_args(codec: &str, deep: bool) -> Option<&'static [&'static str]> {
    Some(match codec {
        "AAC" => &["-c:a", "aac", "-b:a", "256k"],
        // Certaines dispositions de haut-parleurs (AC-3) sont refusées par Opus sans cette conversion.
        "Opus" => &["-c:a", "libopus", "-b:a", "160k", "-af", "aformat=channel_layouts=7.1|5.1|stereo|mono"],
        "MP3" => &["-c:a", "libmp3lame", "-q:a", "0"],
        // 16 bits : la source est compressée, 24 bits ne feraient que grossir le fichier.
        "FLAC" if deep => &["-c:a", "flac"],
        "FLAC" => &["-c:a", "flac", "-sample_fmt", "s16"],
        "WAV" if deep => &["-c:a", "pcm_s24le"],
        "WAV" => &["-c:a", "pcm_s16le"],
        _ => return None,
    })
}

pub fn is_video(codec: &str) -> bool {
    ENCODERS.iter().any(|e| e.codec == codec)
}

/// Encodeurs de la carte graphique qui marchent vraiment. Essayés une fois par lancement de l'app.
static WORKING: OnceLock<Vec<&'static str>> = OnceLock::new();

fn working(app: &AppHandle) -> &'static [&'static str] {
    WORKING.get_or_init(|| {
        let Ok(ffmpeg) = engines::ffmpeg(app) else { return Vec::new() };
        // Quelques images encodées pour de bon : être listé par FFmpeg ne prouve rien.
        let attempts: Vec<_> = ENCODERS
            .iter()
            .filter(|e| e.gpu)
            .map(|encoder| {
                let mut command = Command::new(&ffmpeg);
                command
                    .args(["-v", "quiet", "-f", "lavfi", "-i", "testsrc2=size=1280x720:rate=30", "-frames:v", "5"])
                    .args(["-pix_fmt", encoder.pixels, "-c:v", encoder.name])
                    .args(encoder.args)
                    .args(["-b:v", "2M", "-maxrate", "4M", "-bufsize", "4M", "-f", "null", "-"]);
                thread::spawn(move || hidden(&mut command).status().is_ok_and(|s| s.success()).then_some(encoder.name))
            })
            .collect();
        attempts.into_iter().filter_map(|t| t.join().ok().flatten()).collect()
    })
}

/// Meilleur encodeur pour ce codec. `gpu` à faux : processeur imposé.
pub fn best(app: &AppHandle, codec: &str, gpu: bool) -> Option<&'static Encoder> {
    let working = if gpu { working(app) } else { &[] };
    ENCODERS.iter().find(|e| e.codec == codec && (!e.gpu || working.contains(&e.name)))
}

#[derive(Serialize)]
pub struct Converters {
    video: Vec<VideoConverter>,
    audio: Vec<AudioConverter>,
}
#[derive(Serialize)]
struct VideoConverter {
    codec: &'static str,
    gpu: bool,
    need: f64,
}
#[derive(Serialize)]
struct AudioConverter {
    codec: &'static str,
    kbps: u32,
}

/// Conversions possibles sur ce PC, avec de quoi estimer la taille du fichier.
#[tauri::command]
pub async fn converters(app: AppHandle) -> Result<Converters, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let gpu = app.state::<Current>().get().gpu;
        let video = ["H.264", "H.265", "AV1", "VP9"]
            .into_iter()
            .map(|codec| VideoConverter { codec, gpu: best(&app, codec, gpu).is_some_and(|e| e.gpu), need: need(codec) })
            .collect();
        let audio = AUDIO.into_iter().map(|(codec, kbps)| AudioConverter { codec, kbps }).collect();
        Converters { video, audio }
    })
    .await
    .map_err(|e| e.to_string())
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// Encodeur du processeur, pour les tests des autres modules.
    pub fn processor(codec: &str) -> &'static Encoder {
        ENCODERS.iter().find(|e| e.codec == codec && !e.gpu).unwrap()
    }

    #[test]
    fn every_codec_ends_with_the_processor() {
        for codec in ["H.264", "H.265", "AV1", "VP9"] {
            assert!(!ENCODERS.iter().rfind(|e| e.codec == codec).unwrap().gpu);
        }
        assert!(AUDIO.iter().all(|(codec, _)| audio_args(codec, false).is_some()));
        assert!(audio_args("Vorbis", false).is_none() && !is_video("VP8"));
    }
}
