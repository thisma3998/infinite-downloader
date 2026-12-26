import {
  openPlaylist, pauseDownloads, playDownload, removeDownloads, resumeDownloads, retryYoutube, showDownload,
  type Job, type Target,
} from '../core/backend';
import {
  allJobs, batchTotal, converts, entries, isBatch, isLocal, isPending, total, watchDownloads, youtubeResumes,
  type Batch, type Entry,
} from '../core/downloads';
import { batchState, highlights, isYoutube, partState } from '../core/batch';
import { t } from '../core/i18n';
import { ruleLabel } from '../core/playlist';
import { hour, remaining, size, speed } from '../core/text';
import { ICONS, iconButton, pills, thumbnail } from '../ui/controls';
import { h } from '../ui/dom';
import { loop } from '../ui/loop';
import { virtualList } from '../ui/virtual';
import type { View } from './view';

type Filter = 'all' | 'pending' | 'done';
/** Hauteur d'une vidéo dans le détail d'une playlist. La même que dans app.css. */
const PART = 40;

const keyOf = (entry: Entry) => (isBatch(entry) ? `p${entry.batch}` : `v${entry.id}`);
const isDone = (entry: Entry) => (isBatch(entry) ? entry.jobs.every((j) => j.status === 'done') : entry.status === 'done');
const textOf = (entry: Entry) => (isBatch(entry) ? [entry.jobs[0]!.playlist!.title, ...entry.jobs.map((j) => j.title)].join(' ') : `${entry.title} ${entry.author ?? ''}`);

export function queueView({ goNew, goSettings }: { goNew: () => void; goSettings: () => void }): View {
  const rows = new Map<string, Row<Entry>>();
  let filter: Filter = 'all';
  let search = '';

  const list = h('div', { class: 'rows' });
  const emptyText = h('p', {});
  const empty = h('div', { class: 'empty' }, emptyText, h('button', { class: 'cta', type: 'button', onClick: goNew }, t.common.pasteLink));
  const all = h('button', { class: 'ghost push', type: 'button', onClick: () => void (allPaused() ? resumeDownloads() : pauseDownloads()) });
  const tools = h('div', { class: 'tools' },
    pills<Filter>(t.queue.show, [['all', t.queue.all], ['pending', t.queue.pending], ['done', t.queue.done]], 'all', (value) => { filter = value; draw(); }),
    all,
    h('input', {
      class: 'field search', type: 'search', placeholder: t.common.search, 'aria-label': t.queue.find,
      onInput: (e: Event) => { search = (e.target as HTMLInputElement).value.toLowerCase(); draw(); },
    }),
  );
  const pauseText = h('p', { class: 'recap muted' });
  const banner = h('div', { class: 'banner', role: 'status', hidden: true },
    h('div', { class: 'banner-text' }, h('h2', { class: 'own-title' }, t.queue.youtubePause), pauseText),
    h('button', { class: 'ghost ghost-ink', type: 'button', onClick: () => void retryYoutube() }, t.queue.retryNow));
  const el = h('main', { class: 'view page' }, h('h1', { class: 'title' }, t.queue.title), banner, tools, list, empty);

  const allPaused = () => !allJobs().some((j) => j.status === 'running' || j.status === 'waiting');
  const visible = (entry: Entry) => (filter === 'all' || (filter === 'done') === isDone(entry)) && (!search || textOf(entry).toLowerCase().includes(search));

  /** Remet la liste en ordre en réutilisant les lignes déjà dessinées. */
  function draw(): void {
    const current = entries();
    const keys = new Set(current.map(keyOf));
    for (const key of rows.keys()) if (!keys.has(key)) rows.delete(key);
    const shown = current.filter(visible).map((entry) => {
      const key = keyOf(entry);
      let row = rows.get(key);
      if (!row) rows.set(key, (row = isBatch(entry) ? (createBatch(entry) as Row<Entry>) : (createRow(entry, goSettings) as Row<Entry>)));
      row.update(entry);
      return row.el;
    });
    if (shown.length !== list.children.length || shown.some((row, i) => row !== list.children[i])) list.replaceChildren(...shown);
    empty.hidden = shown.length > 0;
    tools.hidden = current.length === 0;
    emptyText.textContent = current.length ? t.queue.noMatch : t.queue.empty;
    all.hidden = !allJobs().some(isPending);
    all.textContent = allPaused() ? t.queue.resumeAll : t.queue.pauseAll;
    drawBanner();
  }

  function drawBanner(): void {
    const at = youtubeResumes();
    banner.hidden = !at || !allJobs().some((j) => isYoutube(j) && (j.status === 'waiting' || j.status === 'running'));
    if (!at || banner.hidden) return;
    pauseText.textContent = at.getTime() > Date.now()
      ? t.queue.pausedUntil(hour(at))
      : t.queue.probing;
  }

  const statuses = new Map<number, Job['status']>();
  let frame = 0;
  const later = () => { frame ||= requestAnimationFrame(() => { frame = 0; if (el.isConnected) draw(); }); };
  watchDownloads(({ job }) => {
    if (!el.isConnected) return;
    // Simple progression d'une vidéo seule : seule sa ligne bouge.
    const row = job && !job.playlist ? rows.get(`v${job.id}`) : undefined;
    if (job && row && statuses.get(job.id) === job.status) return row.update(job);
    if (job) statuses.set(job.id, job.status);
    later();
  });

  return { el, onShow: draw };
}

interface Row<T> {
  el: HTMLElement;
  update: (entry: T) => void;
}

/** Une playlist : une seule ligne, et ses vidéos au besoin. */
function createBatch({ batch, jobs }: Batch): Row<Batch> {
  const target: Target = { batch };
  const member = jobs[0]!.playlist!;
  const rule = jobs[0]!.rule;
  const state = h('p', { class: 'row-state', 'aria-live': 'off' });
  const progress = loop(104);
  const percent = h('span', { class: 'percent' });
  const meter = h('div', { class: 'meter', role: 'progressbar', 'aria-valuemin': '0', 'aria-valuemax': '100', 'aria-label': member.title }, progress.el, percent);
  const buttons = h('div', { class: 'row-actions batch-actions' });
  const label = h('p', { class: 'muted' });
  const attempt = (run: () => Promise<void>) => () => void run().catch((error) => {
    state.textContent = String(error);
    state.dataset.tone = 'bad';
  });

  // Détail : quelques vidéos autour de celle en cours, ou toutes.
  let open = false;
  let whole = false;
  let current = jobs;
  const some = h('div', {});
  const every = virtualList<number>(t.playlist.videos, PART, (id) => {
    const el = h('div', { class: 'part' });
    const update = () => fillPart(el, current.find((j) => j.id === id));
    update();
    return { el, update };
  }, 'parts-all');
  const more = h('button', { class: 'ghost ghost-ink', type: 'button', onClick: () => { whole = !whole; drawParts(true); } });
  const detail = h('div', { class: 'parts', hidden: true }, some, every.el, h('div', { class: 'parts-more' }, more));
  const chevron = iconButton(t.queue.showDetail, ICONS.open, () => {
    open = !open;
    detail.hidden = !open;
    chevron.setAttribute('aria-expanded', String(open));
    chevron.title = open ? t.queue.hideDetail : t.queue.showDetail;
    chevron.setAttribute('aria-label', chevron.title);
    drawParts(true);
  });
  chevron.classList.add('chevron');
  chevron.setAttribute('aria-expanded', 'false');

  let ids = '';
  function drawParts(reset = false): void {
    if (!open) return;
    const few = highlights(current);
    if (few.length === current.length) whole = false;
    some.hidden = whole;
    every.el.hidden = !whole;
    more.hidden = few.length === current.length;
    more.textContent = whole ? t.queue.seeLess : t.queue.seeAll(current.length);
    if (!whole) {
      some.replaceChildren(...few.map((job) => {
        const el = h('div', { class: 'part' });
        fillPart(el, job);
        return el;
      }));
      return;
    }
    const now = current.map((j) => j.id);
    const key = now.join();
    if (reset || key !== ids) every.set(now, key === ids);
    ids = key;
    every.refresh();
  }

  let shape = '';
  return {
    el: h('article', { class: 'batch' },
      h('div', { class: 'download' },
        thumbnail(smallThumbnail(jobs[0]!)),
        h('div', { class: 'row-main' }, h('h2', { class: 'row-title' }, member.title), label, state),
        meter, buttons),
      detail),
    update: (entry) => {
      current = entry.jobs;
      const view = batchState(current, youtubeResumes());
      const next = `${view.action}${view.files > 0}`;
      if (next !== shape) {
        shape = next;
        meter.hidden = view.action === 'none' || view.action === 'retry';
        const button = {
          pause: () => iconButton(t.queue.pause, ICONS.pause, attempt(() => pauseDownloads(target))),
          resume: () => iconButton(t.queue.resume, ICONS.resume, attempt(() => resumeDownloads(target))),
          retry: () => h('button', { class: 'ghost', type: 'button', onClick: attempt(() => resumeDownloads(target)) }, t.common.retry),
          none: () => null,
        }[view.action]();
        buttons.replaceChildren(...[chevron, button,
          view.files > 0 ? iconButton(t.common.openFolder, ICONS.folder, attempt(() => openPlaylist(member.id))) : null,
          iconButton(t.queue.remove, ICONS.remove, attempt(() => removeDownloads(target)))].filter((b) => b !== null));
      }
      label.textContent = [t.queue.playlist, rule && ruleLabel(rule), t.queue.files(current.length, Boolean(rule?.number))].filter(Boolean).join(', ');
      const value = Math.floor(batchTotal(entry));
      progress.set(batchTotal(entry));
      percent.textContent = t.queue.share(value);
      meter.setAttribute('aria-valuenow', String(value));
      state.textContent = view.text;
      state.dataset.tone = view.tone;
      drawParts();
    },
  };
}

function fillPart(el: HTMLElement, job: Job | undefined): void {
  if (!job) return;
  const { text, tone } = partState(job, youtubeResumes());
  const key = `${job.title}|${text}`;
  if (el.dataset.key === key) return;
  el.dataset.key = key;
  el.replaceChildren(h('span', { class: 'part-number muted' }, String(job.playlist!.number)), h('span', { class: 'one part-title', title: job.title }, job.title),
    h('span', { class: 'one row-state part-state', 'data-tone': tone, title: text }, text));
}

function createRow(job: Job, goSettings: () => void): Row<Job> {
  const { id } = job;
  const target: Target = { id };
  const state = h('p', { class: 'row-state', 'aria-live': 'off' });
  const progress = loop(104);
  const percent = h('span', { class: 'percent' });
  const meter = h('div', { class: 'meter', role: 'progressbar', 'aria-valuemin': '0', 'aria-valuemax': '100', 'aria-label': job.title }, progress.el, percent);
  const buttons = h('div', { class: 'row-actions' });
  let status: Job['status'] | null = null;
  const attempt = (run: () => Promise<void>) => () => void run().catch((error) => {
    state.textContent = String(error);
    state.dataset.tone = 'bad';
  });
  const text = (label: string, run: () => void) => h('button', { class: 'ghost', type: 'button', onClick: run }, label);
  const remove = iconButton(t.queue.remove, ICONS.remove, attempt(() => removeDownloads(target)));

  const actions = (current: Job): HTMLElement[] => {
    switch (current.status) {
      case 'running':
      case 'waiting': return [iconButton(t.queue.pause, ICONS.pause, attempt(() => pauseDownloads(target)))];
      case 'paused': return [iconButton(t.queue.resume, ICONS.resume, attempt(() => resumeDownloads(target)))];
      case 'done': return [...(current.split.length ? [] : [text(t.common.play, attempt(() => playDownload(id)))]), iconButton(t.common.openFolder, ICONS.folder, attempt(() => showDownload(id)))];
      case 'error': return [...(current.needsAccount ? [text(t.common.openSettings, goSettings)] : []), text(t.common.retry, attempt(() => resumeDownloads(target)))];
    }
  };

  const el = h('article', { class: 'download' },
    thumbnail(smallThumbnail(job)),
    h('div', { class: 'row-main' }, h('h2', { class: 'row-title' }, job.title), h('p', { class: 'muted' }, job.label), state),
    meter, buttons,
  );
  return {
    el,
    update: (current) => {
      if (current.status !== status) {
        status = current.status;
        meter.hidden = status === 'done' || status === 'error';
        buttons.replaceChildren(...actions(current), remove);
      }
      const value = Math.floor(total(current));
      if (isLocal(current)) progress.setConversion(current.converted);
      else progress.set(current.percent, converts(current) ? current.converted : null);
      percent.textContent = t.queue.share(value);
      meter.setAttribute('aria-valuenow', String(value));
      state.textContent = describe(current);
      state.dataset.tone = current.status === 'error' ? 'bad' : current.status === 'running' ? (current.phase === 'converting' || isLocal(current) ? 'second' : 'active') : 'quiet';
    },
  };
}

function describe(job: Job): string {
  switch (job.status) {
    case 'waiting': {
      const at = isYoutube(job) ? youtubeResumes() : null;
      if (at && at.getTime() > Date.now()) return t.queue.until(hour(at));
      return isLocal(job) ? t.queue.waitingConversion : t.queue.waitingPlace;
    }
    case 'paused': return t.queue.paused;
    case 'done': return [t.queue.finished, job.split.length > 1 && t.queue.fileCount(job.split.length), job.size && size(job.size), lighter(job), job.note].filter(Boolean).join(', ');
    case 'error': return job.error ?? t.queue.unknownError;
    case 'running':
      return running(job);
  }
}

/** Gain de place par rapport au fichier d'origine, quand il se voit. */
function lighter(job: Job): string | null {
  if (!isLocal(job) || job.kind === 'audio' || job.clip || !job.size || !job.videoSize) return null;
  const change = Math.round((1 - job.size / job.videoSize) * 100);
  return change >= 5 ? t.queue.lighter(change) : change <= -5 ? t.queue.heavier(-change) : null;
}

function running(job: Job): string {
  const left = job.left ? t.queue.left(remaining(job.left)) : '';
  switch (job.phase) {
    case 'preparing': return t.queue.preparing;
    case 'downloading': return job.speed ? t.queue.downloadingAt(speed(job.speed), left) : job.clip ? t.queue.downloadingClip : t.queue.downloading;
    case 'queued': return isLocal(job) ? t.queue.waitingConversion : t.queue.downloadedWaiting;
    case 'converting': return `${t.queue.converting}${left}`;
    case 'finishing': return job.split.length ? `${t.queue.splitting}${left}` : isLocal(job) ? `${t.queue.copying}${left}` : t.queue.assembling;
  }
}

/** Version légère de la miniature YouTube : inutile de décoder une image 4K pour 128 pixels. */
function smallThumbnail(job: Job): string | null {
  const id = /^https:\/\/www\.youtube\.com\/watch\?v=([\w-]+)$/.exec(job.url)?.[1];
  return id ? `https://i.ytimg.com/vi/${id}/mqdefault.jpg` : job.thumbnail;
}
