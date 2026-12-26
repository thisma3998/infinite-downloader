import { currentLanguage, loadSettings, saveSettings, type Settings, type Theme } from './backend';
import { setLanguage } from './i18n';

let current: Settings;

export async function initSettings(): Promise<Settings> {
  current = await loadSettings();
  applyTheme(current.theme);
  setLanguage(await currentLanguage());
  return current;
}

export const settings = (): Settings => current;

/** Applique tout de suite, enregistre, et revient en arrière si l'enregistrement échoue. */
export async function updateSettings(patch: Partial<Settings>): Promise<void> {
  const previous = current;
  current = { ...current, ...patch };
  applyTheme(current.theme);
  try {
    await saveSettings(current);
  } catch (error) {
    current = previous;
    applyTheme(previous.theme);
    throw error;
  }
}

const systemDark = window.matchMedia('(prefers-color-scheme: dark)');
systemDark.addEventListener('change', () => current && applyTheme(current.theme));

function applyTheme(theme: Theme): void {
  const resolved = theme === 'system' ? (systemDark.matches ? 'dark' : 'light') : theme;
  document.documentElement.dataset.theme = resolved;
}
