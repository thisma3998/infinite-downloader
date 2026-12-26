//! Règle de format d'une playlist : un seul choix, appliqué à chaque vidéo au moment de la télécharger.
//!
//! Même logique que `src/core/format.ts` pour une vidéo seule : jamais de conversion si le site
//! fournit déjà le codec voulu, sinon on part du flux le plus riche.

use serde::{Deserialize, Serialize};

use crate::{
    encoders,
    locales::t,
    media::{AudioOption, VideoOption},
    store::Kind,
};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Rule {
    pub kind: Kind,
    /// Absent : la meilleure.
    pub max_quality: Option<u32>,
    /// Absent : codec d'origine, sans conversion.
    pub video_codec: Option<String>,
    pub audio_codec: Option<String>,
    /// Miniature et infos rangées dans le fichier.
    pub embed: bool,
    /// Fichiers numérotés dans l'ordre de la playlist.
    pub number: bool,
}

impl Rule {
    pub fn is_valid(&self) -> bool {
        self.video_codec.as_deref().is_none_or(encoders::is_video)
            && self.audio_codec.as_deref().is_none_or(|c| encoders::audio_args(c, false).is_some())
            && self.max_quality.is_none_or(|q| (100..=4320).contains(&q))
    }

    /// « MP3 » ou « 1080p au maximum, H.264 et AAC », en attendant de connaître chaque vidéo.
    pub fn label(&self) -> String {
        let words = t();
        let video = self.video_codec.as_deref().unwrap_or(words.original_codec);
        let audio = self.audio_codec.as_deref().unwrap_or(words.original_codec);
        let quality = self.max_quality.map_or(words.best_quality.to_owned(), words.up_to);
        match self.kind {
            Kind::Audio => self.audio_codec.clone().unwrap_or_else(|| words.original_sound.to_owned()),
            Kind::Video => format!("{quality}, {video}, {}", words.without_sound),
            Kind::Both if video == audio => format!("{quality}, {}", words.original_codecs),
            Kind::Both => format!("{quality}, {}", (words.both_codecs)(video, audio)),
        }
    }
}

#[derive(Debug, PartialEq)]
pub struct Chosen {
    pub kind: Kind,
    pub video: Option<VideoOption>,
    pub audio: Option<AudioOption>,
    pub convert_video: Option<String>,
    pub convert_audio: Option<String>,
    pub ext: &'static str,
    pub label: String,
}

/// Rien si la vidéo n'a pas ce que la règle demande (du son, par exemple).
pub fn choose(videos: &[VideoOption], audios: &[AudioOption], rule: &Rule) -> Option<Chosen> {
    // Sans image, une « vidéo et audio » devient un simple son.
    let kind = if rule.kind == Kind::Both && videos.is_empty() { Kind::Audio } else { rule.kind };
    let (video, convert_video) = if kind == Kind::Audio { (None, None) } else { pick_video(videos, rule)? };
    let mixed = video.as_ref().is_some_and(|v| v.has_audio);
    let (audio, convert_audio) = match kind {
        Kind::Video => (None, None),
        _ if mixed => (None, None),
        Kind::Audio => pick_audio(audios, rule).map(|(a, c)| (Some(a), c))?,
        Kind::Both => pick_audio(audios, rule).map_or((None, None), |(a, c)| (Some(a), c)),
    };
    let video_codec = convert_video.as_deref().or(video.as_ref().map(|v| v.codec));
    let audio_codec = convert_audio.as_deref().or(audio.as_ref().map(|a| a.codec));
    let ext = extension(video_codec, audio_codec);
    let label = label(ext, video.as_ref(), convert_video.as_deref(), audio_codec, kind);
    Some(Chosen { kind, video, audio, convert_video, convert_audio, ext, label })
}

type Picked = (Option<VideoOption>, Option<String>);

fn pick_video(videos: &[VideoOption], rule: &Rule) -> Option<Picked> {
    let limit = rule.max_quality.unwrap_or(u32::MAX);
    let smallest = videos.iter().map(|v| v.quality).min()?;
    let quality = videos.iter().map(|v| v.quality).filter(|q| *q <= limit).max().unwrap_or(smallest);
    let same: Vec<&VideoOption> = videos.iter().filter(|v| v.quality == quality).collect();
    let Some(wanted) = &rule.video_codec else { return Some((same.first().map(|v| (*v).clone()), None)) };
    if let Some(ready) = same.iter().find(|v| v.codec == wanted && !v.hdr) {
        return Some((Some((*ready).clone()), None));
    }
    let richest = same.into_iter().max_by_key(|v| (!v.hdr, v.detail.unwrap_or(0)))?;
    Some((Some(richest.clone()), Some(wanted.clone())))
}

fn pick_audio(audios: &[AudioOption], rule: &Rule) -> Option<(AudioOption, Option<String>)> {
    let first = audios.first()?.clone();
    let Some(wanted) = &rule.audio_codec else { return Some((first, None)) };
    match audios.iter().find(|a| a.codec == wanted) {
        Some(ready) => Some((ready.clone(), None)),
        None => Some((first, Some(wanted.clone()))),
    }
}

fn extension(video: Option<&str>, audio: Option<&str>) -> &'static str {
    match (video, audio) {
        (None, Some("Opus")) => "opus",
        (None, Some("MP3")) => "mp3",
        (None, Some("Vorbis")) => "ogg",
        (None, Some("FLAC")) => "flac",
        (None, Some("WAV")) => "wav",
        (None, _) => "m4a",
        (Some("H.264" | "H.265" | "AV1"), None | Some("AAC" | "MP3")) => "mp4",
        _ => "mkv",
    }
}

fn label(ext: &str, video: Option<&VideoOption>, converted: Option<&str>, audio: Option<&str>, kind: Kind) -> String {
    let ext = ext.to_uppercase();
    let words = t();
    let Some(video) = video else { return format!("{ext}, {}", words.audio_only) };
    let hdr = if video.hdr && converted.is_none() { " HDR" } else { "" };
    let codec = format!("{}{hdr}", converted.unwrap_or(video.codec));
    let start = format!("{ext}, {}p", video.quality);
    match audio {
        Some(audio) => format!("{start}, {}", (words.both_codecs)(&codec, audio)),
        None if kind == Kind::Video => format!("{start}, {codec}, {}", words.without_sound),
        None => format!("{start}, {codec}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn video(quality: u32, codec: &'static str, id: &str, detail: u64, hdr: bool) -> VideoOption {
        VideoOption { format_id: id.into(), quality, fps: 30, codec, hdr, size: Some(detail), detail: Some(detail), has_audio: false }
    }
    fn audio(codec: &'static str, id: &str) -> AudioOption {
        AudioOption { format_id: id.into(), codec, bitrate: Some(128), size: Some(10) }
    }
    fn rule(kind: Kind, max: Option<u32>, v: Option<&str>, a: Option<&str>) -> Rule {
        Rule { kind, max_quality: max, video_codec: v.map(Into::into), audio_codec: a.map(Into::into), embed: true, number: true }
    }
    fn run(rule: &Rule) -> Chosen {
        let videos = [
            video(2160, "AV1", "401", 100, false),
            video(2160, "VP9", "315", 150, false),
            video(2160, "AV1", "701", 900, true),
            video(1080, "AV1", "399", 60, false),
            video(1080, "H.264", "299", 50, false),
        ];
        choose(&videos, &[audio("Opus", "251"), audio("AAC", "140")], rule).unwrap()
    }
    fn ids(c: &Chosen) -> (Option<&str>, Option<&str>) {
        (c.video.as_ref().map(|v| v.format_id.as_str()), c.audio.as_ref().map(|a| a.format_id.as_str()))
    }

    #[test]
    fn music() {
        let c = run(&rule(Kind::Audio, None, None, Some("MP3")));
        assert_eq!(
            (ids(&c), c.convert_audio.as_deref(), c.ext, c.label.as_str()),
            ((None, Some("251")), Some("MP3"), "mp3", "MP3, audio seul")
        );
        assert_eq!(run(&rule(Kind::Audio, None, None, None)).ext, "opus");
    }

    #[test]
    fn no_conversion_when_the_site_has_the_codec() {
        let c = run(&rule(Kind::Both, Some(1080), Some("H.264"), Some("AAC")));
        assert_eq!((ids(&c), &c.convert_video, &c.convert_audio, c.ext), ((Some("299"), Some("140")), &None, &None, "mp4"));
        assert_eq!(c.label, "MP4, 1080p, H.264 et AAC");
    }

    #[test]
    fn converts_from_the_richest_stream_without_hdr() {
        let c = run(&rule(Kind::Both, None, Some("H.264"), Some("AAC")));
        assert_eq!((ids(&c).0, c.convert_video.as_deref()), (Some("315"), Some("H.264")));
    }

    #[test]
    fn original_codecs_and_smaller_videos() {
        let c = run(&rule(Kind::Both, None, None, None));
        assert_eq!((ids(&c), c.ext), ((Some("401"), Some("251")), "mkv"));
        // Aucune qualité assez petite : la plus petite disponible.
        assert_eq!(run(&rule(Kind::Video, Some(480), None, None)).label, "MP4, 1080p, AV1, sans le son");
    }

    #[test]
    fn missing_streams() {
        assert!(choose(&[video(720, "H.264", "1", 1, false)], &[], &rule(Kind::Audio, None, None, Some("MP3"))).is_none());
        assert_eq!(choose(&[], &[audio("AAC", "1")], &rule(Kind::Both, None, None, None)).unwrap().ext, "m4a");
        let silent = choose(&[video(720, "H.264", "1", 1, false)], &[], &rule(Kind::Both, None, None, Some("AAC"))).unwrap();
        assert_eq!((silent.audio, silent.ext), (None, "mp4"));
    }

    #[test]
    fn labels() {
        assert_eq!(rule(Kind::Audio, None, None, Some("MP3")).label(), "MP3");
        assert_eq!(rule(Kind::Both, None, None, None).label(), "Meilleure qualité, codecs d'origine");
        assert_eq!(rule(Kind::Both, Some(1080), Some("H.264"), Some("AAC")).label(), "1080p au maximum, H.264 et AAC");
        assert!(!rule(Kind::Both, None, Some("DivX"), None).is_valid());
    }
}
