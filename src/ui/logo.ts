import { s } from './dom';
import { LOGO_LEVELS, LOGO_VIEWBOX } from './logo.generated';
import { runner } from './loop';

/** Logo 3B. Le niveau de détail dépend de la taille affichée ; `drop` anime la flèche une seule fois,
 * `runner` ajoute la lueur affichée par la classe « busy ». */
export function logo(width: number, options: { drop?: boolean; runner?: boolean } = {}): SVGElement {
  const level = LOGO_LEVELS[width >= 120 ? 0 : width >= 56 ? 1 : 2];
  const line = { 'stroke-width': level.stroke, class: 'logo-line' };
  return s(
    'svg',
    { class: options.drop ? 'logo logo-drop' : 'logo', width, height: Math.round((width * 82) / 132), viewBox: LOGO_VIEWBOX, 'aria-hidden': 'true' },
    s('path', { d: level.arrow, ...line, class: 'logo-line logo-arrow' }),
    s('path', { d: level.ribbon, class: 'logo-ribbon', 'fill-rule': 'evenodd' }),
    options.runner ? runner() : null,
    s('path', { d: level.bar, ...line }),
  );
}
