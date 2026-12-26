/** Bandeau sous la barre de titre : une nouvelle version est prête, rien ne s'installe sans un clic. */
import { lookForUpdate, watchUpdate } from '../core/app-update';
import { installAppUpdate, onAppUpdateProgress, openReleaseNotes } from '../core/backend';
import { allJobs, isPending } from '../core/downloads';
import { t } from '../core/i18n';
import { settings } from '../core/settings';
import { h } from './dom';

/** Laisse l'app s'afficher et la file reprendre avant de chercher. */
const DELAY = 4000;

export function updateBar(): HTMLElement {
  const text = h('p', { class: 'update-text', 'aria-live': 'polite' });
  const install = h('button', { class: 'pill', type: 'button', onClick: () => void run() }, t.update.install);
  const notes = h('button', { class: 'ghost', type: 'button', onClick: () => void openReleaseNotes(version) }, t.update.notes);
  const later = h('button', { class: 'ghost', type: 'button', onClick: () => { el.hidden = true; } }, t.update.later);
  const el = h('div', { class: 'update', role: 'status', hidden: true }, text, notes, later, install);
  let version = '';

  const busy = (on: boolean) => [install, notes, later].forEach((button) => { button.hidden = on; });

  async function run(): Promise<void> {
    busy(true);
    text.textContent = t.update.progress(0);
    try {
      // En cas de succès, l'app se ferme ici et se rouvre à jour.
      await installAppUpdate();
    } catch (error) {
      busy(false);
      text.textContent = String(error);
    }
  }

  void onAppUpdateProgress((percent) => {
    text.textContent = percent < 100 ? t.update.progress(percent) : t.update.closing;
  });
  watchUpdate((found) => {
    version = found ?? '';
    el.hidden = !found;
    if (found) text.textContent = [t.update.available(found), allJobs().some(isPending) ? t.update.resumes : ''].filter(Boolean).join(' ');
  });
  // Hors ligne, ou dépôt injoignable : ce n'est pas le moment de déranger. Le bouton des réglages, lui, le dira.
  if (settings().appUpdates) setTimeout(() => void lookForUpdate().catch(() => {}), DELAY);
  return el;
}
