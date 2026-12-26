import { readFileSync } from 'node:fs';
import { expect, it } from 'vitest';

const read = (path: string) => readFileSync(new URL(`../${path}`, import.meta.url), 'utf8');

it('la version est la même partout et possède sa note', () => {
  const { version } = JSON.parse(read('package.json')) as { version: string };
  expect(read('src-tauri/Cargo.toml')).toContain(`version = "${version}"`);
  expect(read('PATCHNOTES.md')).toContain(`**Version ${version}**`);
  expect(read('PATCHNOTES.en.md')).toContain(`**Version ${version}**`);
});
