// Télécharge les moteurs dans src-tauri/engines, à des versions figées et vérifiées.
// Pour en changer : mettre à jour l'adresse et l'empreinte SHA-256 affichée sur la page GitHub de la version.
import { createHash } from 'node:crypto';
import { execFileSync } from 'node:child_process';
import { cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

const ENGINES = [
  {
    // Version décompressée : elle démarre deux fois plus vite que l'exécutable unique
    // et ne laisse pas de copie dans le dossier temporaire quand on l'arrête.
    name: 'yt-dlp', version: '2026.12.12 win',
    url: 'https://github.com/yt-dlp/yt-dlp/releases/download/2026.12.12/yt-dlp_win.zip',
    sha256: '838224680e56894d2873fad6441c29a6f52641d96f7ecfd03dd3c799be53a9d7',
    folder: 'yt-dlp',
  },
  {
    name: 'Deno', version: '2.9.10',
    url: 'https://github.com/denoland/deno/releases/download/v2.9.10/deno-x86_64-pc-windows-msvc.zip',
    sha256: 'a450f28de01bcad49005eb4a1963883e871c19a0a1f642292882e5d079f3482d',
    files: ['deno.exe'],
  },
  {
    name: 'FFmpeg', version: 'n9.1-7-gb19b76de55',
    url: 'https://github.com/BtbN/FFmpeg-Builds/releases/download/autobuild-2026-11-30-12-45/ffmpeg-n9.1-7-gb19b76de55-win64-gpl-shared-9.1.zip',
    sha256: '65b78c3dd8e2885e1ac98f8ff39ae04fde4d88e9373fe30f24b87a4644ff3df4',
    files: ['ffmpeg.exe', 'ffprobe.exe', /\.dll$/, 'LICENSE.txt'],
  },
];

const target = fileURLToPath(new URL('../src-tauri/engines/', import.meta.url));
const stampFile = join(target, 'versions.json');
const wanted = JSON.stringify(ENGINES.map((e) => [e.name, e.version, e.sha256]));

if (existsSync(stampFile) && readFileSync(stampFile, 'utf8') === wanted) {
  console.log('Moteurs déjà à jour.');
  process.exit(0);
}
rmSync(target, { recursive: true, force: true });
mkdirSync(target, { recursive: true });

for (const engine of ENGINES) {
  process.stdout.write(`${engine.name} ${engine.version}… `);
  const response = await fetch(engine.url);
  if (!response.ok) throw new Error(`${engine.name} : réponse ${response.status}`);
  const data = Buffer.from(await response.arrayBuffer());
  const hash = createHash('sha256').update(data).digest('hex');
  if (hash !== engine.sha256) throw new Error(`${engine.name} : empreinte inattendue (${hash})`);

  const temp = mkdtempSync(join(tmpdir(), 'engine-'));
  try {
    const zip = join(temp, 'archive.zip');
    writeFileSync(zip, data);
    // tar de Windows sait lire les archives zip.
    execFileSync(join(process.env.SystemRoot, 'System32', 'tar.exe'), ['-xf', zip, '-C', temp]);
    rmSync(zip);
    if (engine.folder) cpSync(temp, join(target, engine.folder), { recursive: true });
    else copyFiles(temp, engine);
  } finally {
    rmSync(temp, { recursive: true, force: true });
  }
  console.log(`ok (${Math.round(data.length / 1e6)} Mo)`);
}
writeFileSync(stampFile, wanted);

function copyFiles(from, engine) {
  const found = readdirSync(from, { recursive: true, withFileTypes: true }).filter(
    (f) => f.isFile() && engine.files.some((w) => (w instanceof RegExp ? w.test(f.name) : w === f.name)),
  );
  for (const file of found) {
    const name = file.name === 'LICENSE.txt' ? `LICENSE-${engine.name}.txt` : file.name;
    cpSync(join(file.parentPath, file.name), join(target, name));
  }
}
