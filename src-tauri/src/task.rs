//! Déroulement d'un téléchargement : récupérer les flux, puis assembler et convertir.
//!
//! Un fichier du PC saute la première étape : il est lu là où il se trouve, sans être modifié.
//!
//! Tout se passe dans un dossier caché `.infinite-<numéro>`, à l'intérieur du dossier choisi.
//! Le fichier n'apparaît sous son vrai nom qu'une fois complet. À la reprise, yt-dlp y retrouve
//! ce qui est déjà téléchargé, et une conversion interrompue recommence sans rien retélécharger.

use std::{
    cell::Cell,
    fs,
    io::{BufRead, BufReader, Read},
    os::windows::ffi::OsStrExt,
    path::{Path, PathBuf},
    process::Command,
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex, MutexGuard,
    },
    thread,
    time::Instant,
};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};
use windows_sys::Win32::Storage::FileSystem::{SetFileAttributesW, FILE_ATTRIBUTE_HIDDEN};

use crate::{
    analyze,
    assemble::{self, Filters, Marks, Parts, VideoTarget},
    encoders, engines,
    failure::{explain, Failure},
    locales::t,
    names,
    pace::Pace,
    probe::{self, Probe},
    process::{self, JobHandle},
    progress::{self, Progress},
    queue::Queue,
    rules,
    settings::Current,
    store::{Job, Kind, Phase, Request},
    subtitles::{self, Chapter, Clip},
    vimeo,
};

/// Options fixes de chaque téléchargement.
pub const FETCH: [&str; 12] = [
    "--newline",
    "--progress",
    "--no-simulate",
    "--no-mtime",
    "--fixup",
    "never",
    "--progress-delta",
    "0.3",
    "--progress-template",
    progress::DOWNLOAD,
    "--print",
    progress::START,
];

/// Écrit quand tous les flux sont là : la reprise passe alors directement à l'assemblage.
const FETCHED: &str = "fetched.json";

/// Un téléchargement en cours, que l'on peut arrêter depuis un autre fil.
#[derive(Default)]
pub struct Run {
    /// Fichier du PC : rien à télécharger.
    pub local: bool,
    stopped: AtomicBool,
    fetched: AtomicBool,
    process: Mutex<Option<JobHandle>>,
}

impl Run {
    pub fn new(local: bool) -> Self {
        Self { local, ..Self::default() }
    }
    fn process(&self) -> MutexGuard<'_, Option<JobHandle>> {
        self.process.lock().unwrap_or_else(|e| e.into_inner())
    }
    pub fn stop(&self) {
        self.stopped.store(true, Ordering::SeqCst);
        if let Some(process) = self.process().as_ref() {
            process.kill();
        }
    }
    pub fn is_stopped(&self) -> bool {
        self.stopped.load(Ordering::SeqCst)
    }
    /// Une fois les flux récupérés, la place est libre pour le téléchargement suivant.
    pub fn is_downloading(&self) -> bool {
        !self.local && !self.fetched.load(Ordering::SeqCst)
    }

    /// Lance un moteur, relaie chaque ligne de sa sortie, et rend ses erreurs s'il échoue.
    fn follow(&self, command: &mut Command, discreet: bool, mut on_line: impl FnMut(&str)) -> Result<(), Failed> {
        let mut child = {
            let mut slot = self.process();
            if self.is_stopped() {
                return Err(Failed::Stopped);
            }
            let (child, process) = process::spawn(command, discreet).map_err(|e| Failed::Error(format!("ERROR: {e}")))?;
            *slot = Some(process);
            child
        };
        let stderr = child.stderr.take();
        let errors = thread::spawn(move || {
            let mut bytes = Vec::new();
            if let Some(mut pipe) = stderr {
                let _ = pipe.read_to_end(&mut bytes);
            }
            String::from_utf8_lossy(&bytes).into_owned()
        });
        if let Some(pipe) = child.stdout.take() {
            for line in BufReader::new(pipe).split(b'\n').map_while(Result::ok) {
                if self.is_stopped() {
                    break;
                }
                on_line(&String::from_utf8_lossy(&line));
            }
        }
        let status = child.wait();
        let errors = errors.join().unwrap_or_default();
        *self.process() = None;
        if self.is_stopped() {
            Err(Failed::Stopped)
        } else if status.is_ok_and(|s| s.success()) {
            Ok(())
        } else {
            Err(Failed::Error(errors))
        }
    }
}

enum Failed {
    Stopped,
    /// Échec d'un encodeur de la carte graphique.
    Gpu(String),
    Error(String),
}

pub struct Finished {
    pub file: PathBuf,
    pub note: Option<String>,
}

/// Fichiers récupérés, dans le dossier de travail. Pour un fichier du PC : son emplacement.
#[derive(Default, Serialize, Deserialize)]
struct Fetched {
    video: Option<String>,
    audio: Option<String>,
}

impl Fetched {
    fn local(request: &Request) -> Self {
        let file = |wanted: &Option<String>| wanted.as_ref().map(|_| request.url.clone());
        Self { video: file(&request.video_format), audio: file(&request.audio_format) }
    }
}

pub fn work_dir(job: &Job) -> PathBuf {
    job.request.dir.join(format!(".infinite-{}", job.id))
}

fn hide(path: &Path) {
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    // SAFETY : texte terminé par zéro, valide pendant l'appel. Un échec est sans conséquence.
    unsafe { SetFileAttributesW(wide.as_ptr(), FILE_ATTRIBUTE_HIDDEN) };
}

pub fn execute(app: &AppHandle, job: &Job, run: &Run) -> Result<Finished, Failure> {
    let chosen;
    let job = if job.request.is_open() {
        chosen = Job { request: choose_format(app, job, run)?, ..job.clone() };
        &chosen
    } else {
        job
    };
    let work = work_dir(job);
    fs::create_dir_all(&work).map_err(|_| Failure::new((t().folder_unreachable)(&job.request.dir.to_string_lossy())))?;
    hide(&work);
    let fetched = if job.request.is_local() {
        Fetched::local(&job.request)
    } else {
        match already_fetched(&work) {
            Some(fetched) => fetched,
            None => fetch(app, job, run, &work)?,
        }
    };
    run.fetched.store(true, Ordering::SeqCst);
    let queue = app.state::<Queue>();
    queue.report(app, job.id, |job| {
        job.percent = 100.0;
        (job.speed, job.left) = (None, None);
        job.phase = Phase::Finishing;
    });
    queue.pump(app);
    assemble(app, job, run, &work, &fetched)
}

/// Vidéo d'une playlist : lit ce que le site propose, puis applique la règle choisie pour toutes.
fn choose_format(app: &AppHandle, job: &Job, run: &Run) -> Result<Request, Failure> {
    let request = &job.request;
    let rule = request.rule.as_ref().ok_or_else(|| Failure::new(t().no_rule))?;
    let media = analyze::describe(app, &request.url, &job.id.to_string(), |command| {
        let mut json = Vec::new();
        let result = run.follow(command, false, |line| {
            if line.starts_with('{') {
                json = line.as_bytes().to_vec();
            }
        });
        match result {
            Ok(()) => Ok(json),
            Err(Failed::Stopped) => Err(Failure::cancelled()),
            Err(Failed::Gpu(errors) | Failed::Error(errors)) => Err(explain(&errors)),
        }
    })?;
    // YouTube a répondu : si une pause était en cours, elle est finie.
    if media.provider == "youtube" {
        let pace = app.state::<Pace>();
        if pace.answered(Some(job.id)) {
            pace.tell(app);
            app.state::<Queue>().pump(app);
        }
    }
    let format = rules::choose(&media.videos, &media.audios, rule)
        .ok_or_else(|| Failure::new(if rule.kind == Kind::Audio { t().no_sound } else { t().no_image }))?;
    let mut playlist = request.playlist.clone();
    if let Some(member) = &mut playlist {
        member.song = media.song;
    }
    let request = Request {
        source: media.source.to_owned(),
        title: media.title,
        author: media.author,
        thumbnail: media.thumbnail,
        upload_date: media.upload_date,
        duration: media.duration,
        kind: format.kind,
        video_format: format.video.as_ref().map(|v| v.format_id.clone()),
        audio_format: format.audio.as_ref().map(|a| a.format_id.clone()),
        video_size: format.video.and_then(|v| v.size),
        audio_size: format.audio.and_then(|a| a.size),
        ext: format.ext.to_owned(),
        label: format.label,
        convert_video: format.convert_video,
        convert_audio: format.convert_audio,
        chapters: media.chapters,
        playlist,
        ..request.clone()
    };
    app.state::<Queue>().settle(app, job.id, &request);
    Ok(request)
}

fn already_fetched(work: &Path) -> Option<Fetched> {
    let fetched: Fetched = serde_json::from_slice(&fs::read(work.join(FETCHED)).ok()?).ok()?;
    let present = [&fetched.video, &fetched.audio].into_iter().flatten().all(|name| work.join(name).is_file());
    present.then_some(fetched)
}

/// Options propres à la demande. Les flux restent séparés : ils seront réunis en un seul passage.
fn fetch_args(request: &Request) -> Vec<String> {
    let formats: Vec<&str> = [&request.video_format, &request.audio_format].into_iter().flatten().map(String::as_str).collect();
    let mut args = vec!["--format".to_owned(), formats.join(",")];
    if let Some(clip) = request.clip {
        args.extend(["--download-sections".to_owned(), format!("*{:.3}-{:.3}", clip.start, clip.end)]);
        // Temps d'origine conservés, pour couper ensuite à l'image près.
        args.extend(["--downloader-args", "ffmpeg_o:-copyts -nostats -progress pipe:1"].map(str::to_owned));
        // Demandé par tranches, comme le fait yt-dlp : sinon YouTube bride la vitesse.
        args.extend(["--downloader-args", "ffmpeg_i:-request_size 10000000"].map(str::to_owned));
    }
    if let Some(track) = &request.subtitles {
        // Des sous-titres refusés ne doivent pas faire échouer la vidéo.
        args.push("--ignore-errors".to_owned());
        args.push(if track.auto { "--write-auto-subs" } else { "--write-subs" }.to_owned());
        args.extend(["--sub-langs", &track.lang, "--sub-format", "srt/vtt/best", "--convert-subs", "srt"].map(str::to_owned));
        args.extend(["--output", "subtitle:subs.%(ext)s"].map(str::to_owned));
    }
    args
}

/// La limite vaut pour chaque morceau téléchargé : avec une limite, un seul à la fois.
fn speed_args(limit: u32) -> Vec<String> {
    match limit {
        0 => ["--concurrent-fragments", "4"].map(str::to_owned).to_vec(),
        limit => vec!["--limit-rate".to_owned(), (u64::from(limit) * 1_000_000).to_string()],
    }
}

fn fetch(app: &AppHandle, job: &Job, run: &Run, work: &Path) -> Result<Fetched, Failure> {
    let request = &job.request;
    // YouTube limite les demandes : on repart de la réponse obtenue à la lecture du lien, si elle est
    // récente. Elle ne sert qu'une fois : au moindre souci, on interroge de nouveau le site.
    if let Some(info) = analyze::take_info(app, &request.url).filter(|_| request.source == "page") {
        let result = fetch_from(app, job, run, work, &Origin::Info(info.clone()));
        let _ = fs::remove_file(info);
        match result {
            Err(failure) if failure.code != "cancelled" => eprintln!("infos réutilisées : {}", failure.message),
            done => return done,
        }
    }
    // Les adresses de Vimeo expirent : on les redemande à chaque lancement.
    let url = if request.source == "player" { vimeo::player(&request.url)?.stream } else { request.url.clone() };
    fetch_from(app, job, run, work, &Origin::Url(url))
}

/// D'où viennent les adresses des flux.
enum Origin {
    Url(String),
    /// Réponse de yt-dlp gardée depuis la lecture du lien.
    Info(PathBuf),
}

fn fetch_from(app: &AppHandle, job: &Job, run: &Run, work: &Path, origin: &Origin) -> Result<Fetched, Failure> {
    let request = &job.request;
    let settings = app.state::<Current>().get();
    let mut command = engines::ytdlp(app).map_err(Failure::new)?;
    let _cookies = if request.source == "page" {
        engines::add_account(app, &mut command, &settings, &job.id.to_string()).map_err(Failure::account)?
    } else {
        None
    };
    command
        .current_dir(work)
        .args(FETCH)
        .args(["--print", progress::FILE])
        .args(speed_args(settings.speed_limit))
        .args(fetch_args(request))
        .args(["--output", "media.%(format_id)s.%(ext)s"]);
    match origin {
        Origin::Url(url) => command.args(["--", url]),
        Origin::Info(file) => command.arg("--load-info-json").arg(file),
    };

    let expected = [(&request.video_format, request.video_size), (&request.audio_format, request.audio_size)];
    let expected = expected.into_iter().filter_map(|(f, size)| Some((f.clone()?, size)));
    let mut progress = Progress::new(expected, request.clip.map(|c| c.length()));
    let mut fetched = Fetched::default();
    let queue = app.state::<Queue>();
    let result = run.follow(&mut command, false, |line| {
        if let Some((format, path)) = line.trim_end().strip_prefix("@file|").and_then(|l| l.split_once('|')) {
            let name = Path::new(path).file_name().map(|n| n.to_string_lossy().into_owned());
            if request.video_format.as_deref() == Some(format) {
                fetched.video = name;
            } else {
                fetched.audio = name;
            }
        } else if let Some(step) = progress.read(line) {
            queue.report(app, job.id, |job| {
                (job.percent, job.speed, job.left) = (step.percent, step.speed, step.left);
                job.phase = Phase::Downloading;
            });
        }
    });
    match result {
        Err(Failed::Stopped) => return Err(Failure::cancelled()),
        Err(Failed::Gpu(errors) | Failed::Error(errors)) => return Err(explain(&errors)),
        Ok(()) => {}
    }
    let there = |wanted: &Option<String>, name: &Option<String>| wanted.is_none() || name.as_ref().is_some_and(|n| work.join(n).is_file());
    if !there(&request.video_format, &fetched.video) || !there(&request.audio_format, &fetched.audio) {
        return Err(Failure::new(t().files_missing));
    }
    let saved = serde_json::to_vec(&fetched).map(|json| fs::write(work.join(FETCHED), json));
    if !matches!(saved, Ok(Ok(()))) {
        return Err(Failure::new(t().cannot_write));
    }
    Ok(fetched)
}

/// Ce qu'il faut savoir pour produire un ou plusieurs fichiers à partir des flux.
struct Bench<'a> {
    app: &'a AppHandle,
    job: &'a Job,
    run: &'a Run,
    work: &'a Path,
    fetched: &'a Fetched,
    source: Probe,
    ffmpeg: PathBuf,
    ffprobe: PathBuf,
    cover: bool,
    /// La carte graphique est abandonnée dès son premier refus.
    gpu: Cell<bool>,
    refused: Cell<bool>,
    started: Instant,
    /// Durée totale à produire, en secondes.
    total: f64,
}

/// Un fichier à produire.
struct Piece<'a> {
    clip: Option<Clip>,
    tags: Vec<(String, String)>,
    chapters: &'a [Chapter],
    /// Durée déjà produite dans les fichiers précédents.
    before: f64,
    output: String,
}

fn assemble(app: &AppHandle, job: &Job, run: &Run, work: &Path, fetched: &Fetched) -> Result<Finished, Failure> {
    let request = &job.request;
    let queue = app.state::<Queue>();
    let (ffmpeg, ffprobe) = (engines::ffmpeg(app).map_err(Failure::new)?, engines::ffprobe(app).map_err(Failure::new)?);
    let mut notes: Vec<&str> = Vec::new();

    let main = fetched.video.as_ref().or(fetched.audio.as_ref()).ok_or_else(|| Failure::new(t().nothing_to_convert))?;
    let unreadable = if request.is_local() { t().source_unreadable } else { t().download_unreadable };
    let source = probe::read(&ffprobe, &work.join(main)).ok_or_else(|| Failure::new(unreadable))?;

    let cover = if request.is_local() {
        source.picture.filter(|_| assemble::holds_cover(&request.ext)).is_some_and(|at| assemble::extract_cover(&ffmpeg, work, main, at))
    } else {
        request.embed && request.thumbnail.as_deref().is_some_and(|url| assemble::prepare_cover(&ffmpeg, work, url))
    };
    if request.embed && !cover && assemble::holds_cover(&request.ext) {
        notes.push(t().note_no_cover);
    }

    // Une seule conversion vidéo à la fois : elles iraient moins vite ensemble. Les sons, eux, vont par quatre.
    let _turn = if request.converts() || request.is_local() || !request.split.is_empty() {
        queue.report(app, job.id, |job| job.phase = Phase::Queued);
        let weight = if request.convert_video.is_some() { Queue::WHOLE } else { 1 };
        Some(queue.wait_turn(job.id, weight, run).ok_or_else(Failure::cancelled)?)
    } else {
        None
    };

    let whole = if source.duration > 0.0 { source.duration } else { request.duration.unwrap_or(0.0) };
    let chosen: Vec<(usize, &Chapter)> =
        request.split.iter().filter_map(|n| Some((*n, request.chapters.get(n.checked_sub(1)?)?))).collect();
    let total = match request.clip {
        _ if !chosen.is_empty() => chosen.iter().map(|(_, c)| c.end - c.start).sum(),
        Some(clip) => clip.length(),
        None => whole,
    };
    let bench = Bench {
        app,
        job,
        run,
        work,
        fetched,
        source,
        ffmpeg,
        ffprobe,
        cover,
        gpu: Cell::new(app.state::<Current>().get().gpu),
        refused: Cell::new(false),
        started: Instant::now(),
        total,
    };

    let mut missing_subtitles = false;
    let file = if chosen.is_empty() {
        // Le temps zéro d'un fichier du PC n'est pas toujours son début.
        let shift = if request.is_local() { bench.source.start } else { 0.0 };
        let clip = request.clip.map(|c| Clip { start: c.start + shift, end: c.end + shift });
        let tags = if request.is_local() { bench.source.tags.clone() } else { tags(request) };
        let output = format!("final.{}", request.ext);
        missing_subtitles |= !bench.produce(Piece { clip, tags, chapters: &request.chapters, before: 0.0, output: output.clone() })?;
        work.join(output)
    } else {
        let folder = work.join("final");
        // Une tentative précédente a pu laisser des fichiers incomplets.
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).map_err(|e| Failure::new((t().cannot_write_because)(&e.to_string())))?;
        let mut before = 0.0;
        for (number, chapter) in &chosen {
            let clip = Clip { start: chapter.start, end: chapter.end };
            let name = names::chapter(*number, request.chapters.len(), &chapter.title);
            let piece = Piece {
                clip: Some(clip),
                tags: chapter_tags(request, *number, chapter),
                chapters: &[],
                before,
                output: format!("final/{name}.{}", request.ext),
            };
            missing_subtitles |= !bench.produce(piece)?;
            before += clip.length();
        }
        folder
    };

    if missing_subtitles && chosen.is_empty() {
        notes.push(if request.clip.is_some() { t().note_no_subtitles_in_clip } else { t().note_no_subtitles });
    }
    if request.is_local() && request.video_format.is_some() && assemble::keep_subtitles(&bench.source.subtitles, &request.ext).1 > 0 {
        notes.push(t().note_image_subtitles);
    }
    if bench.refused.get() {
        notes.push(t().note_processor);
    }
    Ok(Finished { file, note: (!notes.is_empty()).then(|| notes.join(", ")) })
}

impl Bench<'_> {
    /// Produit un fichier. Rend faux si les sous-titres demandés n'ont pas pu être ajoutés.
    fn produce(&self, piece: Piece) -> Result<bool, Failure> {
        let request = &self.job.request;
        let clip = piece.clip.map(|clip| match &self.fetched.video {
            // Sans conversion, une vidéo ne peut commencer que sur une image complète : le son, les
            // sous-titres et les repères partent alors tous de là.
            Some(video) if request.convert_video.is_none() => {
                let start = probe::keyframe(&self.ffprobe, &self.work.join(video), clip.start).unwrap_or(clip.start);
                Clip { start: start.max(0.0), ..clip }
            }
            _ => clip,
        });
        let subtitles = request.subtitles.as_ref().filter(|_| prepare_subtitles(self.work, clip)).map(|t| t.iso());

        let chapters = if request.embed { assemble::clip_chapters(piece.chapters, clip) } else { Vec::new() };
        let marks = match (request.is_local(), chapters.is_empty() || request.ext == "wav") {
            (true, _) if request.ext != "wav" => Marks::Source,
            (_, false) => Marks::Infos,
            _ => Marks::None,
        };
        let infos = request.embed || request.is_local();
        if infos {
            let cover_for = self.cover.then_some(request.ext.as_str());
            assemble::write_infos(self.work, &piece.tags, &chapters, cover_for)
                .map_err(|e| Failure::new((t().infos_unwritable)(&e.to_string())))?;
        }

        let mut result = self.encode(&piece, clip, subtitles, infos, marks, self.gpu.get());
        if let Err(Failed::Gpu(text)) = result {
            eprintln!("carte graphique : {text}");
            self.gpu.set(false);
            self.refused.set(true);
            result = self.encode(&piece, clip, subtitles, infos, marks, false);
        }
        match result {
            Err(Failed::Stopped) => Err(Failure::cancelled()),
            Err(Failed::Gpu(errors) | Failed::Error(errors)) => Err(assembly_failure(&errors)),
            Ok(()) => Ok(request.subtitles.is_none() || subtitles.is_some()),
        }
    }

    fn encode(
        &self,
        piece: &Piece,
        clip: Option<Clip>,
        subtitles: Option<&'static str>,
        infos: bool,
        marks: Marks,
        gpu: bool,
    ) -> Result<(), Failed> {
        let request = &self.job.request;
        let target = match (&request.convert_video, &self.source.video) {
            (Some(codec), Some(video)) => {
                let encoder = encoders::best(self.app, codec, gpu).ok_or_else(|| Failed::Error(t().no_encoder.to_owned()))?;
                // Le débit se mesure sur tout ce qui a été téléchargé, pas sur chaque chapitre.
                let bitrate = request.video_bitrate.unwrap_or_else(|| assemble::bitrate(&self.source, request.clip, codec));
                let filters = Filters {
                    max_quality: request.max_quality,
                    size: (video.width, video.height),
                    interlaced: video.interlaced,
                    hdr: video.hdr,
                };
                Some(VideoTarget { encoder, bitrate, filters })
            }
            _ => None,
        };
        let used_gpu = target.as_ref().is_some_and(|t| t.encoder.gpu);
        let local = request.is_local();
        let parts = Parts {
            video: self.fetched.video.as_deref(),
            // Son déjà mélangé à l'image : le même fichier fournit les deux.
            audio: self.fetched.audio.as_deref().or(self.fetched.video.as_deref().filter(|_| request.kind == Kind::Both && !local)),
            all_audio: local,
            convert_video: target,
            convert_audio: request.convert_audio.as_deref(),
            deep_audio: self.source.audio.as_ref().is_some_and(|a| a.bits > 16),
            clip,
            subtitles,
            kept_subtitles: if local { assemble::keep_subtitles(&self.source.subtitles, &request.ext).0 } else { Vec::new() },
            cover: self.cover,
            infos,
            marks,
            ext: &request.ext,
        };
        let mut command = Command::new(&self.ffmpeg);
        command.current_dir(self.work).args(assemble::args(&parts, &piece.output));
        // Sans conversion, un téléchargement s'assemble en un instant : inutile de montrer une progression.
        let shows = (request.converts() || local || !request.split.is_empty()) && self.total > 0.0;
        let queue = self.app.state::<Queue>();
        let result = self.run.follow(&mut command, true, |line| {
            let Some(position) = assemble::position(line).filter(|_| shows) else { return };
            let part = ((piece.before + position) / self.total).clamp(0.0, 1.0);
            queue.report(self.app, self.job.id, |job| {
                job.phase = if request.converts() { Phase::Converting } else { Phase::Finishing };
                job.converted = part as f32 * 100.0;
                // Trop tôt, l'estimation serait fantaisiste.
                job.left = (part > 0.02).then(|| (self.started.elapsed().as_secs_f64() * (1.0 - part) / part).ceil() as u64);
            });
        });
        result.map_err(|failed| match failed {
            // Le processeur peut encore réussir.
            Failed::Error(text) if used_gpu => Failed::Gpu(text),
            other => other,
        })
    }
}

/// Titre, auteur, date et lien d'une vidéo en ligne. Une playlist se présente comme un album.
fn tags(request: &Request) -> Vec<(String, String)> {
    let song = request.playlist.as_ref().and_then(|m| m.song.as_ref());
    let mut tags = vec![("title".to_owned(), song.map_or(&request.title, |s| &s.title).clone())];
    if let Some(author) = song.and_then(|s| s.artist.as_ref()).or(request.author.as_ref()) {
        tags.push(("artist".to_owned(), author.clone()));
    }
    if let Some(member) = &request.playlist {
        tags.push(("album".to_owned(), member.title.clone()));
        // Sans cela, un autoradio séparerait la playlist en autant d'albums que d'artistes.
        tags.push(("album_artist".to_owned(), t().various_artists.to_owned()));
        tags.push(("track".to_owned(), member.number.to_string()));
    }
    if let Some(date) = request.upload_date.as_deref().filter(|d| d.len() == 8 && d.is_ascii()) {
        tags.push(("date".to_owned(), format!("{}-{}-{}", &date[..4], &date[4..6], &date[6..])));
    }
    tags.push(("comment".to_owned(), request.url.clone()));
    tags
}

/// Un chapitre se présente comme le morceau d'un album, qui porte le nom de la vidéo.
fn chapter_tags(request: &Request, number: usize, chapter: &Chapter) -> Vec<(String, String)> {
    let mut tags = tags(request);
    tags[0].1 = chapter.title.clone();
    tags.push(("album".to_owned(), request.title.clone()));
    if let Some(author) = &request.author {
        tags.push(("album_artist".to_owned(), author.clone()));
    }
    tags.push(("track".to_owned(), format!("{number}/{}", request.chapters.len())));
    tags
}

/// FFmpeg n'écrit pas « ERROR: » : on reconnaît le disque plein, et on garde sa dernière ligne sinon.
fn assembly_failure(errors: &str) -> Failure {
    let last = errors.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("").trim();
    if errors.contains("No space left") {
        explain("ERROR: No space left on device")
    } else if last.is_empty() {
        Failure::new(t().conversion_silent)
    } else {
        Failure::new((t().conversion_failed)(&last.chars().take(200).collect::<String>()))
    }
}

/// Retrouve le fichier de sous-titres et le recale sur l'extrait. Faux s'il n'y a rien à afficher.
fn prepare_subtitles(work: &Path, clip: Option<Clip>) -> bool {
    let found = fs::read_dir(work).ok().and_then(|entries| {
        entries.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).find(|n| n.starts_with("subs.") && n.ends_with(".srt"))
    });
    let Some(text) = found.and_then(|name| fs::read(work.join(name)).ok()) else { return false };
    let text = String::from_utf8_lossy(&text);
    let text = text.trim_start_matches('\u{feff}');
    // Sans extrait, on repasse quand même par là : cela écarte les répliques vides.
    let clip = clip.unwrap_or(Clip { start: 0.0, end: f64::from(u32::MAX) });
    let text = subtitles::cut(text, clip);
    !text.is_empty() && fs::write(work.join(assemble::SUBTITLES), text).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        store::{tests::request, Member, Song},
        subtitles::Track,
    };

    #[test]
    fn streams_are_fetched_separately() {
        assert_eq!(fetch_args(&request()), ["--format", "395,251"]);
        let audio = Request { kind: Kind::Audio, video_format: None, ..request() };
        assert_eq!(fetch_args(&audio), ["--format", "251"]);
    }

    #[test]
    fn speed_limit() {
        assert_eq!(speed_args(0), ["--concurrent-fragments", "4"]);
        assert_eq!(speed_args(5), ["--limit-rate", "5000000"]);
    }

    #[test]
    fn clips_and_subtitles() {
        let line = fetch_args(&Request {
            clip: Some(Clip { start: 62.0, end: 90.5 }),
            subtitles: Some(Track { lang: "en-orig".into(), auto: true }),
            ..request()
        })
        .join(" ");
        assert!(line.contains("--download-sections *62.000-90.500") && line.contains("-copyts"), "{line}");
        assert!(line.contains("--ignore-errors --write-auto-subs --sub-langs en-orig"), "{line}");
    }

    #[test]
    fn a_complete_download_is_not_repeated() {
        let dir = tempfile::tempdir().unwrap();
        assert!(already_fetched(dir.path()).is_none());
        fs::write(dir.path().join(FETCHED), r#"{"video":"media.1.mp4","audio":null}"#).unwrap();
        assert!(already_fetched(dir.path()).is_none());
        fs::write(dir.path().join("media.1.mp4"), "").unwrap();
        assert!(already_fetched(dir.path()).is_some());
    }

    #[test]
    fn subtitles_are_prepared() {
        let dir = tempfile::tempdir().unwrap();
        let clip = |start, end| Some(Clip { start, end });
        assert!(!prepare_subtitles(dir.path(), None));
        fs::write(dir.path().join("subs.fr.srt"), "\u{feff}1\n00:00:05,000 --> 00:00:06,000\nbonjour\n").unwrap();
        assert!(prepare_subtitles(dir.path(), None));
        assert!(prepare_subtitles(dir.path(), clip(4.0, 8.0)));
        assert!(fs::read_to_string(dir.path().join(assemble::SUBTITLES)).unwrap().contains("00:00:01,000 --> 00:00:02,000"));
        assert!(!prepare_subtitles(dir.path(), clip(10.0, 20.0)));
    }

    #[test]
    fn a_local_file_is_read_in_place() {
        let request = Request { url: "C:\\Films\\a.mkv".into(), source: "local".into(), video_format: None, ..request() };
        let fetched = Fetched::local(&request);
        assert_eq!((fetched.video, fetched.audio.as_deref()), (None, Some("C:\\Films\\a.mkv")));
    }

    #[test]
    fn a_playlist_is_an_album() {
        let member = Member { id: 1, batch: 1, title: "Route".into(), number: 7, width: 3, count: 9, song: None };
        let find = |request: &Request, key: &str| tags(request).into_iter().find(|(k, _)| k == key).map(|(_, v)| v);
        let plain = Request { author: Some("Chaîne".into()), playlist: Some(member.clone()), ..request() };
        assert_eq!(
            (find(&plain, "album"), find(&plain, "track"), find(&plain, "artist")),
            (Some("Route".into()), Some("7".into()), Some("Chaîne".into()))
        );
        let song = Some(Song { title: "Vrai titre".into(), artist: Some("Artiste".into()) });
        let music = Request { playlist: Some(Member { song, ..member }), ..plain };
        assert_eq!((find(&music, "title"), find(&music, "artist")), (Some("Vrai titre".into()), Some("Artiste".into())));
    }

    #[test]
    fn a_chapter_is_a_track_of_an_album() {
        let chapter = Chapter { title: "Ouverture".into(), start: 0.0, end: 9.0 };
        let request = Request { author: Some("Moi".into()), chapters: vec![chapter.clone(); 3], ..request() };
        let tags = chapter_tags(&request, 2, &chapter);
        let find = |key: &str| tags.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str());
        assert_eq!((find("title"), find("album"), find("track")), (Some("Ouverture"), Some("Titre"), Some("2/3")));
        assert_eq!((find("artist"), find("album_artist")), (Some("Moi"), Some("Moi")));
    }

    #[test]
    fn conversion_errors() {
        assert!(assembly_failure("x\nNo space left on device\n").message.contains("plein"));
        assert_eq!(assembly_failure("a\nb\n\n").message, "La conversion a échoué : b");
    }
}
