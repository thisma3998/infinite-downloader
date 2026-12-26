import '@fontsource-variable/red-hat-display';
import '@fontsource-variable/red-hat-text';
import './styles/app.css';
import { appWindow } from './core/backend';
import { entries, initDownloads, isBatch, isPending, watchDownloads } from './core/downloads';
import { followed, initFollowed, newsCount, watchFollowed } from './core/followed';
import { t } from './core/i18n';
import { initSettings } from './core/settings';
import { onFilesDropped } from './core/backend';
import { h, icon } from './ui/dom';
import { watchDrops } from './ui/drop';
import { logo } from './ui/logo';
import { strip } from './ui/strip';
import { updateBar } from './ui/update';
import { followedView } from './views/followed';
import { newView } from './views/new';
import { queueView } from './views/queue';
import { settingsView } from './views/settings';
import type { View } from './views/view';

type Name = 'new' | 'queue' | 'followed' | 'settings';
const TABS: Name[] = ['new', 'queue', 'followed', 'settings'];
/** Écran à rouvrir après un changement de langue, qui recharge l'interface (voir views/settings.ts). */
const REOPEN = 'reopen';

function start(): void {
  const goNew = () => go('new');
  const goQueue = () => go('queue');
  const goSettings = () => go('settings');
  const home = newView({ goQueue, goSettings });
  const views: Record<Name, View> = {
    new: home, queue: queueView({ goNew, goSettings }), followed: followedView({ goNew, goQueue }), settings: settingsView(),
  };
  const slot = h('div', { class: 'slot' });
  const labels: Record<Name, string> = { new: t.nav.home, queue: t.nav.queue, followed: t.nav.followed, settings: t.nav.settings };
  const tabs = TABS.map((name) => h('button', { class: 'tab', type: 'button', onClick: () => go(name) }, labels[name]));
  const bottom = strip(goQueue);
  let current: Name | null = null;

  function go(name: Name): void {
    if (current === name) return;
    current = name;
    tabs.forEach((tab, i) => (TABS[i] === name ? tab.setAttribute('aria-current', 'page') : tab.removeAttribute('aria-current')));
    slot.replaceChildren(views[name].el);
    slot.scrollTop = 0;
    bottom.allow(name !== 'queue');
    views[name].onShow?.();
    refreshFollowed();
  }

  // L'onglet « Playlists » n'existe que si au moins une est suivie. Il reste tant qu'on le regarde.
  const newsBadge = h('span', { class: 'tab-count' });
  tabs[2]!.append(newsBadge);
  function refreshFollowed(): void {
    tabs[2]!.hidden = followed().length === 0 && current !== 'followed';
    newsBadge.textContent = newsCount() ? ` ${newsCount()}` : '';
  }
  watchFollowed(refreshFollowed);

  document.getElementById('app')!.replaceChildren(titleBar(tabs), updateBar(), slot, bottom.el, watchDrops((link) => {
    go('new');
    home.paste(link);
  }));
  void onFilesDropped((paths) => {
    go('new');
    home.openFiles(paths);
  });
  go((sessionStorage.getItem(REOPEN) as Name | null) ?? 'new');
  sessionStorage.removeItem(REOPEN);

  // Nombre de téléchargements non terminés, à côté de l'onglet.
  const count = h('span', { class: 'tab-count' });
  tabs[1]!.append(count);
  const refreshCount = () => {
    // Une playlist compte pour un.
    const pending = entries().filter((entry) => (isBatch(entry) ? entry.jobs.some(isPending) : isPending(entry))).length;
    count.textContent = pending ? ` ${pending}` : '';
  };
  watchDownloads(refreshCount);
  refreshCount();

  // Ctrl+V fonctionne partout, sauf dans un champ où l'on est en train d'écrire.
  document.addEventListener('paste', (event) => {
    if (event.target instanceof HTMLInputElement) return;
    event.preventDefault();
    go('new');
    home.paste(event.clipboardData?.getData('text') ?? '');
  });
  document.addEventListener('keydown', (event) => {
    const visible = TABS.filter((_, i) => !tabs[i]!.hidden);
    const tab = event.ctrlKey && !event.altKey && !event.shiftKey ? visible[Number(event.key) - 1] : undefined;
    if (!tab) return;
    event.preventDefault();
    go(tab);
  });
}

function titleBar(tabs: HTMLElement[]): HTMLElement {
  const control = (label: string, path: string, run: () => Promise<void>, extra = '') =>
    h('button', { class: `win ${extra}`, type: 'button', 'aria-label': label, tabindex: '-1', onClick: run }, icon(path));
  const drag = { 'data-tauri-drag-region': true };
  return h('header', { class: 'bar', ...drag },
    h('div', { class: 'brand', ...drag }, logo(44), h('span', { ...drag }, 'Infinite Downloader')),
    h('nav', { class: 'tabs', 'aria-label': t.nav.label }, ...tabs),
    h('div', { class: 'wins', ...drag },
      control(t.nav.minimize, 'M1 6h10', appWindow.minimize),
      control(t.nav.maximize, 'M3 1.5h6A1.5 1.5 0 0 1 10.5 3v6A1.5 1.5 0 0 1 9 10.5H3A1.5 1.5 0 0 1 1.5 9V3A1.5 1.5 0 0 1 3 1.5z', appWindow.toggleMaximize),
      control(t.nav.close, 'M1.5 1.5l9 9M10.5 1.5l-9 9', appWindow.close, 'win-close'),
    ),
  );
}

// La fenêtre naît cachée et s'affiche une fois le thème appliqué : aucun éclair blanc.
initSettings()
  .then(() => Promise.all([initDownloads(), initFollowed()]))
  .then(start)
  .catch((error) => {
    document.getElementById('app')!.replaceChildren(h('p', { class: 'fatal' }, t?.nav.fatal(String(error)) ?? String(error)));
  })
  .finally(() => void appWindow.show());
