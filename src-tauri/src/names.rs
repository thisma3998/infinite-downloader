//! Noms des fichiers enregistrés.

use std::path::{Path, PathBuf};

use crate::{locales::t, settings::FileName};

const MAX_CHARS: usize = 150;

/// Rend un texte utilisable comme nom de fichier sous Windows.
pub fn clean(text: &str) -> String {
    let replaced: String = text
        .chars()
        .filter_map(|c| match c {
            '"' => Some('\''),
            ':' | '/' | '\\' | '|' => Some('-'),
            '<' | '>' | '?' | '*' => None,
            c if c.is_control() => Some(' '),
            c => Some(c),
        })
        .collect();
    let compact = replaced.split_whitespace().collect::<Vec<_>>().join(" ");
    let short: String = compact.chars().take(MAX_CHARS).collect();
    let name = short.trim_matches(|c| c == '.' || c == ' ');
    let stem = name.split('.').next().unwrap_or("").to_ascii_uppercase();
    let numbered = |p: &str| stem.strip_prefix(p).is_some_and(|n| n.len() == 1 && n.bytes().all(|b| b.is_ascii_digit()));
    if name.is_empty() {
        t().default_name.to_owned()
    } else if matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL") || numbered("COM") || numbered("LPT") {
        format!("_{name}")
    } else {
        name.to_owned()
    }
}

/// `date` au format de yt-dlp : 20251225.
pub fn base(pattern: FileName, title: &str, author: Option<&str>, date: Option<&str>) -> String {
    let prefix = match pattern {
        FileName::Title => None,
        FileName::Author => author.map(|a| format!("{a} - ")),
        FileName::Date => date.filter(|d| d.len() == 8 && d.is_ascii()).map(|d| format!("{}-{}-{} ", &d[..4], &d[4..6], &d[6..])),
    };
    clean(&format!("{}{title}", prefix.unwrap_or_default()))
}

/// Marque un extrait, sans dépasser la longueur maximale.
pub fn clip(base: &str) -> String {
    let mark = t().clip_mark;
    let short: String = base.chars().take(MAX_CHARS - mark.len()).collect();
    format!("{}{mark}", short.trim_end())
}

/// Ne remplace jamais un fichier existant : « Titre (2).mp4 », « Titre (3).mp4 »…
pub fn free_path(dir: &Path, base: &str, ext: &str) -> PathBuf {
    let first = dir.join(format!("{base}.{ext}"));
    if !first.exists() {
        return first;
    }
    (2..).map(|n| dir.join(format!("{base} ({n}).{ext}"))).find(|p| !p.exists()).unwrap_or(first)
}

/// Comme `free_path`, pour un dossier.
pub fn free_folder(dir: &Path, base: &str) -> PathBuf {
    let first = dir.join(base);
    if !first.exists() {
        return first;
    }
    (2..).map(|n| dir.join(format!("{base} ({n})"))).find(|p| !p.exists()).unwrap_or(first)
}

/// « 007 Titre » : numéro d'une vidéo dans sa playlist.
pub fn numbered(number: usize, width: usize, title: &str) -> String {
    format!("{number:0width$} {}", clean(title))
}

/// « 01 Ouverture » : le numéro garde les fichiers dans l'ordre.
pub fn chapter(number: usize, count: usize, title: &str) -> String {
    let width = count.to_string().len().max(2);
    numbered(number, width, title)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_valid_on_windows() {
        assert_eq!(clean("Qui ? Moi : \"test\" / 100% <ok>..."), "Qui Moi - 'test' - 100% ok");
        assert_eq!(clean("???"), "Vidéo");
        assert_eq!(clean("con"), "_con");
        assert_eq!(clean("Concert"), "Concert");
        assert_eq!(clean("com1.mp4"), "_com1.mp4");
        assert_eq!(clean(&"é".repeat(400)).chars().count(), MAX_CHARS);
    }

    #[test]
    fn patterns() {
        assert_eq!(base(FileName::Title, "T", Some("A"), Some("20251225")), "T");
        assert_eq!(base(FileName::Author, "T", Some("A"), None), "A - T");
        assert_eq!(base(FileName::Date, "T", None, Some("20251225")), "2025-12-25 T");
        assert_eq!(base(FileName::Date, "T", None, None), "T");
        assert_eq!(clip("T"), "T (extrait)");
        assert_eq!(clip(&"é".repeat(150)).chars().count(), MAX_CHARS);
    }

    #[test]
    fn chapters_and_folders() {
        assert_eq!((chapter(3, 12, "A/B"), chapter(3, 120, "C")), ("03 A-B".into(), "003 C".into()));
        assert_eq!(numbered(7, 3, "A:B"), "007 A-B");
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("T")).unwrap();
        assert_eq!(free_folder(dir.path(), "T").file_name().unwrap(), "T (2)");
    }

    #[test]
    fn existing_files_are_kept() {
        let dir = tempfile::tempdir().unwrap();
        for expected in ["T.mp4", "T (2).mp4", "T (3).mp4"] {
            let path = free_path(dir.path(), "T", "mp4");
            assert_eq!(path.file_name().unwrap(), expected);
            std::fs::write(path, "").unwrap();
        }
    }
}
