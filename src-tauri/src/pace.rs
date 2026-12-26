//! Rythme des demandes à YouTube.
//!
//! Trop de vidéos lues en peu de temps, et YouTube demande une vérification anti-robot. yt-dlp estime
//! la limite à 300 vidéos par heure sans compte. On reste en dessous : les premières partent tout de
//! suite, les suivantes sont espacées. Si YouTube bloque quand même, tout attend, puis une seule vidéo
//! tente sa chance avant que les autres ne repartent.

use std::{
    collections::VecDeque,
    fs,
    path::PathBuf,
    sync::{Mutex, MutexGuard},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, State};

use crate::queue::Queue;

/// Vidéos lues sans attendre, sur une heure glissante.
const FREE: usize = 20;
const HOUR: Duration = Duration::from_secs(60 * 60);
const GAP: Duration = Duration::from_secs(15);
/// Attente avant chaque nouvel essai, en minutes. La dernière se répète.
const WAITS: [u64; 4] = [30, 60, 120, 240];

#[derive(Default)]
pub struct Pace {
    state: Mutex<Inner>,
    /// Garde la pause d'une ouverture à l'autre.
    file: Option<PathBuf>,
}

#[derive(Default)]
struct Inner {
    recent: VecDeque<Instant>,
    block: Option<Block>,
    /// Téléchargement en train de vérifier si YouTube répond de nouveau.
    probe: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
struct Block {
    /// En secondes depuis 1970.
    until: u64,
    level: usize,
}

fn seconds(time: SystemTime) -> u64 {
    time.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

impl Pace {
    pub fn open(file: PathBuf) -> Self {
        let block = fs::read(&file).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok());
        Self { state: Mutex::new(Inner { block, ..Inner::default() }), file: Some(file) }
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn save(&self, block: Option<Block>) {
        let Some(file) = &self.file else { return };
        let _ = match block.and_then(|b| serde_json::to_vec(&b).ok()) {
            Some(bytes) => fs::write(file, bytes),
            None => fs::remove_file(file),
        };
    }

    /// Une demande part vers YouTube.
    pub fn note(&self) {
        self.lock().recent.push_back(Instant::now());
    }

    /// Réserve une demande pour un téléchargement. Pendant une pause, c'est lui qui sert d'essai.
    pub fn start(&self, id: i64) {
        let mut state = self.lock();
        state.recent.push_back(Instant::now());
        state.probe = state.block.map(|_| id);
    }

    /// Temps à attendre avant de lire la prochaine vidéo. Rien : elle peut partir.
    pub fn hold(&self, playlist: bool) -> Option<Duration> {
        self.hold_at(playlist, Instant::now(), SystemTime::now())
    }

    fn hold_at(&self, playlist: bool, now: Instant, clock: SystemTime) -> Option<Duration> {
        let mut state = self.lock();
        if let Some(block) = state.block {
            if state.probe.is_some() {
                // La fin de l'essai en cours relancera la file.
                return Some(HOUR);
            }
            let left = block.until.saturating_sub(seconds(clock));
            return (left > 0).then(|| Duration::from_secs(left));
        }
        while state.recent.front().is_some_and(|t| now.duration_since(*t) >= HOUR) {
            state.recent.pop_front();
        }
        if !playlist || state.recent.len() < FREE {
            return None;
        }
        let since = now.duration_since(*state.recent.back()?);
        GAP.checked_sub(since).filter(|d| !d.is_zero())
    }

    /// YouTube a répondu, même pour dire qu'une vidéo n'existe pas. Vrai si une pause se termine.
    /// `id` : un téléchargement lancé avant la pause ne prouve rien, seul l'essai compte. Rien : lien collé.
    pub fn answered(&self, id: Option<i64>) -> bool {
        let mut state = self.lock();
        if id.is_some() && state.probe != id {
            return false;
        }
        state.probe = None;
        let ended = state.block.take().is_some();
        if ended {
            self.save(None);
        }
        ended
    }

    /// L'essai n'a rien donné (arrêté, ou plus d'Internet) : un autre pourra le refaire.
    pub fn abandoned(&self, id: i64) {
        let mut state = self.lock();
        if state.probe == Some(id) {
            state.probe = None;
        }
    }

    /// YouTube demande une vérification. Vrai si c'est une nouvelle pause.
    pub fn refused(&self, id: Option<i64>) -> bool {
        self.refused_at(id, SystemTime::now())
    }

    fn refused_at(&self, id: Option<i64>, clock: SystemTime) -> bool {
        let mut state = self.lock();
        let now = seconds(clock);
        // Deux vidéos lancées ensemble peuvent être refusées à la suite : c'est le même blocage.
        let other = state.probe.is_some() && state.probe != id;
        if other || state.block.is_some_and(|b| b.until > now) {
            return false;
        }
        let level = state.block.map_or(0, |b| (b.level + 1).min(WAITS.len() - 1));
        let first = state.block.is_none();
        let block = Block { until: now + WAITS[level] * 60, level };
        state.block = Some(block);
        state.probe = None;
        self.save(Some(block));
        first
    }

    /// L'utilisateur veut réessayer tout de suite.
    fn retry(&self) {
        if let Some(block) = &mut self.lock().block {
            block.until = 0;
        }
    }

    /// Fin de la pause, en secondes depuis 1970.
    pub fn until(&self) -> Option<u64> {
        self.lock().block.map(|b| b.until)
    }

    pub fn tell(&self, app: &AppHandle) {
        let _ = app.emit("youtube-pause", self.until());
    }
}

#[tauri::command]
pub fn youtube_pause(pace: State<Pace>) -> Option<u64> {
    pace.until()
}

#[tauri::command]
pub fn retry_youtube(app: AppHandle, pace: State<Pace>) {
    pace.retry();
    pace.tell(&app);
    app.state::<Queue>().pump(&app);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_ones_go_at_once() {
        let pace = Pace::default();
        for _ in 0..FREE {
            assert_eq!(pace.hold(true), None);
            pace.start(1);
        }
        let wait = pace.hold(true).unwrap();
        assert!(wait <= GAP && wait > GAP - Duration::from_secs(1), "{wait:?}");
        // Une vidéo seule n'attend jamais son tour.
        assert_eq!(pace.hold(false), None);
        let later = |s| pace.hold_at(true, Instant::now() + Duration::from_secs(s), SystemTime::now());
        assert_eq!(later(16), None);
        assert_eq!(later(3601), None);
    }

    #[test]
    fn a_refusal_stops_everything_then_one_tries() {
        let pace = Pace::default();
        let clock = SystemTime::now();
        assert!(pace.refused_at(Some(1), clock));
        assert!(!pace.refused_at(Some(2), clock), "même blocage");
        let hold = |minutes: u64| pace.hold_at(false, Instant::now(), clock + Duration::from_secs(minutes * 60));
        assert!(hold(29).is_some());
        assert_eq!(hold(31), None);
        pace.start(3);
        assert!(hold(31).is_some(), "une seule à la fois");
        assert!(!pace.answered(Some(2)), "lancée avant la pause");
        // Toujours bloqué : l'attente suivante est plus longue.
        assert!(!pace.refused_at(Some(3), clock + Duration::from_secs(31 * 60)));
        assert!(hold(31 + 59).is_some());
        assert_eq!(hold(31 + 61), None);
        pace.start(4);
        assert!(pace.answered(Some(4)));
        assert_eq!((hold(0), pace.until()), (None, None));
        assert!(!pace.answered(None));
    }

    #[test]
    fn an_abandoned_try_lets_another_one_go() {
        let pace = Pace::default();
        pace.refused(None);
        pace.retry();
        assert_eq!(pace.hold(true), None);
        pace.start(1);
        assert!(pace.hold(true).is_some());
        pace.abandoned(2);
        assert!(pace.hold(true).is_some());
        pace.abandoned(1);
        assert_eq!(pace.hold(true), None);
    }

    #[test]
    fn the_pause_survives_a_restart() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("pause.json");
        Pace::open(file.clone()).refused(None);
        let again = Pace::open(file.clone());
        assert!(again.hold(true).is_some());
        again.answered(None);
        assert!(!file.exists() && Pace::open(file).until().is_none());
    }
}
