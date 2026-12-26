import { t } from './i18n';

/** Lecture d'un temps écrit à la main : « 83 », « 1:23 », « 1:02:03,5 ». */
export function parseTime(text: string): number | null {
  const parts = text.trim().replace(',', '.').split(':');
  if (parts.length > 3 || !parts.every((p, i) => (i === parts.length - 1 ? /^\d+(\.\d+)?$/ : /^\d+$/).test(p.trim()))) return null;
  return parts.reduce((total, part) => total * 60 + Number(part), 0);
}

/** Extrait valable, ou explication de ce qui ne va pas. */
export function readClip(from: string, to: string, duration: number | null): { start: number; end: number } | string {
  const start = parseTime(from);
  const end = parseTime(to);
  if (start === null || end === null) return t.time.format;
  if (end - start < 0.5) return t.time.endBeforeStart;
  // La durée affichée est arrondie : on tolère une seconde de plus.
  if (duration && start >= duration) return t.time.startTooLate;
  if (duration && end > duration + 1) return t.time.tooLong(Math.floor(duration / 60), Math.round(duration % 60));
  return { start, end: duration ? Math.min(end, duration) : end };
}
