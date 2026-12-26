/** Copie, côté interface, de la file tenue par Rust (src-tauri/src/queue.rs). */
import { appWindow, listDownloads, onJob, onJobs, onJobsRemoved, onYoutubePause, youtubePause, type Job } from './backend';

/** `job` : ce seul téléchargement a bougé. Sinon, tout est à revoir. */
type Listener = (change: { job?: Job }) => void;

const jobs = new Map<number, Job>();
const listeners = new Set<Listener>();
let pause: number | null = null;
/** Fenêtre réduite : on ne redessine rien. Tout est remis à jour quand elle revient. */
let minimized = false;
const tell = (change: Parameters<Listener>[0]) => {
  if (!minimized) listeners.forEach((run) => run(change));
};
void appWindow.onMinimized((now) => {
  if (now === minimized) return;
  minimized = now;
  // Arrête aussi les animations (voir app.css).
  document.documentElement.toggleAttribute('data-minimized', now);
  tell({});
});

export async function initDownloads(): Promise<void> {
  // On écoute avant de lire la liste, pour ne manquer aucun changement.
  const early = new Set<number>();
  await onJob((job) => {
    early.add(job.id);
    jobs.set(job.id, job);
    tell({ job });
  });
  await onJobs((list) => {
    for (const job of list) {
      early.add(job.id);
      jobs.set(job.id, job);
    }
    tell({});
  });
  await onJobsRemoved((ids) => {
    for (const id of ids) jobs.delete(id);
    tell({});
  });
  await onYoutubePause((until) => {
    pause = until;
    tell({});
  });
  pause = await youtubePause();
  for (const job of await listDownloads()) if (!early.has(job.id)) jobs.set(job.id, job);
}

/** Heure à laquelle YouTube sera de nouveau sollicité, s'il a demandé une pause. */
export const youtubeResumes = () => (pause === null ? null : new Date(pause * 1000));
export const watchDownloads = (run: Listener) => listeners.add(run);
/** Du plus récent au plus ancien. */
export const allJobs = () => [...jobs.values()].sort((a, b) => b.id - a.id);
export const converts = (job: Job) => Boolean(job.convertVideo || job.convertAudio);
/** Avancement total, téléchargement et conversion comptant chacun pour moitié. */
export const isLocal = (job: Job) => job.source === 'local';
export const total = (job: Job) => (isLocal(job) ? job.converted : converts(job) ? (job.percent + job.converted) / 2 : job.percent);
export const isPending = (job: Job) => job.status === 'running' || job.status === 'waiting' || job.status === 'paused';

/** Vidéos d'une playlist lancées ensemble : une seule ligne dans la liste. */
export interface Batch {
  batch: number;
  jobs: Job[];
}
export type Entry = Job | Batch;
export const isBatch = (entry: Entry): entry is Batch => 'jobs' in entry;

/** Téléchargements seuls et playlists, du plus récent au plus ancien. Dans une playlist, l'ordre des vidéos. */
export function entries(list: Job[] = allJobs()): Entry[] {
  const batches = new Map<number, Batch>();
  const result: Entry[] = [];
  for (const job of list) {
    const id = job.playlist?.batch;
    if (id === undefined) {
      result.push(job);
      continue;
    }
    let batch = batches.get(id);
    if (!batch) {
      batches.set(id, (batch = { batch: id, jobs: [] }));
      result.push(batch);
    }
    batch.jobs.push(job);
  }
  for (const { jobs } of batches.values()) jobs.sort((a, b) => a.id - b.id);
  return result;
}
/** Avancement d'une playlist : chaque vidéo compte pour une part égale. */
export const batchTotal = ({ jobs }: Batch) => jobs.reduce((sum, job) => sum + (job.status === 'done' ? 100 : total(job)), 0) / jobs.length;
