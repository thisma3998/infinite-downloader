// Génère src/ui/logo.generated.ts et les icônes Windows à partir de la géométrie du logo 3B.
// Trois niveaux de détail : 0 = grand, 1 = moyen, 2 = petit (sans le dédoublement du ruban).
import { writeFileSync } from 'node:fs';
import { Resvg } from '@resvg/resvg-js';
import { LT, H, ss, ruban, sillon, rond, fleche } from './logo-geometry.mjs';

const double = (min, max, gap) => {
  const L = H * 0.3;
  const up = (a, b) => (s) => 1.5 * ss((s - a) / (b - a));
  const down = (a, b) => (s) => 1.5 * (1 - ss((s - a) / (b - a)));
  return (
    ruban({ min, max, gap }) +
    sillon(gap, gap + L, down(gap, gap + L), () => 0) +
    sillon(LT - gap - L, LT - gap, up(LT - gap - L, LT - gap), () => 0) +
    sillon(H - L, H + L, (s) => 1.4 * (1 - ss(Math.abs(s - H) / L)), () => 0)
  );
};

const LEVELS = [
  { ribbon: double(4.8, 6, 8.6), arrow: fleche(-34, 23, 6.5, 7), bar: rond(-38, 38, 38, 38), stroke: 2.5 },
  { ribbon: double(5.8, 7, 10), arrow: fleche(-34, 24, 7, 8.4), bar: rond(-38, 39, 38, 39), stroke: 3.6 },
  { ribbon: ruban({ min: 5.4, max: 7.6, gap: 12.5 }), arrow: fleche(-34, 24, 8, 9.2), bar: rond(-38, 40, 38, 40), stroke: 5.2 },
];

writeFileSync(
  new URL('../src/ui/logo.generated.ts', import.meta.url),
  `// Fichier généré par scripts/build-logo.mjs. Ne pas modifier à la main.\n` +
    `export const LOGO_VIEWBOX = '-66 -38 132 82';\n` +
    `export const LOGO_LEVELS = ${JSON.stringify(LEVELS, null, 2)} as const;\n`,
);

const iconSvg = (size) => {
  const l = LEVELS[size <= 40 ? 2 : size <= 96 ? 1 : 0];
  // Aux petites tailles, le dessin occupe toute la largeur pour rester lisible.
  const scale = size <= 40 ? 0.92 : 0.8;
  const line = `fill="none" stroke="#EAF3F2" stroke-width="${l.stroke}" stroke-linecap="round" stroke-linejoin="round"`;
  return `<svg xmlns="http://www.w3.org/2000/svg" width="${size}" height="${size}" viewBox="0 0 160 160">
<rect width="160" height="160" rx="${size <= 40 ? 30 : 36}" fill="#0F1F26"/>
<g transform="translate(80 ${80 - 3 * scale}) scale(${(scale * 160) / 132})">
<path d="${l.ribbon}" fill="#FFB35C" fill-rule="evenodd"/><path d="${l.arrow}" ${line}/><path d="${l.bar}" ${line}/></g></svg>`;
};
const png = (size) => new Resvg(iconSvg(size), { fitTo: { mode: 'width', value: size } }).render().asPng();

// Fichier .ico : en-tête, table, puis une image PNG par taille.
const ico = (sizes) => {
  const images = sizes.map(png);
  const head = Buffer.alloc(6 + 16 * sizes.length);
  head.writeUInt16LE(1, 2);
  head.writeUInt16LE(sizes.length, 4);
  let offset = head.length;
  sizes.forEach((s, i) => {
    const at = 6 + 16 * i;
    head.writeUInt8(s === 256 ? 0 : s, at);
    head.writeUInt8(s === 256 ? 0 : s, at + 1);
    head.writeUInt16LE(1, at + 4);
    head.writeUInt16LE(32, at + 6);
    head.writeUInt32LE(images[i].length, at + 8);
    head.writeUInt32LE(offset, at + 12);
    offset += images[i].length;
  });
  return Buffer.concat([head, ...images]);
};

const out = (name) => new URL(`../src-tauri/icons/${name}`, import.meta.url);
writeFileSync(out('icon.ico'), ico([32, 16, 20, 24, 40, 48, 64, 96, 128, 256]));
writeFileSync(out('32x32.png'), png(32));
writeFileSync(out('128x128.png'), png(128));
writeFileSync(out('icon.png'), png(512));

// Images de l'installateur. NSIS n'accepte que le format BMP, 24 bits, lignes de bas en haut.
const bmp = (svg, width) => {
  const { pixels, width: w, height } = new Resvg(svg, { fitTo: { mode: 'width', value: width } }).render();
  const stride = Math.ceil((w * 3) / 4) * 4;
  const file = Buffer.alloc(54 + stride * height);
  file.write('BM');
  file.writeUInt32LE(file.length, 2);
  file.writeUInt32LE(54, 10);
  file.writeUInt32LE(40, 14);
  file.writeInt32LE(w, 18);
  file.writeInt32LE(height, 22);
  file.writeUInt16LE(1, 26);
  file.writeUInt16LE(24, 28);
  file.writeUInt32LE(stride * height, 34);
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < w; x++) {
      const from = (y * w + x) * 4;
      const to = 54 + (height - 1 - y) * stride + x * 3;
      file[to] = pixels[from + 2];
      file[to + 1] = pixels[from + 1];
      file[to + 2] = pixels[from];
    }
  }
  return file;
};
/** Logo centré sur un fond uni. `y` : position du centre, `width` : largeur du dessin. */
const banner = (w, h, background, amber, dark, width, y, level) => {
  const l = LEVELS[level];
  const line = `fill="none" stroke="${dark}" stroke-width="${l.stroke}" stroke-linecap="round" stroke-linejoin="round"`;
  return `<svg xmlns="http://www.w3.org/2000/svg" width="${w}" height="${h}"><rect width="${w}" height="${h}" fill="${background}"/>
<g transform="translate(${w / 2} ${y}) scale(${width / 132})"><path d="${l.ribbon}" fill="${amber}" fill-rule="evenodd"/><path d="${l.arrow}" ${line}/><path d="${l.bar}" ${line}/></g></svg>`;
};
writeFileSync(out('installer-side.bmp'), bmp(banner(164, 314, '#0F1F26', '#FFB35C', '#EAF3F2', 116, 146, 0), 164));
writeFileSync(out('installer-top.bmp'), bmp(banner(150, 57, '#FFFFFF', '#DB7A0C', '#10262E', 74, 25, 1), 150));
console.log('Logo, icônes et images de l\'installateur générés.');
