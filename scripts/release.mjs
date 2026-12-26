// Fabrique et publie une version. Mode d'emploi : CONTRIBUTING.md.
//   npm run release   fabrique l'installateur, le place à la racine du projet, et prépare la publication
//   npm run publish   envoie sur GitHub ce que `npm run release` a préparé
import { spawnSync } from 'node:child_process';
import { copyFileSync, existsSync, mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { homedir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('..', import.meta.url));
const read = (file) => readFileSync(join(root, file), 'utf8');
const { version } = JSON.parse(read('package.json'));
const config = JSON.parse(read('src-tauri/tauri.conf.json'));
const repository = config.bundle.homepage.replace('https://github.com/', '');
const bundle = join(root, 'src-tauri/target/release/bundle/nsis');
const installer = `${config.productName}_${version}_x64-setup.exe`;
/** GitHub remplace les espaces par des points : autant choisir le nom nous-mêmes. */
const asset = installer.replaceAll(' ', '');
const outbox = join(root, 'src-tauri/target/release/publication');
/** Clé privée qui signe les mises à jour. Jamais dans le projet, jamais publiée. */
const key = process.env.UPDATE_KEY ?? join(homedir(), '.tauri', 'infinite-downloader.key');

function stop(message) {
  console.error(`\n${message}`);
  process.exit(1);
}
function run(command, args, env = {}) {
  const options = { cwd: root, stdio: 'inherit', env: { ...process.env, ...env } };
  // npm et npx sont des scripts : Windows ne les lance que par l'interpréteur de commandes.
  const { status } = command === 'gh' ? spawnSync(command, args, options) : spawnSync([command, ...args].join(' '), { ...options, shell: true });
  if (status !== 0) stop(`Échec : ${command} ${args.join(' ')}`);
}

/** Texte d'une version dans un fichier de notes, sans son titre de premier niveau. */
function notes(file) {
  const section = read(file).split(/^## /m).find((part) => part.includes(`**Version ${version}**`));
  if (!section) stop(`Aucune note pour la version ${version} dans ${file}.`);
  const [title, ...lines] = section.trim().split('\n');
  return `## ${title}\n${lines.join('\n')}`;
}

function build() {
  const signed = existsSync(key);
  if (!signed) console.warn(`Clé absente (${key}) : l'installateur est utilisable, mais ne pourra pas servir de mise à jour.`);
  run('npm', ['run', 'engines']);
  run('npm', ['test']);
  run('npx', ['tauri', 'build', ...(signed ? ['--config', 'src-tauri/tauri.release.conf.json'] : [])], {
    // Sans cela, le nom d'utilisateur de ce PC resterait lisible dans l'exécutable.
    CARGO_ENCODED_RUSTFLAGS: `--remap-path-prefix=${homedir()}=~`,
    ...(signed ? { TAURI_SIGNING_PRIVATE_KEY: key, TAURI_SIGNING_PRIVATE_KEY_PASSWORD: process.env.TAURI_SIGNING_PRIVATE_KEY_PASSWORD ?? '' } : {}),
  });

  // L'installateur le plus récent est toujours à la racine. L'ancien ne part qu'une fois le nouveau en place.
  copyFileSync(join(bundle, installer), join(root, installer));
  for (const file of readdirSync(root)) {
    if (file.startsWith(`${config.productName}_`) && file.endsWith('_x64-setup.exe') && file !== installer) rmSync(join(root, file));
  }
  console.log(`\nInstallateur à la racine : ${installer}`);
  if (!signed) return;

  rmSync(outbox, { recursive: true, force: true });
  mkdirSync(outbox, { recursive: true });
  copyFileSync(join(bundle, installer), join(outbox, asset));
  // Fichier lu par les apps installées pour savoir si une version est plus récente.
  const latest = {
    version,
    pub_date: new Date().toISOString(),
    platforms: {
      'windows-x86_64': {
        signature: readFileSync(join(bundle, `${installer}.sig`), 'utf8').trim(),
        url: `https://github.com/${repository}/releases/download/v${version}/${asset}`,
      },
    },
  };
  writeFileSync(join(outbox, 'latest.json'), JSON.stringify(latest, null, 2));
  writeFileSync(join(outbox, 'notes.md'), `${notes('PATCHNOTES.en.md')}\n\n---\n\n${notes('PATCHNOTES.md')}\n\n---\n\n${read('docs/RELEASE_FOOTER.md').trim()}\n`);
  console.log('Prête à publier : npm run publish');
}

function publish() {
  const files = [asset, 'latest.json'].map((file) => join(outbox, file));
  if (!files.every(existsSync) || JSON.parse(readFileSync(files[1], 'utf8')).version !== version) stop(`Lance d'abord « npm run release » pour la version ${version}.`);
  const git = (...args) => spawnSync('git', args, { cwd: root, encoding: 'utf8' }).stdout.trim();
  if (git('status', '--porcelain')) stop('Des changements ne sont pas enregistrés dans git.');
  if (git('rev-parse', 'HEAD') !== git('rev-parse', '@{upstream}')) stop("Envoie d'abord les commits : git push.");
  run('gh', ['release', 'create', `v${version}`, ...files, '--repo', repository, '--target', git('rev-parse', 'HEAD'), '--title', `Infinite Downloader ${version}`, '--notes-file', join(outbox, 'notes.md')]);
}

if (process.argv[2] === 'publish') publish();
else build();
