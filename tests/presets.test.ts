import { describe as suite, expect, it } from 'vitest';
import type { Converters, Media, Preset, VideoOption } from '../src/core/backend';
import { plan } from '../src/core/format';
import { apply, builtIn, describe, isBuiltIn, matches, withPreset } from '../src/core/presets';

const video = (quality: number, codec: string): VideoOption => ({ quality, codec, formatId: `${codec}${quality}`, fps: 30, hdr: false, size: 1e8, detail: 1e8, hasAudio: false });
const tools: Converters = {
  video: ['H.264', 'H.265', 'AV1', 'VP9'].map((codec) => ({ codec, gpu: true, need: 2 })),
  audio: ['AAC', 'Opus', 'MP3', 'FLAC', 'WAV'].map((codec) => ({ codec, kbps: 200 })),
};
const media: Media = {
  url: 'https://www.youtube.com/watch?v=aqz-KE-bpKQ', provider: 'youtube', source: 'page', title: 'T', author: null, duration: 100, thumbnail: null, uploadDate: null,
  videos: [video(2160, 'AV1'), video(1080, 'AV1'), video(1080, 'H.264')],
  audios: [{ formatId: '251', codec: 'Opus', bitrate: 128, size: 1e6 }, { formatId: '140', codec: 'AAC', bitrate: 128, size: 1e6 }],
  subtitles: [{ lang: 'fr', auto: false }], chapters: [],
};
const [car, editing] = builtIn() as [Preset, Preset];
const mine: Preset = { name: 'Télé', kind: 'both', quality: 1080, videoCodec: 'H.264', audioCodec: 'AAC', embed: true, subtitles: true };

suite('préréglages', () => {
  it('donnent le fichier annoncé', () => {
    expect(plan(media, apply(media, car, tools), tools)).toMatchObject({ ext: 'mp3', convertAudio: 'MP3', video: null });
    expect(plan(media, apply(media, editing, tools), tools)).toMatchObject({ ext: 'mp4', convertVideo: 'H.264', label: 'MP4, 2160p, H.264 et AAC' });
    // En 1080p, le site fournit déjà H.264 et AAC : rien à convertir.
    expect(plan(media, apply(media, mine, tools), tools)).toMatchObject({ ext: 'mp4', convertVideo: null, convertAudio: null });
  });
  it('s\'adaptent à une vidéo plus petite', () => {
    expect(apply({ ...media, videos: [video(720, 'VP9')] }, editing, tools)).toMatchObject({ quality: 720, videoCodec: 'H.264' });
  });
  it('se reconnaissent', () => {
    const choice = apply(media, mine, tools);
    expect(matches(media, mine, choice, { embed: true, subtitles: true }, tools)).toBe(true);
    expect(matches(media, mine, choice, { embed: false, subtitles: true }, tools)).toBe(false);
    expect(matches(media, mine, choice, { embed: true, subtitles: false }, tools)).toBe(false);
    expect(matches(media, mine, { ...choice, quality: 2160 }, { embed: true, subtitles: true }, tools)).toBe(false);
    expect(matches({ ...media, subtitles: [] }, mine, choice, { embed: true, subtitles: false }, tools)).toBe(true);
    // Pour l'audio seul, la qualité d'image ne compte pas.
    expect(matches(media, car, { ...apply(media, car, tools), quality: 2160 }, { embed: true, subtitles: false }, tools)).toBe(true);
  });
  it('se remplacent par leur nom', () => {
    expect(withPreset([mine], { ...mine, name: ' télé ', quality: 720 })).toEqual([{ ...mine, name: 'télé', quality: 720 }]);
    expect(withPreset([mine], car)).toHaveLength(2);
    expect([isBuiltIn(' mp3 VOITURE '), isBuiltIn('Télé')]).toEqual([true, false]);
  });
  it('se décrivent', () => {
    expect([car, mine, { ...mine, kind: 'video' as const }].map(describe)).toEqual(['Audio seul, MP3', '1080p au maximum, H.264 et AAC', '1080p au maximum, H.264, sans le son']);
  });
});
