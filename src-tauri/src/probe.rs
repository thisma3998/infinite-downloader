//! Ce que FFprobe dit d'un fichier : flux, durée, infos rangées dedans.

use std::{path::Path, process::Command};

use serde_json::Value;

use crate::process::hidden;

#[derive(Debug, Default, Clone, PartialEq)]
pub struct Probe {
    pub start: f64,
    pub duration: f64,
    pub size: f64,
    pub video: Option<Video>,
    pub audio: Option<Audio>,
    /// Numéro du flux et codec.
    pub subtitles: Vec<(usize, String)>,
    /// Numéro du flux de la pochette.
    pub picture: Option<usize>,
    pub tags: Vec<(String, String)>,
}

#[derive(Debug, Default, Clone, PartialEq)]
pub struct Video {
    pub codec: String,
    pub width: u32,
    pub height: u32,
    pub fps: f64,
    pub hdr: bool,
    pub interlaced: bool,
    /// Débit annoncé par le fichier, souvent absent.
    pub bitrate: Option<f64>,
}

#[derive(Debug, Default, Clone, PartialEq)]
pub struct Audio {
    pub codec: String,
    pub bits: u32,
    pub bitrate: Option<f64>,
}

pub fn read(ffprobe: &Path, file: &Path) -> Option<Probe> {
    let output =
        hidden(Command::new(ffprobe).args(["-v", "error", "-show_format", "-show_streams", "-of", "json"]).arg(file)).output().ok()?;
    parse(&serde_json::from_slice(&output.stdout).ok()?)
}

/// Dernière image complète avant ce moment : le seul endroit où couper une vidéo sans la convertir.
pub fn keyframe(ffprobe: &Path, file: &Path, at: f64) -> Option<f64> {
    let output = hidden(
        Command::new(ffprobe)
            .args(["-v", "error", "-select_streams", "V:0", "-show_entries", "packet=pts_time", "-of", "csv=p=0"])
            .args(["-read_intervals", &format!("{at:.3}%+#1")])
            .arg(file),
    )
    .output()
    .ok()?;
    let time = String::from_utf8_lossy(&output.stdout).lines().next()?.trim_end_matches(',').trim().parse::<f64>().ok()?;
    // Certains formats ne savent pas se placer : on garde alors le moment demandé.
    (time <= at).then_some(time)
}

fn video_name(codec: &str) -> String {
    match codec {
        "h264" => "H.264",
        "hevc" => "H.265",
        "av1" => "AV1",
        "vp9" => "VP9",
        "vp8" => "VP8",
        "mpeg2video" => "MPEG-2",
        "mpeg1video" => "MPEG-1",
        "mpeg4" => "MPEG-4",
        "prores" => "ProRes",
        "vc1" => "VC-1",
        other => return other.to_uppercase(),
    }
    .to_owned()
}

fn audio_name(codec: &str) -> String {
    match codec {
        "opus" => "Opus",
        "vorbis" => "Vorbis",
        "ac3" => "AC-3",
        "eac3" => "E-AC-3",
        "truehd" => "TrueHD",
        "wmav1" | "wmav2" | "wmapro" => "WMA",
        pcm if pcm.starts_with("pcm_") => "WAV",
        other => return other.to_uppercase(),
    }
    .to_owned()
}

/// Infos techniques du fichier d'origine, fausses ou inutiles dans le nouveau.
fn is_technical(key: &str) -> bool {
    let key = key.to_lowercase();
    matches!(
        key.as_str(),
        "encoder" | "major_brand" | "minor_version" | "compatible_brands" | "duration" | "bps" | "language" | "handler_name" | "vendor_id"
    ) || key.starts_with("number_of_")
        || key.starts_with("_statistics")
        || key == "metadata_block_picture"
        || key.contains([';', '=', '\n', '['])
}

fn number(value: &Value) -> Option<f64> {
    value.as_f64().or_else(|| value.as_str()?.parse().ok())
}

fn ratio(value: &Value) -> f64 {
    let Some((a, b)) = value.as_str().and_then(|s| s.split_once('/')) else { return 0.0 };
    match (a.parse::<f64>(), b.parse::<f64>()) {
        (Ok(a), Ok(b)) if b > 0.0 => a / b,
        _ => 0.0,
    }
}

fn parse(json: &Value) -> Option<Probe> {
    let format = &json["format"];
    let streams = json["streams"].as_array().filter(|s| !s.is_empty())?;
    let kind = |s: &&Value, wanted: &str| s["codec_type"] == wanted;
    let is_picture = |s: &&Value| s["disposition"]["attached_pic"] == 1;
    let codec = |s: &Value| s["codec_name"].as_str().unwrap_or("").to_owned();
    let index = |s: &Value| s["index"].as_u64().map(|i| i as usize);

    let video = streams.iter().find(|s| kind(s, "video") && !is_picture(s)).map(|s| {
        let side = |name: &str| number(&s[name]).unwrap_or(0.0) as u32;
        let (mut width, mut height) = (side("width"), side("height"));
        // Vidéo de téléphone : l'image est couchée dans le fichier, et redressée à la lecture.
        let turned =
            s["side_data_list"].as_array().into_iter().flatten().filter_map(|d| number(&d["rotation"])).any(|r| r as i64 % 180 != 0);
        if turned {
            std::mem::swap(&mut width, &mut height);
        }
        Video {
            codec: video_name(&codec(s)),
            width,
            height,
            fps: ratio(&s["avg_frame_rate"]),
            hdr: matches!(s["color_transfer"].as_str(), Some("smpte2084" | "arib-std-b67")),
            interlaced: matches!(s["field_order"].as_str(), Some("tt" | "bb" | "tb" | "bt")),
            bitrate: number(&s["bit_rate"]),
        }
    });
    let sound = streams.iter().find(|s| kind(s, "audio"));
    let audio = sound.map(|s| Audio {
        codec: audio_name(&codec(s)),
        bits: number(&s["bits_per_raw_sample"]).unwrap_or(0.0).max(number(&s["bits_per_sample"]).unwrap_or(0.0)) as u32,
        bitrate: number(&s["bit_rate"]),
    });
    if video.is_none() && audio.is_none() {
        return None;
    }
    let mut tags = Vec::new();
    // Les fichiers Ogg et Opus rangent leurs infos dans le flux sonore.
    for list in [&format["tags"], sound.filter(|_| video.is_none()).map_or(&Value::Null, |s| &s["tags"])] {
        for (key, value) in list.as_object().into_iter().flatten() {
            if let Some(value) = value.as_str().filter(|_| !is_technical(key)) {
                tags.push((key.clone(), value.to_owned()));
            }
        }
    }
    Some(Probe {
        start: number(&format["start_time"]).unwrap_or(0.0),
        duration: number(&format["duration"]).unwrap_or(0.0),
        size: number(&format["size"]).unwrap_or(0.0),
        subtitles: streams.iter().filter(|s| kind(s, "subtitle")).filter_map(|s| Some((index(s)?, codec(s)))).collect(),
        picture: streams.iter().find(|s| kind(s, "video") && is_picture(s)).and_then(index),
        video,
        audio,
        tags,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_phone_video() {
        let probe = parse(&json!({
            "format": { "start_time": "0.5", "duration": "10", "size": "100", "tags": { "title": "T", "encoder": "x", "major_brand": "qt" } },
            "streams": [
                { "index": 0, "codec_type": "video", "codec_name": "hevc", "width": 1920, "height": 1080, "avg_frame_rate": "60000/1001",
                  "color_transfer": "arib-std-b67", "bit_rate": "5000", "side_data_list": [{ "rotation": -90 }] },
                { "index": 1, "codec_type": "audio", "codec_name": "aac", "tags": { "handler_name": "son" } },
                { "index": 2, "codec_type": "subtitle", "codec_name": "mov_text" }
            ]
        }))
        .unwrap();
        let video = probe.video.unwrap();
        assert_eq!((video.codec.as_str(), video.width, video.height, video.hdr), ("H.265", 1080, 1920, true));
        assert_eq!((video.fps.round(), video.bitrate, video.interlaced), (60.0, Some(5000.0), false));
        assert_eq!((probe.start, probe.duration, probe.size), (0.5, 10.0, 100.0));
        assert_eq!(probe.subtitles, [(2, "mov_text".to_owned())]);
        assert_eq!(probe.tags, [("title".to_owned(), "T".to_owned())]);
    }

    #[test]
    fn a_song_with_its_cover() {
        let probe = parse(&json!({
            "format": { "duration": "8" },
            "streams": [
                { "index": 0, "codec_type": "audio", "codec_name": "flac", "bits_per_raw_sample": "24", "tags": { "ARTIST": "A" } },
                { "index": 1, "codec_type": "video", "codec_name": "mjpeg", "disposition": { "attached_pic": 1 } }
            ]
        }))
        .unwrap();
        assert!(probe.video.is_none());
        assert_eq!((probe.audio.unwrap(), probe.picture), (Audio { codec: "FLAC".into(), bits: 24, bitrate: None }, Some(1)));
        assert_eq!(probe.tags, [("ARTIST".to_owned(), "A".to_owned())]);
    }

    #[test]
    fn files_without_image_or_sound_are_refused() {
        assert_eq!(parse(&json!({ "format": {}, "streams": [] })), None);
        assert_eq!(parse(&json!({ "streams": [{ "index": 0, "codec_type": "subtitle", "codec_name": "srt" }] })), None);
        assert_eq!(parse(&json!({})), None);
    }

    #[test]
    fn names() {
        assert_eq!((audio_name("pcm_s24le"), audio_name("ac3"), audio_name("dts")), ("WAV".into(), "AC-3".into(), "DTS".into()));
        assert_eq!((video_name("mpeg2video"), video_name("mjpeg")), ("MPEG-2".into(), "MJPEG".into()));
    }
}
