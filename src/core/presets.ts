/** Préréglages : un nom pour un ensemble de choix. */
import type { Converters, Media, Preset } from './backend';
import { settle, type Choice } from './format';
import { t } from './i18n';

/** Fournis avec l'app. « Montage » : H.264 et AAC, lus par tous les logiciels, sans image jointe. */
export const builtIn = (): Preset[] => [
  { name: t.presets.car, kind: 'audio', quality: 1080, videoCodec: '', audioCodec: 'MP3', embed: true, subtitles: false },
  { name: t.presets.editing, kind: 'both', quality: 4320, videoCodec: 'H.264', audioCodec: 'AAC', embed: false, subtitles: false },
];

export interface Options {
  embed: boolean;
  subtitles: boolean;
}

export const apply = (media: Media, preset: Preset, tools: Converters): Choice => settle(media, preset, tools);

/** Vrai si les choix affichés sont exactement ce que donnerait ce préréglage. */
export function matches(media: Media, preset: Preset, choice: Choice, options: Options, tools: Converters): boolean {
  const wanted = apply(media, preset, tools);
  const same = (key: keyof Choice) => wanted[key] === choice[key];
  return same('kind')
    && (choice.kind === 'audio' || (same('quality') && same('videoCodec')))
    && (choice.kind === 'video' || same('audioCodec'))
    && preset.embed === options.embed
    // Une vidéo sans sous-titres ne peut pas contredire le préréglage.
    && (choice.kind === 'audio' || !media.subtitles.length || preset.subtitles === options.subtitles);
}

/** Même nom, sans tenir compte des majuscules : le nouveau remplace l'ancien. */
export function withPreset(list: Preset[], preset: Preset): Preset[] {
  const key = (name: string) => name.trim().toLocaleLowerCase('fr');
  return [...list.filter((p) => key(p.name) !== key(preset.name)), { ...preset, name: preset.name.trim() }];
}

export const isBuiltIn = (name: string) => builtIn().some((p) => p.name.toLocaleLowerCase('fr') === name.trim().toLocaleLowerCase('fr'));

/** « Audio seul, MP3 » ou « 1080p au maximum, H.265 et AAC » */
export function describe(p: Preset): string {
  const { format } = t;
  const video = p.videoCodec || format.originalCodec;
  const audio = p.audioCodec || format.originalCodec;
  if (p.kind === 'audio') return format.audioOf(audio);
  const codecs = p.kind === 'video' ? `${video}, ${format.withoutSound}` : video === audio ? format.originalCodecs : format.and(video, audio);
  return `${p.quality >= 4320 ? format.bestQuality : format.upTo(p.quality)}, ${codecs}`;
}
