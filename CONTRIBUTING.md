# Participer au projet

[English below](#english)

Merci de ton intérêt. Une correction, une traduction ou une idée sont les bienvenues. Pour un gros changement, ouvre d'abord une [discussion dans les tickets](https://github.com/thisma3998/infinite-downloader/issues), pour éviter de travailler pour rien.

## Lancer l'app depuis le code

Il faut Windows 10 ou 11, [Node 24](https://nodejs.org) ou plus, [Rust](https://rustup.rs), et Visual Studio Build Tools 2022 avec la charge de travail C++.

| Commande | Effet |
|---|---|
| `npm install` | Installe les dépendances |
| `npm run engines` | Télécharge yt-dlp, Deno et FFmpeg dans `src-tauri/engines` et vérifie leur empreinte |
| `npm run app` | Lance l'app en développement |
| `npm test` | Tests de l'interface |
| `cargo test` dans `src-tauri` | Tests de la partie système. Ceux qui demandent Internet : `cargo test -- --ignored` |
| `cargo clippy --all-targets -- -D warnings` dans `src-tauri` | Vérifications Rust, sans avertissement toléré |
| `npm run logo` | Régénère le logo et les icônes |
| `npm run release` | Fabrique l'installateur et le place à la racine du projet |

L'organisation du code est dans [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

## Habitudes du projet

- Interface épurée : ne jamais afficher un réglage ou un bouton qui ne fait encore rien.
- Commentaires en français, noms et messages de commit en anglais. Un commentaire dit pourquoi, pas quoi.
- Tout texte affiché va dans les fichiers de langue, en français et en anglais.
- Pas de contournement des protections (DRM, accès limité, vérification anti-robot).
- Une version = le même numéro dans `package.json` et `src-tauri/Cargo.toml`, et une note dans `PATCHNOTES.md` et `PATCHNOTES.en.md`. Un test le vérifie.

## Ajouter une langue

1. Copier `src/locales/en.ts`, le traduire, puis l'ajouter à `LANGUAGES` dans `src/core/i18n.ts`.
2. Copier `src-tauri/src/locales/en.rs`, le traduire, puis compléter `Language`, `Choice`, `t()`, `apply()` et `of_windows()` dans `src-tauri/src/locales/mod.rs`.
3. Ajouter la langue au choix des réglages (`languages` dans `src/views/settings.ts`) et à l'installateur (`languages` dans `src-tauri/tauri.conf.json`).

Le compilateur signale tout texte oublié.

## Essayer sans risque

Une version d'essai a ses propres réglages et n'abîme pas les tiens : `npx tauri build --debug --no-bundle --config essai.json`, où `essai.json` contient `{"identifier":"io.github.thisma3998.infinitedownloader.essai"}`.

- **Piloter l'app** : la lancer avec la variable `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9333`, puis `node scripts/inspect.mjs mon-scenario.mjs`. Ce port n'est jamais ouvert en usage normal.
- **Essayer les playlists** sans envoyer une demande à YouTube : `scripts/fake-ytdlp.rs`, mode d'emploi en tête du fichier.

## Publier une version

Réservé à qui a les droits sur le dépôt. L'installateur est fabriqué par GitHub à partir du code public, jamais sur un PC : chacun peut vérifier d'où il vient.

1. Changer le numéro dans `package.json` et `src-tauri/Cargo.toml`, écrire les deux notes de version.
2. `npm run release`, pour essayer l'installateur sur son PC.
3. Enregistrer dans git et envoyer (`git push`).
4. `npm run publish` : pose l'étiquette `v1.2.3`, puis GitHub fabrique, signe et publie (`.github/workflows/release.yml`). Les apps installées proposeront la version à leur prochaine ouverture.
5. Déposer l'installateur publié sur [VirusTotal](https://www.virustotal.com) et mettre à jour le lien dans les deux README.

Pour essayer la fabrication sans rien publier : onglet Actions, « Release », « Run workflow ».

**La clé de signature.** Sa moitié privée est dans le secret `TAURI_SIGNING_PRIVATE_KEY` du dépôt (Settings, Secrets and variables, Actions). Seule l'étape de publication la voit, pas celle qui exécute le code des dépendances. **Elle ne doit jamais entrer dans le code**, et il faut en garder une copie en lieu sûr : GitHub ne la rend pas. Si elle est perdue, les apps installées refuseront toutes les mises à jour suivantes et devront être réinstallées à la main.

## Reprendre le projet

La licence GPL 3 te permet de continuer l'app de ton côté, à condition que ta version reste libre. Dans ta copie :

1. **Créer ta clé** : `npx tauri signer generate -w %USERPROFILE%\.tauri\infinite-downloader.key`. Mettre la moitié publique dans `plugins.updater.pubkey` de `src-tauri/tauri.conf.json`, garder une copie de la clé privée en lieu sûr, et mettre la clé privée dans le secret `TAURI_SIGNING_PRIVATE_KEY` de ton dépôt.
2. **Changer l'adresse du dépôt** : chercher `thisma3998/infinite-downloader` dans tout le projet. Les deux qui comptent sont `homepage` et `endpoints` dans `src-tauri/tauri.conf.json`.
3. **Changer l'identifiant** (`identifier`, même fichier) si ta version doit pouvoir vivre à côté de l'originale. S'il se termine toujours par `.infinitedownloader`, les réglages et l'historique de l'ancienne app sont repris au premier lancement (`src-tauri/src/moved.rs`).
4. **Changer le lien de don**, pour qu'il ne trompe personne : `DONATION` dans `src/core/project.ts`, `src-tauri/capabilities/default.json`, `.github/FUNDING.yml` et les deux README. Un test vérifie qu'ils concordent.
5. Changer le nom et le logo si ta version s'éloigne beaucoup de celle-ci, et laisser les mentions d'auteur existantes.
6. Publier une première version. Les gens qui ont l'app d'origine devront l'installer une fois à la main : leur app ne fait confiance qu'à la clé d'origine.

L'entretien courant : quand YouTube change, yt-dlp se corrige tout seul. FFmpeg et Deno se changent dans `scripts/fetch-engines.mjs`, avec leur empreinte et `docs/THIRD-PARTY.md`.

---

<a id="english"></a>

# Contributing

Thanks for your interest. Fixes, translations and ideas are welcome. For a large change, please [open an issue](https://github.com/thisma3998/infinite-downloader/issues) first, so that nobody works for nothing.

## Run the app from source

You need Windows 10 or 11, [Node 24](https://nodejs.org) or later, [Rust](https://rustup.rs), and Visual Studio Build Tools 2022 with the C++ workload.

| Command | Effect |
|---|---|
| `npm install` | Installs the dependencies |
| `npm run engines` | Downloads yt-dlp, Deno and FFmpeg into `src-tauri/engines` and checks their hashes |
| `npm run app` | Runs the app in development |
| `npm test` | Interface tests |
| `cargo test` in `src-tauri` | System tests. Those that need the Internet: `cargo test -- --ignored` |
| `cargo clippy --all-targets -- -D warnings` in `src-tauri` | Rust checks, no warning allowed |
| `npm run logo` | Regenerates the logo and icons |
| `npm run release` | Builds the installer and puts it at the project root |

The code layout is described in [docs/ARCHITECTURE.en.md](docs/ARCHITECTURE.en.md).

## Project habits

- A clean interface: never show a setting or a button that doesn't do anything yet.
- Comments in French, names and commit messages in English. A comment says why, not what. Comments in English are fine if you don't speak French.
- Every displayed text goes into the language files, in French and English.
- No bypassing of protections (DRM, restricted access, anti-bot checks).
- A version is the same number in `package.json` and `src-tauri/Cargo.toml`, with a note in `PATCHNOTES.md` and `PATCHNOTES.en.md`. A test checks it.

## Add a language

1. Copy `src/locales/en.ts`, translate it, then add it to `LANGUAGES` in `src/core/i18n.ts`.
2. Copy `src-tauri/src/locales/en.rs`, translate it, then complete `Language`, `Choice`, `t()`, `apply()` and `of_windows()` in `src-tauri/src/locales/mod.rs`.
3. Add the language to the settings choice (`languages` in `src/views/settings.ts`) and to the installer (`languages` in `src-tauri/tauri.conf.json`).

The compiler reports any forgotten text.

## Try things safely

A trial build has its own settings and leaves yours alone: `npx tauri build --debug --no-bundle --config trial.json`, where `trial.json` contains `{"identifier":"io.github.thisma3998.infinitedownloader.essai"}`.

- **Drive the app**: start it with `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9333`, then `node scripts/inspect.mjs my-scenario.mjs`. This port is never open in normal use.
- **Try playlists** without sending YouTube a single request: `scripts/fake-ytdlp.rs`, instructions at the top of the file.

## Publish a version

For whoever has write access to the repository. The installer is built by GitHub from the public code, never on someone's PC, so anyone can check where it comes from.

1. Change the number in `package.json` and `src-tauri/Cargo.toml`, write both release notes.
2. `npm run release`, to try the installer on your PC.
3. Commit and push.
4. `npm run publish`: creates the `v1.2.3` tag, then GitHub builds, signs and publishes (`.github/workflows/release.yml`). Installed apps will offer the version the next time they open.
5. Upload the published installer to [VirusTotal](https://www.virustotal.com) and update the link in both READMEs.

To try the build without publishing anything: Actions tab, “Release”, “Run workflow”.

**The signing key.** Its private half is in the repository secret `TAURI_SIGNING_PRIVATE_KEY` (Settings, Secrets and variables, Actions). Only the publishing step sees it, not the one that runs the dependencies' code. **It must never enter the code**, and you need to keep a safe copy: GitHub won't give it back. If it is lost, installed apps will refuse every later update and will have to be reinstalled by hand.

## Take over the project

The GPL 3 license lets you continue the app on your own, as long as your version stays free software. In your copy:

1. **Create your key**: `npx tauri signer generate -w %USERPROFILE%\.tauri\infinite-downloader.key`. Put the public half in `plugins.updater.pubkey` in `src-tauri/tauri.conf.json`, keep a safe copy of the private key, and put the private key in your repository secret `TAURI_SIGNING_PRIVATE_KEY`.
2. **Change the repository address**: search for `thisma3998/infinite-downloader` in the whole project. The two that matter are `homepage` and `endpoints` in `src-tauri/tauri.conf.json`.
3. **Change the identifier** (`identifier`, same file) if your version must be able to live next to the original. If it still ends with `.infinitedownloader`, the settings and history of the previous app are carried over on first launch (`src-tauri/src/moved.rs`).
4. **Change the donation link**, so that it misleads no one: `DONATION` in `src/core/project.ts`, `src-tauri/capabilities/default.json`, `.github/FUNDING.yml` and both READMEs. A test checks that they match.
5. Change the name and logo if your version moves far away from this one, and keep the existing author notices.
6. Publish a first version. People who have the original app will need to install it by hand once: their app only trusts the original key.

Routine upkeep: when YouTube changes, yt-dlp fixes itself. FFmpeg and Deno are changed in `scripts/fetch-engines.mjs`, with their hash and `docs/THIRD-PARTY.md`.
