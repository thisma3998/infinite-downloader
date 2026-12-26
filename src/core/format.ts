/** Choix du format et textes associés. « Original » : les flux du site, sans conversion. */
import { t } from './i18n';
import type { AudioOption, Clip, Converters, DownloadRequest, Kind, Media, Track, VideoOption } from './backend';

export interface Choice {
  kind: Kind;
  quality: number;
  /** « AV1 », ou « AV1 HDR ». Converti si le site ne le fournit pas. */
  videoCodec: string;
  audioCodec: string;
}
export interface Extras {
  clip: Clip | null;
  subtitles: Track | null;
  embed: boolean;
  /** Numéros des chapitres à séparer. `null` : un seul fichier. */
  split: number[] | null;
}
export const NO_EXTRAS: Extras = { clip: null, subtitles: null, embed: false, split: null };

const DEFAULT_QUALITY = 1080;
export const MP4_VIDEO = ['H.264', 'H.265', 'AV1'];
const MP4_AUDIO = ['AAC', 'MP3'];
export const AUDIO_EXT: Record<string, string> = { AAC: 'm4a', Opus: 'opus', MP3: 'mp3', Vorbis: 'ogg', FLAC: 'flac', WAV: 'wav' };
export const LOSSLESS = ['FLAC', 'WAV'];

export const codecName = (v: VideoOption) => (v.hdr ? `${v.codec} HDR` : v.codec);
export const qualityName = (quality: number) => (quality === 2160 ? '2160p (4K)' : quality === 4320 ? '4320p (8K)' : `${quality}p`);

export function kinds(media: Media): Kind[] {
  const sound = media.audios.length > 0;
  const list: Kind[] = [];
  if (media.videos.some((v) => v.hasAudio || sound)) list.push('both');
  if (sound) list.push('audio');
  if (media.videos.some((v) => !v.hasAudio)) list.push('video');
  return list;
}

export const qualities = (media: Media) => [...new Set(media.videos.map((v) => v.quality))];
const at = (media: Media, quality: number) => media.videos.filter((v) => v.quality === quality);

/** Codecs fournis par le site, puis codecs obtenus par conversion. */
export interface Codecs {
  original: string[];
  converted: string[];
}
export function videoCodecs(media: Media, quality: number, tools: Converters): Codecs {
  const original = at(media, quality).map(codecName);
  return { original, converted: tools.video.map((v) => v.codec).filter((c) => !original.includes(c)) };
}
export function audioCodecs(media: Media, tools: Converters): Codecs {
  const original = media.audios.map((a) => a.codec);
  return { original, converted: media.audios.length ? tools.audio.map((a) => a.codec).filter((c) => !original.includes(c)) : [] };
}

/** Remplace tout ce qui n'existe pas pour cette vidéo par le meilleur choix disponible. */
export function settle(media: Media, wanted: Partial<Choice>, tools: Converters): Choice {
  const allKinds = kinds(media);
  const all = qualities(media);
  const target = wanted.quality ?? DEFAULT_QUALITY;
  const quality = all.includes(target) ? target : (all.find((q) => q <= target) ?? all.at(-1) ?? 0);
  const keep = (value: string | undefined, { original, converted }: Codecs) =>
    (value && (original.includes(value) || converted.includes(value)) ? value : (original[0] ?? ''));
  return {
    kind: wanted.kind && allKinds.includes(wanted.kind) ? wanted.kind : (allKinds[0] ?? 'both'),
    quality,
    videoCodec: keep(wanted.videoCodec, videoCodecs(media, quality, tools)),
    audioCodec: keep(wanted.audioCodec, audioCodecs(media, tools)),
  };
}

/** Pour convertir : le flux le plus riche, de préférence sans HDR. */
function richest(options: VideoOption[]): VideoOption | null {
  return [...options].sort((a, b) => Number(a.hdr) - Number(b.hdr) || (b.detail ?? 0) - (a.detail ?? 0))[0] ?? null;
}

export interface Plan {
  video: VideoOption | null;
  audio: AudioOption | null;
  convertVideo: string | null;
  convertAudio: string | null;
  ext: string;
  size: number | null;
  /** « MKV, 1080p, AV1 et Opus » */
  label: string;
  recap: string;
}

export function plan(media: Media, choice: Choice, tools: Converters, extras: Extras = NO_EXTRAS): Plan {
  const options = choice.kind === 'audio' ? [] : at(media, choice.quality);
  const originalVideo = options.find((v) => codecName(v) === choice.videoCodec) ?? null;
  const video = originalVideo ?? richest(options);
  const convertVideo = video && !originalVideo ? choice.videoCodec : null;

  const wantsSound = choice.kind !== 'video';
  const originalAudio = media.audios.find((a) => a.codec === choice.audioCodec) ?? null;
  const audio = wantsSound && !video?.hasAudio ? (originalAudio ?? media.audios[0] ?? null) : null;
  const convertAudio = audio && !originalAudio ? choice.audioCodec : null;

  const videoCodec = convertVideo ?? video?.codec ?? null;
  const audioCodec = convertAudio ?? audio?.codec ?? null;
  const ext = extension(videoCodec, audioCodec);
  const whole = estimate(media, video, audio, convertVideo, convertAudio, tools);
  return {
    video, audio, convertVideo, convertAudio, ext,
    size: whole === null ? null : whole * share(media, extras),
    label: label(ext, video, convertVideo, audioCodec, wantsSound, extras),
    recap: recap(media, { video, audio, convertVideo, convertAudio, videoCodec, audioCodec, ext }, tools, extras),
  };
}

function extension(video: string | null, audio: string | null): string {
  if (!video) return AUDIO_EXT[audio ?? ''] ?? 'm4a';
  return MP4_VIDEO.includes(video) && (!audio || MP4_AUDIO.includes(audio)) ? 'mp4' : 'mkv';
}

function estimate(
  media: Media, video: VideoOption | null, audio: AudioOption | null,
  convertVideo: string | null, convertAudio: string | null, tools: Converters,
): number | null {
  const need = tools.video.find((v) => v.codec === convertVideo)?.need;
  const image = !video ? 0 : convertVideo ? video.detail && need ? video.detail * need : null : video.size;
  const kbps = tools.audio.find((a) => a.codec === convertAudio)?.kbps;
  const sound = !audio ? 0 : convertAudio ? kbps && media.duration ? (kbps * 1000 * media.duration) / 8 : null : audio.size;
  // Le son pèse peu : s'il n'annonce pas sa taille (Vimeo), celle de l'image suffit pour estimer.
  if (image === null || (!video && sound === null)) return null;
  return image + (sound ?? 0);
}

/** Part de la vidéo gardée par l'extrait ou les chapitres cochés, de 0 à 1. */
function share(media: Media, { clip, split }: Extras): number {
  if (!media.duration) return 1;
  const kept = split ? split.reduce((sum, n) => sum + length(media.chapters[n - 1]), 0) : clip ? length(clip) : media.duration;
  return Math.min(1, kept / media.duration);
}
const length = (part: Clip | undefined) => (part ? part.end - part.start : 0);

function label(ext: string, video: VideoOption | null, convertVideo: string | null, audio: string | null, wantsSound: boolean, { clip, split }: Extras): string {
  const image = video && `${video.quality}p, ${convertVideo ?? codecName(video)}`;
  const count = split && t.format.chapters(split.length);
  const sound = !video ? (split ? '' : t.format.audioOnly) : audio ? '' : wantsSound ? '' : t.format.withoutSound;
  return [ext.toUpperCase(), image && audio ? t.format.and(image, audio) : image, sound, clip && t.format.clip, count].filter(Boolean).join(', ');
}

type Parts = Pick<Plan, 'video' | 'audio' | 'convertVideo' | 'convertAudio' | 'ext'> & { videoCodec: string | null; audioCodec: string | null };

function recap(media: Media, p: Parts, tools: Converters, { clip, subtitles, split, embed }: Extras): string {
  const text: string[] = [];
  const name = p.ext.toUpperCase();
  if (split && !split.length) return t.recap.checkChapter;
  if (split) text.push(t.recap.filesInFolder(split.length, name));
  if (!p.convertVideo && !p.convertAudio) {
    text.push(split ? t.recap.originalCodecs : t.recap.originalFile(name));
  } else {
    if (!split) text.push(t.recap.file(name));
    if (p.convertVideo) {
      const gpu = tools.video.find((v) => v.codec === p.convertVideo)?.gpu;
      text.push(t.recap.videoConverted(p.convertVideo, Boolean(gpu)));
    } else if (p.video) text.push(t.recap.videoKept(p.videoCodec ?? ''));
    if (p.convertAudio) text.push(t.recap.soundConverted(p.convertAudio));
    else if (p.audio) text.push(t.recap.soundKept(p.audioCodec ?? ''));
  }
  if (p.convertAudio && LOSSLESS.includes(p.convertAudio)) text.push(t.recap.heavier);
  if (p.video && p.video.fps >= 50) text.push(t.recap.fps(p.video.fps));
  if (p.audio?.bitrate && !p.convertAudio) text.push(t.recap.bitrate(p.audio.bitrate));
  if (clip && p.video && !p.convertVideo) text.push(t.recap.clipEarly);
  if (split && p.video && !p.convertVideo) text.push(t.recap.chapterEarly);
  if (split && !p.video && embed) text.push(t.recap.album);
  if (!split && !clip && embed && media.chapters.length && p.ext !== 'wav') text.push(t.recap.markers(media.chapters.length));
  if (subtitles?.auto && p.video) text.push(t.recap.autoSubtitles);
  if (p.ext === 'mkv' && media.videos.length) text.push(t.recap.mkv);
  return text.join(' ');
}

export function toRequest(media: Media, choice: Choice, tools: Converters, extras: Extras, dir: string): DownloadRequest {
  const { video, audio, convertVideo, convertAudio, ext, label } = plan(media, choice, tools, extras);
  // Pour des chapitres, toute la vidéo est téléchargée puis découpée.
  const kept = extras.clip ? share(media, extras) : 1;
  const part = (size: number | null | undefined) => (size ? Math.round(size * kept) : null);
  return {
    url: media.url, source: media.source, title: media.title, author: media.author,
    thumbnail: media.thumbnail, uploadDate: media.uploadDate, duration: media.duration,
    kind: choice.kind,
    videoFormat: video?.formatId ?? null, audioFormat: audio?.formatId ?? null,
    videoSize: part(video?.size), audioSize: part(audio?.size),
    ext, label, dir, convertVideo, convertAudio,
    clip: extras.clip, subtitles: video ? extras.subtitles : null, embed: extras.embed,
    chapters: media.chapters, split: extras.split ?? [], maxQuality: null, videoBitrate: null,
  };
}

/** « Français », « Anglais (automatique) », « Français (traduction automatique) » */
export function trackName(track: Track, all: Track[]): string {
  const code = track.lang.replace(/-orig$/, '');
  let name = code;
  try {
    name = new Intl.DisplayNames(t.locale, { type: 'language' }).of(code) ?? code;
  } catch {
    // Code inconnu du système : on l'affiche tel quel.
  }
  name = name.charAt(0).toUpperCase() + name.slice(1);
  if (!track.auto) return name;
  const original = track.lang.endsWith('-orig') || !all.some((other) => other.auto && other !== track);
  return `${name} (${original ? t.video.automatic : t.video.translated})`;
}

/** Piste proposée d'office : la langue de l'interface, sinon la première, qui est celle de l'auteur s'il y en a une. */
export function preferredTrack(all: Track[]): Track | null {
  const mine = all.filter((track) => track.lang.split('-')[0] === t.locale.slice(0, 2));
  return mine.find((track) => !track.auto) ?? mine[0] ?? all[0] ?? null;
}
