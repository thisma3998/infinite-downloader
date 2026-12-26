import { readFileSync } from 'node:fs';
import { expect, it } from 'vitest';
import { DONATION, REPOSITORY } from '../src/core/project';

const read = (path: string) => readFileSync(new URL(`../${path}`, import.meta.url), 'utf8');

it('la version est la même partout et possède sa note', () => {
  const { version } = JSON.parse(read('package.json')) as { version: string };
  expect(read('src-tauri/Cargo.toml')).toContain(`version = "${version}"`);
  expect(read('PATCHNOTES.md')).toContain(`**Version ${version}**`);
  expect(read('PATCHNOTES.en.md')).toContain(`**Version ${version}**`);
});

it('les adresses ouvertes par l\'app sont autorisées, et celles-là seulement', () => {
  const { permissions } = JSON.parse(read('src-tauri/capabilities/default.json')) as { permissions: (string | { allow: { url: string }[] })[] };
  const allowed = permissions.flatMap((p) => (typeof p === 'string' ? [] : p.allow.map((a) => a.url)));
  expect(allowed).toEqual([`${REPOSITORY}/*`, DONATION]);
  expect(read('.github/FUNDING.yml')).toContain(DONATION);
  for (const file of ['README.md', 'README.en.md']) expect(read(file)).toContain(DONATION);
});
