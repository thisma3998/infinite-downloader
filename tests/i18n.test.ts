import { readdirSync, readFileSync } from 'node:fs';
import { afterEach, describe, expect, it } from 'vitest';
import type { Rule } from '../src/core/backend';
import { setLanguage, t } from '../src/core/i18n';
import { recap, ruleLabel } from '../src/core/playlist';
import { builtIn } from '../src/core/presets';
import { ago, clock, remaining, size, span } from '../src/core/text';
import { readClip } from '../src/core/time';
import { en } from '../src/locales/en';
import { fr } from '../src/locales/fr';

const root = new URL('../', import.meta.url);
const list = (dir: string, ext: string) => (readdirSync(new URL(dir, root), { recursive: true }) as string[]).filter((f) => f.endsWith(ext)).map((f) => dir + f.replaceAll('\\', '/'));
const read = (file: string) => readFileSync(new URL(file, root), 'utf8');

afterEach(() => setLanguage('fr'));

describe('anglais', () => {
  it('nombres, tailles et durées', () => {
    setLanguage('en');
    expect([1500, 2.54e6, 1.84e9].map(size)).toEqual(['2 KB', '2.5 MB', '1.8 GB']);
    expect([span(4440), remaining(3720), clock(187)]).toEqual(['1 h 14', '1 h 2 min', '3:07']);
    expect(ago(new Date(2026, 11, 26, 14, 2), new Date(2026, 11, 26, 15, 0))).toBe('today at 14:02');
    expect(readClip('9', '3', null)).toBe('The end must come after the start.');
  });

  it('formats et playlists', () => {
    setLanguage('en');
    const rule: Rule = { kind: 'both', maxQuality: 1080, videoCodec: 'H.264', audioCodec: 'AAC', embed: true, number: true };
    expect(ruleLabel(rule)).toBe('up to 1080p, H.264 and AAC');
    expect(recap(30, rule, 'youtube')).toContain('30 MP4 files, numbered in playlist order.');
    expect(recap(1, rule, 'vimeo')).toContain('One MP4 file.');
    expect(builtIn().map((p) => p.name)).toEqual(['MP3 for the car', 'Video editing']);
  });

  it('pluriels', () => {
    expect([0, 1, 2].map(en.queue.fileCount)).toEqual(['0 files', '1 file', '2 files']);
    expect([0, 1, 2].map(fr.queue.fileCount)).toEqual(['0 fichier', '1 fichier', '2 fichiers']);
    expect([1, 3].map((n) => en.files.result(n, 'MP4'))).toEqual(['One MP4 file.', '3 MP4 files.']);
  });
});

describe('traductions', () => {
  /** Tous les textes d'une langue, fonctions comprises, avec leur chemin. */
  const texts = (value: unknown, path = ''): [string, string][] => {
    if (typeof value === 'string') return [[path, value]];
    if (typeof value === 'function') return [[path, String((value as (...args: unknown[]) => unknown)(...Array.from({ length: value.length }, () => 2)))]];
    return Object.entries(value as object).flatMap(([key, inner]) => texts(inner, path ? `${path}.${key}` : key));
  };

  it('aucun texte vide, et rien de français en anglais', () => {
    const allowed = ['files.unreadable'];
    const model = Object.keys(Object.fromEntries(texts({ ...fr, files: { ...fr.files, unreadable: '' } })));
    const english = texts({ ...en, files: { ...en.files, unreadable: '' } });
    expect(english.map(([key]) => key).sort()).toEqual(model.sort());
    for (const [key, text] of english) {
      if (!allowed.includes(key)) expect(text, key).not.toBe('');
      expect(text, key).not.toMatch(/[éèêàçùôîû«»]/i);
    }
  });

  it('aucun texte affiché hors des fichiers de langue', () => {
    const quoted = /(["'`])(?:(?!\1).)*[éèêàçùôîûÉÀ](?:(?!\1).)*\1/;
    const code = (text: string) => text.split(/^#\[cfg\(test\)\]/m)[0]!.split('\n').filter((line) => !/^\s*(\/\/|\/?\*)|eprintln!|\.expect\(/.test(line));
    const found = [...list('src/', '.ts'), ...list('src-tauri/src/', '.rs')]
      .filter((file) => !file.includes('/locales/'))
      .flatMap((file) => code(read(file)).filter((line) => quoted.test(line) && !line.includes("'Français'")).map((line) => `${file} : ${line.trim()}`));
    expect(found).toEqual([]);
  });

  it('la langue change pour de bon', () => {
    setLanguage('en');
    expect(t.nav.settings).toBe('Settings');
    setLanguage('fr');
    expect(t.nav.settings).toBe('Réglages');
  });
});
