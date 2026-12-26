//! Traduction des erreurs des moteurs en phrases utiles.

use serde::Serialize;

use crate::locales::{t, Messages};

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Failure {
    /// « account » : l'interface propose d'ouvrir les réglages. « blocked » : YouTube demande une pause.
    /// « offline » : pas de réponse du tout.
    /// « cancelled » : rien à afficher.
    pub code: &'static str,
    pub message: String,
}

impl Failure {
    pub fn new(message: impl Into<String>) -> Self {
        Self { code: "error", message: message.into() }
    }
    pub fn account(message: impl Into<String>) -> Self {
        Self { code: "account", message: message.into() }
    }
    pub fn is_blocked(&self) -> bool {
        self.code == "blocked"
    }
    pub fn cancelled() -> Self {
        Self { code: "cancelled", message: String::new() }
    }
}

/// Extrait reconnaissable (en minuscules), besoin d'un compte, message affiché.
type Known = (&'static [&'static str], bool, fn(&Messages) -> &'static str);
const KNOWN: &[Known] = &[
    (&["not a bot", "content isn't available, try again later", "content isn’t available, try again later"], true, |t| t.bot_check),
    (&["confirm your age", "age-restricted", "inappropriate for some users"], true, |t| t.age_limit),
    (&["members-only", "members only", "join this channel"], true, |t| t.members_only),
    (&["private video", "video is private"], true, |t| t.private_video),
    (&["only works when logged-in", "login required", "log in", "use --cookies"], true, |t| t.needs_account),
    (&["could not find firefox", "firefox cookies database"], true, |t| t.no_firefox),
    (&["netscape format", "cookies file"], true, |t| t.bad_cookies),
    (&["drm"], false, |t| t.drm),
    (&["not made this video available in your country", "geo restrict", "not available from your location"], false, |t| t.wrong_country),
    (&["requested format is not available"], false, |t| t.format_gone),
    (&["no space left", "errno 28", "winerror 112"], false, |t| t.disk_full),
    (&["permission denied", "winerror 5]"], false, |t| t.write_refused),
    (&["premieres in", "live event will begin"], false, |t| t.not_aired),
    (&["429", "too many requests"], false, |t| t.too_many),
    (
        &[
            "getaddrinfo",
            "timed out",
            "unable to connect",
            "connection refused",
            "connection reset",
            "failed to resolve",
            "network is unreachable",
            "connection aborted",
            "io error",
        ],
        false,
        |t| t.offline,
    ),
    (&["video unavailable", "video is unavailable", "has been removed", "does not exist", "been terminated", "404"], false, |t| {
        t.not_found
    }),
    (&["403"], false, |t| t.forbidden),
];

/// `stderr` : tout ce que yt-dlp a écrit comme erreur.
pub fn explain(stderr: &str) -> Failure {
    // Les avertissements ne sont pas la cause : seule la dernière vraie erreur compte.
    let line = stderr.lines().rev().find(|l| l.to_lowercase().contains("error:")).unwrap_or("").trim();
    let lower = line.to_lowercase();
    for (needles, account, message) in KNOWN {
        if needles.iter().any(|n| lower.contains(n)) {
            if needles.contains(&"not a bot") || needles.contains(&"429") {
                return Failure { code: "blocked", message: message(t()).to_owned() };
            }
            if needles.contains(&"getaddrinfo") {
                return Failure { code: "offline", message: message(t()).to_owned() };
            }
            return if *account { Failure::account(message(t())) } else { Failure::new(message(t())) };
        }
    }
    let detail: String = line.trim_start_matches("ERROR:").trim().chars().take(200).collect();
    Failure::new(if detail.is_empty() { t().stopped_silently.to_owned() } else { (t().engine_error)(&detail) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_errors_are_explained() {
        let vimeo = explain("WARNING: x\nERROR: [vimeo] 1: The web client only works when logged-in. Use --cookies");
        assert_eq!(vimeo.code, "account");
        assert!(explain("ERROR: This format is DRM protected; Try").message.contains("DRM"));
        assert!(explain("ERROR: [youtube] x: Video unavailable").message.contains("introuvable"));
        assert!(explain("ERROR: unable to write data: [Errno 28] No space left on device").message.contains("plein"));
    }

    #[test]
    fn a_block_is_recognized() {
        assert!(explain("ERROR: [youtube] x: Sign in to confirm you’re not a bot. Use --cookies").is_blocked());
        assert!(explain("ERROR: HTTP Error 429: Too Many Requests").is_blocked());
        assert!(!explain("ERROR: [youtube] x: Video unavailable").is_blocked());
    }

    #[test]
    fn unknown_errors_keep_the_detail() {
        assert_eq!(explain("ERROR: bizarre").message, "Erreur du moteur : bizarre");
        assert!(explain("").message.contains("sans explication"));
        assert!(explain("WARNING: Unknown codec iamf").message.contains("sans explication"));
    }
}
