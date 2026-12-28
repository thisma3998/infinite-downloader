<p align="center"><img src="src-tauri/icons/128x128.png" width="96" alt=""></p>
<h1 align="center">Infinite Downloader</h1>
<p align="center">Colle un lien YouTube ou Vimeo, choisis ton format, c'est prêt.<br>Application Windows, libre et gratuite, en français et en anglais.</p>
<p align="center"><a href="https://github.com/thisma3998/infinite-downloader/releases/latest"><b>Télécharger la dernière version</b></a> &nbsp;|&nbsp; <a href="README.en.md">English</a> &nbsp;|&nbsp; <a href="PATCHNOTES.md">Notes de version</a></p>

![Une vidéo reconnue, avec le choix du format](docs/images/video-fr.png)

## Ce qu'elle fait

- **Reconnaît le lien toute seule** : titre, miniature, durée et qualités réellement disponibles.
- **Garde les codecs d'origine** par défaut : aucune conversion, donc aucune perte.
- **Convertit quand tu le demandes**, codec vidéo et codec audio choisis séparément : H.264, H.265, AV1, VP9, AAC, Opus, MP3, FLAC, WAV. La carte graphique fait le travail si elle en est capable (AMD, NVIDIA, Intel), sinon le processeur.
- **Télécharge des playlists entières**, avec un dossier et des fichiers numérotés. Une playlist peut être suivie pour récupérer ses nouveautés.
- **Respecte le rythme de YouTube** : les demandes sont espacées, et tout reprend seul si le site demande une pause.
- **Convertit aussi tes propres fichiers**, sans jamais toucher aux originaux.
- **Extraits, chapitres, sous-titres, pochettes et infos** rangés dans le fichier.
- **Pause, reprise, historique**, et téléchargements repris après une fermeture.

![Une playlist, ses vidéos à cocher et un seul format pour toutes](docs/images/playlist-fr.png)

## Installer

1. Télécharge l'installateur `.exe` sur la [page de la dernière version](https://github.com/thisma3998/infinite-downloader/releases/latest).
2. Lance-le. Il n'a pas besoin de droits administrateur, et tout est dedans.

Il faut Windows 10 ou 11 en 64 bits. L'application n'est pas signée par un certificat payant : Windows peut afficher « Windows a protégé votre ordinateur ». Clique alors sur « Informations complémentaires », puis « Exécuter quand même ».

Ensuite, elle te prévient quand une nouvelle version existe et s'installe en un clic. Tes réglages et ton historique sont conservés.

## Vérifier l'installateur

Tu n'as pas à me croire sur parole.

- **Antivirus** : [analyse VirusTotal de la version 1.3.2](https://www.virustotal.com/gui/file/8dde0b5e7cffac728e223123f4ad51de8a7526cef7207738518c484714d035d8), le 28 décembre 2026. 63 antivirus sur 64 ne signalent rien, dont Microsoft, Bitdefender, ESET, Kaspersky et Malwarebytes. Le dernier, Trapmine, donne une note automatique « modérée », sans nommer de menace. C'est fréquent pour une application récente et non signée.
- **Fichier intact** : GitHub affiche l'empreinte SHA-256 de chaque fichier sur la page de la version. Compare-la avec celle que donne `Get-FileHash` dans PowerShell.
- **Preuve d'origine** : depuis la 1.3.1, l'installateur est fabriqué par GitHub à partir du code de cette page, jamais sur un PC. Avec l'[outil de GitHub](https://cli.github.com) : `gh attestation verify InfiniteDownloader_1.3.2_x64-setup.exe -R thisma3998/infinite-downloader`.
- **Code ouvert** : tout ce que fait l'application est lisible ici, et tu peux [fabriquer l'installateur toi-même](CONTRIBUTING.md).

## Vie privée

Aucun compte, aucune publicité, aucune statistique. L'application ne contacte que YouTube et Vimeo pour les liens que tu donnes, et GitHub pour chercher les mises à jour d'elle-même et de yt-dlp (désactivable dans les réglages). L'accès aux vidéos de ton compte est éteint par défaut.

## Bon usage

L'application est faite pour un usage personnel. Ne télécharge que ce que tu as le droit de copier : tes vidéos, des œuvres libres, ou des contenus dont l'auteur est d'accord. Les conditions de YouTube et de Vimeo s'appliquent à toi. Les vidéos protégées contre la copie (DRM) sont refusées, et le resteront.

Ce projet n'est lié ni à YouTube, ni à Google, ni à Vimeo.

## Soutenir

L'application est gratuite et complète, et le restera. Si elle te rend service, tu peux [faire un don avec PayPal](https://www.paypal.me/LastFINITY), pour aider à continuer les mises à jour ou simplement remercier son créateur. C'est entièrement facultatif.

## Participer, ou reprendre le projet

Le code est ouvert pour être lu, corrigé, traduit et repris.

- [CONTRIBUTING.md](CONTRIBUTING.md) : lancer l'app depuis le code, ajouter une langue, publier une version, reprendre le projet.
- [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) : qui fait quoi, parcours d'un téléchargement, choix techniques.
- [Signaler un problème](https://github.com/thisma3998/infinite-downloader/issues)

```powershell
git clone https://github.com/thisma3998/infinite-downloader
cd infinite-downloader
npm install
npm run engines
npm run app
```

## Licence

[GPL 3 ou ultérieure](LICENSE). Tu peux utiliser, modifier et redistribuer l'application, à condition que ta version reste libre elle aussi.

Elle s'appuie sur [Tauri](https://tauri.app), [yt-dlp](https://github.com/yt-dlp/yt-dlp), [Deno](https://deno.com) et [FFmpeg](https://ffmpeg.org) : versions, licences et sources dans [docs/THIRD-PARTY.md](docs/THIRD-PARTY.md). Captures d'écran : films libres de la Blender Foundation (CC BY).
