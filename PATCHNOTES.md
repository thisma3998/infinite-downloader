# Notes de version

[English](PATCHNOTES.en.md)

## Un coup de pouce, si tu veux

**Version 1.3.2** (2026-12-26)

Ceux qui veulent **soutenir l'application** peuvent maintenant faire un don. C'est **facultatif** : rien n'est réservé aux donateurs, et l'application ne le réclamera jamais.

- Rubrique « Soutenir » tout en bas des réglages, avec un lien vers PayPal
- Lien de don dans la présentation du projet et sur la page GitHub

## Origine vérifiable

**Version 1.3.1** (2026-12-26)

L'installateur est maintenant **fabriqué par GitHub**, directement à partir du code public. Chacun peut **vérifier d'où il vient**. L'application elle-même ne change pas.

- Installateur fabriqué, signé et publié par GitHub, et non plus depuis un PC
- Preuve d'origine jointe à chaque version, vérifiable en une commande
- Empreinte SHA-256 et lien VirusTotal sur la page de chaque version
- Mise à jour refusée si le numéro annoncé n'est pas celui qui a été signé
- Section « Vérifier l'installateur » dans la présentation du projet

## Pour tout le monde

**Version 1.3.0** (2026-12-26)

Infinite Downloader devient **open source**, parle **français et anglais**, et **se met à jour toute seule** depuis GitHub.

- Interface, messages d'erreur, notifications et installateur en français et en anglais
- Langue de Windows suivie par défaut, ou choisie dans les réglages
- Nouvelle version signalée à l'ouverture, installée en un clic, puis l'application se rouvre
- Mise à jour refusée si elle n'est pas signée par l'auteur
- Recherche des nouvelles versions désactivable, et bouton pour chercher tout de suite
- Téléchargements en cours repris après une mise à jour
- Sous-titres proposés d'abord dans la langue de l'interface
- Code publié sous licence GPL 3, avec un guide pour contribuer ou reprendre le projet
- Réglages, historique et playlists suivies repris automatiquement depuis la 1.2.0

## Les playlists

**Version 1.2.0** (2026-12-26)

Colle le lien d'une **playlist** : tu choisis les vidéos et un seul format pour toutes, l'application fait le reste, à un **rythme que YouTube accepte**. Une playlist peut aussi être **suivie** pour récupérer ses nouveautés.

- Playlists YouTube et vitrines Vimeo reconnues dès le lien collé, jusqu'à 5000 vidéos
- Vidéos à cocher, avec recherche et tri par titre, chaîne ou durée
- Un seul format pour toute la playlist : préréglage, contenu, qualité maximale et codecs
- Codec déjà fourni par le site : la vidéo n'est pas convertie
- Un dossier par playlist, et des fichiers numérotés dans l'ordre (désactivable)
- En audio, la playlist devient un album : titres, artistes, numéros et pochettes
- Demandes à YouTube espacées sur les longues playlists, pour ne pas être bloqué
- Si YouTube demande une pause, tout attend et reprend seul, là où ça s'est arrêté
- Une seule ligne par playlist dans Téléchargements, avec le détail de chaque vidéo au besoin
- Pause, reprise et retrait de toute une playlist en un clic
- Playlists suivies : menu à part, nombre de nouveautés et téléchargement en un bouton
- Mode automatique par playlist : les nouveautés se téléchargent à l'ouverture de l'application
- Une seule notification par playlist terminée
- Lien d'une vidéo venant d'une playlist : bouton pour voir la playlist entière
- Une vidéo seule passe devant une longue playlist déjà en attente

## Tes fichiers et les chapitres

**Version 1.1.0** (2026-12-26)

L'application convertit aussi **tes propres vidéos et musiques**, et découpe une vidéo **par chapitres**. Tes originaux ne sont jamais modifiés.

- Conversion des fichiers du PC : bouton Choisir des fichiers, ou dépôt dans la fenêtre
- Plusieurs fichiers à la fois, ou un dossier entier
- Chaque réglage peut rester « Comme l'original », et un fichier déjà au bon format est copié sans perte
- Qualité maximale au choix, et option Fichiers plus légers
- Films : toutes les langues et les sous-titres sont gardés quand le format le permet
- Musiques : pochette, titre, artiste et album conservés
- Vieilles vidéos entrelacées et vidéos verticales prises en charge
- Un fichier par chapitre pour YouTube et Vimeo, avec les chapitres à cocher
- En audio, chapitres numérotés et rangés comme un album, avec la pochette
- Sans découpage, chapitres gardés comme repères dans le fichier
- Conversions de sons faites par quatre, plus rapides sur une longue liste

## Version complète

**Version 1.0.0** (2026-12-26)

Tout ce qui était prévu pour la première version complète est là : **préréglages** en un clic, moteur qui **se met à jour seul** et app qui se fait oublier quand elle ne sert pas.

- Préréglages MP3 voiture et Montage, et les tiens à enregistrer depuis l'écran d'une vidéo
- Alerte quand une vidéo est déjà téléchargée, avec les boutons Lire et Ouvrir le dossier
- Limite de vitesse : 20, 5 ou 1 Mo/s par téléchargement
- Notification Windows quand un fichier est prêt ou qu'un téléchargement s'arrête
- Mise à jour de yt-dlp une fois par jour, ou à la demande, vérifiée et essayée avant d'être utilisée
- Lancement plus rapide des téléchargements YouTube : le site n'est interrogé qu'une fois par vidéo
- Plus aucun dessin quand la fenêtre est réduite
- Installateur aux couleurs de l'application

## Conversion

**Version 0.3.0** (2026-12-25)

L'application convertit : choisis séparément le **codec vidéo** et le **codec audio**, ta carte graphique fait le travail. Les codecs d'origine restent proposés en premier, **sans conversion ni perte**.

- Vidéo en H.264, H.265, AV1 ou VP9
- Son en AAC, Opus, MP3, FLAC ou WAV
- Carte graphique détectée et testée automatiquement (AMD, NVIDIA, Intel), sinon processeur
- Retour automatique au processeur si la carte graphique refuse une vidéo
- Double progression dans l'infini : téléchargement à gauche, conversion à droite
- Extrait : seul le passage choisi est téléchargé
- Sous-titres ajoutés au fichier, en français de préférence
- Miniature, titre, auteur, date et lien rangés dans le fichier
- Pause et fermeture possibles pendant une conversion, sans rien retélécharger
- Une conversion vidéo à la fois, en priorité réduite pour garder le PC fluide
- Vidéos HDR adaptées aux écrans ordinaires lors d'une conversion
- Taille du fichier estimée avant de lancer
- Assemblage plus rapide : une seule écriture sur le disque au lieu de deux

## Téléchargement

**Version 0.2.0** (2026-12-25)

L'application télécharge : colle un lien **YouTube** ou **Vimeo**, choisis, c'est lancé. Les codecs d'origine sont conservés, **sans conversion ni perte**. La conversion arrive avec la **0.3.0**.

- Lecture automatique du lien : titre, miniature, durée et qualités réellement disponibles
- Vidéo et audio, audio seul ou vidéo sans le son
- Choix de la qualité, du codec vidéo et du codec audio parmi ceux fournis par le site
- File d'attente avec pause, reprise, recherche et filtres
- Progression affichée dans l'infini, avec vitesse et temps restant
- Reprise automatique après une fermeture de l'application
- Historique conservé, avec les boutons Lire et Ouvrir le dossier
- Lien copié repéré au retour dans l'application (désactivable)
- Glisser-déposer d'un lien depuis le navigateur
- Réglages : nom des fichiers, téléchargements en même temps, accès aux vidéos du compte
- Messages d'erreur en français, avec la marche à suivre
- Aucun fichier existant remplacé, aucun fichier incomplet visible dans tes dossiers
- Démarrage du moteur deux fois plus rapide

## Première fenêtre

**Version 0.1.0** (2026-12-25)

La base de l'application : une fenêtre Windows installable, ses trois menus, ses thèmes et les moteurs intégrés. Le téléchargement arrive avec la **0.2.0**.

- Fenêtre sur mesure avec barre de titre, taille et position mémorisées
- Menus Nouveau, Téléchargements et Réglages, avec raccourcis Ctrl+1, Ctrl+2 et Ctrl+3
- Logo 3B et icônes Windows redessinées pour chaque taille
- Thèmes sombre, clair ou identique à Windows
- Reconnaissance des liens YouTube et Vimeo, avec le bouton Coller ou Ctrl+V
- Message clair pour les playlists et les liens non reconnus
- Choix des dossiers pour les vidéos et les audios
- yt-dlp, Deno et FFmpeg intégrés, avec leur état dans les réglages
- Une seule fenêtre ouverte à la fois
- Installateur Windows en français, sans droits administrateur
