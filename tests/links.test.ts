import { describe, expect, it } from 'vitest';
import { parseLink } from '../src/core/links';

const YT = 'https://www.youtube.com/watch?v=dQw4w9WgXcQ';

describe('parseLink', () => {
  it.each([
    ['https://www.youtube.com/watch?v=dQw4w9WgXcQ', YT],
    ['youtube.com/watch?v=dQw4w9WgXcQ&list=PL123&index=2', YT],
    ['  https://youtu.be/dQw4w9WgXcQ?t=42  ', YT],
    ['https://m.youtube.com/shorts/dQw4w9WgXcQ', YT],
    ['https://music.youtube.com/watch?v=dQw4w9WgXcQ', YT],
    ['https://www.youtube.com/live/dQw4w9WgXcQ?feature=share', YT],
    ['https://www.youtube-nocookie.com/embed/dQw4w9WgXcQ', YT],
    ['https://vimeo.com/76979871', 'https://vimeo.com/76979871'],
    ['https://vimeo.com/76979871/abcdef1234', 'https://vimeo.com/76979871/abcdef1234'],
    ['https://player.vimeo.com/video/76979871?h=abcdef1234', 'https://vimeo.com/76979871/abcdef1234'],
    ['https://vimeo.com/channels/staffpicks/76979871', 'https://vimeo.com/76979871'],
    ['https://vimeo.com/showcase/1234567/video/76979871', 'https://vimeo.com/76979871'],
  ])('reconnaît %s', (input, url) => {
    expect(parseLink(input)).toMatchObject({ kind: 'video', url });
  });

  it.each([
    ['https://www.youtube.com/playlist?list=PL123&si=abc', 'https://www.youtube.com/playlist?list=PL123'],
    ['https://music.youtube.com/playlist?list=OLAK5uy_abc', 'https://www.youtube.com/playlist?list=OLAK5uy_abc'],
    ['https://www.youtube.com/watch?list=PL123', 'https://www.youtube.com/playlist?list=PL123'],
    ['https://vimeo.com/showcase/1234567', 'https://vimeo.com/showcase/1234567'],
    ['https://vimeo.com/album/1234567?share=copy', 'https://vimeo.com/showcase/1234567'],
  ])('reconnaît la playlist %s', (input, url) => {
    expect(parseLink(input)).toMatchObject({ kind: 'playlist', url });
  });

  it('garde la playlist dont vient une vidéo', () => {
    expect(parseLink(`${YT}&list=PL123&index=2`)).toMatchObject({ url: YT, playlist: 'https://www.youtube.com/playlist?list=PL123' });
    expect(parseLink('https://vimeo.com/showcase/1234567/video/76979871')).toMatchObject({ playlist: 'https://vimeo.com/showcase/1234567' });
    expect(parseLink(YT)).not.toHaveProperty('playlist');
    // Un « Mix » est fabriqué à la volée, sans fin : ce n'est pas une playlist.
    expect(parseLink(`${YT}&list=RDdQw4w9WgXcQ`)).not.toHaveProperty('playlist');
  });

  it.each([
    '', 'bonjour', 'deux mots', 'https://example.com/watch?v=dQw4w9WgXcQ', 'https://youtube.com.pirate.test/watch?v=dQw4w9WgXcQ',
    'https://www.youtube.com/watch?v=court', 'https://www.youtube.com/@chaine', 'https://www.youtube.com/playlist?list=RDdQw4w9WgXcQ', 'https://vimeo.com/showcase/abc', 'https://vimeo.com/about', 'javascript:alert(1)', 'file:///C:/a.mp4',
  ])('refuse « %s »', (input) => {
    expect(parseLink(input).kind).toBe('unknown');
  });
});
