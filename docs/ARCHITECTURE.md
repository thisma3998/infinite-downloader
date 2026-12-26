# Architecture

[English](ARCHITECTURE.en.md)

Deux moitiés : une interface web légère (TypeScript, sans framework) et une partie système en Rust, réunies par [Tauri 2](https://tauri.app). Les téléchargements et conversions sont faits par trois programmes séparés, livrés avec l'app : yt-dlp, Deno (dont yt-dlp a besoin pour YouTube) et FFmpeg.

Les commentaires du code sont en français, les noms et les messages de commit en anglais.

## Organisation

```
src/                    Interface (TypeScript, sans framework)
  main.ts               Démarrage, barre de titre, navigation, raccourcis, glisser-déposer
  locales/              Tous les textes affichés, un fichier par langue
  core/i18n.ts          Langue en cours
  core/links.ts         Reconnaissance des liens
  core/format.ts        Choix du format, conteneur, taille estimée, textes
  core/local.ts         Fichiers du PC : ce qui change pour chacun, débit, textes
  core/presets.ts       Préréglages fournis et personnels
  core/time.ts          Temps écrits à la main, contrôle de l'extrait
  core/playlist.ts      Playlists : tri, cases, estimation, textes
  core/batch.ts         Playlists en cours : avancement et temps restant
  core/followed.ts      Copie des playlists suivies tenues par Rust
  core/downloads.ts     Copie de la file tenue par Rust, vidéos regroupées par playlist
  core/backend.ts       Seul point de contact avec Rust
  core/project.ts       Adresses du dépôt et du don
  core/app-update.ts    Recherche d'une nouvelle version de l'app
  core/settings.ts      Réglages et thème
  ui/                   Création d'éléments, logo, infini de progression, commandes communes
  views/                Un fichier par écran (found.ts : vidéo reconnue, playlist.ts : playlist reconnue,
                        followed.ts : playlists suivies, files.ts : fichiers du PC)
  ui/virtual.ts         Longue liste : seules les lignes visibles existent
  ui/drop.ts            Dépôt d'un lien ou de fichiers
  ui/update.ts          Bandeau « nouvelle version »
  styles/app.css        Couleurs et styles
src-tauri/              Partie système (Rust, Tauri 2)
  src/lib.rs            Assemblage de l'app, démarrage et fermeture
  src/locales/          Erreurs et notifications, un fichier par langue
  src/analyze.rs        Lecture d'un lien
  src/playlist.rs       Playlists : lecture, numéros, suivi, nouveautés
  src/rules.rs          Format commun à une playlist, appliqué à chaque vidéo
  src/pace.rs           Rythme des demandes à YouTube, et pause s'il bloque
  src/media.rs          Tri des formats de yt-dlp
  src/vimeo.rs          Infos publiques de Vimeo
  src/queue.rs          File d'attente, pause, reprise, rangement du fichier
  src/task.rs           Déroulement d'un téléchargement, de bout en bout
  src/assemble.rs       Commande FFmpeg finale : assemblage, conversion, miniature, infos
  src/probe.rs          Lecture d'un fichier avec FFprobe
  src/local.rs          Fichiers du PC : infos et miniatures
  src/drop.rs           Emplacement des fichiers déposés
  src/encoders.rs       Encodeurs, détection de la carte graphique, débits
  src/subtitles.rs      Langues, découpe des sous-titres, extrait
  src/update.rs         Mise à jour de yt-dlp
  src/app_update.rs     Mise à jour de l'app elle-même
  src/moved.rs          Reprise des données si l'identifiant de l'app change
  src/notify.rs         Notifications Windows
  src/http.rs           Requêtes simples et miniatures
  src/progress.rs       Lignes de progression de yt-dlp
  src/store.rs          Historique SQLite
  src/names.rs          Noms de fichiers
  src/failure.rs        Erreurs des moteurs en français
  src/process.rs        Lancement et arrêt des moteurs
  src/engines.rs        Moteurs embarqués, accès au compte
  src/settings.rs       Réglages
  fixtures/             Réponses réelles de yt-dlp, pour les tests
  capabilities/         Droits accordés à la fenêtre
  engines/              Moteurs, téléchargés, hors de git
scripts/                Moteurs, logo, publication, inspection de l'app, faux yt-dlp pour les essais
tests/                  Tests de l'interface
docs/                   Architecture, conversion, licences des composants
```

## Parcours d'un téléchargement

1. `links.ts` reconnaît le lien et le remet en forme. `analyze.rs` n'accepte que cette forme.
2. `analyze.rs` lance yt-dlp, `media.rs` garde un flux par qualité et par codec. Pour YouTube, la réponse est gardée une heure au plus et sert au téléchargement, une seule fois.
3. L'interface envoie une demande (`DownloadRequest`), vérifiée puis enregistrée par `queue.rs`.
4. Le moteur travaille dans un dossier caché `.infinite-<numéro>`, à l'intérieur du dossier choisi.
5. L'image et le son arrivent dans deux fichiers séparés. `fetched.json` note qu'ils sont complets, et la place est libérée pour le téléchargement suivant.
6. `assemble.rs` réunit tout en un seul passage de FFmpeg, et ne convertit que ce qui est demandé.
7. Une fois complet, le fichier reçoit son vrai nom et le dossier caché disparaît.

Un fichier du PC (`source: "local"`) commence directement à l'étape 6 : il est lu là où il se trouve. Avec un découpage, l'étape 6 est répétée pour chaque chapitre, dans un dossier.

## Parcours d'une playlist

1. `playlist.rs` lit la liste en une seule demande (`--flat-playlist`) : titres et durées, mais pas les codecs. Pour Vimeo, les titres sont demandés vidéo par vidéo, jusqu'à 60.
2. L'interface envoie une règle de format (`Rule`) et les vidéos cochées. `playlist.rs` note chaque vidéo vue, avec son numéro, et met en file un lot (`batch`).
3. Au tour d'une vidéo, `task.rs` la lit, `rules.rs` choisit ses flux, puis le parcours ci-dessus reprend à l'étape 4. Le choix est enregistré : une reprise ne le refait pas.
4. `pace.rs` décide quand la vidéo suivante de YouTube peut partir : 20 sans attendre sur une heure glissante, puis une toutes les 15 secondes.
5. Erreur `blocked` (« not a bot » ou 429) : la vidéo retourne en attente et tout YouTube s'arrête 30 min, puis 1 h, 2 h et 4 h. Une seule vidéo sert d'essai à chaque fois. La pause survit à une fermeture (`youtube-pause.json`).

État d'une vidéo dans sa playlist (`playlist_items`) : absente de la table = nouvelle, `taken = 0` = laissée de côté, `taken = 1` = téléchargée ou en cours. Une vidéo indisponible n'est pas notée, pour compter comme nouvelle si elle le devient.

`rules.rs` et `core/format.ts` suivent la même logique de choix, comme `pace.rs` et `core/playlist.ts` pour le rythme : les changer ensemble.

Les conversions se partagent la puissance (`Queue::wait_turn`) : une vidéo la prend toute, un son un quart.

Pause : le moteur est arrêté, le dossier caché reste. Reprise : yt-dlp continue où il en était. Une conversion interrompue recommence, sans retélécharger.

## Mises à jour

**yt-dlp** (`update.rs`) : une fois par jour, l'app lit la dernière version sur le dépôt officiel, vérifie l'empreinte SHA-256, puis lance le nouveau moteur avec nos options avant de l'adopter. La version de l'installateur reste en secours : l'app prend toujours la plus récente des deux.

**L'app** (`app_update.rs`) : à l'ouverture, elle lit `latest.json` dans la dernière publication GitHub. Le fichier téléchargé doit être signé avec la clé privée du projet, dont la moitié publique est dans `tauri.conf.json`. Rien ne s'installe sans un clic.

Deno et FFmpeg ne changent qu'avec une nouvelle version de l'app.

## Langues

`src/locales/fr.ts` et `src-tauri/src/locales/mod.rs` servent de modèles : le compilateur refuse une traduction incomplète. Un test (`tests/i18n.test.ts`) refuse aussi un texte accentué écrit en dehors de ces fichiers. Changer de langue recharge l'interface, sans toucher aux téléchargements, qui vivent côté Rust. Les textes enregistrés dans l'historique gardent la langue du jour où ils ont été écrits.

## Données de l'app

| Emplacement | Contenu |
|---|---|
| `%APPDATA%\io.github.thisma3998.infinitedownloader\settings.json` | Réglages |
| `%APPDATA%\io.github.thisma3998.infinitedownloader\downloads.db` | File d'attente, historique et playlists (SQLite, voir `store.rs`) |
| `%APPDATA%\io.github.thisma3998.infinitedownloader\youtube-pause.json` | Pause demandée par YouTube, présent seulement pendant celle-ci |
| `%LOCALAPPDATA%\io.github.thisma3998.infinitedownloader` | Cache, et versions de yt-dlp téléchargées (`engines`) |

La base évolue par paliers (`user_version`) : on en ajoute un, on ne modifie jamais les précédents.

## Choix à connaître avant de modifier

- **Codecs d'origine d'abord.** Jamais de conversion si le site fournit déjà le codec voulu. Débits et mesures : [CONVERSION.md](CONVERSION.md).
- **Ne pas déranger YouTube.** Une seule demande par vidéo (`--load-info-json`), rythme limité (`pace.rs`). Trop de demandes déclenchent une vérification anti-robot pendant des heures. On ne cherche pas à la contourner.
- **Vimeo.** yt-dlp exige un compte pour vimeo.com. L'app lit donc la description publique du lecteur (`vimeo.rs`) et donne le flux à yt-dlp. Ces adresses expirent : on les redemande à chaque lancement. Accès limité ou DRM : refus clair, sans contournement.
- **Rien d'incomplet n'est visible.** Tout se passe dans un dossier caché `.infinite-<numéro>`, et le fichier ne prend son nom qu'une fois terminé. Aucun fichier existant n'est remplacé.
- **Fichiers du PC** : lus sur place, jamais modifiés ni déplacés.
- **Cookies** : copie temporaire donnée à yt-dlp, qui réécrit son fichier, puis effacée. Jamais dans les journaux.
- **Moteurs dans un « job » Windows** (`process.rs`) : une pause ou une fermeture arrête aussi Deno et FFmpeg.
- **Dépôt de fichiers** : une page web ne connaît pas l'emplacement des fichiers. `drop.ts` les transmet à WebView2, `drop.rs` lit les emplacements. Le message doit être un texte, sinon Tauri le rejette. Ne pas activer `dragDropEnabled`, qui empêche de déposer un lien.
- **Listes longues** : `ui/virtual.ts` ne crée que les lignes visibles.
- **yt-dlp décompressé**, et non l'exécutable unique : deux fois plus rapide à démarrer, sans copie oubliée dans le dossier temporaire.
- **Droits de la fenêtre** (`capabilities/`) : le strict nécessaire. Toute adresse reçue de l'interface est revérifiée côté Rust.
