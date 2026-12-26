import {
  alreadyDownloaded, cancelReading, converters, pickFiles, readClipboard, readFiles, readLink, readPlaylist,
  type Failure,
} from '../core/backend';
import { t } from '../core/i18n';
import { parseLink, type LinkResult } from '../core/links';
import { settings } from '../core/settings';
import { h } from '../ui/dom';
import { logo } from '../ui/logo';
import { filesView, type FilesView } from './files';
import { foundView } from './found';
import { playlistView } from './playlist';
import type { View } from './view';

interface Navigation {
  goQueue: () => void;
  goSettings: () => void;
}

type Known = Exclude<LinkResult, { kind: 'unknown' }>;

/** Écran « Nouveau » : coller un lien, puis choisir le format. */
export function newView({ goQueue, goSettings }: Navigation): View & { paste: (text: string) => void; openFiles: (paths: string[]) => void } {
  const status = h('div', { class: 'status', 'aria-live': 'polite' });
  const input = h('input', {
    class: 'field field-xl', type: 'text', placeholder: 'https://', spellcheck: 'false', autocomplete: 'off',
    'aria-label': t.home.field, onInput: () => check(),
  });
  const box = h('div', { class: 'home-box' },
    logo(190, { drop: true, runner: true }),
    h('h1', { class: 'title-xl' }, t.home.title),
    h('div', { class: 'paste-row' }, input,
      h('button', { class: 'cta cta-xl', type: 'button', onClick: () => readClipboard().then(paste, () => paste('')) }, t.home.paste)),
    status,
    h('div', { class: 'own' },
      h('div', { class: 'own-text' }, h('h2', { class: 'own-title' }, t.home.ownTitle),
        h('p', { class: 'muted' }, t.home.ownText)),
      h('button', { class: 'pill', type: 'button', onClick: () => void pickFiles().then(openFiles) }, t.common.chooseFiles)),
  );
  const start = h('div', { class: 'home' }, box);
  const el = h('main', { class: 'view' }, start);

  /** Lien en cours de lecture, ou dernier lien lu. Évite de le proposer à nouveau. */
  let current: string | null = null;
  /** Écran de conversion ouvert, s'il y en a un. */
  let local: FilesView | null = null;

  const say = (tone: 'info' | 'bad', text: string, ...actions: HTMLElement[]) => {
    status.dataset.tone = tone;
    status.replaceChildren(...(text ? [h('span', {}, text)] : []), ...actions);
  };
  const action = (text: string, run: () => void) => h('button', { class: 'ghost ghost-ink', type: 'button', onClick: run }, text);
  const busy = (on: boolean) => box.classList.toggle('busy', on);

  function check(): void {
    const link = parseLink(input.value);
    if (link.kind !== 'unknown') return void read(link);
    stop();
    if (!input.value.trim()) say('info', '');
    else say('bad', t.home.notALink);
  }

  function stop(): void {
    if (box.classList.contains('busy')) void cancelReading();
    busy(false);
    current = null;
  }

  async function read(link: Known): Promise<void> {
    const { url } = link;
    if (current === url && box.classList.contains('busy')) return;
    current = url;
    busy(true);
    say('info', link.kind === 'playlist' ? t.home.readingPlaylist : t.home.readingVideo);
    try {
      // La carte graphique est vérifiée pendant la lecture du lien : aucune attente en plus.
      const launched = () => { reset(); goQueue(); };
      if (link.kind === 'playlist') {
        const [list, tools] = await Promise.all([readPlaylist(url), converters()]);
        if (current === url) show(playlistView(list, tools, { back: reset, launched }));
        return;
      }
      const [media, tools, owned] = await Promise.all([readLink(url), converters(), alreadyDownloaded(url)]);
      const { playlist } = link;
      if (current === url) show(foundView(media, tools, owned, { back: reset, launched, openPlaylist: playlist ? () => paste(playlist) : null }));
    } catch (error) {
      const failure = error as Failure;
      if (current !== url || failure.code === 'cancelled') return;
      busy(false);
      say('bad', failure.message ?? String(error),
        failure.code === 'account' ? action(t.common.openSettings, goSettings) : action(t.common.retry, () => void read(link)));
    }
  }

  function show(screen: HTMLElement): void {
    busy(false);
    say('info', '');
    el.replaceChildren(screen);
  }

  async function openFiles(paths: string[]): Promise<void> {
    if (!paths.length) return;
    if (local) return local.add(await readFiles(paths));
    stop();
    const turn = (current = paths.join('|'));
    el.replaceChildren(start);
    input.value = '';
    busy(true);
    say('info', t.home.readingFiles);
    try {
      const [reading, tools] = await Promise.all([readFiles(paths), converters()]);
      if (current !== turn) return;
      busy(false);
      if (!reading.files.length) return say('bad', t.home.nothingReadable);
      say('info', '');
      local = filesView(reading, tools, { back: reset, launched: () => { reset(); goQueue(); } });
      el.replaceChildren(local.el);
    } catch (error) {
      if (current !== turn) return;
      busy(false);
      say('bad', String(error));
    }
  }

  function reset(): void {
    stop();
    local = null;
    input.value = '';
    say('info', '');
    el.replaceChildren(start);
    if (el.isConnected) input.focus();
  }

  function paste(text: string): void {
    local = null;
    if (!start.isConnected || !el.contains(start)) el.replaceChildren(start);
    input.value = text.trim();
    input.focus();
    if (input.value) check();
    else say('bad', t.home.noText);
  }

  // Lien copié ailleurs : proposé au retour dans l'app, une seule fois par lien.
  let offered: string | null = null;
  async function offer(): Promise<void> {
    if (!settings().watchClipboard || !el.isConnected || !el.contains(start) || input.value || box.classList.contains('busy')) return;
    const link = parseLink(await readClipboard().catch(() => ''));
    if (link.kind === 'unknown' || link.url === offered || input.value) return;
    offered = link.url;
    say('info', t.home.copied(link.url.replace(/^https:\/\/(www\.)?/, '')), action(t.home.useLink, () => paste(link.url)));
  }
  window.addEventListener('focus', () => void offer());

  return {
    el, paste, openFiles: (paths) => void openFiles(paths),
    onShow: () => {
      if (el.contains(start)) input.focus();
      void offer();
    },
  };
}
