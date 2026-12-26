/** Seul point de contact avec la partie Rust (src-tauri/src). */
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { getVersion } from '@tauri-apps/api/app';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { readText } from '@tauri-apps/plugin-clipboard-manager';
import { open } from '@tauri-apps/plugin-dialog';
import { openUrl } from '@tauri-apps/plugin-opener';
import { t, type Language } from './i18n';
import type { Provider } from './links';
import { DONATION, REPOSITORY } from './project';

export type Theme = 'system' | 'dark' | 'light';
export type FileName = 'title' | 'author' | 'date';
export type Account = 'off' | 'firefox' | 'file';
export interface Settings {
  language: 'system' | Language;
  theme: Theme;
  videoDir: string;
  audioDir: string;
  fileName: FileName;
  parallel: number;
  watchClipboard: boolean;
  gpu: boolean;
  account: Account;
  cookiesFile: string | null;
  /** En Mo/s, pour chaque téléchargement. Zéro : sans limite. */
  speedLimit: number;
  notify: boolean;
  autoUpdate: boolean;
  /** Chercher une nouvelle version de l'app à l'ouverture. */
  appUpdates: boolean;
  presets: Preset[];
}
/** Choix de format enregistré sous un nom. */
export interface Preset {
  name: string;
  kind: Kind;
  /** Qualité maximale. */
  quality: number;
  videoCodec: string;
  audioCodec: string;
  embed: boolean;
  subtitles: boolean;
}
export interface EngineStatus {
  name: string;
  role: string;
  version: string | null;
  error: string | null;
}

export interface VideoOption {
  formatId: string;
  quality: number;
  fps: number;
  codec: string;
  hdr: boolean;
  size: number | null;
  /** Taille ramenée au codec VP9, pour comparer et estimer. */
  detail: number | null;
  hasAudio: boolean;
}
export interface AudioOption {
  formatId: string;
  codec: string;
  bitrate: number | null;
  size: number | null;
}
export interface Media {
  url: string;
  provider: Provider;
  source: 'page' | 'player';
  title: string;
  author: string | null;
  duration: number | null;
  thumbnail: string | null;
  uploadDate: string | null;
  videos: VideoOption[];
  audios: AudioOption[];
  subtitles: Track[];
  chapters: Chapter[];
}
export interface Chapter {
  title: string;
  start: number;
  end: number;
}

/** Fichier du PC à convertir. */
export interface LocalFile {
  path: string;
  name: string;
  dir: string;
  size: number;
  duration: number;
  thumbnail: string | null;
  video: LocalVideo | null;
  /** Codec du son. */
  audio: string | null;
}
export interface LocalVideo {
  codec: string;
  quality: number;
  pixels: number;
  fps: number;
  bitrate: number;
}
export interface FileReading {
  files: LocalFile[];
  /** Noms des fichiers illisibles. */
  ignored: string[];
}

export interface Track {
  lang: string;
  /** Créée par une machine : reconnaissance vocale ou traduction. */
  auto: boolean;
}
export interface Clip {
  start: number;
  end: number;
}
/** Conversions possibles sur ce PC. */
export interface Converters {
  video: { codec: string; gpu: boolean; need: number }[];
  audio: { codec: string; kbps: number }[];
}
/** Erreur de lecture d'un lien. « cancelled » : un autre lien a pris la place, rien à afficher. */
export interface Failure {
  code: 'error' | 'account' | 'blocked' | 'offline' | 'cancelled';
  message: string;
}

export type Kind = 'both' | 'audio' | 'video';

/** Format commun à toute une playlist, appliqué à chaque vidéo (src-tauri/src/rules.rs). */
export interface Rule {
  kind: Kind;
  /** `null` : la meilleure. */
  maxQuality: number | null;
  /** `null` : codec d'origine, sans conversion. */
  videoCodec: string | null;
  audioCodec: string | null;
  embed: boolean;
  number: boolean;
}
export interface PlaylistEntry {
  url: string;
  title: string;
  author: string | null;
  duration: number | null;
  thumbnail: string | null;
  available: boolean;
  /** Ne change plus une fois la vidéo téléchargée. Zéro : indisponible, pas encore de numéro. */
  number: number;
  state: 'new' | 'queued' | 'here' | 'gone' | 'skipped';
}
export interface Playlist {
  url: string;
  provider: Provider;
  title: string;
  author: string | null;
  thumbnail: string | null;
  entries: PlaylistEntry[];
  /** Playlist déjà téléchargée une première fois. */
  known: { id: number; rule: Rule; folder: string; width: number; followed: boolean; auto: boolean; taken: number; checkedAt: number | null } | null;
}
export interface PlaylistDemand {
  url: string;
  title: string;
  author: string | null;
  thumbnail: string | null;
  /** Dossier où créer celui de la playlist. */
  base: string;
  /** Dossier déjà utilisé par cette playlist. */
  folder: string | null;
  rule: Rule;
  followed: boolean;
  auto: boolean;
  entries: PlaylistEntry[];
  chosen: string[];
}
export interface Followed {
  id: number;
  url: string;
  title: string;
  thumbnail: string | null;
  label: string;
  files: number;
  news: number;
  auto: boolean;
  /** En secondes depuis 1970. */
  checkedAt: number | null;
  error: string | null;
  checking: boolean;
}
/** Place d'un téléchargement dans sa playlist. */
export interface Member {
  id: number;
  /** Vidéos lancées ensemble. */
  batch: number;
  title: string;
  number: number;
  width: number;
  count: number;
}

export interface DownloadRequest {
  url: string;
  /** « local » : fichier du PC, dont `url` donne l'emplacement. */
  source: Media['source'] | 'local';
  title: string;
  author: string | null;
  thumbnail: string | null;
  uploadDate: string | null;
  kind: Kind;
  videoFormat: string | null;
  audioFormat: string | null;
  videoSize: number | null;
  audioSize: number | null;
  duration: number | null;
  ext: string;
  label: string;
  dir: string;
  /** Codec d'arrivée. Absent : codec d'origine, sans conversion. */
  convertVideo: string | null;
  convertAudio: string | null;
  clip: Clip | null;
  subtitles: Track | null;
  /** Miniature et infos rangées dans le fichier. */
  embed: boolean;
  chapters: Chapter[];
  /** Numéros des chapitres à enregistrer chacun dans son fichier. */
  split: number[];
  maxQuality: number | null;
  videoBitrate: number | null;
}
export interface Job extends DownloadRequest {
  id: number;
  playlist: Member | null;
  rule: Rule | null;
  status: 'waiting' | 'running' | 'paused' | 'done' | 'error';
  /** Avancement du téléchargement, puis de la conversion. */
  percent: number;
  converted: number;
  error: string | null;
  needsAccount: boolean;
  path: string | null;
  size: number | null;
  speed: number | null;
  left: number | null;
  note: string | null;
  phase: 'preparing' | 'downloading' | 'queued' | 'converting' | 'finishing';
}

export const loadSettings = () => invoke<Settings>('load_settings');
/** Langue à afficher, quand le réglage suit Windows. */
export const currentLanguage = () => invoke<Language>('language');
export const saveSettings = (settings: Settings) => invoke<void>('save_settings', { settings });
/** Nouvelle version de l'app, s'il y en a une (src-tauri/src/app_update.rs). */
export const checkAppUpdate = () => invoke<{ version: string } | null>('check_app_update');
/** Télécharge, installe, puis l'app se rouvre : ne rend la main qu'en cas d'échec. */
export const installAppUpdate = () => invoke<void>('install_app_update');
export const onAppUpdateProgress = (run: (percent: number) => void) => listen<number>('app-update-progress', (e) => run(e.payload));
export const openReleaseNotes = (version: string) => openUrl(`${REPOSITORY}/releases/tag/v${version}`);
export const openDonation = () => openUrl(DONATION);
/** Cherche et installe la dernière version de yt-dlp. */
export const updateEngine = () => invoke<{ version: string; updated: boolean }>('update_engine');
export const engineStatus = () => invoke<EngineStatus[]>('engine_status');
export const converters = () => invoke<Converters>('converters');
export const appVersion = () => getVersion();
export const readClipboard = () => readText();

export const readLink = (url: string) => invoke<Media>('read_link', { url });
export const cancelReading = () => invoke<void>('cancel_reading');

export const readFiles = (paths: string[]) => invoke<FileReading>('read_files', { paths });
export const onFilesDropped = (run: (paths: string[]) => void) => listen<string[]>('files-dropped', (e) => run(e.payload));

export const listDownloads = () => invoke<Job[]>('list_downloads');
/** Téléchargements terminés de cette vidéo, dont le fichier existe encore. */
export const alreadyDownloaded = (url: string) => invoke<Job[]>('already_downloaded', { url });
export const addDownload = (request: DownloadRequest) => invoke<void>('add_download', { request });
/** Un téléchargement, ou toutes les vidéos d'une playlist lancées ensemble. */
export type Target = { id: number } | { batch: number };
/** Sans cible, l'action porte sur toute la liste. */
export const pauseDownloads = (target: Target | null = null) => invoke<void>('pause_downloads', { ...target });
export const resumeDownloads = (target: Target | null = null) => invoke<void>('resume_downloads', { ...target });
export const removeDownloads = (target: Target) => invoke<void>('remove_download', { ...target });
export const playDownload = (id: number) => invoke<void>('play_download', { id });
export const showDownload = (id: number) => invoke<void>('show_download', { id });
export const onJob = (run: (job: Job) => void) => listen<Job>('job', (e) => run(e.payload));
/** Plusieurs téléchargements ajoutés ou modifiés d'un coup. */
export const onJobs = (run: (jobs: Job[]) => void) => listen<Job[]>('jobs', (e) => run(e.payload));
export const onJobsRemoved = (run: (ids: number[]) => void) => listen<number[]>('jobs-removed', (e) => run(e.payload));

/** Fin de la pause demandée par YouTube, en secondes depuis 1970. */
export const youtubePause = () => invoke<number | null>('youtube_pause');
export const retryYoutube = () => invoke<void>('retry_youtube');
export const onYoutubePause = (run: (until: number | null) => void) => listen<number | null>('youtube-pause', (e) => run(e.payload));

export const readPlaylist = (url: string) => invoke<Playlist>('read_playlist', { url });
export const downloadPlaylist = (demand: PlaylistDemand) => invoke<void>('download_playlist', { demand });
export const followedPlaylists = () => invoke<Followed[]>('followed_playlists');
export const followPlaylist = (id: number, followed: boolean, auto: boolean) => invoke<void>('follow_playlist', { id, followed, auto });
/** Sans numéro : toutes les playlists suivies. */
export const checkPlaylists = (id: number | null = null) => invoke<void>('check_playlists', { id });
export const downloadNews = (id: number) => invoke<void>('download_news', { id });
export const openPlaylist = (id: number) => invoke<void>('open_playlist', { id });
export const onPlaylists = (run: () => void) => listen('playlists', run);

export async function pickFolder(title: string, current: string): Promise<string | null> {
  return open({ directory: true, multiple: false, title, defaultPath: current });
}
export async function pickFiles(): Promise<string[]> {
  const extensions = ['mp4', 'mkv', 'mov', 'avi', 'webm', 'm4v', 'wmv', 'flv', 'mpg', 'mpeg', 'ts', 'mts', 'm2ts', 'vob', '3gp', 'mp3', 'm4a', 'aac', 'flac', 'wav', 'ogg', 'opus', 'wma', 'aiff', 'ac3', 'dts', 'mka'];
  return (await open({ multiple: true, title: t.common.filesToConvert, filters: [{ name: t.common.videosAndMusic, extensions }, { name: t.common.allFiles, extensions: ['*'] }] })) ?? [];
}
export async function pickCookies(): Promise<string | null> {
  return open({ multiple: false, title: t.settings.accounts.file, filters: [{ name: t.settings.cookies, extensions: ['txt'] }] });
}

const win = getCurrentWindow();
export const appWindow = {
  show: async () => {
    await win.show();
    await win.setFocus();
  },
  minimize: () => win.minimize(),
  toggleMaximize: () => win.toggleMaximize(),
  close: () => win.close(),
  /** Prévient quand la fenêtre est réduite dans la barre des tâches, puis quand elle revient. */
  onMinimized: (run: (minimized: boolean) => void) => win.onResized(async () => run(await win.isMinimized())),
};
