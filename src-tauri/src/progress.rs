//! Lecture des lignes de progression de yt-dlp.

pub const DOWNLOAD: &str = "download:@dl|%(progress.status)s|%(progress.downloaded_bytes)s|%(progress.total_bytes)s|%(progress.total_bytes_estimate)s|%(progress.speed)s|%(info.format_id)s";
pub const START: &str = "before_dl:@start|%(format_id)s";
pub const FILE: &str = "after_move:@file|%(format_id)s|%(filepath)s";

#[derive(Debug, PartialEq)]
pub struct Step {
    /// De 0 à 100, image et son réunis.
    pub percent: f32,
    /// En octets par seconde.
    pub speed: Option<f64>,
    /// En secondes.
    pub left: Option<u64>,
}

struct Stream {
    format: String,
    done: f64,
    total: f64,
}

/// L'image et le son sont téléchargés l'un après l'autre : on additionne les deux.
pub struct Progress {
    streams: Vec<Stream>,
    current: usize,
    /// Durée de l'extrait. FFmpeg le télécharge et ne donne que le temps atteint, pas la taille.
    clip: Option<f64>,
}

impl Progress {
    /// Flux attendus, dans l'ordre, avec leur taille annoncée.
    pub fn new(expected: impl IntoIterator<Item = (String, Option<u64>)>, clip: Option<f64>) -> Self {
        let streams =
            expected.into_iter().map(|(format, size)| Stream { format, done: 0.0, total: size.unwrap_or(0).max(1) as f64 }).collect();
        Self { streams, current: 0, clip }
    }

    pub fn read(&mut self, line: &str) -> Option<Step> {
        let line = line.trim_end();
        if let Some(format) = line.strip_prefix("@start|") {
            self.current = self.streams.iter().position(|s| s.format == format)?;
            return None;
        }
        if let (Some(length), Some(position)) = (self.clip, crate::assemble::position(line)) {
            let stream = self.streams.get_mut(self.current)?;
            stream.done = stream.total * (position / length).min(1.0);
            return Some(self.step(None));
        }
        let mut parts = line.strip_prefix("@dl|")?.split('|');
        let status = parts.next()?;
        let mut number = || parts.next().and_then(|v| v.parse::<f64>().ok());
        let (done, total, estimate, speed) = (number(), number(), number(), number());
        let format = parts.next()?;
        self.current = self.streams.iter().position(|s| s.format == format)?;
        let stream = &mut self.streams[self.current];
        // Pour un extrait, la taille annoncée est celle de la vidéo entière.
        if let Some(total) = total.or(estimate).filter(|_| self.clip.is_none()) {
            stream.total = total;
        }
        stream.done = match (status, self.clip) {
            ("finished", _) => stream.total.max(done.unwrap_or(0.0)),
            (_, Some(_)) => stream.done,
            _ => done.unwrap_or(stream.done),
        };
        stream.total = stream.total.max(stream.done);
        Some(self.step(speed))
    }

    fn step(&mut self, speed: Option<f64>) -> Step {
        // Un flux entamé signifie que les précédents sont complets (utile après une reprise).
        for earlier in &mut self.streams[..self.current] {
            earlier.done = earlier.total;
        }
        let (done, total) = self.streams.iter().fold((0.0, 0.0), |(d, t), s| (d + s.done, t + s.total));
        Step {
            percent: (done / total * 100.0).clamp(0.0, 100.0) as f32,
            speed,
            left: speed.filter(|s| *s > 0.0).map(|s| ((total - done) / s).ceil() as u64),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn progress(clip: Option<f64>) -> Progress {
        Progress::new([("401".into(), Some(900)), ("251".into(), Some(100))], clip)
    }

    #[test]
    fn streams_are_added_up() {
        let mut p = progress(None);
        assert_eq!(p.read("@dl|downloading|450|900|NA|50.0|401"), Some(Step { percent: 45.0, speed: Some(50.0), left: Some(11) }));
        assert_eq!(p.read("@dl|finished|900|900|NA|NA|401").unwrap().percent, 90.0);
        assert_eq!(p.read("@dl|downloading|50|100|NA|NA|251").unwrap().percent, 95.0);
        assert_eq!(p.read("@dl|finished|NA|100|NA|NA|251").unwrap().percent, 100.0);
    }

    #[test]
    fn resuming_on_the_second_stream() {
        assert_eq!(progress(None).read("@dl|downloading|50|NA|100.0|NA|251").unwrap().percent, 95.0);
    }

    #[test]
    fn a_clip_is_measured_in_time() {
        let mut p = progress(Some(20.0));
        assert_eq!(p.read("@start|401"), None);
        assert_eq!(p.read("out_time_us=10000000").unwrap().percent, 45.0);
        p.read("@start|251");
        assert_eq!(p.read("out_time_us=10000000").unwrap().percent, 95.0);
        assert_eq!(p.read("@dl|finished|99999|99999|NA|NA|251").unwrap().percent, 100.0);
    }

    #[test]
    fn other_lines_are_ignored() {
        assert_eq!(progress(None).read("[youtube] bla"), None);
        assert_eq!(progress(None).read("out_time_us=10"), None);
        assert_eq!(progress(None).read("@dl|downloading|1|2|3|4|inconnu"), None);
    }
}
