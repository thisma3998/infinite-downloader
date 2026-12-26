//! Faux yt-dlp, pour essayer les playlists sans envoyer une seule demande à YouTube.
//! Jamais livré : il ne sert qu'à la version d'essai (voir README.md).
//!
//! 1. Dans `engines/yt-dlp` de la version d'essai, renommer `yt-dlp.exe` en `yt-dlp-vrai.exe`.
//! 2. `rustc -O scripts/fake-ytdlp.rs -o <essai>/engines/yt-dlp/yt-dlp.exe`
//! 3. Servir trois petits fichiers de 20 s, `a.webm` (Opus), `a.m4a` (AAC) et `v.mp4` (H.264), sur
//!    http://127.0.0.1:8099 : `python -m http.server 8099 --bind 127.0.0.1`
//! 4. Dans l'app, coller `https://www.youtube.com/playlist?list=PLESSAI`.
//!
//! À côté de l'exécutable : `nombre.txt` donne le nombre de vidéos, un fichier `bloque` simule la
//! vérification anti-robot, un fichier `casse` rend la vidéo 7 introuvable, `appels.txt` note chaque appel.
use std::{
    env, fs,
    io::Write,
    process::{exit, Command},
    time::{SystemTime, UNIX_EPOCH},
};

fn info(id: &str) -> String {
    let n: usize = id.trim_start_matches(|c: char| !c.is_ascii_digit()).parse().unwrap_or(0);
    let f = |fid: &str, file: &str, ext: &str, v: &str, a: &str, extra: &str| {
        format!(
            r#"{{"format_id":"{fid}","url":"http://127.0.0.1:8099/{file}","ext":"{ext}","vcodec":"{v}","acodec":"{a}","protocol":"http"{extra}}}"#
        )
    };
    let song = if n % 2 == 0 {
        format!(r#","track":"Vrai titre {n}","artist":"Artiste {n}""#)
    } else {
        String::new()
    };
    format!(
        r#"{{"id":"{id}","title":"Chanson n° {n} : essai","channel":"Chaîne {}","duration":20,"webpage_url":"https://www.youtube.com/watch?v={id}","original_url":"https://www.youtube.com/watch?v={id}","extractor":"youtube","extractor_key":"Youtube","upload_date":"20260101","thumbnail":"https://i.ytimg.com/vi/jNQXAC9IVRw/mqdefault.jpg","formats":[{},{},{}]{song},"_type":"video"}}"#,
        n % 5,
        f("251", "a.webm", "webm", "none", "opus", r#","abr":128,"filesize":320000"#),
        f("140", "a.m4a", "m4a", "none", "mp4a.40.2", r#","abr":128,"filesize":320000"#),
        f(
            "299",
            "v.mp4",
            "mp4",
            "avc1.64002a",
            "none",
            r#","height":1080,"width":1920,"fps":30,"vbr":3000,"tbr":3000,"filesize":7000000"#
        )
    )
}

fn main() {
    let dir = env::current_exe().unwrap().parent().unwrap().to_path_buf();
    let mut args: Vec<String> = env::args().skip(1).collect();
    let last = args.last().cloned().unwrap_or_default();
    let has = |name: &str| args.iter().any(|a| a == name);
    let kind = if has("--flat-playlist") {
        "liste"
    } else if has("--dump-single-json") {
        "lecture"
    } else if has("--load-info-json") {
        "fichier"
    } else {
        "autre"
    };
    let t = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis();
    if let Ok(mut log) = fs::OpenOptions::new().create(true).append(true).open(dir.join("appels.txt")) {
        let _ = writeln!(log, "{t} {kind} {last}");
    }
    if last.contains("showcase/99999") {
        println!(
            r#"{{"title":"Vitrine d'essai","entries":[{{"id":"336812686","url":"https://vimeo.com/336812686"}},{{"id":"79761619","url":"https://vimeo.com/79761619"}}]}}"#
        );
        return;
    }
    if last.contains("list=PLESSAI") {
        let count: usize = fs::read_to_string(dir.join("nombre.txt"))
            .ok()
            .and_then(|s| s.trim().parse().ok())
            .unwrap_or(30);
        let entries: Vec<String> = (1..=count)
            .map(|n| {
                if n == 4 {
                    r#"{"id":"prive000004","title":"[Private video]","duration":null}"#.into()
                } else {
                    format!(
                        r#"{{"id":"essai{n:06}","title":"Chanson n° {n} : essai","channel":"Chaîne {}","duration":{}}}"#,
                        n % 5,
                        100 + n % 200
                    )
                }
            })
            .collect();
        println!(
            r#"{{"title":"Ma liste d'essai","channel":"Moi","thumbnails":[],"entries":[{}]}}"#,
            entries.join(",")
        );
        return;
    }
    if let Some(id) = last.strip_prefix("https://www.youtube.com/watch?v=") {
        if dir.join("bloque").exists() {
            eprintln!("ERROR: [youtube] {id}: Sign in to confirm you’re not a bot. Use --cookies-from-browser");
            exit(1);
        }
        if id.ends_with("000007") && dir.join("casse").exists() {
            eprintln!("ERROR: [youtube] {id}: Video unavailable");
            exit(1);
        }
        std::thread::sleep(std::time::Duration::from_millis(400));
        if kind == "lecture" {
            println!("{}", info(id));
            return;
        }
        let file = env::temp_dir().join(format!("faux-{id}.json"));
        fs::write(&file, info(id)).unwrap();
        // Enlève « -- adresse », remplacé par la réponse toute prête.
        args.pop();
        args.pop();
        args.push("--load-info-json".into());
        args.push(file.to_string_lossy().into_owned());
    }
    let status = Command::new(dir.join("yt-dlp-vrai.exe")).args(&args).status().unwrap();
    exit(status.code().unwrap_or(1));
}
