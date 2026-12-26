import { addDownload, pickFiles, pickFolder, readFiles, type Converters, type FileReading, type Kind, type LocalFile } from '../core/backend';
import { t } from '../core/i18n';
import { applyPreset, describeFile, planBatch, presetMatches, QUALITIES, START, toLocalRequest, toPreset, type LocalChoice } from '../core/local';
import { clock, size } from '../core/text';
import { iconButton, pills, thumbnail, toggle } from '../ui/controls';
import { h } from '../ui/dom';
import { choiceGroup, clipOption, presetGroup } from '../ui/options';

const REMOVE = 'M4 4l10 10M14 4L4 14';

export interface FilesView {
  el: HTMLElement;
  add: (reading: FileReading) => void;
}

/** Fichiers du PC à convertir : un seul choix de format pour tous. */
export function filesView(first: FileReading, tools: Converters, { back, launched }: { back: () => void; launched: () => void }): FilesView {
  const same = t.format.sameAsOriginal;
  const kindNames: [Kind, string][] = [['both', t.format.kinds.both], ['audio', t.format.kinds.audio], ['video', t.format.kinds.video]];
  let files: LocalFile[] = [];
  let choice: LocalChoice = { ...START };
  let clipError = '';
  let clipFor: string | null = null;
  let dir: string | null = null;

  const title = h('h1', { class: 'files-title' });
  const list = h('div', {});
  const ignored = h('p', { class: 'bad', 'aria-live': 'polite' });
  const extras = h('div', { class: 'files-extras' });
  const groups = h('div', { class: 'choices' });
  const recap = h('p', { class: 'recap muted', 'aria-live': 'polite' });
  const problem = h('p', { class: 'bad', 'aria-live': 'polite' });
  const folder = h('span', { class: 'path' });
  const launch = h('button', { class: 'cta', type: 'button', onClick: start });
  const presets = presetGroup({
    matches: (preset) => presetMatches(preset, choice),
    pick: (preset) => {
      choice = applyPreset(preset, choice);
      drawGroups();
      refresh();
    },
    current: (name) => toPreset(name, choice),
  });
  const light = toggle(t.files.lighter, t.files.lighterHelp, false, (on) => pick({ light: on }));

  const hasImage = () => files.some((f) => f.video);
  function pick(patch: Partial<LocalChoice>): void {
    const before = choice.kind;
    choice = { ...choice, ...patch };
    if (choice.kind !== before) {
      const label = document.activeElement?.textContent;
      drawGroups();
      [...groups.querySelectorAll('button')].find((b) => b.textContent === label)?.focus();
    }
    refresh();
  }

  function drawGroups(): void {
    const codecs = (names: string[]): [string | null, string][] => [[null, same], ...names.map((n): [string, string] => [n, n])];
    const image = choice.kind !== 'audio' && hasImage();
    groups.replaceChildren(
      ...(hasImage() ? [choiceGroup(t.format.content, pills(t.format.content, kindNames, choice.kind, (kind) => pick({ kind })))] : []),
      ...(image ? [
        choiceGroup(t.format.maxQuality, pills<number | null>(t.format.maxQuality, [[null, same], ...QUALITIES.map((q): [number, string] => [q, `${q}p`])], choice.quality, (quality) => pick({ quality }))),
        choiceGroup(t.format.videoCodec, pills(t.format.videoCodec, codecs(tools.video.map((v) => v.codec)), choice.videoCodec, (videoCodec) => pick({ videoCodec }))),
      ] : []),
      ...(choice.kind !== 'video' && files.some((f) => f.audio)
        ? [choiceGroup(t.format.audioCodec, pills(t.format.audioCodec, codecs(tools.audio.map((a) => a.codec)), choice.audioCodec, (audioCodec) => pick({ audioCodec })))] : []),
    );
    light.hidden = !image;
  }

  /** L'extrait n'a de sens que pour un seul fichier. */
  function drawClip(): void {
    const only = files.length === 1 ? files[0]! : null;
    if (clipFor === (only?.path ?? null) && extras.childElementCount) return;
    clipFor = only?.path ?? null;
    clipError = '';
    choice = { ...choice, clip: null };
    const clip = only && clipOption(only.duration || null, (value, error) => {
      clipError = error;
      pick({ clip: value });
    });
    extras.replaceChildren(light, ...(clip ? [clip] : []));
  }

  function drawFiles(): void {
    title.textContent = t.files.title(files.length);
    list.replaceChildren(...files.map((file) => h('div', { class: 'file' },
      thumbnail(file.thumbnail, 'thumb-file'),
      h('div', { class: 'file-text' },
        h('h2', { class: 'file-name' }, file.name),
        h('p', { class: 'muted' }, [describeFile(file), file.duration ? clock(file.duration) : '', size(file.size)].filter(Boolean).join(', '))),
      iconButton(t.files.remove(file.name), REMOVE, () => {
        files = files.filter((f) => f !== file);
        draw();
      }))));
  }

  function refresh(): void {
    const batch = planBatch(files, choice, tools, dir === null);
    const count = batch.todo.length;
    recap.textContent = batch.recap;
    launch.disabled = !count || clipError !== '';
    launch.textContent = t.files.convert(count ? size(batch.size) : null);
    folder.textContent = dir ?? t.files.beside(files.length);
    folder.title = dir ?? '';
    presets.refresh();
  }

  function draw(): void {
    // Uniquement des musiques : l'image ne se choisit pas.
    if (files.length && !hasImage() && choice.kind !== 'audio') choice = { ...choice, kind: 'audio' };
    drawFiles();
    drawClip();
    drawGroups();
    refresh();
  }

  function add({ files: found, ignored: names }: FileReading): void {
    const known = new Set(files.map((f) => f.path));
    const wasMusic = files.length > 0 && !hasImage();
    files = [...files, ...found.filter((f) => !known.has(f.path))];
    if (wasMusic && hasImage()) choice = { ...choice, kind: 'both' };
    ignored.textContent = names.length ? t.files.unreadable(names) : '';
    draw();
  }

  async function addMore(): Promise<void> {
    const paths = await pickFiles();
    if (paths.length) add(await readFiles(paths));
  }

  async function changeFolder(): Promise<void> {
    const picked = await pickFolder(t.common.saveIn, dir ?? files[0]?.dir ?? '');
    if (picked) dir = picked;
    refresh();
  }

  async function start(): Promise<void> {
    launch.disabled = true;
    try {
      for (const { file, plan } of planBatch(files, choice, tools, dir === null).todo) await addDownload(toLocalRequest(file, plan, choice, dir));
      launched();
    } catch (error) {
      launch.disabled = false;
      problem.textContent = String(error);
    }
  }

  const el = h('div', { class: 'found' },
    h('div', { class: 'found-body' },
      h('section', { class: 'found-info', 'aria-label': t.common.filesToConvert },
        h('div', { class: 'files-head' }, title, h('button', { class: 'ghost ghost-ink', type: 'button', onClick: addMore }, t.files.add)),
        list, ignored, extras,
      ),
      h('section', { class: 'found-format', 'aria-label': t.format.section }, presets.el, groups, recap, problem),
    ),
    h('div', { class: 'found-bar' },
      h('div', { class: 'found-bar-in' },
        h('div', { class: 'found-folder' }, h('span', { class: 'muted' }, t.files.save), folder),
        h('button', { class: 'ghost', type: 'button', onClick: changeFolder }, t.common.changeFolder),
        h('button', { class: 'ghost push', type: 'button', onClick: back }, t.common.cancel),
        launch,
      ),
    ),
  );
  add(first);
  return { el, add };
}
