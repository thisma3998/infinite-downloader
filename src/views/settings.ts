import { appVersion, converters, engineStatus, openDonation, pickCookies, pickFolder, updateEngine, type Account, type EngineStatus, type FileName, type Settings, type Theme } from '../core/backend';
import { lookForUpdate } from '../core/app-update';
import { listed, t } from '../core/i18n';
import { describe } from '../core/presets';
import { settings, updateSettings } from '../core/settings';
import { speed } from '../core/text';
import { iconButton, pills, toggle } from '../ui/controls';
import { h } from '../ui/dom';
import type { View } from './view';

/** Chaque langue garde son propre nom : on la retrouve même dans une interface qu'on ne lit pas. */
const languages = (): [Settings['language'], string][] => [['system', t.settings.system], ['fr', 'Français'], ['en', 'English']];
const themes = (): [Theme, string][] => [['system', t.settings.system], ['dark', t.settings.dark], ['light', t.settings.light]];
const fileNames = (): [FileName, string][] => [['title', t.settings.names.title], ['author', t.settings.names.author], ['date', t.settings.names.date]];
const accounts = (): [Account, string][] => [['off', t.settings.accounts.off], ['firefox', t.settings.accounts.firefox], ['file', t.settings.accounts.file]];
const speeds = (): [number, string][] => [[0, t.settings.noLimit], ...[20, 5, 1].map((n): [number, string] => [n, speed(n * 1e6)])];
const MAX_PARALLEL = 6;

type Save = (patch: Partial<Settings>) => Promise<void>;

export function settingsView(): View {
  const notice = h('p', { class: 'status', 'aria-live': 'polite', 'data-tone': 'bad' });
  const save: Save = async (patch) => {
    try {
      await updateSettings(patch);
      notice.textContent = '';
    } catch (error) {
      notice.textContent = t.settings.notSaved(String(error));
    }
  };

  const engines = h('div', { class: 'engines' });
  let enginesLoaded = false;
  async function loadEngines(): Promise<void> {
    if (enginesLoaded) return;
    enginesLoaded = true;
    engines.replaceChildren(h('p', { class: 'muted' }, t.settings.enginesChecking));
    try {
      engines.replaceChildren(...(await engineStatus()).map(engineRow));
    } catch (error) {
      enginesLoaded = false;
      engines.replaceChildren(h('p', { class: 'bad' }, t.settings.enginesFailed(String(error))));
    }
  }

  const onShow: (() => void)[] = [];
  const version = h('span', {});
  void appVersion().then((v) => { version.textContent = t.settings.version(v); });

  return {
    onShow: () => {
      void loadEngines();
      onShow.forEach((run) => run());
    },
    el: h('main', { class: 'view page page-narrow' },
      h('h1', { class: 'title' }, t.settings.title),
      notice,
      group(t.settings.saving,
        folderRow(t.settings.videoDir, 'videoDir', save),
        folderRow(t.settings.audioDir, 'audioDir', save),
        row(t.settings.fileName, '', pills(t.settings.fileName, fileNames(), settings().fileName, (fileName) => void save({ fileName }))),
      ),
      group(t.settings.downloading,
        parallelRow(save),
        row(t.settings.speed, t.settings.speedHelp, pills(t.settings.speed, speeds(), settings().speedLimit, (speedLimit) => void save({ speedLimit }))),
        ...accountRows(save),
      ),
      group(t.settings.presets, presetRows(save, onShow)),
      group(t.settings.conversion, gpuRow(save, onShow)),
      group(t.settings.app,
        row(t.settings.language, '', pills(t.settings.language, languages(), settings().language, (language) => void save({ language }).then(() => {
          sessionStorage.setItem('reopen', 'settings');
          location.reload();
        }))),
        row(t.settings.theme, '', pills(t.settings.theme, themes(), settings().theme, (theme) => void save({ theme }))),
        toggle(t.settings.clipboard, t.settings.clipboardHelp, settings().watchClipboard, (watchClipboard) => void save({ watchClipboard })),
        toggle(t.settings.notify, t.settings.notifyHelp, settings().notify, (notify) => void save({ notify })),
        toggle(t.settings.appUpdates, t.settings.appUpdatesHelp, settings().appUpdates, (appUpdates) => void save({ appUpdates })),
        updateRow(version, async () => ((await lookForUpdate()) ? '' : t.settings.appUpToDate)),
      ),
      group(t.settings.engines, engines,
        toggle(t.settings.engineUpdates, t.settings.engineUpdatesHelp, settings().autoUpdate, (autoUpdate) => void save({ autoUpdate })),
        updateRow(null, async () => {
          const { version, updated } = await updateEngine();
          if (!updated) return t.settings.engineUpToDate;
          enginesLoaded = false;
          void loadEngines();
          return t.settings.engineInstalled(version);
        }),
      ),
      group(t.settings.support,
        row(t.settings.supportText, t.settings.supportHelp, h('button', { class: 'pill', type: 'button',
          onClick: () => void openDonation().catch((error) => { notice.textContent = String(error); }) }, t.settings.donate)),
      ),
    ),
  };
}

function group(title: string, ...rows: HTMLElement[]): HTMLElement {
  return h('section', { class: 'group' }, h('h2', { class: 'group-title' }, title), h('div', { class: 'group-body' }, ...rows));
}

function folderRow(label: string, key: 'videoDir' | 'audioDir', save: Save): HTMLElement {
  const path = h('span', { class: 'path muted' });
  const refresh = () => {
    path.textContent = settings()[key];
    path.title = settings()[key];
  };
  refresh();
  const change = async () => {
    const chosen = await pickFolder(label, settings()[key]);
    if (!chosen) return;
    await save({ [key]: chosen });
    refresh();
  };
  return h('div', { class: 'row' },
    h('div', { class: 'row-text' }, h('span', {}, label), path),
    h('button', { class: 'pill', type: 'button', 'aria-label': t.settings.changeWhat(label), onClick: change }, t.settings.change),
  );
}

function row(label: string, help: string, control: HTMLElement): HTMLElement {
  return h('div', { class: 'row' }, h('div', { class: 'row-text' }, h('span', {}, label), help ? h('span', { class: 'muted' }, help) : null), control);
}

/** Dit ce que la carte graphique sait vraiment faire sur ce PC. */
function gpuRow(save: Save, onShow: (() => void)[]): HTMLElement {
  const row = toggle(t.settings.gpu, t.settings.gpuChecking, settings().gpu, (gpu) => void save({ gpu }).then(refresh));
  const help = row.querySelector('.muted')!;
  async function refresh(): Promise<void> {
    if (!settings().gpu) {
      help.textContent = t.settings.gpuOff;
      return;
    }
    const { video } = await converters();
    // Le réglage a pu changer pendant la vérification.
    if (!settings().gpu) return;
    const fast = video.filter((v) => v.gpu).map((v) => v.codec);
    const slow = video.filter((v) => !v.gpu).map((v) => v.codec);
    help.textContent = !fast.length ? t.settings.gpuNone
      : `${t.settings.gpuFor(listed(fast))}${slow.length ? t.settings.cpuFor(listed(slow)) : ''}`;
  }
  onShow.push(() => void refresh().catch(() => { help.textContent = t.settings.gpuFailed; }));
  return row;
}

/** Préréglages de l'utilisateur, créés depuis l'écran d'une vidéo. */
function presetRows(save: Save, onShow: (() => void)[]): HTMLElement {
  const list = h('div', { class: 'engines' });
  const draw = () => {
    const { presets } = settings();
    list.replaceChildren(...(presets.length
      ? presets.map((preset) => row(preset.name, describe(preset),
        iconButton(t.settings.deletePreset(preset.name), 'M4 4l10 10M14 4L4 14', () => void save({ presets: settings().presets.filter((p) => p.name !== preset.name) }).then(draw))))
      : [h('p', { class: 'muted row' }, t.settings.noPreset)]));
  };
  draw();
  onShow.push(draw);
  return list;
}

/** Bouton de recherche. `look` rend la phrase à afficher, vide si la suite se passe ailleurs. */
function updateRow(label: HTMLElement | null, look: () => Promise<string>): HTMLElement {
  const state = h('span', { class: 'muted', 'aria-live': 'polite' });
  const button = h('button', { class: 'pill', type: 'button' }, t.settings.checkUpdate);
  button.addEventListener('click', async () => {
    button.disabled = true;
    state.className = 'muted';
    state.textContent = t.settings.searching;
    try {
      state.textContent = await look();
    } catch (error) {
      state.className = 'bad';
      state.textContent = String(error);
    }
    button.disabled = false;
  });
  return h('div', { class: 'row' }, h('div', { class: 'row-text' }, label, state), button);
}

function parallelRow(save: Save): HTMLElement {
  const value = h('span', { class: 'count', 'aria-live': 'polite' });
  const less = iconButton(t.settings.less, 'M4 9h10', () => step(-1));
  const more = iconButton(t.settings.more, 'M4 9h10M9 4v10', () => step(1));
  const refresh = () => {
    const { parallel } = settings();
    value.textContent = String(parallel);
    less.disabled = parallel <= 1;
    more.disabled = parallel >= MAX_PARALLEL;
  };
  const step = async (by: number) => {
    await save({ parallel: Math.min(MAX_PARALLEL, Math.max(1, settings().parallel + by)) });
    refresh();
  };
  refresh();
  return row(t.settings.parallel, '', h('div', { class: 'stepper' }, less, value, more));
}

/** Accès au compte : rien n'est lu tant que l'option est désactivée. */
function accountRows(save: Save): HTMLElement[] {
  const file = h('span', { class: 'path muted' });
  const fileRow = h('div', { class: 'row' },
    h('div', { class: 'row-text' }, h('span', {}, t.settings.accounts.file), file),
    h('button', { class: 'pill', type: 'button', onClick: () => void choose() }, t.settings.choose),
  );
  const refresh = () => {
    fileRow.hidden = settings().account !== 'file';
    file.textContent = settings().cookiesFile ?? t.settings.noFile;
  };
  const choose = async () => {
    const cookiesFile = await pickCookies();
    if (cookiesFile) await save({ cookiesFile });
    refresh();
  };
  refresh();
  return [
    row(t.settings.account, t.settings.accountHelp,
      pills(t.settings.account, accounts(), settings().account, (account) => void save({ account }).then(refresh))),
    fileRow,
  ];
}

function engineRow(engine: EngineStatus): HTMLElement {
  return h('div', { class: 'row' },
    h('div', { class: 'row-text' }, h('span', {}, engine.name), h('span', { class: 'muted' }, engine.role)),
    engine.version ? h('span', {}, engine.version) : h('span', { class: 'bad' }, engine.error ?? t.settings.engineMissing),
  );
}
