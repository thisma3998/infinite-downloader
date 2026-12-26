//! Requêtes simples, avec les certificats et le chiffrement de Windows.

use std::time::Duration;

use ureq::tls::{RootCerts, TlsConfig, TlsProvider};

/// Une miniature pèse quelques centaines de Ko : au-delà, ce n'en est pas une.
const MAX_IMAGE: u64 = 10_000_000;

pub fn agent() -> ureq::Agent {
    build(Duration::from_secs(20))
}

/// Pour les gros fichiers, sur une connexion lente.
pub fn patient_agent() -> ureq::Agent {
    build(Duration::from_secs(15 * 60))
}

fn build(timeout: Duration) -> ureq::Agent {
    let tls = TlsConfig::builder().provider(TlsProvider::NativeTls).root_certs(RootCerts::PlatformVerifier).build();
    ureq::Agent::config_builder().timeout_global(Some(timeout)).tls_config(tls).build().into()
}

/// Les miniatures ne viennent que des serveurs d'images de YouTube et de Vimeo.
pub fn image_host(url: &str) -> bool {
    let host = url.strip_prefix("https://").and_then(|rest| rest.split('/').next()).unwrap_or("");
    host.ends_with(".ytimg.com") || host == "i.vimeocdn.com"
}

pub fn image(url: &str) -> Option<Vec<u8>> {
    if !image_host(url) {
        return None;
    }
    agent().get(url).call().ok()?.body_mut().with_config().limit(MAX_IMAGE).read_to_vec().ok()
}

#[cfg(test)]
mod tests {
    use super::image_host;

    #[test]
    fn only_known_image_servers() {
        assert!(image_host("https://i.ytimg.com/vi/x/mqdefault.jpg"));
        assert!(image_host("https://i.vimeocdn.com/video/1"));
        for bad in ["http://i.ytimg.com/x", "https://ytimg.com.pirate.test/x", "https://exemple.fr/i.ytimg.com", "file:///c:/x"] {
            assert!(!image_host(bad), "{bad}");
        }
    }
}
