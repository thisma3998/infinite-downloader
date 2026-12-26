/** Langue de l'interface. Ajouter une langue : voir CONTRIBUTING.md. */
import { en } from '../locales/en';
import { fr, type Messages } from '../locales/fr';

const LANGUAGES = { fr, en };
export type Language = keyof typeof LANGUAGES;

/**
 * Textes dans la langue en cours. Choisis avant le premier affichage : une constante calculée au
 * chargement d'un fichier ne peut donc pas les utiliser. Changer de langue recharge l'interface.
 */
export let t: Messages;

export function setLanguage(language: Language): void {
  t = LANGUAGES[language];
  if (typeof document !== 'undefined') document.documentElement.lang = language;
}

/** « H.264, H.265 et AV1 » */
export const listed = (items: string[]) => new Intl.ListFormat(t.locale).format(items);
