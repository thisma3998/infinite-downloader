// Fabrique et publie une version. Mode d'emploi : CONTRIBUTING.md.
//   npm run release   fabrique l'installateur sur ce PC et le place à la racine du projet
//   npm run publish   demande à GitHub de fabriquer, signer et publier la version en cours
//   (GitHub) prepare  signe l'installateur fabriqué et prépare la page de la version
import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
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
function stop(message) {
  console.error(`\n${message}`);
  process.exit(1);
}
function run(command, args, env = {}) {
  const options = { cwd: root, stdio: 'inherit', env: { ...process.env, ...env } };
  // npm et npx sont des scripts : Windows ne les lance que par l'interpréteur de commandes.
  const { status } = command === 'gh' || command === 'git' ? spawnSync(command, args, options) : spawnSync([command, ...args].join(' '), { ...options, shell: true });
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
  run('npm', ['run', 'engines']);
  run('npm', ['test']);
  // Sans cela, le nom d'utilisateur du PC resterait lisible dans l'exécutable.
  run('npx', ['tauri', 'build'], { CARGO_ENCODED_RUSTFLAGS: `--remap-path-prefix=${homedir()}=~` });
  copyFileSync(join(bundle, installer), join(root, installer));
  keepOnlyLatest();
}

/** L'installateur le plus récent est toujours à la racine. L'ancien ne part qu'une fois le nouveau en place. */
function keepOnlyLatest() {
  for (const file of readdirSync(root)) {
    if (file.startsWith(`${config.productName}_`) && file.endsWith('_x64-setup.exe') && file !== installer) rmSync(join(root, file));
  }
  console.log(`\nInstallateur à la racine : ${installer}`);
}

/** Sur GitHub, dans une étape à part : seule cette fonction voit la clé privée, donnée par TAURI_SIGNING_PRIVATE_KEY. */
function prepare() {
  const tag = process.env.GITHUB_REF_NAME;
  if (tag !== `v${version}`) stop(`L'étiquette ${tag} ne correspond pas à la version ${version}.`);
  if (!process.env.TAURI_SIGNING_PRIVATE_KEY) stop('Clé de signature absente : ajouter le secret TAURI_SIGNING_PRIVATE_KEY au dépôt (voir CONTRIBUTING.md).');
  rmSync(outbox, { recursive: true, force: true });
  mkdirSync(outbox, { recursive: true });
  const file = join(outbox, asset);
  copyFileSync(join(root, installer), file);
  run('npx', ['tauri', 'signer', 'sign', '--app-version', version, `"${file}"`], { TAURI_SIGNING_PRIVATE_KEY_PASSWORD: process.env.TAURI_SIGNING_PRIVATE_KEY_PASSWORD ?? '' });

  // Fichier lu par les apps installées pour savoir si une version est plus récente.
  const latest = {
    version,
    pub_date: new Date().toISOString(),
    platforms: {
      'windows-x86_64': {
        signature: readFileSync(`${file}.sig`, 'utf8').trim(),
        url: `https://github.com/${repository}/releases/download/v${version}/${asset}`,
      },
    },
  };
  writeFileSync(join(outbox, 'latest.json'), JSON.stringify(latest, null, 2));
  const sha256 = createHash('sha256').update(readFileSync(file)).digest('hex');
  const footer = read('docs/RELEASE_FOOTER.md').replaceAll('{{sha256}}', sha256).replaceAll('{{asset}}', asset).trim();
  writeFileSync(join(outbox, 'notes.md'), `${notes('PATCHNOTES.en.md')}\n\n---\n\n${notes('PATCHNOTES.md')}\n\n---\n\n${footer}\n`);
}

function publish() {
  const ask = (command, ...args) => spawnSync(command, args, { cwd: root, encoding: 'utf8' }).stdout.trim();
  notes('PATCHNOTES.md');
  notes('PATCHNOTES.en.md');
  if (ask('git', 'status', '--porcelain')) stop('Des changements ne sont pas enregistrés dans git.');
  if (ask('git', 'rev-parse', 'HEAD') !== ask('git', 'rev-parse', '@{upstream}')) stop("Envoie d'abord les commits : git push.");
  const tag = `v${version}`;
  run('git', ['tag', tag]);
  run('git', ['push', 'origin', tag]);
  console.log('GitHub fabrique la version. Compter une dizaine de minutes.');
  let id = '';
  for (let i = 0; i < 30 && !id; i++) {
    Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, 2000);
    id = ask('gh', 'run', 'list', '--repo', repository, '--workflow', 'release.yml', '--branch', tag, '--json', 'databaseId', '--jq', '.[0].databaseId // ""');
  }
  if (!id) stop(`Fabrication introuvable : https://github.com/${repository}/actions`);
  run('gh', ['run', 'watch', id, '--repo', repository, '--exit-status', '--interval', '15']);
  // Le fichier gardé à la racine est celui que tout le monde télécharge.
  run('gh', ['release', 'download', tag, '--repo', repository, '--pattern', asset, '--output', join(root, installer), '--clobber']);
  keepOnlyLatest();
}

const actions = { build, prepare, publish };
const action = actions[process.argv[2] ?? 'build'];
if (!action) stop(`Action inconnue. Choix : ${Object.keys(actions).join(', ')}.`);
action();
