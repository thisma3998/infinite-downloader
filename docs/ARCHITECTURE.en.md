# Architecture

[Français](ARCHITECTURE.md)

Two halves: a light web interface (TypeScript, no framework) and a system part in Rust, joined by [Tauri 2](https://tauri.app). Downloads and conversions are done by three separate programs shipped with the app: yt-dlp, Deno (which yt-dlp needs for YouTube) and FFmpeg.

Code comments are in French, names and commit messages in English.

## Layout

```
src/                    Interface (TypeScript, no framework)
  main.ts               Startup, title bar, navigation, shortcuts, drag and drop
  locales/              Every displayed text, one file per language
  core/i18n.ts          Current language
  core/links.ts         Link recognition
  core/format.ts        Format choice, container, estimated size, texts
  core/local.ts         Files from the PC: what changes for each, bitrate, texts
  core/presets.ts       Built-in and personal presets
  core/time.ts          Hand-written times, clip checks
  core/playlist.ts      Playlists: sorting, selection, estimates, texts
  core/batch.ts         Running playlists: progress and time left
  core/followed.ts      Copy of the followed playlists held by Rust
  core/downloads.ts     Copy of the queue held by Rust, videos grouped by playlist
  core/backend.ts       The only contact point with Rust
  core/project.ts       Repository and donation addresses
  core/app-update.ts    Looks for a new version of the app
  core/settings.ts      Settings and theme
  ui/                   Element creation, logo, progress loop, shared controls
  views/                One file per screen
  styles/app.css        Colors and styles
src-tauri/              System part (Rust, Tauri 2)
  src/lib.rs            App assembly, startup and shutdown
  src/locales/          Errors and notifications, one file per language
  src/analyze.rs        Reads a link
  src/playlist.rs       Playlists: reading, numbering, following, new videos
  src/rules.rs          One format rule for a playlist, applied to each video
  src/pace.rs           Pace of the requests to YouTube, and break when it blocks
  src/media.rs          Sorts the formats given by yt-dlp
  src/vimeo.rs          Public details of a Vimeo video
  src/queue.rs          Queue, pause, resume, final file name
  src/task.rs           A download from start to finish
  src/assemble.rs       Final FFmpeg command: assembly, conversion, cover, details
  src/probe.rs          Reads a file with FFprobe
  src/local.rs          Files from the PC: details and thumbnails
  src/drop.rs           Location of dropped files
  src/encoders.rs       Encoders, graphics card detection, bitrates
  src/subtitles.rs      Languages, subtitle cutting, clips
  src/update.rs         Updates yt-dlp
  src/app_update.rs     Updates the app itself
  src/moved.rs          Carries data over if the app identifier changes
  src/notify.rs         Windows notifications
  src/http.rs           Simple requests and thumbnails
  src/progress.rs       yt-dlp progress lines
  src/store.rs          SQLite history
  src/names.rs          File names
  src/failure.rs        Turns engine errors into useful sentences
  src/process.rs        Starts and stops the engines
  src/engines.rs        Bundled engines, account access
  src/settings.rs       Settings
  fixtures/             Real yt-dlp answers, for the tests
  capabilities/         Rights granted to the window
  engines/              Engines, downloaded, not in git
scripts/                Engines, logo, publishing, app inspection, fake yt-dlp for trials
tests/                  Interface tests
docs/                   Architecture, conversion, component licenses
```

## Life of a download

1. `links.ts` recognizes the link and rewrites it. `analyze.rs` only accepts that form.
2. `analyze.rs` runs yt-dlp, `media.rs` keeps one stream per quality and codec. For YouTube, the answer is kept for an hour at most and used once for the download.
3. The interface sends a request (`DownloadRequest`), checked then stored by `queue.rs`.
4. The engine works in a hidden `.infinite-<number>` folder inside the chosen folder.
5. Picture and sound arrive in two separate files. `fetched.json` notes that they are complete, and the slot is freed for the next download.
6. `assemble.rs` puts everything together in a single FFmpeg pass, and only converts what was asked for.
7. Once complete, the file gets its real name and the hidden folder disappears.

A file from the PC (`source: "local"`) starts at step 6: it is read where it is. When splitting by chapter, step 6 is repeated for each chapter, in a folder.

Conversions share the power (`Queue::wait_turn`): a video takes it all, a sound takes a quarter.

Pause: the engine is stopped, the hidden folder stays. Resume: yt-dlp carries on where it was. An interrupted conversion starts again, without downloading again.

## Life of a playlist

1. `playlist.rs` reads the list in one request (`--flat-playlist`): titles and lengths, but not the codecs. For Vimeo, titles are asked video by video, up to 60.
2. The interface sends a format rule (`Rule`) and the selected videos. `playlist.rs` notes each video it has seen, with its number, and queues a `batch`.
3. When a video's turn comes, `task.rs` reads it, `rules.rs` picks its streams, then the path above continues at step 4. The choice is stored, so resuming doesn't redo it.
4. `pace.rs` decides when the next YouTube video may start: 20 without waiting per sliding hour, then one every 15 seconds.
5. On a `blocked` error (“not a bot” or 429), the video goes back to waiting and everything from YouTube stops for 30 min, then 1 h, 2 h and 4 h. A single video is used to try again each time. The break survives a restart (`youtube-pause.json`).

State of a video in its playlist (`playlist_items`): not in the table = new, `taken = 0` = left out, `taken = 1` = downloaded or in progress. An unavailable video isn't noted, so that it counts as new if it becomes available.

`rules.rs` and `core/format.ts` follow the same logic, as do `pace.rs` and `core/playlist.ts` for the pace: change them together.

## Updates

**yt-dlp** (`update.rs`): once a day, the app reads the latest version from the official repository, checks its SHA-256 hash, then runs the new engine with our options before adopting it. The version from the installer stays as a fallback: the app always uses the newer of the two.

**The app** (`app_update.rs`): when it opens, it reads `latest.json` from the latest GitHub release. The downloaded file must be signed with the project's private key, whose public half is in `tauri.conf.json`. Nothing is installed without a click.

Deno and FFmpeg only change with a new version of the app.

## Languages

`src/locales/fr.ts` and `src-tauri/src/locales/mod.rs` are the models: the compiler rejects an incomplete translation. A test (`tests/i18n.test.ts`) also rejects French text written outside these files. Changing the language reloads the interface without touching the downloads, which live on the Rust side. Texts stored in the history keep the language they were written in.

## App data

| Location | Content |
|---|---|
| `%APPDATA%\io.github.thisma3998.infinitedownloader\settings.json` | Settings |
| `%APPDATA%\io.github.thisma3998.infinitedownloader\downloads.db` | Queue, history and playlists (SQLite, see `store.rs`) |
| `%APPDATA%\io.github.thisma3998.infinitedownloader\youtube-pause.json` | Break asked by YouTube, only present during it |
| `%LOCALAPPDATA%\io.github.thisma3998.infinitedownloader` | Cache, and downloaded yt-dlp versions (`engines`) |

The database evolves in steps (`user_version`): add one, never change the previous ones.

## Choices to know before changing things

- **Original codecs first.** Never convert if the site already provides the wanted codec. Bitrates and measurements: [CONVERSION.md](CONVERSION.md) (in French).
- **Don't bother YouTube.** One request per video (`--load-info-json`), limited pace (`pace.rs`). Too many requests trigger an anti-bot check for hours. We don't try to get around it.
- **Vimeo.** yt-dlp requires an account for vimeo.com, so the app reads the player's public description (`vimeo.rs`) and gives the stream to yt-dlp. These addresses expire and are asked again each time. Restricted or DRM videos are clearly refused, never bypassed.
- **Nothing incomplete is visible.** Everything happens in a hidden `.infinite-<number>` folder, and the file only gets its name once finished. No existing file is ever replaced.
- **Files from the PC** are read in place, never changed or moved.
- **Cookies**: a temporary copy is given to yt-dlp, which rewrites its file, then deleted. Never logged.
- **Engines run in a Windows “job”** (`process.rs`): pausing or closing also stops Deno and FFmpeg.
- **Dropping files**: a web page doesn't know where files are. `drop.ts` hands them to WebView2, `drop.rs` reads their location. The message must be a string, otherwise Tauri rejects it. Don't turn on `dragDropEnabled`, which prevents dropping a link.
- **Long lists**: `ui/virtual.ts` only creates the visible rows.
- **Unpacked yt-dlp** rather than the single executable: twice as fast to start, and no copy left behind in the temporary folder.
- **Window rights** (`capabilities/`): the bare minimum. Any address coming from the interface is checked again on the Rust side.
