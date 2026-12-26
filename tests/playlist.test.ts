import { describe, expect, it } from 'vitest';
import { batchState, highlights, partState } from '../src/core/batch';
import type { Converters, Job, Playlist, PlaylistEntry, Rule } from '../src/core/backend';
import { builtIn } from '../src/core/presets';
import {
  arrange, defaultRule, estimate, example, firstChoice, folderName, fromPreset, headline, isPreset, likelyExt, note, qualityChoices, recap, ruleLabel, toPreset,
} from '../src/core/playlist';

const tools: Converters = {
  video: [{ codec: 'H.264', gpu: true, need: 2 }, { codec: 'H.265', gpu: true, need: 1.2 }],
  audio: [{ codec: 'AAC', kbps: 256 }, { codec: 'MP3', kbps: 245 }],
};
const entry = (number: number, more: Partial<PlaylistEntry> = {}): PlaylistEntry => ({
  url: `https://www.youtube.com/watch?v=${String(number).padStart(11, 'a')}`, title: `Titre ${number}`, author: 'Chaîne', duration: 200,
  thumbnail: null, available: true, number, state: 'new', ...more,
});
const list = (entries: PlaylistEntry[], known = false): Playlist => ({
  url: 'https://www.youtube.com/playlist?list=PL1', provider: 'youtube', title: 'Route', author: null, thumbnail: null, entries,
  known: known ? { id: 1, rule: mp3, folder: 'C:\\Route', width: 3, followed: true, auto: false, taken: 2, checkedAt: null } : null,
});
const mp3: Rule = { kind: 'audio', maxQuality: 1080, videoCodec: null, audioCodec: 'MP3', embed: true, number: true };

describe('choix des vidéos', () => {
  const known = list([entry(1, { state: 'here' }), entry(2, { state: 'skipped' }), entry(3, { available: false }), entry(4), entry(5, { state: 'gone' })], true);

  it('coche tout la première fois, sauf les indisponibles', () => {
    expect(firstChoice(list([entry(1), entry(2, { available: false }), entry(3)])).size).toBe(2);
  });
  it('ne coche ensuite que les nouvelles', () => {
    expect([...firstChoice(known)]).toEqual([entry(4).url]);
    expect(known.entries.map((e) => note(e, true))).toEqual(['Déjà là', '', 'Indisponible', 'Nouvelle', 'Fichier absent']);
    expect(note(entry(1), false)).toBe('');
  });
  it('montre les nouveautés en premier', () => {
    expect(arrange(known, 'order', '').map((e) => e.number)).toEqual([4, 1, 2, 3, 5]);
    expect(arrange(known, 'order', 'titre').map((e) => e.number)).toEqual([1, 2, 3, 4, 5]);
  });
  it('trie et cherche sans toucher à la playlist', () => {
    const songs = list([entry(1, { title: 'Écho', duration: 90 }), entry(2, { title: 'Zoo', author: 'ABBA' }), entry(3, { title: 'Aube' })]);
    expect(arrange(songs, 'title', '').map((e) => e.number)).toEqual([3, 1, 2]);
    expect(arrange(songs, 'author', '').map((e) => e.number)).toEqual([2, 1, 3]);
    expect(arrange(songs, 'length', '')[0]!.number).toBe(1);
    expect(arrange(songs, 'order', 'abba').map((e) => e.number)).toEqual([2]);
    expect(songs.entries.map((e) => e.number)).toEqual([1, 2, 3]);
  });
});

describe('format', () => {
  it('part du préréglage pour la voiture', () => {
    expect(defaultRule(tools)).toEqual(mp3);
    expect(isPreset(builtIn()[0]!, mp3, tools)).toBe(true);
    expect(isPreset(builtIn()[1]!, mp3, tools)).toBe(false);
  });
  it('reconnaît « Montage » et un codec inconnu', () => {
    const rule = fromPreset(builtIn()[1]!, tools);
    expect(rule).toMatchObject({ kind: 'both', maxQuality: null, videoCodec: 'H.264', audioCodec: 'AAC', embed: false });
    expect(fromPreset({ ...builtIn()[1]!, videoCodec: 'AV1 HDR' }, tools).videoCodec).toBeNull();
    expect(isPreset(toPreset(rule, 'Test'), rule, tools)).toBe(true);
  });
  it('garde une qualité venue d’un préréglage', () => {
    expect(qualityChoices({ ...mp3, maxQuality: 1440 })).toEqual([null, 2160, 1440, 1080, 720, 480]);
  });
  it('devine l’extension seulement quand elle est sûre', () => {
    expect(likelyExt(mp3)).toBe('mp3');
    expect(likelyExt({ ...mp3, audioCodec: null })).toBeNull();
    expect(likelyExt({ ...mp3, kind: 'both', videoCodec: 'H.264', audioCodec: 'AAC' })).toBe('mp4');
    expect(likelyExt({ ...mp3, kind: 'both', videoCodec: 'VP9', audioCodec: 'AAC' })).toBe('mkv');
    expect(likelyExt({ ...mp3, kind: 'both', videoCodec: 'H.264', audioCodec: null })).toBeNull();
  });
  it('nomme la règle comme Rust', () => {
    expect(ruleLabel(mp3)).toBe('MP3');
    expect(ruleLabel({ ...mp3, kind: 'both', maxQuality: null, audioCodec: null })).toBe("Meilleure qualité, codecs d'origine");
  });
});

describe('textes', () => {
  const many = (n: number) => Array.from({ length: n }, (_, i) => entry(i + 1));
  it('résume la playlist', () => {
    expect(headline(list(many(18)), 'YouTube')).toBe('18 vidéos, 1 h 00, sur YouTube');
    expect(headline(list([entry(1, { state: 'here' }), entry(2)], true), 'YouTube')).toBe('1 nouvelle vidéo, 2 en tout');
    expect(headline(list([entry(1, { state: 'here' })], true), 'YouTube')).toBe('Aucune nouveauté, 1 vidéo');
  });
  it('annonce la durée due au rythme de YouTube', () => {
    expect(recap(0, mp3, 'youtube')).toBe('Coche au moins une vidéo.');
    expect(recap(1, mp3, 'youtube')).toBe('Un fichier MP3.');
    expect(recap(316, mp3, 'youtube')).toContain('au moins 1 h 14.');
    expect(recap(316, mp3, 'vimeo')).not.toContain('Durée prévue');
  });
  it('estime la taille, même sans toutes les durées', () => {
    expect(estimate([entry(1), entry(2, { duration: null })], mp3, tools)).toBeCloseTo((400 * 245_000) / 8);
    expect(estimate([entry(1, { duration: null })], mp3, tools)).toBeNull();
    // H.264 fourni par le site en 720p, à convertir au-delà de 1080p.
    const film: Rule = { ...mp3, kind: 'video', videoCodec: 'H.264', maxQuality: 720 };
    expect(estimate([entry(1)], film, tools)).toBeCloseTo((200 * 900_000) / 8);
    expect(estimate([entry(1)], { ...film, maxQuality: null }, tools)).toBeCloseTo((200 * 12_000_000) / 8);
  });
  it('montre un exemple de nom', () => {
    expect(example(entry(7, { title: 'A/B' }), list(many(95)), mp3)).toBe('007 A-B.mp3');
    expect(example(entry(7), list(many(9)), { ...mp3, audioCodec: null })).toBe('07 Titre 7');
    expect(folderName('Mix: été...')).toBe('Mix- été');
  });
});

describe('avancement', () => {
  const now = new Date(2026, 11, 26, 16, 0);
  const later = new Date(2026, 11, 26, 16, 20);
  const job = (id: number, status: Job['status'], more: Partial<Job> = {}) =>
    ({ ...entry(id), id, status, percent: 40, converted: 0, size: status === 'done' ? 5e6 : null, phase: 'downloading', error: null, ...more }) as unknown as Job;
  const batch = (...groups: [Job['status'], number][]) => {
    let id = 0;
    return groups.flatMap(([status, n]) => Array.from({ length: n }, () => job(++id, status)));
  };

  it('compte les vidéos et le temps restant', () => {
    expect(batchState(batch(['done', 124], ['running', 2], ['waiting', 190]), null, now)).toEqual({ text: '124 sur 316, encore 48 min', tone: 'active', action: 'pause', files: 124 });
    expect(batchState(batch(['done', 1], ['running', 1], ['waiting', 2]), null, now).text).toBe('1 sur 4');
    // Les 20 premières partent sans attendre : seules les 10 autres comptent.
    expect(batchState(batch(['done', 2], ['waiting', 28]), null, now).text).toBe('2 sur 30, encore 3 min');
  });
  it('annonce la reprise pendant une pause de YouTube', () => {
    expect(batchState(batch(['done', 3], ['waiting', 9]), later, now).text).toBe("3 sur 12, en pause jusqu'à 16:20");
    expect(partState(job(1, 'waiting'), later, now).text).toBe('Reprend à 16:20');
    expect(partState(job(1, 'waiting', { url: 'https://vimeo.com/1' }), later, now).text).toBe('En attente');
  });
  it('propose de reprendre ce qui a échoué', () => {
    expect(batchState(batch(['done', 3], ['error', 2]), null, now)).toEqual({ text: 'Terminé, 3 fichiers, 15 Mo, 2 en erreur', tone: 'bad', action: 'retry', files: 3 });
    expect(batchState(batch(['done', 1], ['paused', 2]), null, now)).toMatchObject({ text: 'En pause, 1 sur 3', action: 'resume' });
    expect(batchState(batch(['done', 1]), null, now)).toMatchObject({ text: 'Terminé, 1 fichier, 5 Mo', action: 'none' });
  });
  it('résume une longue playlist autour de la vidéo en cours', () => {
    expect(highlights(batch(['done', 100], ['running', 2], ['waiting', 50])).map((j) => j.id)).toEqual([99, 100, 101, 102, 103, 104]);
    expect(highlights(batch(['done', 100])).length).toBe(5);
    expect(highlights(batch(['done', 8])).length).toBe(8);
  });
});
