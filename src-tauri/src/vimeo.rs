//! Lecture des infos publiques de Vimeo.
//!
//! yt-dlp exige un compte connecté pour les pages vimeo.com. Le lecteur public, lui, décrit la
//! vidéo à qui la demande : on lit cette description, puis yt-dlp télécharge le flux annoncé.
//! Une vidéo dont l'auteur limite l'accès, ou protégée par DRM, est refusée ici, sans contournement.

use serde_json::Value;

use crate::{failure::Failure, http, locales::t, media::RawChapter};

pub struct Player {
    pub stream: String,
    pub title: String,
    pub author: Option<String>,
    pub duration: Option<f64>,
    pub thumbnail: Option<String>,
    pub chapters: Vec<RawChapter>,
}

/// `https://vimeo.com/123` ou `https://vimeo.com/123/code` devient l'adresse du lecteur.
fn config_url(url: &str) -> Option<String> {
    let mut parts = url.strip_prefix("https://vimeo.com/")?.split('/');
    let id = parts.next().filter(|id| !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()))?;
    Some(match parts.next() {
        Some(hash) => format!("https://player.vimeo.com/video/{id}/config?h={hash}"),
        None => format!("https://player.vimeo.com/video/{id}/config"),
    })
}

pub fn player(url: &str) -> Result<Player, Failure> {
    let address = config_url(url).ok_or_else(|| Failure::new(t().vimeo_incomplete))?;
    let mut response = http::agent().get(&address).call().map_err(|error| match error {
        ureq::Error::StatusCode(401 | 403) => Failure::account(t().vimeo_restricted),
        ureq::Error::StatusCode(404 | 410) => Failure::new(t().vimeo_not_found),
        ureq::Error::StatusCode(429) => Failure::new(t().too_many),
        ureq::Error::StatusCode(code) => Failure::new((t().vimeo_code)(code)),
        other => {
            eprintln!("vimeo : {other:?}");
            Failure::new(t().vimeo_offline)
        }
    })?;
    let config: Value = response
        .body_mut()
        .read_to_string()
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .ok_or_else(|| Failure::new(t().vimeo_unreadable))?;
    parse(&config)
}

fn parse(config: &Value) -> Result<Player, Failure> {
    let request = &config["request"];
    if !request["drm"].is_null() {
        return Err(Failure::new(t().drm));
    }
    let hls = &request["files"]["hls"];
    let cdns = &hls["cdns"];
    let cdn =
        hls["default_cdn"].as_str().map(|name| &cdns[name]).filter(|cdn| !cdn.is_null()).or_else(|| cdns.as_object()?.values().next());
    let stream = cdn
        .and_then(|cdn| cdn["avc_url"].as_str().or_else(|| cdn["url"].as_str()))
        .filter(|url| url.starts_with("https://"))
        .ok_or_else(|| Failure::new(t().vimeo_no_stream))?;
    let video = &config["video"];
    let text = |value: &Value| value.as_str().filter(|s| !s.is_empty()).map(str::to_owned);
    Ok(Player {
        stream: stream.to_owned(),
        title: text(&video["title"]).unwrap_or_else(|| t().vimeo_title.to_owned()),
        author: text(&video["owner"]["name"]),
        duration: video["duration"].as_f64(),
        thumbnail: text(&video["thumbnail_url"]),
        chapters: chapters(config),
    })
}

fn chapters(config: &Value) -> Vec<RawChapter> {
    let list = config["embed"]["chapters"].as_array().into_iter().flatten();
    list.map(|c| RawChapter { title: c["title"].as_str().map(str::to_owned), start_time: c["timecode"].as_f64(), end_time: None }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn builds_the_player_address() {
        assert_eq!(config_url("https://vimeo.com/123").unwrap(), "https://player.vimeo.com/video/123/config");
        assert_eq!(config_url("https://vimeo.com/123/ab12cd").unwrap(), "https://player.vimeo.com/video/123/config?h=ab12cd");
        assert!(config_url("https://vimeo.com/about").is_none());
    }

    #[test]
    fn reads_the_default_stream() {
        let config = json!({
            "video": { "title": "Titre", "duration": 40, "owner": { "name": "Auteur" }, "thumbnail_url": "https://i.vimeocdn.com/x" },
            "embed": { "chapters": [{ "title": "Intro", "timecode": 0 }, { "title": "Suite", "timecode": 12 }] },
            "request": { "files": { "hls": { "default_cdn": "b", "cdns": { "a": { "url": "https://a" }, "b": { "avc_url": "https://b", "url": "https://c" } } } } }
        });
        let player = parse(&config).ok().unwrap();
        assert_eq!((player.stream.as_str(), player.title.as_str(), player.duration), ("https://b", "Titre", Some(40.0)));
        assert_eq!(player.chapters.iter().map(|c| c.start_time).collect::<Vec<_>>(), [Some(0.0), Some(12.0)]);
    }

    #[test]
    fn refuses_protected_videos() {
        let config = json!({ "request": { "drm": { "asset": "x" }, "files": {} } });
        assert!(parse(&config).err().unwrap().message.contains("DRM"));
    }

    /// Essai réel, à lancer à la main : `cargo test -- --ignored`.
    #[test]
    #[ignore = "demande Internet"]
    fn reads_a_public_video() {
        let player = player("https://vimeo.com/336812686").map_err(|f| f.message).unwrap();
        assert!(player.stream.contains("m3u8"), "{}", player.stream);
    }
}
