//! Reprise des données quand l'identifiant de l'app change.
//!
//! Windows range les données d'une app dans un dossier à son identifiant. S'il change, l'ancien dossier
//! prend le nouveau nom au premier lancement : réglages, historique et playlists suivies sont conservés.

use std::{env, fs, path::Path};

/// Fin commune à tous les identifiants que l'app a portés.
const SUFFIX: &str = ".infinitedownloader";

/// À appeler avant tout le reste : Tauri crée le nouveau dossier dès son démarrage.
pub fn adopt(identifier: &str) {
    if !identifier.ends_with(SUFFIX) {
        return;
    }
    for variable in ["APPDATA", "LOCALAPPDATA"] {
        if let Some(root) = env::var_os(variable) {
            rename_previous(Path::new(&root), identifier);
        }
    }
}

fn rename_previous(root: &Path, identifier: &str) {
    let new = root.join(identifier);
    if new.exists() {
        return;
    }
    let previous = fs::read_dir(root).into_iter().flatten().flatten().find(|entry| {
        let name = entry.file_name();
        name.to_str().is_some_and(|name| name.ends_with(SUFFIX) && name != identifier) && entry.path().is_dir()
    });
    if let Some(previous) = previous {
        if let Err(error) = fs::rename(previous.path(), new) {
            eprintln!("anciennes données : {error}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn data_follows_the_new_identifier() {
        let dir = tempfile::tempdir().unwrap();
        for name in ["org.ancien.infinitedownloader", "org.ancien.infinitedownloader.essai", "autre.app"] {
            fs::create_dir(dir.path().join(name)).unwrap();
        }
        fs::write(dir.path().join("org.ancien.infinitedownloader").join("settings.json"), "{}").unwrap();
        rename_previous(dir.path(), "org.nouveau.infinitedownloader");
        assert!(dir.path().join("org.nouveau.infinitedownloader").join("settings.json").is_file());
        assert!(dir.path().join("org.ancien.infinitedownloader.essai").is_dir() && dir.path().join("autre.app").is_dir());
        // Une seconde fois : rien ne bouge, même si un ancien dossier réapparaît.
        fs::create_dir(dir.path().join("org.ancien.infinitedownloader")).unwrap();
        rename_previous(dir.path(), "org.nouveau.infinitedownloader");
        assert!(dir.path().join("org.ancien.infinitedownloader").is_dir());
    }
}
