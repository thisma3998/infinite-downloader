import { describe, expect, it } from 'vitest';
import type { Converters, LocalFile, Preset } from '../src/core/backend';
import { applyPreset, planBatch, planFile, presetMatches, START, targetBitrate, toLocalRequest, toPreset, type LocalChoice } from '../src/core/local';
import { builtIn, describe as describePreset } from '../src/core/presets';

const tools: Converters = {
  video: [{ codec: 'H.264', gpu: true, need: 2.2 }, { codec: 'H.265', gpu: true, need: 1.6 }, { codec: 'AV1', gpu: true, need: 1.6 }, { codec: 'VP9', gpu: false, need: 1.7 }],
  audio: [{ codec: 'AAC', kbps: 256 }, { codec: 'Opus', kbps: 160 }, { codec: 'MP3', kbps: 240 }, { codec: 'FLAC', kbps: 900 }, { codec: 'WAV', kbps: 1536 }],
};
const file = (name: string, codec: string | null, audio: string | null, quality = 1080, bitrate = 6e6): LocalFile => ({
  path: `C:\\V\\${name}`, name, dir: 'C:\\V', duration: 100, thumbnail: null, audio, size: codec ? (bitrate * 100) / 8 + 1e6 : 5e6,
  video: codec ? { codec, quality, pixels: ((quality * 16) / 9) * quality, fps: 30, bitrate } : null,
});
const film = file('Film.mkv', 'H.264', 'AC-3');
const phone = file('Tel.mov', 'H.265', 'AAC', 2160, 40e6);
const done = file('Fini.mp4', 'H.265', 'AAC');
const song = file('Musique.flac', null, 'FLAC');
const choice = (patch: Partial<LocalChoice> = {}): LocalChoice => ({ ...START, ...patch });
const plan = (f: LocalFile, patch: Partial<LocalChoice> = {}, beside = true) => planFile(f, choice(patch), tools, beside)!;

describe('ce qui change pour chaque fichier', () => {
  it('ne convertit que le nécessaire', () => {
    expect(plan(film)).toMatchObject({ convertVideo: 'H.265', convertAudio: 'AAC', ext: 'mp4', useless: false });
    expect(plan(phone)).toMatchObject({ convertVideo: null, convertAudio: null, ext: 'mp4', useless: false });
    expect(plan(phone, { quality: 1080 })).toMatchObject({ convertVideo: 'H.265', quality: 1080 });
    expect(plan(film, { videoCodec: null, audioCodec: null, light: true })).toMatchObject({ convertVideo: 'H.264', convertAudio: null });
  });
  it('laisse un fichier déjà bon, sauf si on le veut ailleurs', () => {
    expect(plan(done).useless).toBe(true);
    expect(plan(done, {}, false).useless).toBe(false);
    expect(plan(done, { clip: { start: 0, end: 9 } }).useless).toBe(false);
    expect(plan(done, { kind: 'video' }).useless).toBe(false);
  });
  it('traite une musique comme une musique', () => {
    expect(plan(song)).toMatchObject({ kind: 'audio', convertVideo: null, convertAudio: 'AAC', ext: 'm4a', quality: null });
    expect(planFile(song, choice({ kind: 'video' }), tools, true)).toBeNull();
    expect(planFile(file('Muet.mp4', 'H.264', null), choice({ kind: 'audio' }), tools, true)).toBeNull();
  });
  it('choisit un conteneur qui accepte le contenu', () => {
    expect(plan(film, { videoCodec: null, audioCodec: null }).ext).toBe('mp4');
    expect(plan(file('Dvd.mpg', 'MPEG-2', 'MP2'), { videoCodec: null, audioCodec: null }).ext).toBe('mkv');
    expect(plan(film, { videoCodec: 'VP9' }).ext).toBe('mkv');
    expect(plan(film, { kind: 'audio', audioCodec: null }).ext).toBe('mka');
  });
  it('remplace un codec que personne ne réécrit', () => {
    expect(plan(file('Dvd.mpg', 'MPEG-2', 'MP2'), { videoCodec: null, light: true }).convertVideo).toBe('H.264');
  });
});

describe('débit', () => {
  const rate = (f: LocalFile, codec: string, limit: number | null = null, light = false) => targetBitrate(f.video!, codec, limit, light, tools) / 1e6;
  it('ne grossit jamais vers un codec aussi bon', () => {
    expect(rate(film, 'H.265')).toBeCloseTo(5.4);
    expect(rate(film, 'H.264')).toBeCloseTo(5.4);
  });
  it('plafonne une caméra', () => {
    expect(rate(file('Cam.mp4', 'H.264', 'AAC', 1080, 100e6), 'H.265')).toBeCloseTo(9.6, 1);
    expect(rate(phone, 'H.264', 1080)).toBeCloseTo(13.2, 1);
  });
  it('allège vraiment', () => {
    expect(rate(film, 'H.265', null, true)).toBeCloseTo(3);
    expect(rate(file('Cam.mp4', 'H.264', 'AAC', 1080, 100e6), 'H.265', null, true)).toBeCloseTo(5.3, 1);
  });
});

describe('ensemble', () => {
  const recap = (files: LocalFile[], patch: Partial<LocalChoice> = {}) => planBatch(files, choice(patch), tools, true).recap;
  it('explique le résultat', () => {
    expect(recap([film, phone, file('Studio.mp4', 'H.264', 'AAC')])).toBe(
      "3 fichiers MP4. L'image est convertie en H.265 par la carte graphique, sauf pour le fichier déjà au bon format, copié sans perte. Le son passe en AAC quand il ne l'est pas déjà. Tes originaux restent intacts.");
    expect(recap([film], { kind: 'audio', audioCodec: 'MP3' })).toBe('Un fichier MP3. Le son passe en MP3. Tes originaux restent intacts.');
    expect(recap([film], { videoCodec: 'VP9' })).toContain('par le processeur');
    expect(recap([])).toBe('Ajoute au moins un fichier.');
  });
  it('dit ce qui est laissé de côté', () => {
    expect(planBatch([film, done], choice(), tools, true)).toMatchObject({ todo: { length: 1 } });
    expect(recap([film, done])).toContain('Un fichier est déjà au bon format : il est laissé de côté.');
    expect(recap([done])).toContain('Rien à convertir');
    expect(recap([film, song], { kind: 'video' })).toContain('Un fichier sans image : il est laissé de côté.');
    expect(recap([song], { kind: 'video' })).toBe('Un fichier sans image : il est laissé de côté.');
  });
  it('estime la taille', () => {
    expect(planBatch([phone], choice(), tools, true).size).toBeCloseTo(phone.size);
    expect(planBatch([song], choice({ audioCodec: 'MP3' }), tools, true).size).toBeCloseTo(3e6);
    expect(planBatch([song], choice({ audioCodec: 'MP3', clip: { start: 0, end: 50 } }), tools, true).size).toBeCloseTo(1.5e6);
  });
});

it('demande envoyée', () => {
  const c = choice({ quality: 720 });
  expect(toLocalRequest(film, planFile(film, c, tools, true)!, c, null)).toMatchObject({
    url: 'C:\\V\\Film.mkv', source: 'local', dir: 'C:\\V', videoFormat: 'local', audioFormat: 'local', maxQuality: 720,
    label: 'Ton fichier, converti en MP4, 720p, H.265 et AAC',
  });
  const copy = choice({ clip: { start: 1, end: 5 } });
  expect(toLocalRequest(phone, planFile(phone, copy, tools, true)!, copy, 'D:\\S')).toMatchObject({
    dir: 'D:\\S', maxQuality: null, videoBitrate: null, label: 'Ton fichier, copié en MP4, 2160p, H.265 et AAC, extrait',
  });
});

it('préréglages', () => {
  const [car, editing] = builtIn() as [Preset, Preset];
  expect(applyPreset(car, START)).toMatchObject({ kind: 'audio', audioCodec: 'MP3' });
  expect(applyPreset(editing, START)).toMatchObject({ kind: 'both', quality: null, videoCodec: 'H.264', audioCodec: 'AAC' });
  expect(presetMatches(editing, applyPreset(editing, START))).toBe(true);
  expect(presetMatches(editing, START)).toBe(false);
  const same = toPreset('Copie', choice({ videoCodec: null, audioCodec: null }));
  expect(presetMatches(same, applyPreset(same, START))).toBe(true);
  expect(describePreset(same)).toBe("Meilleure qualité, codecs d'origine");
});
