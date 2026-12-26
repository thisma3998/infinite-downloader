# Conversion : choix et mesures

Mesuré le 2026-12-25 sur le PC principal (Ryzen 7 9800X3D, Radeon RX 9070 XT, FFmpeg 9.1). Qualité notée avec VMAF, de 0 à 100, par rapport à la vidéo fournie par le site.

## Principe

- « Original » : les flux sont copiés, rien n'est réencodé.
- Si le site fournit déjà le codec voulu, on le prend tel quel : aucune conversion.
- Sinon, on part du flux le plus riche à cette qualité, de préférence sans HDR.
- Le débit d'arrivée suit celui de la source. La taille est donc prévisible, et la règle est la même sur AMD, NVIDIA, Intel ou processeur.

## Débit

`débit = débit source ÷ poids(codec source) × besoin(codec d'arrivée)`, dans `src-tauri/src/encoders.rs`.

| Codec | Poids | Besoin |
|---|---|---|
| VP9 | 1 | 1,7 |
| H.265 | 1 | 1,6 |
| AV1 | 0,6 | 1,6 |
| H.264 | 1,3 | 2,2 |

| Source VP9 1080p | Encodeur | VMAF animation | VMAF prise de vue |
|---|---|---|---|
| × 1,6 | H.265 AMD | 96,4 | 94,6 |
| × 1,6 | AV1 AMD | 95,8 | 93,9 |
| × 2,2 | H.264 AMD (mode qualité) | 96,7 | 94,8 |
| × 1,6 | H.265 processeur (`fast`) | 96,1 | |
| × 1,6 | AV1 processeur (préréglage 8) | 97,1 | |
| × 2,2 | H.264 processeur (`fast`) | 96,7 | |

Contrôle sur les 200 premières secondes d'une vraie conversion H.265 : 94,4 en moyenne.

## Fichiers du PC

Même formule, avec deux garde-fous, dans `src/core/local.ts` :

- vers un codec aussi efficace ou meilleur, le débit ne dépasse jamais 90 % de celui de l'original ;
- un plafond selon la taille de l'image, car une caméra filme avec bien plus de débit que nécessaire : `6 Mbit/s × besoin × (pixels ÷ 1080p)^0,85 × (images par seconde ÷ 30)^0,6`, soit 9,6 Mbit/s en H.265 pour du 1080p à 30 images/s.

« Fichiers plus légers » : la moitié du débit d'origine au plus, et 55 % du plafond.

Ce plafond est un choix raisonné, sans vraie vidéo de caméra pour le mesurer. À revoir si une vidéo convertie paraît moins nette que l'original.

| Cas | Traitement |
|---|---|
| Plusieurs langues | Toutes gardées dans une vidéo, la première seulement en audio seul |
| Sous-titres en texte | Gardés, en MP4 comme en MKV |
| Sous-titres en images (Blu-ray, DVD) | Gardés en MKV, laissés de côté en MP4, et la liste le dit |
| Vidéo entrelacée | Désentrelacée lors d'une conversion |
| HDR | Ramené à un écran ordinaire lors d'une conversion |
| Son sans perte en 24 bits | Garde ses 24 bits en FLAC et en WAV |
| AV1 sur AMD | Largeur arrondie à un multiple de 8, sinon la carte ajoute des colonnes vides |

## Vitesse

- AMD : mode `balanced`. Même qualité que `quality` à moins d'un point près, deux à trois fois plus vite. 10 s de 4K à 60 images/s : 3,2 s au lieu de 8,8 s.
- Le décodage reste sur le processeur : 1,2 s pour ces mêmes 10 s. Le confier à la carte graphique n'a rien apporté.
- 10 min 35 de 1080p à 60 images/s en H.265 : environ une minute.
- VP9 passe par le processeur, environ à la vitesse de lecture en 1080p à 60 images/s.

## Choix de l'encodeur

Chaque encodeur de carte graphique est essayé pour de vrai, une fois par lancement de l'app, pendant la lecture du premier lien. Si une conversion échoue quand même sur la carte graphique (images de 144p, par exemple), elle recommence sur le processeur et la liste le signale.

Une seule conversion vidéo à la fois, ou quatre sons, en priorité réduite. Les téléchargements continuent en parallèle.

## Son

AAC 256 kbit/s, Opus 160 kbit/s, MP3 VBR V0 (environ 245 kbit/s), FLAC et WAV en 16 bits. FLAC et WAV n'améliorent pas une source déjà compressée : l'interface le dit.

## Extraits

- yt-dlp ne télécharge que le passage voulu, avec les temps d'origine (`-copyts`).
- `-request_size` découpe la demande : sans lui, YouTube bride FFmpeg à environ 1 Mo/s.
- Avec conversion, la coupe est exacte à l'image. Sans conversion, l'extrait commence sur l'image complète précédente, quelques secondes plus tôt au plus. Image, son et sous-titres partent alors tous de ce point.
- Les sous-titres sont coupés par l'app (`subtitles.rs`) : FFmpeg décalerait toute la vidéo pour une réplique à cheval sur le début.

## Miniature et infos

| Fichier | Miniature |
|---|---|
| MP4, M4A, MP3, FLAC | Image jointe |
| MKV | Fichier `cover.jpg` joint |
| Opus, Ogg | Bloc `METADATA_BLOCK_PICTURE` dans les infos |
| WAV | Non prévue par ce format |

## Non testé

NVIDIA et Intel : réglages écrits d'après la documentation de FFmpeg, sans matériel pour les vérifier.
