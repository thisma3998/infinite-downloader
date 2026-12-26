# Composants tiers / Third-party components

L'installateur contient les programmes ci-dessous, non modifiés, à des versions figées dans [`scripts/fetch-engines.mjs`](../scripts/fetch-engines.mjs) avec leur empreinte SHA-256. L'app les lance comme des programmes séparés.

The installer includes the programs below, unmodified, at versions pinned in [`scripts/fetch-engines.mjs`](../scripts/fetch-engines.mjs) with their SHA-256 hash. The app runs them as separate programs.

| Programme | Version | Licence | Code source / Source code |
|---|---|---|---|
| FFmpeg | n9.1-7-gb19b76de55 | GPL 3 | [FFmpeg, commit b19b76de55](https://github.com/FFmpeg/FFmpeg/commit/b19b76de55). [Recette de compilation et bibliothèques / build recipe and libraries](https://github.com/FFmpeg-Builds/FFmpeg-Builds/tree/autobuild-2026-11-30-12-45) |
| yt-dlp | 2026.12.12 | Unlicense. L'exécutable Windows inclut du code GPL 3 / the Windows executable includes GPL 3 code | [yt-dlp 2026.12.12](https://github.com/yt-dlp/yt-dlp/tree/2026.12.12) |
| Deno | 2.9.10 | MIT | [Deno 2.9.10](https://github.com/denoland/deno/tree/v2.9.10) |

yt-dlp se met ensuite à jour tout seul depuis son dépôt officiel. / yt-dlp then updates itself from its official repository.

L'app elle-même utilise [Tauri](https://github.com/tauri-apps/tauri) (MIT ou Apache 2.0), des bibliothèques Rust et JavaScript listées dans `src-tauri/Cargo.lock` et `package-lock.json`, et les polices [Red Hat](https://github.com/RedHatOfficial/RedHatFont) (OFL 1.1).

The app itself uses [Tauri](https://github.com/tauri-apps/tauri) (MIT or Apache 2.0), the Rust and JavaScript libraries listed in `src-tauri/Cargo.lock` and `package-lock.json`, and the [Red Hat](https://github.com/RedHatOfficial/RedHatFont) fonts (OFL 1.1).

En changeant la version d'un moteur, mettre ce tableau à jour. / When changing an engine version, update this table.
