import { checkPlaylists, downloadNews, followPlaylist, openPlaylist, type Followed } from '../core/backend';
import { followed, watchFollowed } from '../core/followed';
import { t } from '../core/i18n';
import { ago } from '../core/text';
import { ICONS, iconButton, thumbnail, toggle } from '../ui/controls';
import { h } from '../ui/dom';
import type { View } from './view';

/** Playlists suivies : leurs nouveautés, et le mode automatique. */
export function followedView({ goNew, goQueue }: { goNew: () => void; goQueue: () => void }): View {
  const list = h('div', { class: 'rows' });
  const problem = h('p', { class: 'bad', 'aria-live': 'polite' });
  const all = h('button', { class: 'pill', type: 'button', onClick: () => attempt(checkPlaylists) }, '');
  const help = h('p', { class: 'recap muted' },
    t.followed.help);
  const empty = h('div', { class: 'empty' }, h('p', {}, t.followed.empty),
    h('button', { class: 'cta', type: 'button', onClick: goNew }, t.common.pasteLink));
  const el = h('main', { class: 'view page' },
    h('div', { class: 'title-row' }, h('h1', { class: 'title' }, t.followed.title), all), problem, list, help, empty);

  function attempt(run: () => Promise<void>): void {
    problem.textContent = '';
    void run().catch((error) => { problem.textContent = String(error); });
  }

  const row = (p: Followed) => {
    const news = p.news > 0 && !p.checking;
    const status = p.checking ? t.followed.inProgress
      : p.error ? t.followed.failed(p.error)
        : p.news ? t.followed.news(p.news)
          : p.checkedAt ? t.followed.checkedAt(ago(new Date(p.checkedAt * 1000))) : t.followed.upToDate;
    const auto = toggle(t.followed.auto, '', p.auto, (on) => attempt(() => followPlaylist(p.id, true, on)));
    auto.classList.add('switch-small');
    auto.setAttribute('aria-label', t.followed.autoFor(p.title));
    return h('article', { class: 'download' },
      thumbnail(p.thumbnail),
      h('div', { class: 'row-main' }, h('h2', { class: 'row-title' }, p.title), h('p', { class: 'muted' }, `${p.label}, ${t.queue.fileCount(p.files)}`),
        h('p', { class: 'row-state', 'data-tone': p.error && !p.checking ? 'bad' : news ? 'active' : 'quiet' }, status)),
      auto,
      h('div', { class: 'row-actions followed-actions' },
        news && h('button', { class: 'pill', type: 'button', onClick: () => attempt(async () => { await downloadNews(p.id); goQueue(); }) },
          t.followed.download(p.news)),
        !news && !p.checking && h('button', { class: 'ghost', type: 'button', onClick: () => attempt(() => checkPlaylists(p.id)) }, t.followed.check),
        iconButton(t.common.openFolder, ICONS.folder, () => attempt(() => openPlaylist(p.id))),
        iconButton(t.followed.stop, ICONS.remove, () => attempt(() => followPlaylist(p.id, false, false)))));
  };

  function draw(): void {
    if (!el.isConnected) return;
    const items = followed();
    const checking = items.some((p) => p.checking);
    all.textContent = checking ? t.followed.checking : t.followed.checkAll;
    all.disabled = checking;
    all.hidden = help.hidden = items.length === 0;
    empty.hidden = items.length > 0;
    // Le bouton touché garde le focus après la mise à jour.
    const focus = [...list.querySelectorAll('button')].indexOf(document.activeElement as HTMLButtonElement);
    list.replaceChildren(...items.map(row));
    if (focus >= 0) list.querySelectorAll('button')[focus]?.focus();
  }
  watchFollowed(draw);
  return { el, onShow: draw };
}
