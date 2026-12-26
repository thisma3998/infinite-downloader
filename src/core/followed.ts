/** Playlists suivies : copie, côté interface, de ce que garde Rust (src-tauri/src/playlist.rs). */
import { followedPlaylists, onPlaylists, type Followed } from './backend';

let list: Followed[] = [];
const listeners = new Set<() => void>();
let timer = 0;

async function load(): Promise<void> {
  list = await followedPlaylists();
  listeners.forEach((run) => run());
}

export async function initFollowed(): Promise<void> {
  await onPlaylists(() => {
    // Chaque fichier terminé prévient : une seule lecture suffit pour plusieurs messages.
    clearTimeout(timer);
    timer = window.setTimeout(() => void load().catch(console.error), 150);
  });
  await load();
}

export const followed = () => list;
export const newsCount = () => list.reduce((sum, p) => sum + p.news, 0);
export const watchFollowed = (run: () => void) => listeners.add(run);
