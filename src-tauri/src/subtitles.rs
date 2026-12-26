//! Sous-titres : langues proposées et découpe au format SRT.

use serde::{Deserialize, Serialize};

/// Extrait demandé, en secondes depuis le début de la vidéo.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Clip {
    pub start: f64,
    pub end: f64,
}

impl Clip {
    pub fn length(&self) -> f64 {
        self.end - self.start
    }
}

/// Chapitre d'une vidéo, en secondes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Chapter {
    pub title: String,
    pub start: f64,
    pub end: f64,
}

/// Une piste proposée par le site.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Track {
    /// Code de yt-dlp : « fr », « en-orig »…
    pub lang: String,
    /// Créée par une machine : reconnaissance vocale ou traduction.
    pub auto: bool,
}

impl Track {
    pub fn is_safe(&self) -> bool {
        self.lang.starts_with(|c: char| c.is_ascii_alphabetic())
            && self.lang.len() <= 24
            && self.lang.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
    }

    /// Code à trois lettres attendu par les lecteurs vidéo.
    pub fn iso(&self) -> &'static str {
        match self.lang.split('-').next().unwrap_or("") {
            "fr" => "fra",
            "en" => "eng",
            "es" => "spa",
            "de" => "deu",
            "it" => "ita",
            "pt" => "por",
            "nl" => "nld",
            "pl" => "pol",
            "ru" => "rus",
            "uk" => "ukr",
            "tr" => "tur",
            "ar" => "ara",
            "he" | "iw" => "heb",
            "hi" => "hin",
            "ja" => "jpn",
            "ko" => "kor",
            "zh" => "zho",
            _ => "und",
        }
    }
}

/// Garde les répliques de l'extrait et recale leur temps sur son début.
/// Fait ici plutôt que par FFmpeg : une réplique à cheval sur le début y décalerait toute la vidéo.
pub fn cut(srt: &str, clip: Clip) -> String {
    let mut out = String::new();
    let mut count = 0;
    for block in srt.replace("\r\n", "\n").split("\n\n") {
        let mut lines = block.trim_matches('\n').lines().skip_while(|l| !l.contains("-->"));
        let Some((from, to)) = lines.next().and_then(|l| l.split_once("-->")) else { continue };
        let (Some(from), Some(to)) = (seconds(from), seconds(to)) else { continue };
        let (from, to) = (from.max(clip.start) - clip.start, to.min(clip.end) - clip.start);
        let text = lines.collect::<Vec<_>>().join("\n");
        if to <= from || text.trim().is_empty() {
            continue;
        }
        count += 1;
        out.push_str(&format!("{count}\n{} --> {}\n{text}\n\n", stamp(from), stamp(to)));
    }
    out
}

/// « 00:01:02,500 »
fn seconds(text: &str) -> Option<f64> {
    let text = text.split_whitespace().next()?.replace(',', ".");
    text.split(':').try_fold(0.0, |total, part| Some(total * 60.0 + part.parse::<f64>().ok()?))
}

fn stamp(seconds: f64) -> String {
    let ms = (seconds * 1000.0).round() as u64;
    format!("{:02}:{:02}:{:02},{:03}", ms / 3_600_000, ms / 60_000 % 60, ms / 1000 % 60, ms % 1000)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cues_follow_the_clip() {
        let srt = "1\r\n00:00:01,000 --> 00:00:02,000\r\navant\r\n\r\n2\r\n00:00:09,000 --> 00:00:12,500\r\nà cheval\r\nsur deux lignes\r\n\r\n3\r\n00:00:19,000 --> 00:00:25,000\r\nfin\r\n\r\n4\r\n00:01:00,000 --> 00:01:01,000\r\naprès\r\n";
        assert_eq!(
            cut(srt, Clip { start: 10.0, end: 20.0 }),
            "1\n00:00:00,000 --> 00:00:02,500\nà cheval\nsur deux lignes\n\n2\n00:00:09,000 --> 00:00:10,000\nfin\n\n"
        );
    }

    #[test]
    fn languages() {
        let track = |lang: &str| Track { lang: lang.into(), auto: true };
        assert_eq!(track("en-orig").iso(), "eng");
        assert_eq!(track("xx").iso(), "und");
        assert!(track("zh-Hans").is_safe());
        assert!(!track("--exec").is_safe() && !track(".*").is_safe() && !track("").is_safe());
    }
}
