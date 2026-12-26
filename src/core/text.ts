/** Mise en forme des tailles et des durées. */
import { t } from './i18n';

const decimal = (n: number) => n.toLocaleString(t.locale, { maximumFractionDigits: 1 });

export function size(bytes: number): string {
  if (bytes >= 1e9) return `${decimal(bytes / 1e9)} ${t.units.go}`;
  if (bytes >= 1e7) return `${Math.round(bytes / 1e6)} ${t.units.mo}`;
  if (bytes >= 1e6) return `${decimal(bytes / 1e6)} ${t.units.mo}`;
  return `${Math.max(1, Math.round(bytes / 1e3))} ${t.units.ko}`;
}

export const speed = (bytes: number) => `${size(bytes)}${t.units.perSecond}`;

/** 3:07 ou 1:02:03 */
export function clock(seconds: number): string {
  const s = Math.round(seconds);
  const two = (n: number) => String(n).padStart(2, '0');
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  return h ? `${h}:${two(m)}:${two(s % 60)}` : `${m}:${two(s % 60)}`;
}

/** Durée ronde : « 12 min », « 1 h 14 ». */
export function span(seconds: number): string {
  const minutes = Math.max(1, Math.round(seconds / 60));
  return minutes < 60 ? t.time.minutes(minutes) : t.time.span(Math.floor(minutes / 60), String(minutes % 60).padStart(2, '0'));
}

/** 16:20 */
export const hour = (date: Date) => date.toLocaleTimeString(t.locale, { hour: '2-digit', minute: '2-digit' });

/** « aujourd'hui à 14:02 », « hier à 9:10 », « il y a 6 jours ». */
export function ago(date: Date, now = new Date()): string {
  const midnight = (d: Date) => new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime();
  const days = Math.round((midnight(now) - midnight(date)) / 86_400_000);
  if (days <= 0) return t.time.today(hour(date));
  return days === 1 ? t.time.yesterday(hour(date)) : t.time.daysAgo(days);
}

export function remaining(seconds: number): string {
  if (seconds < 60) return t.time.seconds(Math.max(1, Math.round(seconds)));
  if (seconds < 3600) return t.time.minutes(Math.ceil(seconds / 60));
  return t.time.hours(Math.floor(seconds / 3600), Math.round((seconds % 3600) / 60));
}
