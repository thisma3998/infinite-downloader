/** Longue liste : seules les lignes visibles existent. Des milliers de vidéos restent fluides. */
import { h } from './dom';

export interface VirtualRow {
  el: HTMLElement;
  update: () => void;
}
interface Slot extends VirtualRow {
  at: number;
}

/** Lignes gardées au-dessus et au-dessous de la partie visible. */
const MARGIN = 6;

export function virtualList<T>(label: string, rowHeight: number, create: (item: T) => VirtualRow, extra = '') {
  const inner = h('div', { class: 'virtual-in' });
  const el = h('div', { class: `virtual ${extra}`, role: 'group', 'aria-label': label, tabindex: '0' }, inner);
  let items: T[] = [];
  let rows = new Map<T, Slot>();
  let frame = 0;

  function draw(): void {
    frame = 0;
    const from = Math.max(0, Math.floor(el.scrollTop / rowHeight) - MARGIN);
    const to = Math.min(items.length, Math.ceil((el.scrollTop + el.clientHeight) / rowHeight) + MARGIN);
    const next = new Map<T, Slot>();
    for (let at = from; at < to; at++) {
      const item = items[at]!;
      const row = rows.get(item) ?? { ...create(item), at: -1 };
      if (row.at !== at) {
        row.at = at;
        row.el.style.transform = `translateY(${at * rowHeight}px)`;
      }
      next.set(item, row);
    }
    for (const [item, row] of rows) if (!next.has(item)) row.el.remove();
    // Même ordre dans la page qu'à l'écran, pour le clavier. Une ligne déjà bien placée n'est pas touchée.
    let cursor = inner.firstChild;
    for (const { el: line } of next.values()) {
      if (line === cursor) cursor = cursor.nextSibling;
      else inner.insertBefore(line, cursor);
    }
    rows = next;
  }
  const schedule = () => { frame ||= requestAnimationFrame(draw); };
  el.addEventListener('scroll', schedule, { passive: true });
  // Aussi au premier affichage, quand la hauteur devient connue.
  new ResizeObserver(schedule).observe(el);

  return {
    el,
    set(list: T[], keepScroll = false): void {
      items = list;
      inner.style.height = `${list.length * rowHeight}px`;
      if (!keepScroll) el.scrollTop = 0;
      draw();
    },
    /** Met à jour les lignes visibles, sans en changer l'ordre. */
    refresh: () => rows.forEach((row) => row.update()),
  };
}
