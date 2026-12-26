/** Nouvelle version de l'app : cherchée à l'ouverture ou à la demande, montrée par `ui/update.ts`. */
import { checkAppUpdate } from './backend';

let found: string | null = null;
const listeners = new Set<(version: string | null) => void>();

/** Rend le numéro de la nouvelle version, ou `null` si l'app est à jour. */
export async function lookForUpdate(): Promise<string | null> {
  found = (await checkAppUpdate())?.version ?? null;
  listeners.forEach((run) => run(found));
  return found;
}
export const watchUpdate = (run: (version: string | null) => void) => listeners.add(run);
