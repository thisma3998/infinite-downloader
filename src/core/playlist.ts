/** Playlists : tri, cases cochées, estimation et textes. Aucun affichage ici. */
import type { Converters, Preset, Playlist, PlaylistEntry, Rule } from './backend';
import { AUDIO_EXT, MP4_VIDEO } from './format';
import { t } from './i18n';
import { builtIn } from './presets';
import { span } from './text';

/** Au-delà, l'app espace ses demandes à YouTube : une vidéo toutes les 15 s (src-tauri/src/pace.rs). */
export const FREE = 20;
export const GAP = 15;
/** Débit moyen d'une vidéo en kbit/s, selon la qualité maximale demandée. */
const RATES: [number, number][] = [[2160, 6000], [1440, 3500], [1080, 1700], [720, 900], [0, 480]];
const ORIGINAL_SOUND = 130;

/** « Vidéo sans le son » avec « D'origine » : `null` veut dire que le codec du site est gardé. */
export const fromPreset = (p: Preset, tools: Converters): Rule => ({
  kind: p.kind,
  maxQuality: p.quality >= 4320 ? null : p.quality,
  videoCodec: known(p.videoCodec.replace(/ HDR$/, ''), tools.video),
  audioCodec: known(p.audioCodec, tools.audio),
  embed: p.embed,
  number: true,
});
const known = (codec: string, list: { codec: string }[]) => (list.some((c) => c.codec === codec) ? codec : null);

export const toPreset = (rule: Rule, name: string): Preset => ({
  name, kind: rule.kind, quality: rule.maxQuality ?? 4320, videoCodec: rule.videoCodec ?? '', audioCodec: rule.audioCodec ?? '',
  embed: rule.embed, subtitles: false,
});

export const defaultRule = (tools: Converters) => fromPreset(builtIn()[0]!, tools);

/** Vrai si ce préréglage donnerait exactement les choix affichés. */
export function isPreset(p: Preset, rule: Rule, tools: Converters): boolean {
  const wanted = fromPreset(p, tools);
  return wanted.kind === rule.kind && wanted.embed === rule.embed
    && (rule.kind === 'audio' || (wanted.maxQuality === rule.maxQuality && wanted.videoCodec === rule.videoCodec))
    && (rule.kind === 'video' || wanted.audioCodec === rule.audioCodec);
}

export const qualityChoices = (rule: Rule): (number | null)[] =>
  [null, ...[...new Set([2160, 1080, 720, 480, ...(rule.maxQuality ? [rule.maxQuality] : [])])].sort((a, b) => b - a)];

/** Cochées d'office : tout la première fois, puis seulement les nouvelles. */
export const firstChoice = (list: Playlist): Set<string> =>
  new Set(list.entries.filter((e) => e.available && e.state === 'new').map((e) => e.url));

export type Sort = 'order' | 'title' | 'author' | 'length';

export function arrange(list: Playlist, sort: Sort, search: string): PlaylistEntry[] {
  const wanted = search.trim().toLocaleLowerCase('fr');
  const shown = list.entries.filter((e) => !wanted || `${e.title} ${e.author ?? ''}`.toLocaleLowerCase('fr').includes(wanted));
  const byText = (pick: (e: PlaylistEntry) => string) => shown.sort((a, b) => pick(a).localeCompare(pick(b), t.locale));
  switch (sort) {
    case 'title': return byText((e) => e.title);
    case 'author': return byText((e) => e.author ?? '');
    case 'length': return shown.sort((a, b) => (a.duration ?? 0) - (b.duration ?? 0));
    case 'order':
      // Playlist déjà connue : ses nouveautés d'abord, elles sont souvent tout en bas.
      if (!list.known || wanted) return shown;
      return [...shown.filter(isNews), ...shown.filter((e) => !isNews(e))];
  }
}
const isNews = (e: PlaylistEntry) => e.available && e.state === 'new';

export function note(entry: PlaylistEntry, known: boolean): string {
  if (!entry.available) return t.playlist.unavailable;
  switch (entry.state) {
    case 'here': return t.playlist.here;
    case 'queued': return t.playlist.queued;
    case 'gone': return t.playlist.gone;
    case 'new': return known ? t.playlist.isNew : '';
    case 'skipped': return '';
  }
}

const seconds = (entries: PlaylistEntry[]): number => {
  const lengths = entries.map((e) => e.duration).filter((d): d is number => d !== null);
  if (!lengths.length) return 0;
  // Vimeo ne donne pas toujours les durées : les absentes comptent comme la moyenne des autres.
  return (lengths.reduce((a, b) => a + b, 0) / lengths.length) * entries.length;
};

export function headline(list: Playlist, site: string): string {
  const count = t.playlist.count(list.entries.length);
  if (!list.known) {
    const length = seconds(list.entries);
    return [count, length ? span(length) : '', t.playlist.onSite(site)].filter(Boolean).join(', ');
  }
  const news = list.entries.filter(isNews).length;
  return news ? t.playlist.news(news, list.entries.length) : t.playlist.noNews(count);
}

/** Taille approximative, en octets. Rien si aucune durée n'est connue. */
export function estimate(chosen: PlaylistEntry[], rule: Rule, tools: Converters): number | null {
  const length = seconds(chosen);
  if (!length) return null;
  const rate = RATES.find(([quality]) => (rule.maxQuality ?? 2160) >= quality)![1];
  // YouTube fournit déjà AV1, VP9, et H.264 jusqu'en 1080p : pas de conversion, donc pas de surpoids.
  const converted = rule.videoCodec === 'H.265' || (rule.videoCodec === 'H.264' && (rule.maxQuality ?? 2160) > 1080);
  const need = converted ? (tools.video.find((v) => v.codec === rule.videoCodec)?.need ?? 1) : 1;
  const image = rule.kind === 'audio' ? 0 : rate * need;
  const sound = rule.kind === 'video' ? 0 : (tools.audio.find((a) => a.codec === rule.audioCodec)?.kbps ?? ORIGINAL_SOUND);
  return (length * (image + sound) * 1000) / 8;
}

/** Extension la plus probable. Elle dépend du site quand le codec d'origine est gardé. */
export function likelyExt(rule: Rule): string | null {
  if (rule.kind === 'audio') return rule.audioCodec ? (AUDIO_EXT[rule.audioCodec] ?? null) : null;
  if (!rule.videoCodec) return null;
  const sound = rule.kind === 'video' || rule.audioCodec === 'AAC' || rule.audioCodec === 'MP3';
  if (rule.kind === 'both' && !rule.audioCodec) return null;
  return MP4_VIDEO.includes(rule.videoCodec) && sound ? 'mp4' : 'mkv';
}

export function recap(count: number, rule: Rule, provider: Playlist['provider']): string {
  if (!count) return t.playlist.checkOne;
  const text = [t.playlist.files(count, likelyExt(rule)?.toUpperCase() ?? '', count > 1 && rule.number)];
  const codec = rule.kind === 'audio' ? null : rule.videoCodec;
  if (codec) text.push(t.playlist.noNeedToConvert(codec));
  else if (!rule.audioCodec || rule.kind === 'video') text.push(t.recap.originalCodecs);
  if (provider === 'youtube' && count > FREE) {
    text.push(t.playlist.paced(span((count - FREE) * GAP)));
  }
  return text.join(' ');
}

/** « 007 Titre.mp3 », tel que le fera names.rs. */
export function example(entry: PlaylistEntry, list: Playlist, rule: Rule): string {
  const width = list.known?.width ?? (list.entries.length >= 90 ? Math.max(3, String(list.entries.length).length) : 2);
  const ext = likelyExt(rule);
  return `${String(entry.number).padStart(width, '0')} ${folderName(entry.title)}${ext ? `.${ext}` : ''}`;
}

/** Aperçu du nom de dossier. Le vrai nettoyage est fait par names.rs. */
export const folderName = (title: string) => title.replace(/[<>:"/\\|?*]/g, '-').replace(/[. ]+$/, '').trim() || t.playlist.folder;

/** « MP3 » ou « 1080p au maximum, H.264 et AAC » : même texte que rules.rs. */
export function ruleLabel(rule: Rule): string {
  const { format } = t;
  const video = rule.videoCodec ?? format.originalCodec;
  const audio = rule.audioCodec ?? format.originalCodec;
  const quality = rule.maxQuality ? format.upTo(rule.maxQuality) : format.bestQuality;
  if (rule.kind === 'audio') return rule.audioCodec ?? format.originalSound;
  if (rule.kind === 'video') return `${quality}, ${video}, ${format.withoutSound}`;
  return `${quality}, ${video === audio ? format.originalCodecs : format.and(video, audio)}`;
}
