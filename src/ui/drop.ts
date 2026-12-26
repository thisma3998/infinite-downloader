/** Dépôt dans la fenêtre : un lien venu du navigateur, ou des fichiers du PC. */
import { t } from '../core/i18n';
import { h, s } from './dom';
import { LOOP } from './loop';

interface WebView {
  postMessageWithAdditionalObjects?: (message: string, objects: File[]) => void;
}

export function watchDrops(onLink: (text: string) => void): HTMLElement {
  const text = h('p', { class: 'drop-title' });
  const el = h('div', { class: 'drop', hidden: true, 'aria-hidden': 'true' },
    h('div', { class: 'drop-in' },
      s('svg', { class: 'loop', width: 176, height: 78, viewBox: '-68 -30 136 60', 'stroke-width': 7 },
        s('path', { d: LOOP.left + LOOP.right, class: 'loop-track' }), s('path', { d: LOOP.right, class: 'loop-second' })),
      text, h('p', { class: 'muted' }, t.drop.safe)));

  // Chaque élément survolé émet entrée et sortie : on compte pour savoir quand on quitte la fenêtre.
  let depth = 0;
  const hide = () => {
    depth = 0;
    el.hidden = true;
  };
  document.addEventListener('dragenter', (event) => {
    depth++;
    if (!event.dataTransfer?.types.includes('Files')) return;
    const count = [...event.dataTransfer.items].filter((item) => item.kind === 'file').length;
    text.textContent = t.drop.title(count);
    el.hidden = false;
  });
  document.addEventListener('dragleave', () => {
    if (--depth <= 0) hide();
  });
  document.addEventListener('dragover', (event) => {
    event.preventDefault();
    if (event.dataTransfer) event.dataTransfer.dropEffect = 'copy';
  });
  document.addEventListener('drop', (event) => {
    event.preventDefault();
    hide();
    const data = event.dataTransfer;
    if (!data) return;
    if (data.files.length) {
      // L'app répond par l'événement « files-dropped », avec les emplacements (src-tauri/src/drop.rs).
      const webview = (window as { chrome?: { webview?: WebView } }).chrome?.webview;
      // Le message doit être un texte : sinon Tauri, qui écoute avant nous, le rejette et bloque la suite.
      webview?.postMessageWithAdditionalObjects?.('files', [...data.files]);
      return;
    }
    // La liste d'adresses peut contenir des commentaires, précédés d'un #.
    const link = data.getData('text/uri-list').split(/\r?\n/).find((line) => line && !line.startsWith('#')) ?? data.getData('text/plain');
    if (link) onLink(link);
  });
  return el;
}
