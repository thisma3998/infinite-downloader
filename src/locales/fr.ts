/**
 * Textes de l'interface en français. C'est aussi le modèle des autres langues : le compilateur refuse
 * une traduction à laquelle il manque un texte. Les textes de la partie système (erreurs, notifications)
 * sont dans `src-tauri/src/locales`.
 */
const many = (n: number, one: string, more: string) => (n > 1 ? `${n} ${more}` : one);

export const fr = {
  /** Mise en forme des nombres, des heures et des listes. */
  locale: 'fr-FR',

  units: { ko: 'Ko', mo: 'Mo', go: 'Go', perSecond: '/s' },
  time: {
    seconds: (n: number) => `${n} s`,
    minutes: (n: number) => `${n} min`,
    hours: (h: number, min: number) => `${h} h ${min} min`,
    /** « 1 h 14 » */
    span: (h: number, min: string) => `${h} h ${min}`,
    today: (hour: string) => `aujourd'hui à ${hour}`,
    yesterday: (hour: string) => `hier à ${hour}`,
    daysAgo: (n: number) => `il y a ${n} jours`,
    format: 'Écris les temps comme 1:23 ou 1:02:03.',
    endBeforeStart: 'La fin doit être après le début.',
    startTooLate: 'Le début est après la fin de la vidéo.',
    tooLong: (min: number, s: number) => `La vidéo ne dure que ${min} min ${s} s.`,
  },

  nav: {
    label: 'Menu principal', home: 'Nouveau', queue: 'Téléchargements', followed: 'Playlists', settings: 'Réglages',
    minimize: 'Réduire', maximize: 'Agrandir', close: 'Fermer',
    fatal: (error: string) => `Démarrage impossible : ${error}`,
  },

  /** Communs à plusieurs écrans. */
  common: {
    cancel: 'Annuler', retry: 'Réessayer', openSettings: 'Ouvrir les réglages', openFolder: 'Ouvrir le dossier', play: 'Lire',
    changeFolder: 'Changer de dossier', changeLink: 'Changer de lien', saveIn: 'Enregistrer dans',
    search: 'Rechercher', pasteLink: 'Coller un lien', checkAll: 'Tout cocher', uncheckAll: 'Tout décocher', chooseFiles: 'Choisir des fichiers',
    filesToConvert: 'Fichiers à convertir', videosAndMusic: 'Vidéos et musiques', allFiles: 'Tous les fichiers',
  },

  update: {
    available: (version: string) => `La version ${version} de l'application est disponible.`,
    resumes: 'Tes téléchargements en cours reprendront ensuite.',
    install: 'Mettre à jour', later: 'Plus tard', notes: 'Voir les nouveautés',
    progress: (percent: number) => `Téléchargement de la mise à jour, ${percent} %`,
    closing: "Installation… L'application va se rouvrir toute seule.",
  },

  home: {
    title: 'Colle un lien YouTube ou Vimeo', field: 'Lien de la vidéo ou de la playlist', paste: 'Coller',
    ownTitle: 'Convertir tes propres fichiers', ownText: 'Vidéos et musiques de ton PC. Tu peux aussi les déposer dans la fenêtre.',
    notALink: "Ce lien n'est ni une vidéo ni une playlist de YouTube ou Vimeo. Vérifie l'adresse copiée.",
    readingPlaylist: 'Lecture de la playlist…', readingVideo: 'Lecture des informations de la vidéo…', readingFiles: 'Lecture de tes fichiers…',
    nothingReadable: 'Aucune vidéo ni musique lisible dans ce que tu as choisi.',
    noText: "Le presse-papiers ne contient pas de texte. Copie d'abord un lien.",
    copied: (link: string) => `Lien copié : ${link}`, useLink: 'Utiliser ce lien',
  },

  drop: {
    title: (n: number) => (n > 1 ? `Dépose tes ${n} fichiers pour les convertir` : 'Dépose ton fichier pour le convertir'),
    safe: 'Les originaux restent intacts.',
  },

  /** Choix du contenu, de la qualité et des codecs. */
  format: {
    section: 'Choix du format', content: 'Contenu', quality: 'Qualité', maxQuality: 'Qualité maximale', videoCodec: 'Codec vidéo', audioCodec: 'Codec audio',
    kinds: { both: 'Vidéo et audio', audio: 'Audio seul', video: 'Vidéo sans le son' },
    withConversion: 'Avec conversion', best: 'La meilleure', original: "D'origine", sameAsOriginal: "Comme l'original",
    and: (a: string, b: string) => `${a} et ${b}`,
    withoutSound: 'sans le son', silent: 'sans son', audioOnly: 'audio seul', clip: 'extrait',
    chapters: (n: number) => `${n} chapitre${n > 1 ? 's' : ''}`,
    originalCodec: "codec d'origine", originalCodecs: "codecs d'origine", originalSound: "Son d'origine",
    bestQuality: 'Meilleure qualité', upTo: (quality: number) => `${quality}p au maximum`, audioOf: (codec: string) => `Audio seul, ${codec}`,
  },

  presets: {
    title: 'Préréglage', car: 'MP3 voiture', editing: 'Montage', save: 'Enregistrer ce choix', confirm: 'Enregistrer', name: 'Nom du préréglage',
    needsName: 'Donne-lui un nom.', taken: 'Ce nom est déjà pris.',
  },

  clip: { option: 'Garder seulement un extrait', from: 'De', to: 'à', start: "Début de l'extrait", end: "Fin de l'extrait" },

  /** Vidéo reconnue. */
  video: {
    section: 'Vidéo reconnue', on: (author: string, site: string) => `${author} sur ${site}`,
    embed: 'Ajouter la miniature et les infos au fichier', subtitles: 'Ajouter les sous-titres', subtitleLanguage: 'Langue des sous-titres',
    automatic: 'automatique', translated: 'traduction automatique',
    oneFilePerChapter: 'Un fichier par chapitre', hasChapters: (n: number) => `Cette vidéo contient ${n} chapitres`, chosen: (n: number, all: number) => `${n} sur ${all}`,
    download: (files: number, size: string | null) => `Télécharger${files > 1 ? ` ${files} fichiers` : ''}${size ? `, environ ${size}` : ''}`,
    owned: (label: string, others: number) => `Déjà téléchargée : ${label}${others ? `, et ${others} autre${others > 1 ? 's' : ''}` : ''}.`,
    fromPlaylist: "Cette vidéo vient d'une playlist.", seePlaylist: 'Voir la playlist',
  },

  /** Phrases qui expliquent le fichier obtenu, assemblées à la suite. */
  recap: {
    checkChapter: 'Coche au moins un chapitre.',
    filesInFolder: (n: number, ext: string) => `${n > 1 ? `${n} fichiers` : 'Un fichier'} ${ext}, dans un dossier au nom de la vidéo.`,
    originalCodecs: "Codecs d'origine : aucune conversion, donc aucune perte.",
    originalFile: (ext: string) => `Fichier ${ext} avec les codecs d'origine : aucune conversion, donc aucune perte.`,
    file: (ext: string) => `Fichier ${ext}.`,
    videoConverted: (codec: string, gpu: boolean) => `La vidéo est convertie en ${codec} par ${gpu ? 'la carte graphique' : 'le processeur'}.`,
    videoKept: (codec: string) => `La vidéo reste en ${codec} d'origine.`,
    soundConverted: (codec: string) => `Le son est converti en ${codec}.`,
    soundKept: (codec: string) => `Le son reste en ${codec} d'origine.`,
    heavier: 'Le fichier sera plus lourd, sans meilleure qualité que la source.',
    fps: (n: number) => `${n}\u00a0images par seconde.`,
    bitrate: (n: number) => `Son à ${n}\u00a0kbit/s.`,
    clipEarly: "Sans conversion, l'extrait peut commencer quelques secondes plus tôt.",
    chapterEarly: 'Sans conversion, un chapitre peut commencer quelques secondes plus tôt.',
    album: 'Titres, numéros et pochette sont remplis, comme pour un album.',
    markers: (n: number) => `Les ${n} chapitres restent comme repères dans le fichier.`,
    autoSubtitles: 'Sous-titres créés automatiquement : ils peuvent contenir des erreurs.',
    mkv: 'Si ton lecteur ne lit pas le MKV, choisis H.264 et AAC.',
  },

  /** Playlist reconnue. */
  playlist: {
    section: 'Playlist reconnue', videos: 'Vidéos de la playlist', find: 'Rechercher dans la playlist', nothingFound: 'Rien ne correspond à cette recherche.',
    sort: 'Trier', sorts: { order: 'Ordre de la playlist', title: 'Titre', author: 'Chaîne', length: 'Durée' },
    onlyNew: 'Seulement les nouvelles', checked: (n: number, all: number) => `${n} sur ${all} cochée${n > 1 ? 's' : ''}`,
    unavailable: 'Indisponible', here: 'Déjà là', queued: 'Dans la liste', gone: 'Fichier absent', isNew: 'Nouvelle',
    number: 'Numéroter les fichiers', embed: 'Ajouter la miniature et les infos',
    follow: 'Suivre cette playlist', followHelp: 'Pour retrouver ses nouveautés en un clic',
    auto: 'Télécharger les nouveautés automatiquement', autoHelp: "À chaque ouverture de l'application, avec ces réglages",
    download: (n: number, size: string | null) => `Télécharger ${n > 1 ? `${n} vidéos` : 'la vidéo'}${size ? `, environ ${size}` : ''}`,
    folderIn: 'Créer le dossier de la playlist dans', folder: 'Playlist',
    count: (n: number) => `${n} vidéo${n > 1 ? 's' : ''}`, onSite: (site: string) => `sur ${site}`,
    news: (n: number, all: number) => `${n} ${n > 1 ? 'nouvelles vidéos' : 'nouvelle vidéo'}, ${all} en tout`, noNews: (count: string) => `Aucune nouveauté, ${count}`,
    checkOne: 'Coche au moins une vidéo.',
    files: (n: number, ext: string, numbered: boolean) =>
      `${n > 1 ? `${n} fichiers` : 'Un fichier'}${ext && ` ${ext}`}${numbered ? ", numérotés dans l'ordre de la playlist" : ''}.`,
    noNeedToConvert: (codec: string) => `Une vidéo déjà fournie en ${codec} n'est pas convertie.`,
    paced: (span: string) =>
      `Durée prévue : au moins ${span}. Les demandes sont espacées pour que YouTube ne te bloque pas, tu peux laisser l'application travailler.`,
  },

  /** Fichiers du PC. */
  files: {
    title: (n: number) => (n > 1 ? `${n} fichiers à convertir` : n ? 'Un fichier à convertir' : 'Aucun fichier'),
    add: 'Ajouter', remove: (name: string) => `Retirer ${name}`, save: 'Enregistrer',
    lighter: 'Fichiers plus légers', lighterHelp: 'Deux fois moins lourds environ, avec une petite perte de qualité',
    convert: (size: string | null) => (size ? `Convertir, environ ${size}` : 'Convertir'),
    beside: (n: number): string => (n > 1 ? 'À côté des originaux' : "À côté de l'original"),
    unreadable: (names: string[]) =>
      names.length === 1 ? `${names[0]} n'est pas une vidéo ou une musique lisible.` : `${names.length} fichiers illisibles ont été laissés de côté.`,
    addOne: 'Ajoute au moins un fichier.',
    nothingToDo: 'Rien à convertir pour le moment : choisis un autre codec, une autre qualité ou des fichiers plus légers.',
    result: (n: number, exts: string) => `${many(n, 'Un fichier', 'fichiers')} ${exts}.`,
    imageConverted: (codecs: string, gpu: boolean, copied: number) =>
      `L'image est convertie en ${codecs} par ${gpu ? 'la carte graphique' : 'le processeur'}${
        copied ? `, sauf pour ${many(copied, 'le fichier déjà au bon format, copié', 'fichiers déjà au bon format, copiés')} sans perte` : ''}.`,
    imageCopied: "L'image est copiée sans perte.",
    soundConverted: (codec: string, all: boolean) => `Le son passe en ${codec}${all ? '' : " quand il ne l'est pas déjà"}.`,
    noBetter: 'Cela ne change rien à la qualité de départ.',
    alreadyGood: (n: number) => `${many(n, 'Un fichier est déjà au bon format : il est laissé', 'fichiers sont déjà au bon format : ils sont laissés')} de côté.`,
    missing: (n: number, sound: boolean) => `${many(n, 'Un fichier', 'fichiers')} sans ${sound ? 'son' : 'image'} : ${n > 1 ? 'ils sont laissés' : 'il est laissé'} de côté.`,
    intact: 'Tes originaux restent intacts.',
    label: (converted: boolean, format: string) => `Ton fichier, ${converted ? 'converti' : 'copié'} en ${format}`,
  },

  /** Téléchargements. */
  queue: {
    title: 'Téléchargements', show: 'Afficher', all: 'Tous', pending: 'En cours', done: 'Terminés', find: 'Rechercher un téléchargement',
    pauseAll: 'Tout mettre en pause', resumeAll: 'Tout reprendre', noMatch: 'Rien ne correspond ici.', empty: 'Aucun téléchargement pour le moment.',
    pause: 'Mettre en pause', resume: 'Reprendre', remove: 'Retirer de la liste',
    youtubePause: 'YouTube demande une pause', retryNow: 'Réessayer maintenant',
    pausedUntil: (hour: string) => `Trop de vidéos en peu de temps. Tout reprendra seul à ${hour}, là où ça s'est arrêté. Vimeo et tes fichiers continuent.`,
    probing: 'Un essai est en cours avec une seule vidéo. Les autres suivront si YouTube répond.',
    showDetail: 'Voir le détail', hideDetail: 'Masquer le détail', seeAll: (n: number) => `Voir les ${n} vidéos`, seeLess: 'Réduire la liste',
    playlist: 'Playlist', files: (n: number, numbered: boolean) => `${n} fichier${n > 1 ? 's' : ''}${numbered ? ` numéroté${n > 1 ? 's' : ''}` : ''}`,
    waitingConversion: 'Conversion en attente', waitingPlace: "En attente d'une place libre", waiting: 'En attente',
    until: (hour: string) => `En pause jusqu'à ${hour}`, resumesAt: (hour: string) => `Reprend à ${hour}`, paused: 'En pause',
    finished: 'Terminé', fileCount: (n: number) => `${n} fichier${n > 1 ? 's' : ''}`, unknownError: 'Erreur inconnue',
    lighter: (percent: number) => `${percent} % plus léger`, heavier: (percent: number) => `${percent} % plus lourd`,
    left: (time: string) => `, encore ${time}`,
    preparing: 'Préparation', downloading: 'Téléchargement', downloadingAt: (speed: string, left: string) => `Téléchargement à ${speed}${left}`,
    downloadingClip: "Téléchargement de l'extrait", downloadedWaiting: 'Téléchargé, conversion en attente',
    converting: 'Conversion', splitting: 'Découpage des chapitres', copying: 'Copie', assembling: 'Assemblage du fichier', assemblingShort: 'Assemblage',
    share: (percent: number) => `${percent} %`,
    percent: (label: string, percent: number) => `${label}, ${percent} %`,
    progress: (n: number, all: number) => `${n} sur ${all}`, errors: (n: number) => `, ${n} en erreur`,
    batchUntil: (progress: string, hour: string) => `${progress}, en pause jusqu'à ${hour}`, batchPaused: (progress: string) => `En pause, ${progress}`,
    running: (n: number, conversions: boolean) => `${n} ${conversions ? 'conversions' : 'téléchargements'} en cours`,
  },

  /** Playlists suivies. */
  followed: {
    title: 'Playlists suivies', checkAll: 'Chercher toutes les nouveautés', checking: 'Recherche…', check: 'Chercher les nouveautés', stop: 'Ne plus suivre',
    help: "Avec « Automatique », les nouveautés se téléchargent à chaque ouverture de l'application. Les fichiers déjà là ne sont jamais touchés, même si une vidéo quitte la playlist.",
    empty: "Tu ne suis plus aucune playlist. Colle le lien d'une playlist, puis active « Suivre cette playlist ».",
    inProgress: 'Recherche en cours…', failed: (error: string) => `Dernière recherche impossible. ${error}`,
    news: (n: number) => `${n} ${n > 1 ? 'nouvelles vidéos' : 'nouvelle vidéo'}`, upToDate: 'À jour', checkedAt: (when: string) => `À jour, vérifiée ${when}`,
    auto: 'Automatique', autoFor: (title: string) => `Télécharger automatiquement les nouveautés de ${title}`,
    download: (n: number) => (n > 1 ? `Télécharger les ${n} nouvelles` : 'Télécharger la nouvelle'),
  },

  settings: {
    title: 'Réglages', notSaved: (error: string) => `Le réglage n'a pas pu être enregistré : ${error}`,
    saving: 'Enregistrement', videoDir: 'Dossier des vidéos', audioDir: 'Dossier des audios', change: 'Changer', changeWhat: (what: string) => `Changer : ${what}`,
    fileName: 'Nom des fichiers', names: { title: 'Titre', author: 'Chaîne et titre', date: 'Date et titre' },
    downloading: 'Téléchargement', parallel: 'Téléchargements en même temps', less: 'Un de moins', more: 'Un de plus',
    speed: 'Vitesse maximale', speedHelp: 'Pour chaque téléchargement, sauf les extraits', noLimit: 'Sans limite',
    account: 'Accès aux vidéos de ton compte', accountHelp: 'Pour les vidéos privées, réservées aux abonnés ou limitées par âge',
    accounts: { off: 'Désactivé', firefox: 'Session de Firefox', file: 'Fichier de cookies' }, choose: 'Choisir', noFile: 'Aucun fichier choisi',
    presets: 'Préréglages', deletePreset: (name: string) => `Supprimer ${name}`,
    noPreset: "Pour en créer un, choisis un format sur l'écran d'une vidéo, puis « Enregistrer ce choix ».",
    conversion: 'Conversion', gpu: 'Convertir avec la carte graphique', gpuChecking: 'Vérification de la carte graphique…', gpuOff: 'Le processeur fait tout le travail, plus lentement',
    gpuNone: 'Aucune carte graphique compatible : le processeur fera le travail', gpuFor: (codecs: string) => `Utilisée pour ${codecs}`,
    cpuFor: (codecs: string) => `, le processeur pour ${codecs}`, gpuFailed: 'Vérification impossible',
    app: 'Application', language: 'Langue', theme: 'Thème', system: 'Comme Windows', dark: 'Sombre', light: 'Clair',
    clipboard: 'Repérer les liens copiés', clipboardHelp: "Propose le lien quand tu reviens dans l'application",
    notify: 'Prévenir quand un fichier est prêt', notifyHelp: 'Notification Windows, seulement si tu es dans une autre fenêtre',
    appUpdates: "Chercher les nouvelles versions de l'application", appUpdatesHelp: "À l'ouverture. Rien ne s'installe sans ton accord",
    version: (version: string) => `Version ${version}`, checkUpdate: 'Rechercher une mise à jour', searching: 'Recherche en cours…',
    appUpToDate: "L'application est à jour.", engineUpToDate: 'yt-dlp est à jour.', engineInstalled: (version: string) => `yt-dlp ${version} est installé.`,
    engines: 'Moteurs', enginesChecking: 'Vérification des moteurs…', enginesFailed: (error: string) => `Vérification impossible : ${error}`, engineMissing: 'Introuvable',
    engineUpdates: 'Mettre à jour yt-dlp automatiquement', engineUpdatesHelp: 'Une fois par jour. Utile quand YouTube modifie son site',
    cookies: 'Cookies',
    support: 'Soutenir', supportText: "Soutenir l'application et son créateur", donate: 'Faire un don',
    supportHelp: "Un don aide à continuer les mises à jour. Il est facultatif : l'application reste gratuite et complète",
  },
};

export type Messages = typeof fr;
