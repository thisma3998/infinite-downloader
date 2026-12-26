//! File d'attente : quoi lancer, quand, et ce que l'interface doit en savoir.
//! Le déroulement d'un téléchargement est dans `task.rs`.

use std::{
    cell::Cell,
    collections::{HashMap, VecDeque},
    fs,
    path::{Path, PathBuf},
    sync::{Arc, Condvar, Mutex, MutexGuard},
    thread,
    time::{Duration, Instant},
};

use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_opener::OpenerExt;

use crate::{
    analyze, assemble, encoders,
    failure::Failure,
    locales::t,
    names, notify,
    pace::Pace,
    settings::Current,
    store::{Job, Kind, Phase, Request, Status, Store},
    task::{self, work_dir, Finished, Run},
};

/// Conteneurs que l'interface peut demander (voir src/core/format.ts).
const EXTENSIONS: [&str; 9] = ["mp4", "mkv", "m4a", "opus", "mp3", "ogg", "flac", "wav", "mka"];
/// Fichiers du PC traités en même temps. Les conversions se partagent ensuite la puissance disponible.
const MAX_LOCAL: usize = 5;

pub struct Queue {
    inner: Mutex<Inner>,
    line: Mutex<Line>,
    freed: Condvar,
    /// Prochain réveil prévu, quand des vidéos attendent leur tour.
    waking: Mutex<Option<Instant>>,
}

/// Partage de la puissance entre conversions, dans l'ordre d'arrivée.
#[derive(Default)]
struct Line {
    used: u32,
    waiting: VecDeque<i64>,
}

/// Droit de convertir, rendu automatiquement à la fin.
pub struct Turn<'a> {
    queue: &'a Queue,
    weight: u32,
}

impl Drop for Turn<'_> {
    fn drop(&mut self) {
        self.queue.line().used -= self.weight;
        self.queue.freed.notify_all();
    }
}

struct Inner {
    store: Store,
    jobs: Vec<Job>,
    running: HashMap<i64, Arc<Run>>,
    /// L'app se ferme : ne plus rien lancer.
    closing: bool,
}

impl Inner {
    fn job(&mut self, id: i64) -> Option<&mut Job> {
        self.jobs.iter_mut().find(|j| j.id == id)
    }

    /// Modifie, enregistre et prévient l'interface.
    fn change(&mut self, app: &AppHandle, id: i64, edit: impl FnOnce(&mut Job)) {
        let Some(job) = self.job(id) else { return };
        edit(job);
        rest(job);
        let job = job.clone();
        if let Err(error) = self.store.save(&job) {
            eprintln!("historique : {error}");
        }
        let _ = app.emit("job", &job);
    }

    /// Comme `change`, pour plusieurs à la fois : une écriture, un message.
    fn change_all(&mut self, app: &AppHandle, wanted: impl Fn(&Job) -> bool, edit: impl Fn(&mut Job)) {
        let mut changed = Vec::new();
        for job in self.jobs.iter_mut().filter(|j| wanted(j)) {
            edit(job);
            rest(job);
            changed.push(job.clone());
        }
        if changed.is_empty() {
            return;
        }
        if let Err(error) = self.store.together(|store| changed.iter().try_for_each(|job| store.save(job))) {
            eprintln!("historique : {error}");
        }
        let _ = app.emit("jobs", &changed);
    }
}

/// Vitesse, temps restant et étape n'ont de sens que pendant le travail.
fn rest(job: &mut Job) {
    if job.status != Status::Running {
        (job.speed, job.left, job.phase) = (None, None, Phase::default());
    }
}

impl Queue {
    pub fn open(file: &Path) -> Result<Self, String> {
        if let Some(dir) = file.parent() {
            fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        let store = Store::open(file).map_err(|e| e.to_string())?;
        let jobs = store.all().map_err(|e| e.to_string())?;
        let inner = Mutex::new(Inner { store, jobs, running: HashMap::new(), closing: false });
        Ok(Self { inner, line: Mutex::default(), freed: Condvar::new(), waking: Mutex::default() })
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Accès à la base, que la file garde sous son verrou.
    pub fn store<T>(&self, run: impl FnOnce(&Store) -> rusqlite::Result<T>) -> Result<T, String> {
        run(&self.lock().store).map_err(|e| e.to_string())
    }

    /// Met plusieurs vidéos en file, en prévenant l'interface une seule fois.
    pub fn add_all(&self, app: &AppHandle, requests: Vec<Request>) -> Result<(), String> {
        {
            let mut inner = self.lock();
            let jobs = inner.store.add_all(requests).map_err(|e| e.to_string())?;
            let _ = app.emit("jobs", &jobs);
            inner.jobs.extend(jobs);
        }
        self.pump(app);
        Ok(())
    }

    /// Le format d'une vidéo de playlist est choisi : la reprise n'aura plus à le refaire.
    pub fn settle(&self, app: &AppHandle, id: i64, request: &Request) {
        let mut inner = self.lock();
        if let Err(error) = inner.store.save_request(id, request) {
            eprintln!("historique : {error}");
        }
        if let Some(job) = inner.job(id) {
            job.request = request.clone();
            let _ = app.emit("job", &*job);
        }
    }

    /// Relance la file un peu plus tard. Un seul réveil suffit s'il arrive assez tôt.
    fn wake(&self, app: &AppHandle, delay: Duration) {
        let at = Instant::now() + delay;
        {
            let mut waking = self.waking.lock().unwrap_or_else(|e| e.into_inner());
            if waking.is_some_and(|planned| planned > Instant::now() && planned <= at) {
                return;
            }
            *waking = Some(at);
        }
        let app = app.clone();
        thread::spawn(move || {
            thread::sleep(delay + Duration::from_millis(50));
            app.state::<Queue>().pump(&app);
        });
    }

    /// Progression : gardée en mémoire et envoyée à l'interface, sans écriture sur le disque.
    pub fn report(&self, app: &AppHandle, id: i64, edit: impl FnOnce(&mut Job)) {
        let mut inner = self.lock();
        if let Some(job) = inner.job(id).filter(|j| j.status == Status::Running) {
            edit(job);
            let _ = app.emit("job", &*job);
        }
    }

    /// Puissance totale : une conversion vidéo la prend toute, un son un quart.
    pub const WHOLE: u32 = 4;

    fn line(&self) -> MutexGuard<'_, Line> {
        self.line.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Attend son tour pour convertir. Rien si le téléchargement est arrêté entre-temps.
    pub fn wait_turn(&self, id: i64, weight: u32, run: &Run) -> Option<Turn<'_>> {
        let mut line = self.line();
        line.waiting.push_back(id);
        loop {
            if run.is_stopped() {
                line.waiting.retain(|other| *other != id);
                self.freed.notify_all();
                return None;
            }
            if line.waiting.front() == Some(&id) && line.used + weight <= Self::WHOLE {
                line.waiting.pop_front();
                line.used += weight;
                // Le suivant peut peut-être passer aussi.
                self.freed.notify_all();
                return Some(Turn { queue: self, weight });
            }
            line = self.freed.wait_timeout(line, Duration::from_millis(500)).unwrap_or_else(|e| e.into_inner()).0;
        }
    }

    /// Remplit les places libres, les plus anciens d'abord.
    pub fn pump(&self, app: &AppHandle) {
        let slots = app.state::<Current>().get().parallel;
        let pace = app.state::<Pace>();
        let mut inner = self.lock();
        while !inner.closing {
            let downloading = inner.running.values().filter(|r| r.is_downloading()).count();
            let local = inner.running.values().filter(|r| r.local).count();
            let free = |job: &Job| if job.request.is_local() { local < MAX_LOCAL } else { downloading < slots };
            // YouTube a son rythme : une playlist avance doucement, et tout attend quand il demande une pause.
            let (list_hold, single_hold) = (pace.hold(true), pace.hold(false));
            let wait = Cell::new(None::<Duration>);
            let held = |job: &Job| {
                if !asks_youtube(app, &job.request) {
                    return false;
                }
                let hold = if job.request.playlist.is_some() { list_hold } else { single_hold };
                wait.set(hold.into_iter().chain(wait.get()).min());
                hold.is_some()
            };
            // Après une pause, l'ancien processus peut encore finir de s'arrêter : on l'attend.
            let ready = |j: &&Job| j.status == Status::Waiting && !inner.running.contains_key(&j.id) && free(j) && !held(j);
            // Une vidéo seule passe devant une longue playlist.
            let Some(next) = inner.jobs.iter().filter(ready).min_by_key(|j| j.request.playlist.is_some()) else {
                if let Some(delay) = wait.get() {
                    self.wake(app, delay);
                }
                break;
            };
            let id = next.id;
            if asks_youtube(app, &next.request) {
                pace.start(id);
            }
            let run = Arc::new(Run::new(next.request.is_local()));
            inner.running.insert(id, run.clone());
            inner.change(app, id, |job| {
                job.status = Status::Running;
                job.error = None;
                job.needs_account = false;
                job.converted = 0.0;
            });
            let Some(job) = inner.job(id).cloned() else { break };
            let app = app.clone();
            thread::spawn(move || {
                let result = task::execute(&app, &job, &run);
                app.state::<Queue>().finish(&app, &job, &run, result);
            });
        }
    }

    /// Arrête les moteurs sans rien changer à la liste : tout reprendra au prochain démarrage.
    pub fn close(&self) {
        let mut inner = self.lock();
        inner.closing = true;
        inner.running.values().for_each(|run| run.stop());
    }

    fn finish(&self, app: &AppHandle, job: &Job, run: &Run, result: Result<Finished, Failure>) {
        let work = work_dir(job);
        let mut message = None;
        let blocked = self.listen(app, job, run, &result);
        {
            let mut inner = self.lock();
            inner.running.remove(&job.id);
            // Le format d'une vidéo de playlist a pu être choisi entre-temps.
            let current = inner.job(job.id).cloned();
            let job = current.as_ref().unwrap_or(job);
            let removed = inner.job(job.id).is_none();
            if removed {
                let _ = fs::remove_dir_all(&work);
            } else if blocked && !run.is_stopped() {
                // Rien n'est perdu : la vidéo reprendra après la pause.
                inner.change(app, job.id, |job| job.status = Status::Waiting);
            } else if !run.is_stopped() {
                let saved = result.and_then(|done| Ok((publish(app, job, &done.file)?, done.note)));
                match saved {
                    Ok((path, note)) => {
                        let _ = fs::remove_dir_all(&work);
                        message = Some((t().file_ready.to_owned(), job.request.title.clone()));
                        if let Some(member) = &job.request.playlist {
                            if let Err(error) = inner.store.settle(member.id, &job.request.url, Some(&path)) {
                                eprintln!("playlist : {error}");
                            }
                        }
                        let size = size(&path);
                        inner.change(app, job.id, |job| {
                            job.status = Status::Done;
                            job.percent = 100.0;
                            job.converted = 100.0;
                            job.note = note;
                            job.path = Some(path);
                            job.size = size;
                        });
                    }
                    Err(failure) => {
                        message = Some((
                            if job.request.is_local() { t().conversion_stopped } else { t().download_stopped }.to_owned(),
                            (t().job_failed)(&job.request.title, &failure.message),
                        ));
                        inner.change(app, job.id, |job| {
                            job.status = Status::Error;
                            job.needs_account = failure.code == "account";
                            job.error = Some(failure.message);
                        });
                    }
                }
            }
        }
        // Une playlist ne s'annonce qu'une fois, quand tout est fini.
        if let Some(member) = &job.request.playlist {
            message = message.and_then(|_| self.summary(member.batch)).map(|text| (member.title.clone(), text));
            let _ = app.emit("playlists", ());
        }
        if let Some((title, text)) = message {
            notify::show(app, &title, &text);
        }
        self.pump(app);
    }

    /// Tient à jour l'état de YouTube. Vrai s'il vient de demander une pause.
    fn listen(&self, app: &AppHandle, job: &Job, run: &Run, result: &Result<Finished, Failure>) -> bool {
        if job.request.source != "page" || analyze::provider(&job.request.url) != Some("youtube") {
            return false;
        }
        let pace = app.state::<Pace>();
        let refused = matches!(result, Err(failure) if failure.is_blocked());
        if refused {
            if pace.refused(Some(job.id)) {
                notify::show(app, t().pause_title, t().pause_text);
            }
            pace.tell(app);
        } else if run.is_stopped() || matches!(result, Err(failure) if failure.code == "offline") {
            pace.abandoned(job.id);
        } else if pace.answered(Some(job.id)) {
            pace.tell(app);
        }
        refused
    }

    /// Bilan d'un lot, quand plus rien n'est en cours.
    fn summary(&self, batch: i64) -> Option<String> {
        let inner = self.lock();
        let jobs = inner.jobs.iter().filter(|j| j.request.playlist.as_ref().is_some_and(|m| m.batch == batch));
        let (mut done, mut failed) = (0, 0);
        for job in jobs {
            match job.status {
                Status::Done => done += 1,
                Status::Error => failed += 1,
                _ => return None,
            }
        }
        let files = (t().files_ready)(done);
        Some(if failed > 0 { (t().with_errors)(&files, failed) } else { files })
    }

    fn pause(&self, app: &AppHandle, wanted: impl Fn(&Job) -> bool) {
        let mut inner = self.lock();
        let active = |j: &Job| matches!(j.status, Status::Running | Status::Waiting) && wanted(j);
        for job in inner.jobs.iter().filter(|j| active(j)) {
            if let Some(run) = inner.running.get(&job.id) {
                run.stop();
            }
        }
        inner.change_all(app, active, |job| job.status = Status::Paused);
    }

    fn resume(&self, app: &AppHandle, wanted: impl Fn(&Job) -> bool) {
        self.lock().change_all(app, wanted, |job| {
            job.status = Status::Waiting;
            job.error = None;
            job.needs_account = false;
        });
        self.pump(app);
    }
}

/// Vrai si cette vidéo va demander quelque chose à YouTube avant de se télécharger.
fn asks_youtube(app: &AppHandle, request: &Request) -> bool {
    request.source == "page"
        && analyze::provider(&request.url) == Some("youtube")
        && (request.playlist.is_some() || !analyze::has_info(app, &request.url))
}

/// Donne au fichier terminé son nom définitif.
fn publish(app: &AppHandle, job: &Job, file: &Path) -> Result<PathBuf, Failure> {
    let request = &job.request;
    let base = if request.is_local() {
        // Le nouveau fichier garde le nom de l'original.
        names::clean(&Path::new(&request.title).file_stem().map_or_else(|| request.title.clone(), |n| n.to_string_lossy().into_owned()))
    } else if let Some(member) = request.playlist.as_ref().filter(|_| request.rule.as_ref().is_some_and(|r| r.number)) {
        names::numbered(member.number, member.width, &request.title)
    } else {
        let pattern = app.state::<Current>().get().file_name;
        names::base(pattern, &request.title, request.author.as_deref(), request.upload_date.as_deref())
    };
    let base = if request.clip.is_some() { names::clip(&base) } else { base };
    let target = if file.is_dir() { names::free_folder(&request.dir, &base) } else { names::free_path(&request.dir, &base, &request.ext) };
    fs::rename(file, &target).map_err(|e| Failure::new((t().cannot_move)(&e.to_string())))?;
    Ok(target)
}

/// Taille d'un fichier, ou de tous ceux d'un dossier de chapitres.
fn size(path: &Path) -> Option<u64> {
    let whole = fs::metadata(path).ok()?;
    if whole.is_file() {
        return Some(whole.len());
    }
    Some(fs::read_dir(path).ok()?.flatten().filter_map(|e| e.metadata().ok()).map(|m| m.len()).sum())
}

fn check(request: &Request) -> Result<(), String> {
    let format_ok = |f: &Option<String>| {
        f.as_deref()
            .is_none_or(|f| !f.is_empty() && !f.starts_with('-') && !f.contains(|c: char| c.is_whitespace() || ",/+[]()".contains(c)))
    };
    let kind_ok = match request.kind {
        Kind::Both => request.video_format.is_some(),
        Kind::Audio => request.audio_format.is_some() && request.video_format.is_none(),
        Kind::Video => request.video_format.is_some() && request.audio_format.is_none(),
    };
    // Les vidéos d'une playlist sont mises en file par `playlist.rs`, qui les vérifie.
    let alone = request.rule.is_none() && request.playlist.is_none();
    let source_ok = if request.is_local() {
        let path = Path::new(&request.url);
        path.is_absolute() && path.is_file() && request.split.is_empty()
    } else {
        analyze::provider(&request.url).is_some() && matches!(request.source.as_str(), "page" | "player")
    };
    let split_ok =
        request.split.iter().all(|n| (1..=request.chapters.len()).contains(n)) && (request.split.is_empty() || request.clip.is_none());
    let valid = source_ok
        && alone
        && split_ok
        && request.chapters.iter().all(|c| c.start >= 0.0 && c.end.is_finite() && c.end > c.start)
        && request.max_quality.is_none_or(|q| (100..=4320).contains(&q))
        && request.video_bitrate.is_none_or(|b| (assemble::MIN_BITRATE..=assemble::MAX_BITRATE).contains(&b))
        && EXTENSIONS.contains(&request.ext.as_str())
        && kind_ok
        && format_ok(&request.video_format)
        && format_ok(&request.audio_format)
        && request.convert_video.as_deref().is_none_or(|c| request.video_format.is_some() && encoders::is_video(c))
        && request.convert_audio.as_deref().is_none_or(|c| request.kind != Kind::Video && encoders::audio_args(c, false).is_some())
        && request.clip.is_none_or(|c| c.start >= 0.0 && c.end.is_finite() && c.length() >= 0.5)
        && request.subtitles.as_ref().is_none_or(|t| t.is_safe())
        && request.dir.is_absolute();
    if valid {
        Ok(())
    } else {
        Err(t().invalid_request.to_owned())
    }
}

#[tauri::command]
pub fn list_downloads(queue: State<Queue>) -> Vec<Job> {
    queue.lock().jobs.clone()
}

/// Téléchargements terminés de cette vidéo dont le fichier est toujours là, du plus récent au plus ancien.
#[tauri::command]
pub async fn already_downloaded(app: AppHandle, url: String) -> Vec<Job> {
    let same = |job: &&Job| job.status == Status::Done && job.request.url == url;
    let mut jobs: Vec<Job> = app.state::<Queue>().lock().jobs.iter().rev().filter(same).cloned().collect();
    // Hors du verrou : un disque réseau débranché peut mettre du temps à répondre.
    let checked = tauri::async_runtime::spawn_blocking(move || {
        jobs.retain(|job| job.path.as_ref().is_some_and(|p| p.exists()));
        jobs
    });
    checked.await.unwrap_or_default()
}

#[tauri::command]
pub fn add_download(app: AppHandle, queue: State<Queue>, request: Request) -> Result<(), String> {
    check(&request)?;
    {
        let mut inner = queue.lock();
        let job = inner.store.add(request).map_err(|e| e.to_string())?;
        let _ = app.emit("job", &job);
        inner.jobs.push(job);
    }
    queue.pump(&app);
    Ok(())
}

/// Ce que vise une action : un téléchargement, le lot d'une playlist, ou tout.
fn aims(job: &Job, id: Option<i64>, batch: Option<i64>) -> bool {
    id.is_none_or(|id| job.id == id) && batch.is_none_or(|batch| job.request.playlist.as_ref().is_some_and(|m| m.batch == batch))
}

#[tauri::command]
pub fn pause_downloads(app: AppHandle, queue: State<Queue>, id: Option<i64>, batch: Option<i64>) {
    queue.pause(&app, |job| aims(job, id, batch));
    // Une pause libère une place pour le suivant.
    queue.pump(&app);
}

/// Pour un téléchargement ou une playlist, relance aussi ce qui est en erreur.
#[tauri::command]
pub fn resume_downloads(app: AppHandle, queue: State<Queue>, id: Option<i64>, batch: Option<i64>) {
    let precise = id.is_some() || batch.is_some();
    queue.resume(&app, |job| aims(job, id, batch) && (job.status == Status::Paused || (precise && job.status == Status::Error)));
}

/// Retire de la liste. Un fichier déjà terminé reste sur le disque.
#[tauri::command]
pub fn remove_download(app: AppHandle, queue: State<Queue>, id: Option<i64>, batch: Option<i64>) -> Result<(), String> {
    if id.is_none() && batch.is_none() {
        return Ok(());
    }
    {
        let mut inner = queue.lock();
        let gone: Vec<Job> = inner.jobs.iter().filter(|j| aims(j, id, batch)).cloned().collect();
        inner
            .store
            .together(|store| {
                for job in &gone {
                    store.remove(job.id)?;
                    // Annulée avant la fin : la vidéo n'est pas sur le PC, sa playlist doit le savoir.
                    if let Some(member) = job.request.playlist.as_ref().filter(|_| job.status != Status::Done) {
                        store.settle(member.id, &job.request.url, None)?;
                    }
                }
                Ok(())
            })
            .map_err(|e| e.to_string())?;
        inner.jobs.retain(|j| !aims(j, id, batch));
        for job in &gone {
            match inner.running.get(&job.id) {
                // Le dossier de travail sera effacé quand le moteur l'aura libéré.
                Some(run) => run.stop(),
                None => {
                    let _ = fs::remove_dir_all(work_dir(job));
                }
            }
        }
        let ids: Vec<i64> = gone.iter().map(|j| j.id).collect();
        let _ = app.emit("jobs-removed", &ids);
    }
    queue.pump(&app);
    Ok(())
}

fn finished_file(queue: &Queue, id: i64) -> Result<PathBuf, String> {
    let path = queue.lock().job(id).and_then(|j| j.path.clone());
    path.filter(|p| p.exists()).ok_or_else(|| t().file_missing.to_owned())
}

#[tauri::command]
pub fn play_download(app: AppHandle, queue: State<Queue>, id: i64) -> Result<(), String> {
    let path = finished_file(&queue, id)?;
    app.opener().open_path(path.to_string_lossy(), None::<&str>).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn show_download(app: AppHandle, queue: State<Queue>, id: i64) -> Result<(), String> {
    let path = finished_file(&queue, id)?;
    // Des chapitres : le dossier s'ouvre directement sur eux.
    if path.is_dir() {
        return app.opener().open_path(path.to_string_lossy(), None::<&str>).map_err(|e| e.to_string());
    }
    app.opener().reveal_item_in_dir(path).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        store::tests::request,
        subtitles::{Clip, Track},
    };

    #[test]
    fn conversions_share_the_power() {
        let dir = tempfile::tempdir().unwrap();
        let queue = Queue::open(&dir.path().join("q.db")).unwrap();
        let run = Run::default();
        let sounds: Vec<_> = (0..4).map(|id| queue.wait_turn(id, 1, &run).unwrap()).collect();
        assert_eq!(queue.line().used, Queue::WHOLE);
        // Plus de place : un arrêt doit quitter la file sans la bloquer.
        run.stop();
        assert!(queue.wait_turn(9, Queue::WHOLE, &run).is_none());
        assert!(queue.line().waiting.is_empty());
        drop(sounds);
        let video = queue.wait_turn(10, Queue::WHOLE, &Run::default()).unwrap();
        assert_eq!(queue.line().used, Queue::WHOLE);
        drop(video);
        assert_eq!(queue.line().used, 0);
    }

    #[test]
    fn folders_are_measured() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("a"), "123").unwrap();
        fs::write(dir.path().join("b"), "45").unwrap();
        assert_eq!((size(dir.path()), size(&dir.path().join("a")), size(&dir.path().join("c"))), (Some(5), Some(3), None));
    }

    #[test]
    fn local_files_are_accepted() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a.mkv");
        fs::write(&file, "").unwrap();
        let local = Request { source: "local".into(), url: file.to_string_lossy().into_owned(), max_quality: Some(720), ..request() };
        assert!(check(&local).is_ok());
        assert!(check(&Request { max_quality: Some(1), ..local }).is_err());
    }

    #[test]
    fn invalid_requests_are_refused() {
        assert!(check(&request()).is_ok());
        for bad in [
            Request { url: "--exec".into(), ..request() },
            Request { ext: "exe".into(), ..request() },
            Request { video_format: Some("-x".into()), ..request() },
            Request { video_format: None, ..request() },
            Request { dir: "relatif".into(), ..request() },
            Request {
                playlist: Some(crate::store::Member { id: 1, batch: 1, title: "P".into(), number: 1, width: 2, count: 1, song: None }),
                ..request()
            },
            Request { split: vec![1], ..request() },
            Request { source: "local".into(), url: "C:\\absent.mkv".into(), ..request() },
            Request { video_bitrate: Some(1), ..request() },
            Request { convert_video: Some("DivX".into()), ..request() },
            Request { convert_audio: Some("-c".into()), ..request() },
            Request { clip: Some(Clip { start: 9.0, end: 3.0 }), ..request() },
            Request { clip: Some(Clip { start: f64::NAN, end: 3.0 }), ..request() },
            Request { subtitles: Some(Track { lang: ".*".into(), auto: false }), ..request() },
        ] {
            assert!(check(&bad).is_err());
        }
    }
}
