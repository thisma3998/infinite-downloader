/** L'infini comme barre de progression : boucle gauche puis boucle droite. */
import { s } from './dom';

/** Tracé des deux boucles. */
const LEFT = 'M0 0C-13 -11.5 -24 -24 -38 -24C-51.5 -24 -62 -13.3 -62 0C-62 13.3 -51.5 24 -38 24C-24 24 -13 11.5 0 0';
const RIGHT = 'M0 0C13 -11.5 24 -24 38 -24C51.5 -24 62 -13.3 62 0C62 13.3 51.5 24 38 24C24 24 13 11.5 0 0';

export const LOOP = { left: LEFT, right: RIGHT };

export interface Loop {
  el: SVGElement;
  /** Avec une conversion : gauche = téléchargement, droite = conversion. Sans : le téléchargement remplit les deux. */
  set: (percent: number, converted?: number | null) => void;
  /** Fichier du PC : rien à télécharger, la conversion remplit les deux boucles. */
  setConversion: (converted: number) => void;
}

export function loop(width: number, stroke = 8): Loop {
  const arc = (d: string) => s('path', { d, class: 'loop-arc', pathLength: 100 });
  const left = arc(LEFT);
  const right = arc(RIGHT);
  const el = s(
    'svg',
    { class: 'loop', width, height: Math.round((width * 60) / 136), viewBox: '-68 -30 136 60', 'stroke-width': stroke, 'aria-hidden': 'true' },
    s('path', { d: LEFT + RIGHT, class: 'loop-track' }), left, right,
  );
  const fill = (path: SVGElement, value: number) => {
    path.style.strokeDasharray = `${value} 200`;
    // Un trait de longueur nulle dessinerait quand même un point.
    path.style.opacity = value > 0 ? '1' : '0';
  };
  const set = (percent: number, converted: number | null = null) => {
    left.classList.remove('loop-second');
    right.classList.toggle('loop-second', converted !== null);
    fill(left, converted === null ? Math.min(100, percent * 2) : percent);
    fill(right, converted ?? Math.max(0, percent * 2 - 100));
  };
  const setConversion = (converted: number) => {
    set(converted);
    left.classList.add('loop-second');
    right.classList.add('loop-second');
  };
  set(0);
  return { el, set, setConversion };
}

/**
 * Lueur qui parcourt l'infini pendant la lecture d'un lien. Posée sur le logo, même tracé.
 * Les deux boucles sont soudées en un seul trait : sinon la lueur repartirait à zéro sur chacune.
 */
export const runner = () => s('path', { d: LEFT + RIGHT.replace('M0 0', ''), class: 'loop-runner', pathLength: 100 });
