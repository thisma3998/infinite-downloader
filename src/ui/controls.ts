/** Petites commandes partagées par plusieurs écrans. */
import { h, icon } from './dom';

/** Tracés de 18 pixels, pour `iconButton`. */
export const ICONS = {
  pause: 'M6 3v12M12 3v12',
  resume: 'M5 3l10 6l-10 6z',
  folder: 'M2 14.5v-11h5l2 2.2h7v8.8z',
  remove: 'M4 4l10 10M14 4L4 14',
  open: 'M4 7l5 5l5-5',
};

/** Groupe de boutons à choix unique. */
export function pills<T>(label: string, options: [T, string][], current: T, pick: (value: T) => void): HTMLElement {
  const buttons = options.map(([value, text]) =>
    h('button', { class: 'pill', type: 'button', 'aria-pressed': String(value === current), onClick: () => select(value) }, text));
  const select = (value: T) => {
    buttons.forEach((b, i) => b.setAttribute('aria-pressed', String(options[i]![0] === value)));
    pick(value);
  };
  return h('div', { class: 'pills', role: 'group', 'aria-label': label }, ...buttons);
}

export function toggle(label: string, help: string, on: boolean, change: (on: boolean) => void): HTMLElement {
  const button = h('button', { class: 'switch', type: 'button', role: 'switch', 'aria-checked': String(on) },
    h('span', { class: 'row-text' }, h('span', {}, label), help ? h('span', { class: 'muted' }, help) : null),
    h('span', { class: 'switch-track' }, h('i')),
  );
  button.addEventListener('click', () => {
    on = !on;
    button.setAttribute('aria-checked', String(on));
    change(on);
  });
  return button;
}

/** Met l'interrupteur dans l'état voulu, comme si on l'avait touché. */
export function setToggle(row: HTMLElement, on: boolean): void {
  const button = row.matches('.switch') ? row : row.querySelector<HTMLElement>('.switch');
  if (button && button.getAttribute('aria-checked') !== String(on)) button.click();
}

export function iconButton(label: string, path: string, run: () => void): HTMLButtonElement {
  return h('button', { class: 'square', type: 'button', 'aria-label': label, title: label, onClick: run }, icon(path, 18));
}

/** Vignette de vidéo, ou fond uni si l'image ne se charge pas. */
export function thumbnail(url: string | null, extra = ''): HTMLElement {
  const box = h('div', { class: `thumb ${extra}` });
  if (url) {
    const image = h('img', { src: url, alt: '', loading: 'lazy', decoding: 'async', draggable: 'false', referrerpolicy: 'no-referrer' });
    image.addEventListener('error', () => image.remove());
    box.append(image);
  }
  return box;
}
