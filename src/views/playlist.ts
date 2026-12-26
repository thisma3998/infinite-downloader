import {
  downloadPlaylist, followPlaylist, pickFolder,
  type Converters, type Kind, type Playlist, type PlaylistEntry, type Rule,
} from '../core/backend';
import { qualityName } from '../core/format';
import { t } from '../core/i18n';
import { PROVIDER_NAMES } from '../core/links';
import {
  arrange, defaultRule, estimate, example, firstChoice, folderName, fromPreset, headline, isPreset, note, qualityChoices, recap, toPreset,
  type Sort,
} from '../core/playlist';
import { settings } from '../core/settings';
import { clock, size } from '../core/text';
import { pills, setToggle, thumbnail, toggle } from '../ui/controls';
import { h, icon } from '../ui/dom';
import { choiceGroup, presetGroup } from '../ui/options';
import { virtualList, type VirtualRow } from '../ui/virtual';

const KINDS: Kind[] = ['both', 'audio', 'video'];
const SORTS: Sort[] = ['order', 'title', 'author', 'length'];
/** Hauteur d'une ligne, en pixels. La même que dans app.css. */
const ROW = 52;

interface Navigation {
  back: () => void;
  launched: () => void;
}

/** Playlist reconnue : quelles vidéos, dans quel format, et faut-il la suivre. */
export function playlistView(list: Playlist, tools: Converters, { back, launched }: Navigation): HTMLElement {
  const { known } = list;
  let rule: Rule = known?.rule ?? defaultRule(tools);
  let followed = known?.followed ?? false;
  let auto = known?.auto ?? false;
  let base: string | null = null;
  let sort: Sort = 'order';
  let search = '';
  const chosen = firstChoice(list);
  let shown: PlaylistEntry[] = [];

  // Vidéos
  const count = h('span', { class: 'muted', 'aria-live': 'polite' });
  const all = h('button', { class: 'ghost ghost-ink', type: 'button', onClick: toggleAll });
  const news = h('button', { class: 'ghost ghost-ink', type: 'button', hidden: !known, onClick: () => {
    chosen.clear();
    firstChoice(list).forEach((url) => chosen.add(url));
    refresh();
  } }, t.playlist.onlyNew);
  const none = h('p', { class: 'muted virtual-none' }, t.playlist.nothingFound);
  const videos = virtualList<PlaylistEntry>(t.playlist.videos, ROW, row, 'playlist-list');

  function row(entry: PlaylistEntry): VirtualRow {
    const label = note(entry, known !== null);
    const button = h('button', { class: 'item', type: 'button', role: 'checkbox', 'aria-disabled': entry.available ? null : 'true', onClick: () => {
      if (!entry.available) return;
      if (!chosen.delete(entry.url)) chosen.add(entry.url);
      refresh();
    } },
    h('span', { class: 'box' }, icon('M2 6.5l2.8 2.8L10 3.2')),
    h('span', { class: 'item-number muted' }, entry.number ? String(entry.number) : ''),
    thumbnail(entryThumbnail(entry), 'thumb-item'),
    h('span', { class: 'item-text' }, h('span', { class: 'one', title: entry.title }, entry.title), entry.author ? h('span', { class: 'one muted item-author' }, entry.author) : null),
    label ? h('span', { class: `item-note ${label === t.playlist.isNew ? 'ink' : 'muted'}` }, label) : null,
    entry.duration ? h('span', { class: 'item-length muted' }, clock(entry.duration)) : null);
    const update = () => {
      const on = chosen.has(entry.url);
      button.setAttribute('aria-checked', String(on));
      button.classList.toggle('off', !entry.available || (!on && entry.state === 'here'));
    };
    update();
    return { el: button, update };
  }

  /** Porte sur ce qui est affiché : une recherche permet de cocher un artiste d'un coup. */
  function toggleAll(): void {
    const on = !shown.some((e) => chosen.has(e.url));
    for (const entry of shown) {
      if (!on) chosen.delete(entry.url);
      // Ce qui est déjà sur le PC se coche à la main, pour ne pas tout reprendre par erreur.
      else if (entry.available && entry.state !== 'here' && entry.state !== 'queued') chosen.add(entry.url);
    }
    refresh();
  }

  function arrangeList(): void {
    shown = arrange(list, sort, search);
    none.hidden = shown.length > 0;
    videos.set(shown);
    refresh();
  }

  // Format
  const groups = h('div', { class: 'choices' });
  const summary = h('p', { class: 'recap muted', 'aria-live': 'polite' });
  const problem = h('p', { class: 'bad', 'aria-live': 'polite' });
  const sample = h('span', { class: 'muted one' });
  const numberRow = toggle(t.playlist.number, '', rule.number, (number) => change({ number }));
  numberRow.querySelector('.row-text')!.append(sample);
  const embedRow = toggle(t.playlist.embed, '', rule.embed, (embed) => change({ embed }));
  const autoRow = toggle(t.playlist.auto, t.playlist.autoHelp, auto, (on) => {
    auto = on;
    remember();
  });
  const followRow = toggle(t.playlist.follow, t.playlist.followHelp, followed, (on) => {
    followed = on;
    autoRow.hidden = !on;
    if (!on) setToggle(autoRow, false);
    remember();
  });
  autoRow.hidden = !followed;
  const presets = presetGroup({
    matches: (preset) => isPreset(preset, rule, tools),
    pick: (preset) => {
      rule = { ...fromPreset(preset, tools), number: rule.number };
      setToggle(embedRow, preset.embed);
      drawGroups();
      refresh();
    },
    current: (name) => toPreset(rule, name),
  });

  /** Une playlist déjà connue retient le suivi tout de suite, sans attendre un téléchargement. */
  function remember(): void {
    if (known) void followPlaylist(known.id, followed, auto).catch((error) => { problem.textContent = String(error); });
  }

  function change(patch: Partial<Rule>): void {
    const kind = rule.kind;
    rule = { ...rule, ...patch };
    if (rule.kind !== kind) {
      // Le MP3 choisi pour la musique n'a pas de raison de suivre dans une vidéo.
      if (kind === 'audio') rule.audioCodec = null;
      drawGroups();
      groups.querySelector<HTMLElement>('[aria-pressed="true"]')?.focus();
    }
    refresh();
  }

  function drawGroups(): void {
    const codecs = (title: string, list: { codec: string }[], current: string | null, pick: (codec: string | null) => void) =>
      choiceGroup(title, pills<string | null>(title, [[null, t.format.original], ...list.map((c): [string, string] => [c.codec, c.codec])], current, pick));
    groups.replaceChildren(
      choiceGroup(t.format.content, pills(t.format.content, KINDS.map((k): [Kind, string] => [k, t.format.kinds[k]]), rule.kind, (kind) => change({ kind }))),
      ...(rule.kind === 'audio' ? [] : [
        choiceGroup(t.format.maxQuality, pills(t.format.maxQuality, qualityChoices(rule).map((q): [number | null, string] => [q, q ? qualityName(q) : t.format.best]),
          rule.maxQuality, (maxQuality) => change({ maxQuality }))),
        codecs(t.format.videoCodec, tools.video, rule.videoCodec, (videoCodec) => change({ videoCodec })),
      ]),
      ...(rule.kind === 'video' ? [] : [codecs(t.format.audioCodec, tools.audio, rule.audioCodec, (audioCodec) => change({ audioCodec }))]),
    );
  }

  // Dossier et lancement
  const folder = h('span', { class: 'path' });
  const launch = h('button', { class: 'cta', type: 'button', onClick: start });
  const home = () => base ?? (rule.kind === 'audio' ? settings().audioDir : settings().videoDir);
  const destination = () => (known && !base ? known.folder : `${home()}\\${folderName(list.title)}`);

  function refresh(): void {
    const picked = list.entries.filter((e) => chosen.has(e.url));
    const bytes = estimate(picked, rule, tools);
    count.textContent = t.playlist.checked(picked.length, list.entries.length);
    all.textContent = shown.some((e) => chosen.has(e.url)) ? t.common.uncheckAll : t.common.checkAll;
    videos.refresh();
    sample.textContent = rule.number && picked[0] ? example(picked[0], list, rule) : '';
    summary.textContent = recap(picked.length, rule, list.provider);
    launch.hidden = picked.length === 0;
    launch.textContent = t.playlist.download(picked.length, bytes ? size(bytes) : null);
    folder.textContent = folder.title = destination();
    presets.refresh();
  }

  async function changeFolder(): Promise<void> {
    const picked = await pickFolder(t.playlist.folderIn, home());
    if (picked) base = picked;
    refresh();
  }

  async function start(): Promise<void> {
    launch.disabled = true;
    problem.textContent = '';
    try {
      await downloadPlaylist({
        url: list.url, title: list.title, author: list.author, thumbnail: cover, rule, followed, auto,
        base: home(), folder: known && !base ? known.folder : null, entries: list.entries, chosen: [...chosen],
      });
      launched();
    } catch (error) {
      launch.disabled = false;
      problem.textContent = String(error);
    }
  }

  const cover = list.thumbnail ?? list.entries.map(entryThumbnail).find(Boolean) ?? null;
  drawGroups();
  arrangeList();
  const select = h('select', { class: 'field', 'aria-label': t.playlist.sort, onChange: () => { sort = select.value as Sort; arrangeList(); } },
    ...SORTS.map((value) => h('option', { value }, t.playlist.sorts[value])));
  return h('div', { class: 'found' },
    h('div', { class: 'found-body playlist-body' },
      h('section', { class: 'playlist-videos', 'aria-label': t.playlist.section },
        h('div', { class: 'playlist-head' }, mosaic(list, cover), h('div', { class: 'found-head-text' },
          h('h1', { class: 'found-title' }, list.title), h('p', { class: 'muted' }, headline(list, PROVIDER_NAMES[list.provider])))),
        h('div', { class: 'playlist-tools' },
          h('input', { class: 'field', type: 'search', placeholder: t.common.search, 'aria-label': t.playlist.find,
            onInput: (e: Event) => { search = (e.target as HTMLInputElement).value; arrangeList(); } }), select),
        h('div', { class: 'playlist-count' }, count, h('span', {}, news, all)),
        videos.el, none),
      h('section', { class: 'found-format playlist-format', 'aria-label': t.format.section },
        presets.el, groups, h('div', {}, numberRow, embedRow, followRow, autoRow), summary, problem),
    ),
    h('div', { class: 'found-bar' },
      h('div', { class: 'found-bar-in' },
        h('div', { class: 'found-folder' }, h('span', { class: 'muted' }, t.common.saveIn), folder),
        h('button', { class: 'ghost', type: 'button', onClick: changeFolder }, t.common.changeFolder),
        h('button', { class: 'ghost push', type: 'button', onClick: back }, t.common.changeLink),
        launch,
      ),
    ),
  );
}

/** YouTube donne une petite version de chaque miniature, sans la demander à personne. */
export function entryThumbnail(entry: { url: string; thumbnail: string | null }): string | null {
  const id = /^https:\/\/www\.youtube\.com\/watch\?v=([\w-]+)$/.exec(entry.url)?.[1];
  return id ? `https://i.ytimg.com/vi/${id}/mqdefault.jpg` : entry.thumbnail;
}

/** Quatre premières vidéos, ou l'image de la playlist si elle est trop courte. */
function mosaic(list: Playlist, cover: string | null): HTMLElement {
  const images = list.entries.filter((e) => e.available).map(entryThumbnail).filter((t): t is string => t !== null).slice(0, 4);
  if (images.length < 4) return thumbnail(cover);
  return h('div', { class: 'thumb mosaic' }, ...images.map((url) => thumbnail(url)));
}
