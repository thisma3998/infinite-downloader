//! Étape finale : FFmpeg réunit l'image, le son, les sous-titres, la miniature et les infos en un
//! seul passage. Il copie les flux d'origine, et ne convertit que ce qui est demandé.
//!
//! Tous les chemins sont relatifs au dossier de travail du téléchargement.

use std::{fs, path::Path, process::Command};

use base64::{engine::general_purpose::STANDARD, Engine};

use crate::{
    encoders::{self, Encoder},
    http,
    probe::Probe,
    process::hidden,
    subtitles::{Chapter, Clip},
};

pub const COVER: &str = "cover.jpg";
pub const INFOS: &str = "infos.txt";
pub const SUBTITLES: &str = "subtitles.srt";

/// Débit visé, en bits par seconde : celui de la source, traduit dans le codec d'arrivée.
/// Pour un extrait, le fichier commence un peu avant : on mesure sur ce qu'il contient vraiment.
pub fn bitrate(source: &Probe, clip: Option<Clip>, codec: &str) -> u64 {
    let span = clip.map_or(source.duration, |c| c.end - source.start).max(1.0);
    let from = source.video.as_ref().map_or("", |v| v.codec.as_str());
    let reference = source.size * 8.0 / span / encoders::weight(from);
    ((reference * encoders::need(codec)) as u64).clamp(MIN_BITRATE, MAX_BITRATE)
}
pub const MIN_BITRATE: u64 = 150_000;
pub const MAX_BITRATE: u64 = 200_000_000;

#[derive(Clone, Default)]
pub struct Filters {
    /// Image plus petite, si elle dépasse cette qualité.
    pub max_quality: Option<u32>,
    /// Largeur et hauteur du fichier d'origine.
    pub size: (u32, u32),
    /// Vieille vidéo en demi-images.
    pub interlaced: bool,
    /// La source est en HDR : couleurs ramenées à un écran ordinaire.
    pub hdr: bool,
}

impl Filters {
    fn text(&self, encoder: &Encoder) -> String {
        // Les couleurs HDR passent par une image linéaire avant d'être compressées pour un écran SDR.
        const TONEMAP: &str = "zscale=t=linear:npl=100,format=gbrpf32le,zscale=p=bt709,tonemap=hable:desat=0,zscale=t=bt709:m=bt709:r=tv,";
        let mut text = String::new();
        if self.interlaced {
            text.push_str("bwdif=deint=interlaced,");
        }
        // Une image doit avoir des côtés pairs. En AV1, les cartes AMD veulent en plus une largeur multiple
        // de 8, et la complètent sinon avec des colonnes vides.
        let step = if encoder.name == "av1_amf" { 8 } else { 2 };
        if self.max_quality.is_some() || !self.size.0.is_multiple_of(step) || !self.size.1.is_multiple_of(2) {
            // Même règle que `media::quality` : 1920 × 804 est du « 1080p », et une vidéo verticale aussi.
            let short = self.max_quality.unwrap_or(100_000);
            let long = (f64::from(short) * 16.0 / 9.0).ceil() as u32;
            let ratio = format!("min(1,min({long}/max(iw,ih),{short}/min(iw,ih)))");
            text.push_str(&format!("scale=w='{step}*round(iw*{ratio}/{step})':h='2*round(ih*{ratio}/2)':flags=lanczos,"));
        }
        if self.hdr {
            text.push_str(TONEMAP);
        }
        text + "format=" + encoder.pixels
    }
}

pub struct VideoTarget {
    pub encoder: &'static Encoder,
    pub bitrate: u64,
    pub filters: Filters,
}

/// Repères de chapitres du fichier final.
#[derive(Clone, Copy, PartialEq)]
pub enum Marks {
    None,
    /// Écrits dans le fichier d'infos.
    Infos,
    /// Ceux du fichier d'origine.
    Source,
}

pub struct Parts<'a> {
    /// Fichier de l'image, puis celui du son. Le même si la source les contient tous les deux.
    pub video: Option<&'a str>,
    pub audio: Option<&'a str>,
    /// Garder toutes les pistes de son, par exemple les langues d'un film.
    pub all_audio: bool,
    pub convert_video: Option<VideoTarget>,
    pub convert_audio: Option<&'a str>,
    /// Son d'origine sans perte en plus de 16 bits.
    pub deep_audio: bool,
    pub clip: Option<Clip>,
    /// Code de langue à trois lettres du fichier de sous-titres.
    pub subtitles: Option<&'static str>,
    /// Sous-titres du fichier d'origine : numéro du flux et codec d'arrivée.
    pub kept_subtitles: Vec<(usize, &'static str)>,
    pub cover: bool,
    pub infos: bool,
    pub marks: Marks,
    pub ext: &'a str,
}

/// Construit la liste des entrées et leurs numéros.
#[derive(Default)]
struct Inputs {
    args: Vec<String>,
    count: usize,
}

impl Inputs {
    fn add(&mut self, file: &str, clip: Option<Clip>) -> usize {
        // Les temps sont ceux de la vidéo complète, d'où « seek_timestamp ».
        if let Some(clip) = clip {
            self.args.extend(["-seek_timestamp", "1", "-ss"].map(str::to_owned));
            self.args.extend([format!("{:.3}", clip.start), "-t".to_owned(), format!("{:.3}", clip.length())]);
        }
        self.args.extend(["-i".to_owned(), file.to_owned()]);
        self.count += 1;
        self.count - 1
    }
}

pub fn args(parts: &Parts, output: &str) -> Vec<String> {
    let mut inputs = Inputs::default();
    let mut maps: Vec<String> = Vec::new();
    let sound = if parts.all_audio && parts.video.is_some() { "a" } else { "a:0" };
    if let Some(video) = parts.video {
        let at = inputs.add(video, parts.clip);
        // « V » majuscule : une vraie vidéo, pas une pochette.
        maps.push(format!("{at}:V:0"));
        if parts.audio == parts.video {
            maps.push(format!("{at}:{sound}"));
        }
        maps.extend(parts.kept_subtitles.iter().map(|(stream, _)| format!("{at}:{stream}")));
    }
    if let Some(audio) = parts.audio.filter(|a| Some(*a) != parts.video) {
        let at = inputs.add(audio, parts.clip);
        maps.push(format!("{at}:{sound}"));
    }
    let subtitles = parts.subtitles.filter(|_| parts.video.is_some());
    if subtitles.is_some() {
        let at = inputs.add(SUBTITLES, None);
        maps.push(format!("{at}:s:0"));
    }
    let cover = if parts.cover { cover_style(parts.ext) } else { CoverStyle::None };
    if cover == CoverStyle::Picture {
        let at = inputs.add(COVER, None);
        maps.push(format!("{at}:v:0"));
    }
    let infos = (parts.infos || parts.marks == Marks::Infos).then(|| inputs.add(INFOS, None).to_string());

    let mut args: Vec<String> = ["-v", "error", "-y", "-nostats", "-progress", "pipe:1"].map(str::to_owned).to_vec();
    args.append(&mut inputs.args);
    let mut add = |list: &[&str]| args.extend(list.iter().map(|s| (*s).to_owned()));
    for map in &maps {
        add(&["-map", map]);
    }
    let none = "-1".to_owned();
    let marks = match parts.marks {
        Marks::None => "-1",
        Marks::Infos => infos.as_deref().unwrap_or("-1"),
        Marks::Source => "0",
    };
    add(&["-map_metadata", infos.as_ref().filter(|_| parts.infos).unwrap_or(&none), "-map_chapters", marks]);

    if parts.video.is_some() {
        match &parts.convert_video {
            None => add(&["-c:v:0", "copy"]),
            Some(target) => {
                let encoder = target.encoder;
                let rate = target.bitrate.to_string();
                let peak = (target.bitrate * 2).to_string();
                add(&["-filter:v:0", &target.filters.text(encoder), "-c:v:0", encoder.name]);
                add(encoder.args);
                add(&["-b:v:0", &rate]);
                if encoder.capped {
                    add(&["-maxrate:v:0", &peak, "-bufsize:v:0", &peak]);
                }
                // Étiquette attendue par les appareils Apple.
                if encoder.codec == "H.265" && parts.ext == "mp4" {
                    add(&["-tag:v:0", "hvc1"]);
                }
            }
        }
    }
    if parts.audio.is_some() {
        match parts.convert_audio.and_then(|codec| encoders::audio_args(codec, parts.deep_audio)) {
            Some(list) => add(list),
            None => add(&["-c:a", "copy"]),
        }
        // Le son copié commence pile au début de l'extrait, sinon il précéderait l'image.
        if parts.clip.is_some() && parts.convert_audio.is_none() {
            add(&["-copypriorss:a", "0"]);
        }
    }
    for (i, (_, codec)) in parts.kept_subtitles.iter().enumerate().filter(|_| parts.video.is_some()) {
        add(&[&format!("-c:s:{i}"), codec]);
    }
    if let Some(lang) = subtitles {
        add(&["-c:s", if parts.ext == "mp4" { "mov_text" } else { "srt" }, "-metadata:s:s:0", &format!("language={lang}")]);
    }
    match cover {
        CoverStyle::Picture => {
            let at = usize::from(parts.video.is_some());
            add(&[&format!("-c:v:{at}"), "copy", &format!("-disposition:v:{at}"), "attached_pic"]);
        }
        CoverStyle::Attachment => {
            add(&["-attach", COVER, "-metadata:s:t:0", "mimetype=image/jpeg", "-metadata:s:t:0", "filename=cover.jpg"]);
        }
        CoverStyle::Tag | CoverStyle::None => {}
    }
    match parts.ext {
        "mp4" | "m4a" => add(&["-movflags", "+faststart"]),
        "mp3" => add(&["-id3v2_version", "3"]),
        _ => {}
    }
    add(&[output]);
    args
}

/// Sous-titres d'un fichier du PC que le nouveau fichier peut garder. Le nombre laissé de côté suit :
/// les sous-titres en images (Blu-ray, DVD) n'entrent pas dans un MP4.
pub fn keep_subtitles(found: &[(usize, String)], ext: &str) -> (Vec<(usize, &'static str)>, usize) {
    let is_image = |codec: &str| matches!(codec, "hdmv_pgs_subtitle" | "dvd_subtitle" | "dvb_subtitle" | "xsub");
    let kept: Vec<_> = found
        .iter()
        .filter_map(|(stream, codec)| match (ext, codec.as_str()) {
            ("mp4", codec) => (!is_image(codec)).then_some((*stream, "mov_text")),
            ("mkv", "mov_text") => Some((*stream, "srt")),
            ("mkv", _) => Some((*stream, "copy")),
            _ => None,
        })
        .collect();
    let left = found.len() - kept.len();
    (kept, left)
}

#[derive(PartialEq)]
enum CoverStyle {
    /// Image jointe comme une piste.
    Picture,
    /// Fichier joint (MKV).
    Attachment,
    /// Rangée avec les infos (Opus, Ogg).
    Tag,
    None,
}

/// Vrai si ce type de fichier peut contenir une pochette.
pub fn holds_cover(ext: &str) -> bool {
    cover_style(ext) != CoverStyle::None
}

fn cover_style(ext: &str) -> CoverStyle {
    match ext {
        "mp4" | "m4a" | "mp3" | "flac" => CoverStyle::Picture,
        "mkv" | "mka" => CoverStyle::Attachment,
        "opus" | "ogg" => CoverStyle::Tag,
        _ => CoverStyle::None,
    }
}

/// Télécharge la miniature et la met au format JPEG. Faux si elle n'est pas disponible.
pub fn prepare_cover(ffmpeg: &Path, work: &Path, url: &str) -> bool {
    let target = work.join(COVER);
    if target.is_file() {
        return true;
    }
    let source = work.join("cover.src");
    let saved = http::image(url).is_some_and(|bytes| fs::write(&source, bytes).is_ok());
    saved
        && hidden(Command::new(ffmpeg).args(["-v", "error", "-y", "-i"]).arg(&source).args([
            "-vf",
            "scale='min(1280,iw)':-2",
            "-frames:v",
            "1",
            "-update",
            "1",
            "-q:v",
            "3",
        ]))
        .arg(&target)
        .status()
        .is_ok_and(|s| s.success())
}

/// Sort la pochette d'une musique du PC, pour la ranger dans le nouveau fichier.
pub fn extract_cover(ffmpeg: &Path, work: &Path, file: &str, stream: usize) -> bool {
    hidden(Command::new(ffmpeg).args(["-v", "error", "-y", "-i", file, "-map", &format!("0:{stream}")]).args([
        "-frames:v",
        "1",
        "-update",
        "1",
        "-q:v",
        "2",
    ]))
    .arg(work.join(COVER))
    .status()
    .is_ok_and(|s| s.success())
}

/// Écrit les infos et les chapitres dans le format de FFmpeg.
pub fn write_infos(work: &Path, tags: &[(String, String)], chapters: &[Chapter], cover_for: Option<&str>) -> std::io::Result<()> {
    let safe =
        |value: &str| -> String { value.chars().flat_map(|c| if "=;#\\\n".contains(c) { vec!['\\', c] } else { vec![c] }).collect() };
    let mut text = String::from(";FFMETADATA1\n");
    for (key, value) in tags {
        text.push_str(&format!("{key}={}\n", safe(value)));
    }
    if cover_for.is_some_and(|ext| cover_style(ext) == CoverStyle::Tag) {
        text.push_str(&format!("METADATA_BLOCK_PICTURE={}\n", safe(&STANDARD.encode(picture_block(&fs::read(work.join(COVER))?)))));
    }
    for chapter in chapters {
        let ms = |seconds: f64| (seconds * 1000.0).round() as u64;
        text.push_str(&format!("[CHAPTER]\nTIMEBASE=1/1000\nSTART={}\nEND={}\n", ms(chapter.start), ms(chapter.end)));
        text.push_str(&format!("title={}\n", safe(&chapter.title)));
    }
    fs::write(work.join(INFOS), text)
}

/// Repères utiles dans l'extrait, comptés depuis son début.
pub fn clip_chapters(chapters: &[Chapter], clip: Option<Clip>) -> Vec<Chapter> {
    let Some(clip) = clip else { return chapters.to_vec() };
    chapters
        .iter()
        .map(|c| Chapter { title: c.title.clone(), start: c.start.max(clip.start) - clip.start, end: c.end.min(clip.end) - clip.start })
        .filter(|c| c.end > c.start)
        .collect()
}

/// Pochette telle que l'attendent Opus et Vorbis (même structure que dans un FLAC).
fn picture_block(jpeg: &[u8]) -> Vec<u8> {
    const MIME: &[u8] = b"image/jpeg";
    let mut block = Vec::with_capacity(jpeg.len() + 42);
    let number = |out: &mut Vec<u8>, n: usize| out.extend((n as u32).to_be_bytes());
    number(&mut block, 3); // pochette de face
    number(&mut block, MIME.len());
    block.extend(MIME);
    // Description vide, puis largeur, hauteur, profondeur et palette : zéro, le lecteur lit l'image.
    for _ in 0..5 {
        number(&mut block, 0);
    }
    number(&mut block, jpeg.len());
    block.extend(jpeg);
    block
}

/// Position atteinte, en secondes, d'après une ligne « out_time_us=… ».
pub fn position(line: &str) -> Option<f64> {
    line.trim().strip_prefix("out_time_us=")?.parse::<f64>().ok().map(|us| (us / 1e6).max(0.0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::probe::Video;

    fn parts<'a>() -> Parts<'a> {
        Parts {
            video: Some("v.webm"),
            audio: Some("a.webm"),
            all_audio: false,
            convert_video: None,
            convert_audio: None,
            deep_audio: false,
            clip: None,
            subtitles: None,
            kept_subtitles: Vec::new(),
            cover: false,
            infos: false,
            marks: Marks::None,
            ext: "mkv",
        }
    }
    fn line(parts: &Parts) -> String {
        args(parts, "out").join(" ")
    }
    fn encoder(codec: &str) -> &'static Encoder {
        encoders::tests::processor(codec)
    }

    #[test]
    fn original_streams_are_copied() {
        let line = line(&parts());
        assert!(line.contains("-i v.webm -i a.webm -map 0:V:0 -map 1:a:0"), "{line}");
        assert!(line.contains("-c:v:0 copy -c:a copy"), "{line}");
    }

    #[test]
    fn everything_at_once() {
        let line = line(&Parts {
            convert_video: Some(VideoTarget { encoder: encoder("H.265"), bitrate: 1000, filters: Filters::default() }),
            convert_audio: Some("AAC"),
            clip: Some(Clip { start: 10.5, end: 20.0 }),
            subtitles: Some("fra"),
            cover: true,
            infos: true,
            ext: "mp4",
            ..parts()
        });
        assert!(line.contains("-seek_timestamp 1 -ss 10.500 -t 9.500 -i v.webm -seek_timestamp 1 -ss 10.500 -t 9.500 -i a.webm -i subtitles.srt -i cover.jpg -i infos.txt"), "{line}");
        assert!(line.contains("-map 0:V:0 -map 1:a:0 -map 2:s:0 -map 3:v:0 -map_metadata 4"), "{line}");
        assert!(line.contains("-b:v:0 1000 -maxrate:v:0 2000") && line.contains("hvc1") && line.contains("mov_text"), "{line}");
        assert!(line.contains("-disposition:v:1 attached_pic"), "{line}");
    }

    #[test]
    fn covers_follow_the_container() {
        let audio = |ext| Parts { video: None, cover: true, ext, ..parts() };
        assert!(line(&audio("mp3")).contains("-disposition:v:0 attached_pic -id3v2_version 3"));
        assert!(!line(&audio("wav")).contains("cover") && !line(&audio("opus")).contains("cover"));
        assert!(line(&Parts { cover: true, ..parts() }).contains("-attach cover.jpg"));
    }

    #[test]
    fn mixed_streams_and_hdr() {
        let line = line(&Parts {
            video: Some("m.mp4"),
            audio: Some("m.mp4"),
            convert_video: Some(VideoTarget {
                encoder: encoder("AV1"),
                bitrate: 1000,
                filters: Filters { hdr: true, ..Filters::default() },
            }),
            ..parts()
        });
        assert!(line.contains("-i m.mp4 -map 0:V:0 -map 0:a:0") && line.contains("tonemap"), "{line}");
        assert!(!line.contains("-maxrate"), "{line}");
    }

    #[test]
    fn bitrate_follows_the_source() {
        let source = Probe {
            duration: 100.0,
            size: 12_500_000.0,
            video: Some(Video { codec: "VP9".into(), ..Video::default() }),
            ..Probe::default()
        };
        assert_eq!(bitrate(&source, None, "H.264"), 2_200_000);
        let clip = Probe { start: 298.0, duration: 320.0, size: 2_750_000.0, ..source };
        assert_eq!(bitrate(&clip, Some(Clip { start: 300.0, end: 320.0 }), "H.265"), 1_600_000);
    }

    #[test]
    fn copied_sound_starts_with_the_clip() {
        let clip = Some(Clip { start: 20.0, end: 50.0 });
        assert!(line(&Parts { clip, ..parts() }).contains("-c:a copy -copypriorss:a 0"));
    }

    #[test]
    fn a_film_keeps_its_languages() {
        let (kept, left) = keep_subtitles(&[(3, "subrip".into()), (4, "hdmv_pgs_subtitle".into())], "mp4");
        assert_eq!((kept.as_slice(), left), ([(3, "mov_text")].as_slice(), 1));
        assert_eq!(keep_subtitles(&[(3, "mov_text".into()), (4, "hdmv_pgs_subtitle".into())], "mkv"), (vec![(3, "srt"), (4, "copy")], 0));
        assert_eq!(keep_subtitles(&[(3, "subrip".into())], "mp3").1, 1);
        let film = Parts {
            video: Some("C:\\f.mkv"),
            audio: Some("C:\\f.mkv"),
            all_audio: true,
            kept_subtitles: kept,
            marks: Marks::Source,
            ext: "mp4",
            ..parts()
        };
        let line = line(&film);
        assert!(line.contains("-i C:\\f.mkv -map 0:V:0 -map 0:a -map 0:3 -map_metadata -1 -map_chapters 0"), "{line}");
        assert!(line.contains("-c:s:0 mov_text"), "{line}");
    }

    #[test]
    fn filters() {
        let size = |w, h| Filters { size: (w, h), ..Filters::default() }.text(encoder("H.265"));
        assert_eq!((size(1920, 1080).as_str(), size(853, 480).starts_with("scale=w='2*round")), ("format=yuv420p", true));
        let all = Filters { max_quality: Some(720), size: (1920, 1080), interlaced: true, hdr: true }.text(encoder("H.265"));
        assert!(all.starts_with("bwdif=deint=interlaced,scale=w='2*round(iw*min(1,min(1280/max(iw,ih),720/min(iw,ih)))/2)'"), "{all}");
        assert!(all.contains("tonemap") && all.ends_with(",format=yuv420p"), "{all}");
    }

    #[test]
    fn infos_are_escaped() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join(COVER), [1, 2, 3]).unwrap();
        let tags = [("title".to_owned(), "a=b;c#d\\e".to_owned())];
        let chapters = [Chapter { title: "Un;".into(), start: 1.5, end: 20.0 }];
        write_infos(dir.path(), &tags, &chapters, Some("opus")).unwrap();
        let text = fs::read_to_string(dir.path().join(INFOS)).unwrap();
        assert!(text.contains("title=a\\=b\\;c\\#d\\\\e\n"), "{text}");
        assert!(text.contains("METADATA_BLOCK_PICTURE=AAAAAw"), "{text}");
        assert!(text.ends_with("[CHAPTER]\nTIMEBASE=1/1000\nSTART=1500\nEND=20000\ntitle=Un\\;\n"), "{text}");
        write_infos(dir.path(), &tags, &[], Some("mp3")).unwrap();
        assert!(!fs::read_to_string(dir.path().join(INFOS)).unwrap().contains("PICTURE"));
    }

    #[test]
    fn chapters_follow_the_clip() {
        let all = [Chapter { title: "A".into(), start: 0.0, end: 10.0 }, Chapter { title: "B".into(), start: 10.0, end: 30.0 }];
        let cut = clip_chapters(&all, Some(Clip { start: 12.0, end: 20.0 }));
        assert_eq!(cut, [Chapter { title: "B".into(), start: 0.0, end: 8.0 }]);
        assert_eq!(clip_chapters(&all, None), all);
    }

    #[test]
    fn progress_lines() {
        assert_eq!(position("out_time_us=2500000\r"), Some(2.5));
        assert_eq!(position("out_time_us=N/A"), None);
        assert_eq!(position("speed=2x"), None);
    }
}
