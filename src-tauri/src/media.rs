//! Description d'une vidéo et tri de ses formats, à partir du JSON de yt-dlp.

use std::{cmp::Reverse, collections::BTreeMap};

use serde::{Deserialize, Serialize};

use crate::{
    encoders,
    locales::t,
    subtitles::{Chapter, Track},
};

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Raw {
    pub id: Option<String>,
    pub title: Option<String>,
    pub uploader: Option<String>,
    pub channel: Option<String>,
    pub duration: Option<f64>,
    pub thumbnail: Option<String>,
    pub live_status: Option<String>,
    pub upload_date: Option<String>,
    pub formats: Vec<RawFormat>,
    pub language: Option<String>,
    /// Renseignés par YouTube pour les vraies chansons.
    pub track: Option<String>,
    pub artist: Option<String>,
    pub subtitles: Option<BTreeMap<String, serde_json::Value>>,
    pub automatic_captions: Option<BTreeMap<String, serde_json::Value>>,
    pub chapters: Option<Vec<RawChapter>>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct RawChapter {
    pub title: Option<String>,
    pub start_time: Option<f64>,
    pub end_time: Option<f64>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct RawFormat {
    format_id: String,
    vcodec: Option<String>,
    acodec: Option<String>,
    width: Option<u32>,
    height: Option<u32>,
    fps: Option<f64>,
    dynamic_range: Option<String>,
    filesize: Option<f64>,
    filesize_approx: Option<f64>,
    tbr: Option<f64>,
    abr: Option<f64>,
    protocol: Option<String>,
    language_preference: Option<i32>,
    quality: Option<f64>,
    format_note: Option<String>,
    has_drm: Option<serde_json::Value>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VideoOption {
    pub format_id: String,
    /// Qualité usuelle : 1080 pour « 1080p », même en vertical ou en format cinéma.
    pub quality: u32,
    pub fps: u32,
    pub codec: &'static str,
    pub hdr: bool,
    pub size: Option<u64>,
    /// Taille ramenée au codec VP9 : compare la richesse de deux flux de codecs différents.
    pub detail: Option<u64>,
    /// Vrai si le son est déjà dans ce flux.
    pub has_audio: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioOption {
    pub format_id: String,
    pub codec: &'static str,
    /// En kbit/s.
    pub bitrate: Option<u32>,
    pub size: Option<u64>,
}

fn video_codec(name: &str) -> Option<&'static str> {
    Some(match name.split('.').next()? {
        "avc1" | "avc3" | "h264" => "H.264",
        "hvc1" | "hev1" | "h265" | "hevc" => "H.265",
        "av01" | "av1" => "AV1",
        "vp9" | "vp09" => "VP9",
        "vp8" | "vp08" => "VP8",
        _ => return None,
    })
}

fn audio_codec(name: &str) -> Option<&'static str> {
    Some(match name.split('.').next()? {
        "mp4a" | "aac" => "AAC",
        "opus" => "Opus",
        "mp3" => "MP3",
        "vorbis" => "Vorbis",
        "flac" => "FLAC",
        _ => return None,
    })
}

/// Ordre de préférence à qualité égale : le codec le plus efficace d'abord.
fn codec_rank(codec: &str) -> usize {
    ["AV1", "VP9", "H.265", "H.264", "VP8"].iter().position(|c| *c == codec).unwrap_or(9)
}

pub fn quality(width: u32, height: u32) -> u32 {
    let (short, long) = (width.min(height), width.max(height));
    let value = short.max((f64::from(long) * 9.0 / 16.0).round() as u32);
    const USUAL: [u32; 10] = [144, 240, 270, 360, 480, 540, 720, 1080, 1440, 2160];
    USUAL.into_iter().chain([4320]).find(|q| q.abs_diff(value) * 100 <= q * 5).unwrap_or(value)
}

impl RawFormat {
    fn is_hls(&self) -> bool {
        self.protocol.as_deref().is_some_and(|p| p.starts_with("m3u8"))
    }
    fn is_protected(&self) -> bool {
        matches!(&self.has_drm, Some(v) if v.as_bool() != Some(false) && !v.is_null())
    }
    fn usable(&self) -> bool {
        let id = &self.format_id;
        let safe_id = !id.is_empty() && !id.starts_with('-') && !id.contains(|c: char| c.is_whitespace() || ",/+[]()".contains(c));
        // « DRC » : version au volume compressé, ce n'est pas le son d'origine.
        let compressed = id.ends_with("-drc") || self.format_note.as_deref().is_some_and(|n| n.contains("DRC"));
        safe_id && !compressed && !self.is_protected()
    }
    fn size(&self, duration: Option<f64>) -> Option<u64> {
        let from_rate = || Some(self.tbr? * 1000.0 / 8.0 * duration?);
        self.filesize.or(self.filesize_approx).or_else(from_rate).filter(|s| *s > 0.0).map(|s| s as u64)
    }
    /// `None` : pas de son. En HLS le codec n'est pas toujours annoncé, c'est alors de l'AAC.
    fn audio(&self) -> Option<&'static str> {
        match self.acodec.as_deref() {
            Some("none") => None,
            Some(name) => audio_codec(name),
            None if self.is_hls() && self.vcodec.as_deref() == Some("none") => Some("AAC"),
            None => None,
        }
    }
}

/// Un seul flux par qualité, codec et HDR : le plus fluide, puis le plus direct, puis le plus riche.
pub fn videos(raw: &Raw) -> Vec<VideoOption> {
    let separate = raw.formats.iter().any(|f| f.usable() && f.vcodec.as_deref().and_then(video_codec).is_some() && f.audio().is_none());
    let mut found: Vec<(VideoOption, bool, f64)> = raw
        .formats
        .iter()
        .filter(|f| f.usable())
        .filter_map(|f| {
            let codec = video_codec(f.vcodec.as_deref()?)?;
            let has_audio = f.audio().is_some();
            // Les flux déjà mélangés sont moins bons : utiles seulement s'il n'y a rien d'autre.
            if has_audio && separate {
                return None;
            }
            let size = f.size(raw.duration);
            let option = VideoOption {
                format_id: f.format_id.clone(),
                quality: quality(f.width?, f.height?),
                fps: f.fps.unwrap_or(0.0).round() as u32,
                codec,
                hdr: f.dynamic_range.as_deref().is_some_and(|d| d != "SDR"),
                size,
                detail: size.map(|s| (s as f64 / encoders::weight(codec)) as u64),
                has_audio,
            };
            Some((option, f.is_hls(), f.tbr.unwrap_or(0.0)))
        })
        .collect();
    found.sort_by(|(a, a_hls, a_rate), (b, b_hls, b_rate)| {
        let key = |o: &VideoOption, hls: bool| (Reverse(o.quality), o.hdr, codec_rank(o.codec), Reverse(o.fps), hls);
        key(a, *a_hls).cmp(&key(b, *b_hls)).then(b_rate.total_cmp(a_rate))
    });
    let mut options: Vec<VideoOption> = found.into_iter().map(|(o, ..)| o).collect();
    options.dedup_by(|b, a| (a.quality, a.codec, a.hdr) == (b.quality, b.codec, b.hdr));
    options
}

/// Le meilleur flux de chaque codec, dans la langue d'origine. Le premier est le meilleur de tous.
pub fn audios(raw: &Raw) -> Vec<AudioOption> {
    let mut found: Vec<&RawFormat> =
        raw.formats.iter().filter(|f| f.usable() && f.vcodec.as_deref() == Some("none") && f.audio().is_some()).collect();
    let rate = |f: &RawFormat| f.abr.or(f.tbr).unwrap_or(0.0);
    found.sort_by(|a, b| {
        b.language_preference
            .unwrap_or(-1)
            .cmp(&a.language_preference.unwrap_or(-1))
            .then(a.is_hls().cmp(&b.is_hls()))
            .then(b.quality.unwrap_or(0.0).total_cmp(&a.quality.unwrap_or(0.0)))
            .then(rate(b).total_cmp(&rate(a)))
            // Sans aucune mesure (Vimeo), yt-dlp range du moins bon au meilleur.
            .then(position(raw, b).cmp(&position(raw, a)))
    });
    let mut options: Vec<AudioOption> = Vec::new();
    for f in found {
        let codec = f.audio().unwrap_or("AAC");
        if options.iter().any(|o| o.codec == codec) {
            continue;
        }
        let bitrate = f.abr.or(f.tbr).filter(|r| *r > 0.0).map(|r| r.round() as u32);
        options.push(AudioOption { format_id: f.format_id.clone(), codec, bitrate, size: f.size(raw.duration) });
    }
    // Opus est meilleur que l'AAC à débit proche : il passe devant s'il n'est pas nettement plus léger.
    options.sort_by_key(|o| if o.codec == "Opus" { 0 } else { 1 });
    options
}

/// Chapitres dans l'ordre, sans trou ni doublon. Vide s'il n'y en a pas au moins deux.
pub fn chapters(raw: &Raw) -> Vec<Chapter> {
    const MAX: usize = 500;
    let mut starts: Vec<(f64, Option<f64>, String)> = raw
        .chapters
        .iter()
        .flatten()
        .filter_map(|c| {
            let start = c.start_time.filter(|s| s.is_finite() && *s >= 0.0)?;
            Some((start, c.end_time, c.title.clone().unwrap_or_default().trim().to_owned()))
        })
        .collect();
    starts.sort_by(|a, b| a.0.total_cmp(&b.0));
    starts.dedup_by(|b, a| b.0 - a.0 < 0.5);
    let mut chapters = Vec::with_capacity(starts.len());
    for (i, (start, end, title)) in starts.iter().enumerate().take(MAX) {
        // Un chapitre s'arrête où commence le suivant ; le dernier, à la fin de la vidéo.
        let end = starts.get(i + 1).map(|next| next.0).or(raw.duration).or(*end).unwrap_or(0.0);
        if end - start >= 0.5 {
            let title = if title.is_empty() { (t().chapter)(i + 1) } else { title.clone() };
            chapters.push(Chapter { title, start: *start, end });
        }
    }
    if chapters.len() < 2 {
        chapters.clear();
    }
    chapters
}

/// Sous-titres de l'auteur, puis ceux de la reconnaissance vocale, puis la traduction en français.
pub fn subtitles(raw: &Raw) -> Vec<Track> {
    let filled = |list: &Option<BTreeMap<String, serde_json::Value>>| -> Vec<String> {
        list.iter().flatten().filter(|(_, v)| v.as_array().is_some_and(|a| !a.is_empty())).map(|(k, _)| k.clone()).collect()
    };
    let manual = filled(&raw.subtitles);
    let auto = filled(&raw.automatic_captions);
    let original = auto.iter().find(|l| l.ends_with("-orig")).or_else(|| auto.iter().find(|l| Some(*l) == raw.language.as_ref()));
    let in_french = |l: &String| l == "fr" || l.starts_with("fr-");
    let french = auto.iter().find(|l| *l == "fr").filter(|_| !manual.iter().any(in_french) && !original.is_some_and(in_french));
    let machine = original.into_iter().chain(french).map(|lang| Track { lang: lang.clone(), auto: true });
    let mut tracks: Vec<Track> = manual.iter().map(|lang| Track { lang: lang.clone(), auto: false }).chain(machine).collect();
    // « live_chat » : messages d'un direct, pas des sous-titres. Le soulignement l'écarte déjà.
    tracks.retain(Track::is_safe);
    tracks
}

fn position(raw: &Raw, format: &RawFormat) -> usize {
    raw.formats.iter().position(|f| std::ptr::eq(f, format)).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raw(json: &str) -> Raw {
        serde_json::from_str(json).unwrap()
    }

    #[test]
    fn youtube_4k() {
        let raw = raw(include_str!("../fixtures/youtube.json"));
        let videos = videos(&raw);
        assert_eq!((videos[0].quality, videos[0].codec, videos[0].format_id.as_str()), (2160, "AV1", "401"));
        let hd: Vec<_> = videos.iter().filter(|v| v.quality == 1080).map(|v| (v.codec, v.format_id.as_str(), v.fps)).collect();
        assert_eq!(hd, [("AV1", "399", 60), ("VP9", "303", 60), ("H.264", "299", 60)]);
        assert!(videos.iter().all(|v| !v.has_audio && v.size.is_some()));
        let audios = audios(&raw);
        assert_eq!(audios.iter().map(|a| (a.codec, a.format_id.as_str())).collect::<Vec<_>>(), [("Opus", "251"), ("AAC", "258")]);
    }

    #[test]
    fn old_small_video() {
        let raw = raw(include_str!("../fixtures/youtube_sd.json"));
        assert_eq!(videos(&raw)[0].quality, 240);
        assert_eq!(audios(&raw)[1].format_id, "140");
    }

    #[test]
    fn vimeo_hls_has_estimated_sizes() {
        let raw = raw(include_str!("../fixtures/vimeo_hls.json"));
        let videos = videos(&raw);
        assert_eq!((videos[0].quality, videos[0].codec, videos[0].format_id.as_str()), (1080, "H.264", "1901"));
        assert!(videos[0].size.unwrap() > 5_000_000);
        assert_eq!(audios(&raw)[0].codec, "AAC");
    }

    #[test]
    fn subtitles_are_sorted_by_trust() {
        let list = |json: &str| subtitles(&raw(json)).into_iter().map(|t| (t.lang, t.auto)).collect::<Vec<_>>();
        assert_eq!(
            list(r#"{"subtitles":{"en":[{}],"live_chat":[{}],"vide":[]},"automatic_captions":{"ab":[{}],"en-orig":[{}],"fr":[{}]}}"#),
            [("en".into(), false), ("en-orig".into(), true), ("fr".into(), true)]
        );
        assert_eq!(list(r#"{"subtitles":{"fr-FR":[{}]},"automatic_captions":{"fr":[{}]}}"#), [("fr-FR".into(), false)]);
        assert_eq!(list(r#"{"subtitles":null}"#), []);
    }

    #[test]
    fn chapters_follow_each_other() {
        let list = raw(
            r#"{"duration":100,"chapters":[{"start_time":40,"end_time":60,"title":" Deux "},{"start_time":0,"title":"Un"},{"start_time":40.2,"title":"Doublon"},{"start_time":70},{"title":"Sans temps"}]}"#,
        );
        let list: Vec<_> = chapters(&list).into_iter().map(|c| (c.title, c.start, c.end)).collect();
        assert_eq!(list, [("Un".into(), 0.0, 40.0), ("Deux".into(), 40.0, 70.0), ("Chapitre 3".into(), 70.0, 100.0)]);
        assert!(chapters(&raw(r#"{"duration":9,"chapters":[{"start_time":0,"title":"Seul"}]}"#)).is_empty());
        assert!(chapters(&raw(r#"{"chapters":null}"#)).is_empty());
    }

    #[test]
    fn quality_names() {
        assert_eq!(quality(1920, 1080), 1080);
        assert_eq!(quality(1080, 1920), 1080);
        assert_eq!(quality(1920, 804), 1080);
        assert_eq!(quality(854, 480), 480);
        assert_eq!(quality(1440, 1080), 1080);
        assert_eq!(quality(7680, 4320), 4320);
    }

    #[test]
    fn original_language_wins_and_mixed_streams_are_a_fallback() {
        let dubbed = raw(r#"{"formats":[
            {"format_id":"251-0","vcodec":"none","acodec":"opus","abr":140,"language_preference":-1},
            {"format_id":"251-1","vcodec":"none","acodec":"opus","abr":120,"language_preference":10}]}"#);
        assert_eq!(audios(&dubbed)[0].format_id, "251-1");
        let mixed = raw(r#"{"formats":[{"format_id":"http-720p","vcodec":"avc1.x","acodec":"mp4a.40.2","width":1280,"height":720}]}"#);
        assert!(videos(&mixed)[0].has_audio);
    }

    #[test]
    fn protected_and_unsafe_formats_are_ignored() {
        let raw = raw(r#"{"formats":[
            {"format_id":"1","vcodec":"avc1","acodec":"none","width":1280,"height":720,"has_drm":true},
            {"format_id":"a+b","vcodec":"avc1","acodec":"none","width":1280,"height":720}]}"#);
        assert!(videos(&raw).is_empty());
    }
}
