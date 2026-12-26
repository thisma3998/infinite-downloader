import { describe, expect, it } from 'vitest';
import type { Converters, Media, VideoOption } from '../src/core/backend';
import { audioCodecs, kinds, NO_EXTRAS, plan, preferredTrack, qualities, settle, toRequest, trackName, videoCodecs, type Choice, type Extras } from '../src/core/format';

const video = (quality: number, codec: string, formatId: string, more: Partial<VideoOption> = {}): VideoOption => ({
  quality, codec, formatId, fps: 30, hdr: false, size: 100e6, detail: 100e6, hasAudio: false, ...more,
});
const tools: Converters = {
  video: [
    { codec: 'H.264', gpu: true, need: 2.2 }, { codec: 'H.265', gpu: true, need: 1.6 },
    { codec: 'AV1', gpu: true, need: 1.6 }, { codec: 'VP9', gpu: false, need: 1.7 },
  ],
  audio: [{ codec: 'AAC', kbps: 256 }, { codec: 'Opus', kbps: 160 }, { codec: 'MP3', kbps: 240 }, { codec: 'FLAC', kbps: 900 }, { codec: 'WAV', kbps: 1536 }],
};
const media: Media = {
  url: 'https://www.youtube.com/watch?v=aqz-KE-bpKQ', provider: 'youtube', source: 'page', title: 'Titre', author: 'Auteur',
  duration: 100, thumbnail: null, uploadDate: '20251225', subtitles: [], chapters: [],
  videos: [
    video(2160, 'AV1', '401'), video(2160, 'AV1', '701', { hdr: true, detail: 900e6 }), video(2160, 'VP9', '315', { detail: 150e6 }),
    video(1080, 'AV1', '399'), video(1080, 'H.264', '299'), video(144, 'VP9', '278'),
  ],
  audios: [{ formatId: '251', codec: 'Opus', bitrate: 129, size: 10e6 }, { formatId: '140', codec: 'AAC', bitrate: 130, size: 11e6 }],
};
const choose = (patch: Partial<Choice>, from = media) => settle(from, patch, tools);
const of = (patch: Partial<Choice>, extras: Partial<Extras> = {}) => plan(media, choose(patch), tools, { ...NO_EXTRAS, ...extras });

describe('choix du format', () => {
  it('propose 1080p et les codecs d\'origine par défaut', () => {
    expect(choose({})).toEqual({ kind: 'both', quality: 1080, videoCodec: 'AV1', audioCodec: 'Opus' });
    expect(of({})).toMatchObject({ convertVideo: null, convertAudio: null });
  });
  it('descend à la qualité inférieure la plus proche', () => {
    expect(choose({}, { ...media, videos: [video(720, 'H.264', '1'), video(480, 'H.264', '2')] }).quality).toBe(720);
    expect(choose({}, { ...media, videos: [video(2160, 'VP9', '1')] }).quality).toBe(2160);
  });
  it('sépare les codecs fournis de ceux à convertir', () => {
    expect(qualities(media)).toEqual([2160, 1080, 144]);
    expect(videoCodecs(media, 2160, tools)).toEqual({ original: ['AV1', 'AV1 HDR', 'VP9'], converted: ['H.264', 'H.265'] });
    expect(audioCodecs(media, tools)).toEqual({ original: ['Opus', 'AAC'], converted: ['MP3', 'FLAC', 'WAV'] });
    expect(audioCodecs({ ...media, audios: [] }, tools).converted).toEqual([]);
  });
  it('évite la conversion dès que le site fournit le codec voulu', () => {
    expect(of({ quality: 1080, videoCodec: 'H.264' })).toMatchObject({ convertVideo: null, video: { formatId: '299' } });
    expect(of({ quality: 2160, videoCodec: 'H.264' }).convertVideo).toBe('H.264');
  });
  it('convertit depuis le flux le plus riche, sans HDR', () => {
    expect(of({ quality: 2160, videoCodec: 'H.265' }).video?.formatId).toBe('315');
    const hdrOnly = { ...media, videos: [video(2160, 'VP9', '337', { hdr: true })] };
    expect(plan(hdrOnly, choose({ videoCodec: 'H.265' }, hdrOnly), tools)).toMatchObject({ convertVideo: 'H.265', video: { formatId: '337' } });
  });
});

describe('fichier obtenu', () => {
  it.each<[Partial<Choice>, string]>([
    [{ videoCodec: 'AV1', audioCodec: 'Opus' }, 'mkv'],
    [{ videoCodec: 'H.264', audioCodec: 'AAC' }, 'mp4'],
    [{ videoCodec: 'H.265', audioCodec: 'MP3' }, 'mp4'],
    [{ videoCodec: 'H.265', audioCodec: 'FLAC' }, 'mkv'],
    [{ kind: 'video', videoCodec: 'H.264' }, 'mp4'],
    [{ kind: 'video', quality: 144 }, 'mkv'],
    [{ kind: 'audio', audioCodec: 'Opus' }, 'opus'],
    [{ kind: 'audio', audioCodec: 'AAC' }, 'm4a'],
    [{ kind: 'audio', audioCodec: 'MP3' }, 'mp3'],
    [{ kind: 'audio', audioCodec: 'WAV' }, 'wav'],
  ])('%o donne %s', (patch, ext) => {
    expect(of(patch).ext).toBe(ext);
  });
  it('estime la taille', () => {
    expect(of({}).size).toBe(110e6);
    expect(of({ quality: 2160, videoCodec: 'H.265' }).size).toBeCloseTo(150e6 * 1.6 + 10e6);
    expect(of({ kind: 'audio', audioCodec: 'MP3' }).size).toBeCloseTo(3e6);
    expect(of({}, { clip: { start: 10, end: 20 } }).size).toBeCloseTo(11e6);
    const quiet = { ...media, audios: [{ ...media.audios[0]!, size: null }] };
    expect(plan(quiet, choose({}, quiet), tools).size).toBe(100e6);
    expect(plan(quiet, choose({ kind: 'audio' }, quiet), tools).size).toBeNull();
  });
  it('explique ce qui sera converti', () => {
    expect(of({ quality: 2160, videoCodec: 'H.265' }).recap).toContain('convertie en H.265 par la carte graphique. Le son reste en Opus');
    expect(of({ quality: 1080, videoCodec: 'VP9' }).recap).toContain('par le processeur');
    expect(of({ kind: 'audio', audioCodec: 'FLAC' }).recap).toContain('sans meilleure qualité');
    expect(of({}, { clip: { start: 1, end: 9 } }).recap).toContain('quelques secondes plus tôt');
    expect(of({ videoCodec: 'H.265' }, { clip: { start: 1, end: 9 } }).recap).not.toContain('plus tôt');
  });
  it('décrit la demande envoyée', () => {
    const request = (patch: Partial<Choice>, extras: Partial<Extras> = {}) => toRequest(media, choose(patch), tools, { ...NO_EXTRAS, ...extras }, 'C:\\V');
    expect(request({})).toMatchObject({ videoFormat: '399', audioFormat: '251', ext: 'mkv', label: 'MKV, 1080p, AV1 et Opus' });
    expect(request({ videoCodec: 'H.265', audioCodec: 'AAC' })).toMatchObject({ convertVideo: 'H.265', convertAudio: null, audioFormat: '140', label: 'MP4, 1080p, H.265 et AAC' });
    const track = { lang: 'fr', auto: false };
    expect(request({ kind: 'audio', audioCodec: 'MP3' }, { subtitles: track, clip: { start: 0, end: 10 } }))
      .toMatchObject({ videoFormat: null, audioFormat: '251', convertAudio: 'MP3', subtitles: null, audioSize: 1e6, label: 'MP3, audio seul, extrait' });
    expect(request({ kind: 'video' }).label).toBe('MP4, 1080p, AV1, sans le son');
  });
  it('un flux qui contient déjà le son se suffit', () => {
    const mixed: Media = { ...media, videos: [video(720, 'H.264', '22', { hasAudio: true })], audios: [] };
    expect(kinds(mixed)).toEqual(['both']);
    expect(plan(mixed, choose({}, mixed), tools)).toMatchObject({ audio: null, ext: 'mp4', label: 'MP4, 720p, H.264' });
  });
});

describe('chapitres', () => {
  const concert: Media = { ...media, chapters: [{ title: 'Un', start: 0, end: 20 }, { title: 'Deux', start: 20, end: 50 }, { title: 'Trois', start: 50, end: 100 }] };
  const split = (patch: Partial<Choice>, numbers: number[] | null, extras: Partial<Extras> = {}) =>
    plan(concert, choose(patch, concert), tools, { ...NO_EXTRAS, embed: true, split: numbers, ...extras });
  it('un fichier chacun, seulement ceux qui sont cochés', () => {
    const album = split({ kind: 'audio', audioCodec: 'MP3' }, [1, 2]);
    expect(album).toMatchObject({ ext: 'mp3', label: 'MP3, 2 chapitres' });
    expect(album.size).toBeCloseTo(1.5e6);
    expect(album.recap).toBe('2 fichiers MP3, dans un dossier au nom de la vidéo. Le son est converti en MP3. Titres, numéros et pochette sont remplis, comme pour un album.');
    expect(split({}, []).recap).toBe('Coche au moins un chapitre.');
    expect(split({}, [3]).label).toBe('MKV, 1080p, AV1 et Opus, 1 chapitre');
    expect(split({}, [3]).recap).toContain('quelques secondes plus tôt');
  });
  it('sinon, des repères dans le fichier', () => {
    expect(split({}, null).recap).toContain('Les 3 chapitres restent comme repères');
    expect(split({}, null, { embed: false }).recap).not.toContain('repères');
    expect(split({}, null, { clip: { start: 0, end: 9 } }).recap).not.toContain('repères');
  });
  it('la demande contient tous les chapitres et les numéros voulus', () => {
    const request = toRequest(concert, choose({}, concert), tools, { ...NO_EXTRAS, split: [2, 3] }, 'C:\\V');
    expect(request).toMatchObject({ split: [2, 3], videoSize: 100e6 });
    expect(request.chapters).toHaveLength(3);
  });
});

describe('sous-titres', () => {
  const tracks = [{ lang: 'de', auto: false }, { lang: 'en-orig', auto: true }, { lang: 'fr', auto: true }];
  it('noms lisibles', () => {
    expect(tracks.map((t) => trackName(t, tracks))).toEqual(['Allemand', 'Anglais (automatique)', 'Français (traduction automatique)']);
  });
  it('préfère le français, puis l\'auteur', () => {
    expect(preferredTrack(tracks)?.lang).toBe('fr');
    expect(preferredTrack(tracks.slice(0, 2))?.lang).toBe('de');
    expect(preferredTrack([])).toBeNull();
  });
});
