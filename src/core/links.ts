/** Reconnaissance des liens. Aucune requête réseau ici : on ne lit que l'adresse. */

export type Provider = 'youtube' | 'vimeo';

export type LinkResult =
  /** `playlist` : adresse de la playlist d'où vient le lien, s'il y en a une. */
  | { kind: 'video'; provider: Provider; id: string; url: string; playlist?: string }
  | { kind: 'playlist'; provider: Provider; url: string }
  | { kind: 'unknown' };

export const PROVIDER_NAMES: Record<Provider, string> = { youtube: 'YouTube', vimeo: 'Vimeo' };

const UNKNOWN: LinkResult = { kind: 'unknown' };
const YOUTUBE_ID = /^[\w-]{11}$/;
const VIMEO_ID = /^\d{5,}$/;

export function parseLink(text: string): LinkResult {
  const url = toUrl(text);
  if (!url) return UNKNOWN;
  const host = url.hostname.toLowerCase().replace(/^(www|m|music|player)\./, '');
  const parts = url.pathname.split('/').filter(Boolean);

  const list = youtubeList(url.searchParams.get('list'));
  if (host === 'youtu.be') return youtube(parts[0], list);
  if (host === 'youtube.com' || host === 'youtube-nocookie.com') {
    if (parts[0] === 'watch' && url.searchParams.has('v')) return youtube(url.searchParams.get('v'), list);
    if (['shorts', 'live', 'embed', 'v'].includes(parts[0] ?? '')) return youtube(parts[1]);
    if ((parts[0] === 'playlist' || parts[0] === 'watch') && list) return { kind: 'playlist', provider: 'youtube', url: list };
    return UNKNOWN;
  }
  if (host === 'vimeo.com') return vimeo(parts, url.searchParams.get('h'));
  return UNKNOWN;
}

function toUrl(text: string): URL | null {
  const value = text.trim();
  if (!value || /\s/.test(value)) return null;
  try {
    const url = new URL(/^https?:\/\//i.test(value) ? value : `https://${value}`);
    return url.protocol === 'https:' || url.protocol === 'http:' ? url : null;
  } catch {
    return null;
  }
}

/** Les « Mix » (RD…) sont fabriqués à la volée et sans fin : ce ne sont pas de vraies playlists. */
function youtubeList(id: string | null): string | undefined {
  if (!id || !/^[\w-]{2,79}$/.test(id) || /^(RD(?!CLAK)|UL)/.test(id)) return undefined;
  return `https://www.youtube.com/playlist?list=${id}`;
}

function youtube(id: string | null | undefined, playlist?: string): LinkResult {
  if (!id || !YOUTUBE_ID.test(id)) return UNKNOWN;
  return { kind: 'video', provider: 'youtube', id, url: `https://www.youtube.com/watch?v=${id}`, ...(playlist && { playlist }) };
}

function vimeo(parts: string[], hashParam: string | null): LinkResult {
  // Le numéro peut suivre /video/, /channels/nom/, /groups/nom/videos/, /showcase/n/video/…
  const isShowcase = parts[0] === 'showcase' || parts[0] === 'album';
  const playlist = isShowcase && /^\d+$/.test(parts[1] ?? '') ? `https://vimeo.com/showcase/${parts[1]}` : undefined;
  const at = parts.findIndex((p, i) => VIMEO_ID.test(p) && !(isShowcase && i === 1));
  if (at < 0) return playlist ? { kind: 'playlist', provider: 'vimeo', url: playlist } : UNKNOWN;
  const id = parts[at]!;
  // Vidéo non répertoriée : son code secret doit rester dans l'adresse.
  const hash = hashParam ?? parts[at + 1];
  const secret = hash && /^[0-9a-f]{6,}$/i.test(hash) ? `/${hash}` : '';
  return { kind: 'video', provider: 'vimeo', id, url: `https://vimeo.com/${id}${secret}`, ...(playlist && { playlist }) };
}
