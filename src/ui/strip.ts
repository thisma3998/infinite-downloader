/** Bandeau du bas : rappelle les téléchargements en cours sur les autres écrans. */
import { allJobs, batchTotal, isLocal, total, watchDownloads } from '../core/downloads';
import { t } from '../core/i18n';
import { speed } from '../core/text';
import { h } from './dom';
import { loop } from './loop';

export function strip(open: () => void): { el: HTMLElement; allow: (on: boolean) => void } {
  const mark = loop(44, 11);
  const text = h('span', { class: 'strip-text' });
  const rate = h('span', { class: 'muted' });
  const el = h('button', { class: 'strip', type: 'button', hidden: true, onClick: open }, mark.el, text, rate);
  let allowed = true;

  function draw(): void {
    const active = allJobs().filter((j) => j.status === 'running');
    el.hidden = !allowed || active.length === 0;
    if (el.hidden) return;
    // Toute l'activité vient d'une même playlist : c'est elle qu'on montre.
    const list = active[0]!.playlist;
    const batch = list && active.every((j) => j.playlist?.batch === list.batch) ? allJobs().filter((j) => j.playlist?.batch === list.batch) : null;
    const mean = batch ? batchTotal({ batch: list!.batch, jobs: batch }) : active.reduce((sum, j) => sum + total(j), 0) / active.length;
    const local = active.every(isLocal);
    if (local) mark.setConversion(mean);
    else mark.set(mean);
    text.textContent = batch ? `${list!.title}, ${t.queue.progress(batch.filter((j) => j.status === 'done').length, batch.length)}` : active.length > 1 ? t.queue.running(active.length, local) : active[0]!.title;
    const bytes = active.reduce((sum, j) => sum + (j.speed ?? 0), 0);
    rate.textContent = bytes ? speed(bytes) : active.some((j) => j.phase === 'converting') ? t.queue.converting : '';
  }
  watchDownloads(draw);
  draw();
  return { el, allow: (on) => { allowed = on; draw(); } };
}
