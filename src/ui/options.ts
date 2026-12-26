/** Réglages communs aux vidéos en ligne et aux fichiers du PC. */
import type { Clip, Preset } from '../core/backend';
import { t } from '../core/i18n';
import { builtIn, isBuiltIn, withPreset } from '../core/presets';
import { settings, updateSettings } from '../core/settings';
import { clock } from '../core/text';
import { readClip } from '../core/time';
import { toggle } from './controls';
import { h } from './dom';

export const choiceGroup = (title: string, control: HTMLElement) =>
  h('div', { class: 'choice' }, h('h2', { class: 'choice-title' }, title), control);

interface PresetActions {
  matches: (preset: Preset) => boolean;
  pick: (preset: Preset) => void;
  current: (name: string) => Preset;
}

/** Préréglages, et enregistrement des choix affichés sous un nouveau nom. */
export function presetGroup({ matches, pick, current }: PresetActions): { el: HTMLElement; refresh: () => void } {
  const list = h('div', { class: 'pills', role: 'group', 'aria-label': t.presets.title });
  const problem = h('span', { class: 'bad', 'aria-live': 'polite' });
  const name = h('input', { class: 'field', type: 'text', maxlength: 40, placeholder: t.presets.name, 'aria-label': t.presets.name, autocomplete: 'off' });
  const form = h('form', { class: 'preset-form', hidden: true }, name,
    h('button', { class: 'pill', type: 'submit' }, t.presets.confirm),
    h('button', { class: 'ghost', type: 'button', onClick: () => close() }, t.common.cancel), problem);
  const open = h('button', { class: 'ghost ghost-ink', type: 'button' }, t.presets.save);
  let buttons: [Preset, HTMLElement][] = [];

  const close = () => {
    form.hidden = true;
    problem.textContent = '';
    refresh();
  };
  open.addEventListener('click', () => {
    form.hidden = false;
    open.hidden = true;
    name.value = '';
    name.focus();
  });
  form.addEventListener('submit', async (event) => {
    event.preventDefault();
    if (!name.value.trim()) return void (problem.textContent = t.presets.needsName);
    if (isBuiltIn(name.value)) return void (problem.textContent = t.presets.taken);
    try {
      await updateSettings({ presets: withPreset(settings().presets, current(name.value)) });
      draw();
      close();
    } catch (error) {
      problem.textContent = String(error);
    }
  });

  function draw(): void {
    buttons = [...builtIn(), ...settings().presets].map((preset) =>
      [preset, h('button', { class: 'pill', type: 'button', onClick: () => pick(preset) }, preset.name)]);
    list.replaceChildren(...buttons.map(([, button]) => button), open);
  }
  function refresh(): void {
    const active = buttons.map(([preset, button]) => {
      const on = matches(preset);
      button.setAttribute('aria-pressed', String(on));
      return on;
    });
    open.hidden = !form.hidden || active.includes(true);
  }
  draw();
  const el = choiceGroup(t.presets.title, list);
  el.append(form);
  return { el, refresh };
}

export function clipOption(duration: number | null, change: (clip: Clip | null, error: string) => void): HTMLElement {
  const time = (label: string, value: string) =>
    h('input', { class: 'field time', type: 'text', inputmode: 'numeric', value, autocomplete: 'off', 'aria-label': label, onInput: () => read() });
  const from = time(t.clip.start, '0:00');
  const to = time(t.clip.end, duration ? clock(duration) : '0:30');
  const error = h('p', { class: 'bad', 'aria-live': 'polite' });
  const detail = h('div', { class: 'extra', hidden: true }, h('span', {}, t.clip.from), from, h('span', {}, t.clip.to), to, error);
  const read = () => {
    const result = readClip(from.value, to.value, duration);
    const wrong = typeof result === 'string';
    error.textContent = wrong ? result : '';
    for (const input of [from, to]) input.setAttribute('aria-invalid', String(wrong));
    change(wrong ? null : result, wrong ? result : '');
  };
  return h('div', {},
    toggle(t.clip.option, '', false, (on) => {
      detail.hidden = !on;
      if (on) {
        read();
        from.select();
      } else change(null, '');
    }),
    detail,
  );
}
