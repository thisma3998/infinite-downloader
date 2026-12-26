import {
  addDownload, pickFolder, playDownload, showDownload,
  type Chapter, type Converters, type Job, type Kind, type Media, type Track,
} from '../core/backend';
import {
  audioCodecs, kinds, plan, preferredTrack, qualities, qualityName, settle, toRequest, trackName, videoCodecs,
  type Choice, type Codecs, type Extras,
} from '../core/format';
import { t } from '../core/i18n';
import { PROVIDER_NAMES } from '../core/links';
import { apply, matches } from '../core/presets';
import { settings } from '../core/settings';
import { clock, size } from '../core/text';
import { pills, setToggle, thumbnail, toggle } from '../ui/controls';
import { h } from '../ui/dom';
import { choiceGroup, clipOption, presetGroup } from '../ui/options';

interface Navigation {
  back: () => void;
  launched: () => void;
  /** Ouvre la playlist d'où vient le lien, s'il y en a une. */
  openPlaylist: (() => void) | null;
}

/** Vidéo reconnue : choix du contenu, de la qualité, des codecs, des options et du dossier. */
export function foundView(media: Media, tools: Converters, owned: Job[], { back, launched, openPlaylist }: Navigation): HTMLElement {
  let choice = settle(media, {}, tools);
  const extras: Extras = { clip: null, subtitles: null, embed: true, split: null };
  let clipError = '';
  let chosenDir: string | null = null;
  const dir = () => chosenDir ?? (choice.kind === 'audio' ? settings().audioDir : settings().videoDir);

  const groups = h('div', { class: 'choices' });
  const recap = h('p', { class: 'recap muted', 'aria-live': 'polite' });
  const folder = h('span', { class: 'path' });
  const problem = h('p', { class: 'bad', 'aria-live': 'polite' });
  const launch = h('button', { class: 'cta', type: 'button', onClick: start });
  const embedRow = toggle(t.video.embed, '', extras.embed, (on) => { extras.embed = on; refresh(); });
  const subtitleRow = subtitleOption(media.subtitles, (track) => { extras.subtitles = track; refresh(); });
  const clipRow = clipOption(media.duration, (clip, error) => {
    extras.clip = clip;
    clipError = error;
    // Un extrait ou des chapitres, pas les deux.
    if (clip || error) setToggle(chapterRow, false);
    refresh();
  });
  const info = h('section', { class: 'found-info', 'aria-label': t.video.section });
  const chapterRow = chapterOption(media.chapters, (split) => {
    extras.split = split;
    info.classList.toggle('split', split !== null);
    if (split) setToggle(clipRow, false);
    refresh();
  });
  const presets = presetGroup({
    matches: (preset) => matches(media, preset, choice, { embed: extras.embed, subtitles: extras.subtitles !== null }, tools),
    pick: (preset) => {
      choice = apply(media, preset, tools);
      setToggle(embedRow, preset.embed);
      setToggle(subtitleRow, preset.subtitles && choice.kind !== 'audio');
      drawGroups();
      refresh();
    },
    current: (name) => ({ name, ...choice, embed: extras.embed, subtitles: extras.subtitles !== null }),
  });

  const pick = (patch: Partial<Choice>) => {
    const before = choice;
    choice = settle(media, { ...choice, ...patch }, tools);
    // Les groupes ne sont redessinés que si leur contenu change : le bouton cliqué garde le focus.
    const codecs = (quality: number) => JSON.stringify(videoCodecs(media, quality, tools));
    if (choice.kind !== before.kind || codecs(choice.quality) !== codecs(before.quality)) {
      const label = (document.activeElement as HTMLElement | null)?.textContent;
      drawGroups();
      [...groups.querySelectorAll('button')].find((b) => b.textContent === label)?.focus();
    }
    refresh();
  };

  function drawGroups(): void {
    const codecs = (title: string, { original, converted }: Codecs, current: string, choose: (codec: string) => void) => {
      const options = [...original, ...converted].map((c): [string, string] => [c, c]);
      const control = pills(title, options, current, choose);
      if (converted.length) control.children[original.length]!.before(h('span', { class: 'pills-label' }, t.format.withConversion));
      return choiceGroup(title, control);
    };
    groups.replaceChildren(
      choiceGroup(t.format.content, pills(t.format.content, kinds(media).map((k): [Kind, string] => [k, t.format.kinds[k]]), choice.kind, (kind) => pick({ kind }))),
      ...(choice.kind === 'audio' ? [] : [
        choiceGroup(t.format.quality, pills(t.format.quality, qualities(media).map((q): [number, string] => [q, qualityName(q)]), choice.quality, (quality) => pick({ quality }))),
        codecs(t.format.videoCodec, videoCodecs(media, choice.quality, tools), choice.videoCodec, (videoCodec) => pick({ videoCodec })),
      ]),
      ...(choice.kind !== 'video' && media.audios.length
        ? [codecs(t.format.audioCodec, audioCodecs(media, tools), choice.audioCodec, (audioCodec) => pick({ audioCodec }))] : []),
    );
    subtitleRow.hidden = choice.kind === 'audio' || !media.subtitles.length;
  }

  function refresh(): void {
    const current = plan(media, choice, tools, extras);
    recap.textContent = current.recap;
    const count = extras.split?.length ?? 1;
    launch.textContent = t.video.download(count, current.size ? size(current.size) : null);
    launch.disabled = clipError !== '' || count === 0;
    presets.refresh();
    folder.textContent = dir();
    folder.title = dir();
  }

  async function changeFolder(): Promise<void> {
    const picked = await pickFolder(t.common.saveIn, dir());
    if (picked) chosenDir = picked;
    refresh();
  }

  async function start(): Promise<void> {
    launch.disabled = true;
    try {
      await addDownload(toRequest(media, choice, tools, extras, dir()));
      launched();
    } catch (error) {
      launch.disabled = false;
      problem.textContent = String(error);
    }
  }

  drawGroups();
  refresh();
  const cover = thumbnail(media.thumbnail, 'thumb-xl');
  if (media.duration) cover.append(h('span', { class: 'duration' }, clock(media.duration)));
  info.append(
    h('div', { class: 'found-head' }, cover, h('div', { class: 'found-head-text' },
      h('h1', { class: 'found-title' }, media.title),
      h('p', { class: 'muted' }, media.author ? t.video.on(media.author, PROVIDER_NAMES[media.provider]) : PROVIDER_NAMES[media.provider]))),
  );
  const notice = ownedNotice(owned);
  if (notice) info.append(notice);
  if (openPlaylist) {
    info.append(h('div', { class: 'owned' }, h('p', {}, t.video.fromPlaylist),
      h('div', { class: 'owned-actions' }, h('button', { class: 'ghost ghost-ink', type: 'button', onClick: openPlaylist }, t.video.seePlaylist))));
  }
  info.append(h('div', { class: 'found-extras' }, embedRow, subtitleRow, clipRow, chapterRow));
  return h('div', { class: 'found' },
    h('div', { class: 'found-body' },
      info,
      h('section', { class: 'found-format', 'aria-label': t.format.section }, presets.el, groups, recap, problem),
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

/** Prévient sans bloquer : on peut vouloir la même vidéo dans un autre format. */
function ownedNotice(owned: Job[]): HTMLElement | null {
  const last = owned[0];
  if (!last) return null;
  const text = h('p', {}, t.video.owned(last.label, owned.length - 1));
  const attempt = (run: () => Promise<void>) => () => void run().catch((error) => { text.textContent = String(error); });
  const action = (label: string, run: () => Promise<void>) => h('button', { class: 'ghost ghost-ink', type: 'button', onClick: attempt(run) }, label);
  return h('div', { class: 'owned', role: 'status' }, text,
    h('div', { class: 'owned-actions' }, action(t.common.play, () => playDownload(last.id)), action(t.common.openFolder, () => showDownload(last.id))));
}

function subtitleOption(tracks: Track[], change: (track: Track | null) => void): HTMLElement {
  const first = preferredTrack(tracks);
  const select = h('select', { class: 'field', 'aria-label': t.video.subtitleLanguage, onChange: () => change(tracks[Number(select.value)] ?? null) },
    ...tracks.map((track, i) => h('option', { value: i, selected: track === first }, trackName(track, tracks))));
  const detail = h('div', { class: 'extra', hidden: true }, select);
  return h('div', {},
    toggle(t.video.subtitles, '', false, (on) => {
      detail.hidden = !on;
      change(on ? (tracks[Number(select.value)] ?? null) : null);
    }),
    detail,
  );
}

/** Un fichier par chapitre, au choix. Sans chapitres, l'option n'existe pas. */
function chapterOption(chapters: Chapter[], change: (split: number[] | null) => void): HTMLElement {
  const chosen = new Set(chapters.map((_, i) => i + 1));
  const count = h('span', { class: 'muted', 'aria-live': 'polite' });
  const all = h('button', { class: 'ghost ghost-ink', type: 'button' });
  const boxes = chapters.map((chapter, i) => {
    const box = h('input', { type: 'checkbox', checked: true });
    box.addEventListener('change', () => {
      if (box.checked) chosen.add(i + 1);
      else chosen.delete(i + 1);
      update();
    });
    return { box, row: h('label', { class: 'chapter' }, box, h('span', { class: 'chapter-number muted' }, String(i + 1)),
      h('span', { class: 'chapter-title', title: chapter.title }, chapter.title), h('span', { class: 'muted' }, clock(chapter.end - chapter.start))) };
  });
  all.addEventListener('click', () => {
    const on = chosen.size === 0;
    boxes.forEach(({ box }, i) => {
      box.checked = on;
      if (on) chosen.add(i + 1);
      else chosen.delete(i + 1);
    });
    update();
  });
  const detail = h('div', { class: 'chapters', hidden: true }, h('div', { class: 'chapters-head' }, count, all), ...boxes.map((b) => b.row));
  const update = () => {
    count.textContent = t.video.chosen(chosen.size, chapters.length);
    all.textContent = chosen.size ? t.common.uncheckAll : t.common.checkAll;
    change([...chosen].sort((a, b) => a - b));
  };
  return h('div', { hidden: chapters.length === 0 },
    toggle(t.video.oneFilePerChapter, t.video.hasChapters(chapters.length), false, (on) => {
      detail.hidden = !on;
      if (on) update();
      else change(null);
    }),
    detail,
  );
}
