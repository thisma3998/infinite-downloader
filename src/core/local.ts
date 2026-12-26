/** Conversion des fichiers du PC : ce qui change pour chacun, et ce que l'on obtient. */
import { listed, t } from './i18n';
import type { Clip, Converters, DownloadRequest, Kind, LocalFile, LocalVideo, Preset } from './backend';
import { AUDIO_EXT, LOSSLESS, MP4_VIDEO } from './format';

/** `null` : comme l'original. */
export interface LocalChoice {
  kind: Kind;
  quality: number | null;
  videoCodec: string | null;
  audioCodec: string | null;
  light: boolean;
  clip: Clip | null;
}
export const START: LocalChoice = { kind: 'both', quality: null, videoCodec: 'H.265', audioCodec: 'AAC', light: false, clip: null };
export const QUALITIES = [1080, 720, 480];

const MP4_AUDIO = ['AAC', 'MP3', 'AC-3', 'E-AC-3'];
/** Débit nécessaire à chaque codec pour une même qualité, VP9 valant 1 (voir docs/CONVERSION.md). */
const WEIGHT: Record<string, number> = { AV1: 0.6, 'H.265': 1, VP9: 1, 'H.264': 1.3, 'MPEG-4': 1.8, 'MPEG-2': 2.6 };
const weight = (codec: string) => WEIGHT[codec] ?? 1.3;

export interface FilePlan {
  kind: Kind;
  convertVideo: string | null;
  convertAudio: string | null;
  videoCodec: string | null;
  audioCodec: string | null;
  quality: number | null;
  bitrate: number | null;
  ext: string;
  size: number;
  /** Rien ne change et le fichier irait à côté de l'original : inutile de le refaire. */
  useless: boolean;
}

/** `beside` : le résultat va dans le dossier de l'original. Rend `null` si ce fichier n'a pas ce qu'on demande. */
export function planFile(file: LocalFile, choice: LocalChoice, tools: Converters, beside: boolean): FilePlan | null {
  // Une musique n'a pas d'image : on ne garde que son son.
  const kind: Kind = choice.kind === 'both' && !file.video ? 'audio' : choice.kind;
  if ((kind === 'audio' && !file.audio) || (kind === 'video' && !file.video)) return null;

  const video = kind === 'audio' ? null : file.video;
  const audio = kind === 'video' ? null : file.audio;
  const smaller = Boolean(video && choice.quality && video.quality > choice.quality);
  const wanted = choice.videoCodec ?? video?.codec;
  const convertVideo = video && (choice.light || smaller || wanted !== video.codec) ? encodable(wanted, tools) : null;
  const convertAudio = audio && choice.audioCodec && choice.audioCodec !== audio ? choice.audioCodec : null;

  const videoCodec = convertVideo ?? video?.codec ?? null;
  const audioCodec = convertAudio ?? audio;
  const quality = video && (smaller ? choice.quality : video.quality);
  const bitrate = video && convertVideo ? targetBitrate(video, convertVideo, smaller ? choice.quality : null, choice.light, tools) : null;
  const ext = extension(videoCodec, audioCodec);
  const dropped = (choice.kind === 'audio' && Boolean(file.video)) || (choice.kind === 'video' && Boolean(file.audio));
  const sameExt = file.name.toLowerCase().endsWith(`.${ext}`);
  return {
    kind, convertVideo, convertAudio, videoCodec, audioCodec, quality, bitrate, ext,
    size: estimate(file, video, audio, bitrate, convertAudio, tools, choice.clip),
    useless: beside && sameExt && !convertVideo && !convertAudio && !choice.clip && !dropped,
  };
}

/** Un codec ancien ou de montage ne se réécrit pas : H.264 le remplace. */
const encodable = (codec: string | undefined, tools: Converters) => (tools.video.some((v) => v.codec === codec) ? codec! : 'H.264');

/**
 * Débit de l'image, en bits par seconde. Il suit la source, avec un plafond selon la taille de l'image :
 * une caméra filme avec bien plus de débit qu'il n'en faut une fois la vidéo compressée correctement.
 */
export function targetBitrate(video: LocalVideo, codec: string, limit: number | null, light: boolean, tools: Converters): number {
  const need = tools.video.find((v) => v.codec === codec)?.need ?? 2;
  const shrink = limit && video.quality > limit ? (limit / video.quality) ** 2 : 1;
  const source = video.bitrate * shrink ** 0.85;
  const translated = (source / weight(video.codec)) * need;
  // Vers un codec aussi efficace ou meilleur, le fichier ne doit jamais grossir.
  const faithful = weight(codec) <= weight(video.codec) ? Math.min(translated, source * 0.9) : translated;
  const cap = 6e6 * need * ((video.pixels * shrink) / (1920 * 1080)) ** 0.85 * (Math.max(24, video.fps || 30) / 30) ** 0.6;
  const bitrate = light ? Math.min(source * 0.5, cap * 0.55) : Math.min(faithful, cap);
  return Math.round(Math.min(200e6, Math.max(150e3, bitrate)));
}

function extension(video: string | null, audio: string | null): string {
  if (!video) return AUDIO_EXT[audio ?? ''] ?? 'mka';
  return MP4_VIDEO.includes(video) && (!audio || MP4_AUDIO.includes(audio)) ? 'mp4' : 'mkv';
}

function estimate(
  file: LocalFile, video: LocalVideo | null, audio: string | null, bitrate: number | null,
  convertAudio: string | null, tools: Converters, clip: Clip | null,
): number {
  const image = file.video ? Math.min(file.size, (file.video.bitrate * file.duration) / 8) : 0;
  const kbps = tools.audio.find((a) => a.codec === convertAudio)?.kbps;
  const picture = !video ? 0 : bitrate ? (bitrate * file.duration) / 8 : image;
  const sound = !audio ? 0 : kbps ? (kbps * 1000 * file.duration) / 8 : Math.max(0, file.size - image);
  const share = clip && file.duration ? Math.min(1, (clip.end - clip.start) / file.duration) : 1;
  return (picture + sound) * share;
}

export interface Batch {
  /** Fichiers à convertir, avec ce qui les attend. */
  todo: { file: LocalFile; plan: FilePlan }[];
  size: number;
  recap: string;
}

export function planBatch(files: LocalFile[], choice: LocalChoice, tools: Converters, beside: boolean): Batch {
  const plans = files.map((file) => ({ file, plan: planFile(file, choice, tools, beside) }));
  const todo = plans.flatMap(({ file, plan }) => (plan && !plan.useless ? [{ file, plan }] : []));
  return {
    todo,
    size: todo.reduce((sum, { plan }) => sum + plan.size, 0),
    recap: recap(files, todo.map((t) => t.plan), plans.filter((p) => p.plan?.useless).length, plans.filter((p) => !p.plan).length, choice, tools),
  };
}

function recap(files: LocalFile[], plans: FilePlan[], useless: number, impossible: number, choice: LocalChoice, tools: Converters): string {
  if (!files.length) return t.files.addOne;
  const text: string[] = [];
  if (!plans.length) {
    text.push(useless ? t.files.nothingToDo : t.files.missing(impossible, choice.kind === 'audio'));
    return text.join(' ');
  }
  const exts = [...new Set(plans.map((p) => p.ext.toUpperCase()))];
  text.push(t.files.result(plans.length, listed(exts)));

  const images = plans.filter((p) => p.videoCodec);
  const converted = images.filter((p) => p.convertVideo);
  const copied = images.length - converted.length;
  if (converted.length) {
    const codecs = [...new Set(converted.map((p) => p.convertVideo!))];
    const gpu = codecs.every((codec) => tools.video.find((v) => v.codec === codec)?.gpu);
    text.push(t.files.imageConverted(listed(codecs), gpu, copied));
  } else if (images.length) {
    text.push(t.files.imageCopied);
    if (choice.clip) text.push(t.recap.clipEarly);
  }
  const sounds = plans.filter((p) => p.convertAudio);
  if (sounds.length) {
    const all = sounds.length === plans.filter((p) => p.audioCodec).length;
    text.push(t.files.soundConverted(choice.audioCodec ?? '', all));
    if (LOSSLESS.includes(choice.audioCodec ?? '')) text.push(t.files.noBetter);
  }
  if (useless) text.push(t.files.alreadyGood(useless));
  if (impossible) text.push(t.files.missing(impossible, choice.kind === 'audio'));
  text.push(t.files.intact);
  return text.join(' ');
}

export function toLocalRequest(file: LocalFile, plan: FilePlan, choice: LocalChoice, dir: string | null): DownloadRequest {
  const image = plan.videoCodec && `${plan.quality}p, ${plan.videoCodec}`;
  const format = [plan.ext.toUpperCase(), image && plan.audioCodec ? t.format.and(image, plan.audioCodec) : image, image && !plan.audioCodec && t.format.withoutSound, choice.clip && t.format.clip];
  const converted = Boolean(plan.convertVideo || plan.convertAudio);
  return {
    url: file.path, source: 'local', title: file.name, author: null, thumbnail: file.thumbnail, uploadDate: null, duration: file.duration,
    kind: plan.kind,
    videoFormat: plan.videoCodec ? 'local' : null, audioFormat: plan.audioCodec ? 'local' : null,
    videoSize: file.size, audioSize: null,
    ext: plan.ext, label: t.files.label(converted, format.filter(Boolean).join(', ')), dir: dir ?? file.dir,
    convertVideo: plan.convertVideo, convertAudio: plan.convertAudio,
    clip: choice.clip, subtitles: null, embed: false, chapters: [], split: [],
    maxQuality: plan.convertVideo && file.video && plan.quality !== file.video.quality ? plan.quality : null,
    videoBitrate: plan.bitrate,
  };
}

/** Un préréglage dit la qualité maximale et les codecs. Sans codec : comme l'original. */
export const applyPreset = (preset: Preset, choice: LocalChoice): LocalChoice => ({
  ...choice, kind: preset.kind,
  quality: QUALITIES.includes(preset.quality) ? preset.quality : null,
  videoCodec: preset.videoCodec.replace(' HDR', '') || null,
  audioCodec: preset.audioCodec || null,
});
export function presetMatches(preset: Preset, choice: LocalChoice): boolean {
  const wanted = applyPreset(preset, choice);
  return wanted.kind === choice.kind
    && (choice.kind === 'audio' || (wanted.quality === choice.quality && wanted.videoCodec === choice.videoCodec))
    && (choice.kind === 'video' || wanted.audioCodec === choice.audioCodec);
}
export const toPreset = (name: string, choice: LocalChoice): Preset => ({
  name, kind: choice.kind, quality: choice.quality ?? 4320, videoCodec: choice.videoCodec ?? '', audioCodec: choice.audioCodec ?? '', embed: true, subtitles: false,
});

/** « 1080p, H.264 et AAC, 48:10, 2,4 Go » : le début de la description, avant la durée. */
export const describeFile = (file: LocalFile): string => {
  if (!file.video) return file.audio ?? '';
  const image = `${file.video.quality}p, ${file.video.codec}`;
  return file.audio ? t.format.and(image, file.audio) : `${image}, ${t.format.silent}`;
};
