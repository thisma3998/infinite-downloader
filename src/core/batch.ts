/** Ce que la liste raconte d'une playlist en cours : avancement, temps restant, vidéos à montrer. */
import type { Job } from './backend';
import { t } from './i18n';
import { FREE, GAP } from './playlist';
import { hour, size, span } from './text';

export type Tone = 'active' | 'second' | 'bad' | 'quiet';
export const isYoutube = (job: Job) => job.url.startsWith('https://www.youtube.com/');

const count = (jobs: Job[], ...wanted: Job['status'][]) => jobs.filter((j) => wanted.includes(j.status)).length;
const held = (at: Date | null, now: Date) => at !== null && at > now;

export interface BatchState {
  text: string;
  tone: Tone;
  /** Bouton principal. « retry » : tout est fini, sauf des vidéos en erreur. */
  action: 'pause' | 'resume' | 'retry' | 'none';
  /** Fichiers déjà prêts. */
  files: number;
}

/** `resumes` : fin de la pause demandée par YouTube. */
export function batchState(jobs: Job[], resumes: Date | null, now = new Date()): BatchState {
  const files = count(jobs, 'done');
  const failed = count(jobs, 'error');
  const active = count(jobs, 'running', 'waiting');
  const paused = count(jobs, 'paused');
  const errors = failed ? t.queue.errors(failed) : '';
  const progress = t.queue.progress(files, jobs.length);
  if (active) {
    const stopped = held(resumes, now) && !count(jobs, 'running') && jobs.some((j) => j.status === 'waiting' && isYoutube(j));
    if (stopped) return { text: `${t.queue.batchUntil(progress, hour(resumes!))}${errors}`, tone: 'quiet', action: 'pause', files };
    // Au rythme choisi pour YouTube, le reste se calcule. Vimeo va aussi vite que la connexion.
    const waiting = jobs.filter((j) => j.status === 'waiting' && isYoutube(j)).length;
    const spaced = waiting - Math.max(0, FREE - (jobs.length - waiting));
    const left = spaced > 4 ? t.queue.left(span(spaced * GAP)) : '';
    return { text: `${progress}${left}${errors}`, tone: 'active', action: 'pause', files };
  }
  if (paused) return { text: `${t.queue.batchPaused(progress)}${errors}`, tone: 'quiet', action: 'resume', files };
  const bytes = jobs.reduce((sum, j) => sum + (j.size ?? 0), 0);
  const done = [t.queue.finished, t.queue.fileCount(files), bytes ? size(bytes) : ''].filter(Boolean).join(', ');
  return { text: `${done}${errors}`, tone: failed ? 'bad' : 'quiet', action: failed ? 'retry' : 'none', files };
}

export function partState(job: Job, resumes: Date | null, now = new Date()): { text: string; tone: Tone } {
  switch (job.status) {
    case 'done': return { text: [t.queue.finished, job.size ? size(job.size) : ''].filter(Boolean).join(', '), tone: 'quiet' };
    case 'error': return { text: job.error ?? t.queue.unknownError, tone: 'bad' };
    case 'paused': return { text: t.queue.paused, tone: 'quiet' };
    case 'waiting': return { text: isYoutube(job) && held(resumes, now) ? t.queue.resumesAt(hour(resumes!)) : t.queue.waiting, tone: 'quiet' };
    case 'running':
      switch (job.phase) {
        case 'preparing': return { text: t.queue.preparing, tone: 'active' };
        case 'downloading': return { text: t.queue.percent(t.queue.downloading, Math.floor(job.percent)), tone: 'active' };
        case 'queued': return { text: t.queue.waitingConversion, tone: 'quiet' };
        case 'converting': return { text: t.queue.percent(t.queue.converting, Math.floor(job.converted)), tone: 'second' };
        case 'finishing': return { text: t.queue.assemblingShort, tone: 'active' };
      }
  }
}

/** Résumé d'une longue playlist : les erreurs, deux vidéos finies, celles en cours et les deux suivantes. */
export function highlights(jobs: Job[]): Job[] {
  if (jobs.length <= 8) return jobs;
  const failed = jobs.filter((j) => j.status === 'error').slice(0, 3);
  const running = jobs.filter((j) => j.status === 'running');
  const next = jobs.filter((j) => j.status === 'waiting' || j.status === 'paused').slice(0, 2);
  const done = jobs.filter((j) => j.status === 'done').slice(running.length + next.length ? -2 : -5);
  const kept = new Set([...failed, ...done, ...running, ...next]);
  return jobs.filter((j) => kept.has(j));
}
