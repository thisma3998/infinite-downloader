<p align="center"><img src="src-tauri/icons/128x128.png" width="96" alt=""></p>
<h1 align="center">Infinite Downloader</h1>
<p align="center">Paste a YouTube or Vimeo link, pick a format, done.<br>A free and open source Windows app, in English and French.</p>
<p align="center"><a href="https://github.com/thisma3998/infinite-downloader/releases/latest"><b>Download the latest version</b></a> &nbsp;|&nbsp; <a href="README.md">Français</a> &nbsp;|&nbsp; <a href="PATCHNOTES.en.md">Release notes</a></p>

![A recognized video, with its format choices](docs/images/video-en.png)

## What it does

- **Recognizes the link by itself**: title, thumbnail, length and the qualities that really exist.
- **Keeps the original codecs** by default: no conversion, so no loss.
- **Converts when you ask**, with video and audio codecs chosen separately: H.264, H.265, AV1, VP9, AAC, Opus, MP3, FLAC, WAV. The graphics card does the work when it can (AMD, NVIDIA, Intel), otherwise the processor.
- **Downloads whole playlists**, with a folder and numbered files. You can follow a playlist to get its new videos.
- **Respects YouTube's pace**: requests are spaced out, and everything resumes on its own if the site asks for a break.
- **Converts your own files too**, without ever touching the originals.
- **Clips, chapters, subtitles, covers and details** stored in the file.
- **Pause, resume, history**, and downloads that pick up again after you close the app.

![A playlist, its videos to select and one format for all](docs/images/playlist-en.png)

## Install

1. Download the `.exe` installer from the [latest release page](https://github.com/thisma3998/infinite-downloader/releases/latest).
2. Run it. It needs no administrator rights, and everything is included.

You need 64-bit Windows 10 or 11. The app isn't signed with a paid certificate, so Windows may show “Windows protected your PC”. Click “More info”, then “Run anyway”.

After that, the app tells you when a new version exists and installs it in one click. Your settings and history are kept.

## Check the installer

You don't have to take my word for it.

- **Antivirus**: [VirusTotal report for version 1.3.1](https://www.virustotal.com/gui/file/bc25886f0a7ad0a4d4d0b881d54d88a4551a8943008e219a49a1dd402676964d), 26 December 2026. 62 out of 63 engines report nothing, including Microsoft, Bitdefender, ESET, Kaspersky and Malwarebytes. The remaining one, Trapmine, gives a “moderate” automatic score without naming any threat. This is common for a recent, unsigned app.
- **Untouched file**: GitHub shows the SHA-256 hash of every file on the release page. Compare it with the one given by `Get-FileHash` in PowerShell.
- **Proof of origin**: since 1.3.1, the installer is built by GitHub from the code on this page, never on someone's PC. With the [GitHub tool](https://cli.github.com): `gh attestation verify InfiniteDownloader_1.3.1_x64-setup.exe -R thisma3998/infinite-downloader`.
- **Open code**: everything the app does can be read here, and you can [build the installer yourself](CONTRIBUTING.md#english).

## Privacy

No account, no ads, no statistics. The app only contacts YouTube and Vimeo for the links you give it, and GitHub to look for updates of itself and of yt-dlp (you can turn this off in Settings). Access to your account's videos is off by default.

## Fair use

This app is meant for personal use. Only download what you are allowed to copy: your own videos, freely licensed works, or content whose author agrees. The YouTube and Vimeo terms apply to you. Copy-protected (DRM) videos are refused, and always will be.

This project is not affiliated with YouTube, Google or Vimeo.

## Support

The app is free and complete, and always will be. If you find it useful, you can [donate with PayPal](https://www.paypal.me/LastFINITY), to help keep the updates coming or simply to thank its creator. It's entirely optional.

## Contribute, or take over the project

The code is open so that it can be read, fixed, translated and taken over.

- [CONTRIBUTING.md](CONTRIBUTING.md#english): run the app from source, add a language, publish a version, take over the project.
- [docs/ARCHITECTURE.en.md](docs/ARCHITECTURE.en.md): who does what, life of a download, technical choices.
- [Report a problem](https://github.com/thisma3998/infinite-downloader/issues)

```powershell
git clone https://github.com/thisma3998/infinite-downloader
cd infinite-downloader
npm install
npm run engines
npm run app
```

## License

[GPL 3 or later](LICENSE). You can use, modify and redistribute the app, as long as your version stays free software too.

It builds on [Tauri](https://tauri.app), [yt-dlp](https://github.com/yt-dlp/yt-dlp), [Deno](https://deno.com) and [FFmpeg](https://ffmpeg.org): versions, licenses and sources in [docs/THIRD-PARTY.md](docs/THIRD-PARTY.md). Screenshots: open movies by the Blender Foundation (CC BY).
