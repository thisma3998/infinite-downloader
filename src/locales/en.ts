/** Interface texts in English. `fr.ts` is the model: the compiler rejects a missing text. */
import type { Messages } from './fr';

const s = (n: number) => (n === 1 ? '' : 's');
const many = (n: number, one: string, more: string) => (n > 1 ? `${n} ${more}` : one);

export const en: Messages = {
  locale: 'en-GB',

  units: { ko: 'KB', mo: 'MB', go: 'GB', perSecond: '/s' },
  time: {
    seconds: (n) => `${n} s`,
    minutes: (n) => `${n} min`,
    hours: (h, min) => `${h} h ${min} min`,
    span: (h, min) => `${h} h ${min}`,
    today: (hour) => `today at ${hour}`,
    yesterday: (hour) => `yesterday at ${hour}`,
    daysAgo: (n) => `${n} days ago`,
    format: 'Write times like 1:23 or 1:02:03.',
    endBeforeStart: 'The end must come after the start.',
    startTooLate: 'The start is past the end of the video.',
    tooLong: (min, sec) => `The video is only ${min} min ${sec} s long.`,
  },

  nav: {
    label: 'Main menu', home: 'New', queue: 'Downloads', followed: 'Playlists', settings: 'Settings',
    minimize: 'Minimize', maximize: 'Maximize', close: 'Close',
    fatal: (error) => `Couldn't start: ${error}`,
  },

  common: {
    cancel: 'Cancel', retry: 'Try again', openSettings: 'Open Settings', openFolder: 'Open folder', play: 'Play',
    changeFolder: 'Change folder', changeLink: 'Change link', saveIn: 'Save to',
    search: 'Search', pasteLink: 'Paste a link', checkAll: 'Select all', uncheckAll: 'Clear selection', chooseFiles: 'Choose files',
    filesToConvert: 'Files to convert', videosAndMusic: 'Videos and music', allFiles: 'All files',
  },

  update: {
    available: (version) => `Version ${version} of the app is available.`,
    resumes: 'Your current downloads will resume afterwards.',
    install: 'Update', later: 'Later', notes: "See what's new",
    progress: (percent) => `Downloading the update, ${percent}%`,
    closing: 'Installing… The app will reopen on its own.',
  },

  home: {
    title: 'Paste a YouTube or Vimeo link', field: 'Video or playlist link', paste: 'Paste',
    ownTitle: 'Convert your own files', ownText: 'Videos and music from your PC. You can also drop them onto the window.',
    notALink: "This link isn't a YouTube or Vimeo video or playlist. Check the address you copied.",
    readingPlaylist: 'Reading the playlist…', readingVideo: 'Reading the video details…', readingFiles: 'Reading your files…',
    nothingReadable: 'No readable video or music in what you chose.',
    noText: "The clipboard doesn't contain any text. Copy a link first.",
    copied: (link) => `Link copied: ${link}`, useLink: 'Use this link',
  },

  drop: {
    title: (n) => (n > 1 ? `Drop your ${n} files to convert them` : 'Drop your file to convert it'),
    safe: 'The originals stay untouched.',
  },

  format: {
    section: 'Format', content: 'Content', quality: 'Quality', maxQuality: 'Maximum quality', videoCodec: 'Video codec', audioCodec: 'Audio codec',
    kinds: { both: 'Video and audio', audio: 'Audio only', video: 'Video without sound' },
    withConversion: 'With conversion', best: 'Best', original: 'Original', sameAsOriginal: 'Same as original',
    and: (a, b) => `${a} and ${b}`,
    withoutSound: 'no sound', silent: 'no sound', audioOnly: 'audio only', clip: 'clip',
    chapters: (n) => `${n} chapter${s(n)}`,
    originalCodec: 'original codec', originalCodecs: 'original codecs', originalSound: 'Original sound',
    bestQuality: 'Best quality', upTo: (quality) => `up to ${quality}p`, audioOf: (codec) => `Audio only, ${codec}`,
  },

  presets: {
    title: 'Preset', car: 'MP3 for the car', editing: 'Video editing', save: 'Save this choice', confirm: 'Save', name: 'Preset name',
    needsName: 'Give it a name.', taken: 'This name is already taken.',
  },

  clip: { option: 'Keep only a clip', from: 'From', to: 'to', start: 'Clip start', end: 'Clip end' },

  video: {
    section: 'Video found', on: (author, site) => `${author} on ${site}`,
    embed: 'Add the thumbnail and details to the file', subtitles: 'Add subtitles', subtitleLanguage: 'Subtitle language',
    automatic: 'automatic', translated: 'automatic translation',
    oneFilePerChapter: 'One file per chapter', hasChapters: (n) => `This video has ${n} chapters`, chosen: (n, all) => `${n} of ${all}`,
    download: (files, size) => `Download${files > 1 ? ` ${files} files` : ''}${size ? `, about ${size}` : ''}`,
    owned: (label, others) => `Already downloaded: ${label}${others ? `, and ${others} other${s(others)}` : ''}.`,
    fromPlaylist: 'This video comes from a playlist.', seePlaylist: 'See the playlist',
  },

  recap: {
    checkChapter: 'Select at least one chapter.',
    filesInFolder: (n, ext) => `${n > 1 ? `${n} ${ext} files` : `One ${ext} file`}, in a folder named after the video.`,
    originalCodecs: 'Original codecs: no conversion, so no loss.',
    originalFile: (ext) => `${ext} file with the original codecs: no conversion, so no loss.`,
    file: (ext) => `${ext} file.`,
    videoConverted: (codec, gpu) => `The video is converted to ${codec} by the ${gpu ? 'graphics card' : 'processor'}.`,
    videoKept: (codec) => `The video stays in its original ${codec}.`,
    soundConverted: (codec) => `The sound is converted to ${codec}.`,
    soundKept: (codec) => `The sound stays in its original ${codec}.`,
    heavier: 'The file will be larger, with no better quality than the source.',
    fps: (n) => `${n}\u00a0frames per second.`,
    bitrate: (n) => `Sound at ${n}\u00a0kbit/s.`,
    clipEarly: 'Without conversion, the clip may start a few seconds early.',
    chapterEarly: 'Without conversion, a chapter may start a few seconds early.',
    album: 'Titles, track numbers and cover are filled in, like an album.',
    markers: (n) => `The ${n} chapters are kept as markers in the file.`,
    autoSubtitles: 'These subtitles were generated automatically and may contain mistakes.',
    mkv: "If your player can't open MKV files, choose H.264 and AAC.",
  },

  playlist: {
    section: 'Playlist found', videos: 'Videos in the playlist', find: 'Search the playlist', nothingFound: 'Nothing matches this search.',
    sort: 'Sort by', sorts: { order: 'Playlist order', title: 'Title', author: 'Channel', length: 'Length' },
    onlyNew: 'New ones only', checked: (n, all) => `${n} of ${all} selected`,
    unavailable: 'Unavailable', here: 'Already here', queued: 'In the list', gone: 'File missing', isNew: 'New',
    number: 'Number the files', embed: 'Add the thumbnail and details',
    follow: 'Follow this playlist', followHelp: 'To get its new videos in one click',
    auto: 'Download new videos automatically', autoHelp: 'Each time the app opens, with these settings',
    download: (n, size) => `Download ${n > 1 ? `${n} videos` : 'the video'}${size ? `, about ${size}` : ''}`,
    folderIn: 'Create the playlist folder in', folder: 'Playlist',
    count: (n) => `${n} video${s(n)}`, onSite: (site) => `on ${site}`,
    news: (n, all) => `${n} new video${s(n)}, ${all} in total`, noNews: (count) => `Nothing new, ${count}`,
    checkOne: 'Select at least one video.',
    files: (n, ext, numbered) => `${n > 1 ? n : 'One'}${ext && ` ${ext}`} file${s(n)}${numbered ? ', numbered in playlist order' : ''}.`,
    noNeedToConvert: (codec) => `A video already provided in ${codec} isn't converted.`,
    paced: (span) => `Expected time: at least ${span}. Requests are spaced out so that YouTube doesn't block you. You can leave the app running.`,
  },

  files: {
    title: (n) => (n > 1 ? `${n} files to convert` : n ? 'One file to convert' : 'No files'),
    add: 'Add', remove: (name) => `Remove ${name}`, save: 'Save',
    lighter: 'Smaller files', lighterHelp: 'About half the size, with a small loss of quality',
    convert: (size) => (size ? `Convert, about ${size}` : 'Convert'),
    beside: (n) => (n > 1 ? 'Next to the originals' : 'Next to the original'),
    unreadable: (names) => (names.length === 1 ? `${names[0]} isn't a readable video or music file.` : `${names.length} unreadable files were left out.`),
    addOne: 'Add at least one file.',
    nothingToDo: 'Nothing to convert yet: choose another codec, another quality or smaller files.',
    result: (n, exts) => `${many(n, 'One', '')}${n > 1 ? '' : ' '}${exts} file${s(n)}.`,
    imageConverted: (codecs, gpu, copied) =>
      `The picture is converted to ${codecs} by the ${gpu ? 'graphics card' : 'processor'}${
        copied ? `, except for ${many(copied, 'the file already in the right format, copied', 'files already in the right format, copied')} without loss` : ''}.`,
    imageCopied: 'The picture is copied without loss.',
    soundConverted: (codec, all) => `The sound becomes ${codec}${all ? '' : " when it isn't already"}.`,
    noBetter: "This doesn't improve the original quality.",
    alreadyGood: (n) => `${many(n, 'One file is already in the right format and is', 'files are already in the right format and are')} left out.`,
    missing: (n, sound) => `${many(n, 'One file has', 'files have')} no ${sound ? 'sound' : 'picture'} and ${n > 1 ? 'are' : 'is'} left out.`,
    intact: 'Your originals stay untouched.',
    label: (converted, format) => `Your file, ${converted ? 'converted' : 'copied'} to ${format}`,
  },

  queue: {
    title: 'Downloads', show: 'Show', all: 'All', pending: 'In progress', done: 'Finished', find: 'Search downloads',
    pauseAll: 'Pause all', resumeAll: 'Resume all', noMatch: 'Nothing matches here.', empty: 'No downloads yet.',
    pause: 'Pause', resume: 'Resume', remove: 'Remove from the list',
    youtubePause: 'YouTube is asking for a break', retryNow: 'Try again now',
    pausedUntil: (hour) => `Too many videos in a short time. Everything will resume on its own at ${hour}, right where it stopped. Vimeo and your own files carry on.`,
    probing: 'Trying again with a single video. The others will follow if YouTube responds.',
    showDetail: 'Show details', hideDetail: 'Hide details', seeAll: (n) => `See all ${n} videos`, seeLess: 'Show fewer',
    playlist: 'Playlist', files: (n, numbered) => `${n}${numbered ? ' numbered' : ''} file${s(n)}`,
    waitingConversion: 'Waiting to convert', waitingPlace: 'Waiting for a free slot', waiting: 'Waiting',
    until: (hour) => `Paused until ${hour}`, resumesAt: (hour) => `Resumes at ${hour}`, paused: 'Paused',
    finished: 'Finished', fileCount: (n) => `${n} file${s(n)}`, unknownError: 'Unknown error',
    lighter: (percent) => `${percent}% smaller`, heavier: (percent) => `${percent}% larger`,
    left: (time) => `, ${time} left`,
    preparing: 'Preparing', downloading: 'Downloading', downloadingAt: (speed, left) => `Downloading at ${speed}${left}`,
    downloadingClip: 'Downloading the clip', downloadedWaiting: 'Downloaded, waiting to convert',
    converting: 'Converting', splitting: 'Splitting chapters', copying: 'Copying', assembling: 'Putting the file together', assemblingShort: 'Finishing',
    share: (percent) => `${percent}%`,
    percent: (label, percent) => `${label}, ${percent}%`,
    progress: (n, all) => `${n} of ${all}`, errors: (n) => `, ${n} failed`,
    batchUntil: (progress, hour) => `${progress}, paused until ${hour}`, batchPaused: (progress) => `Paused, ${progress}`,
    running: (n, conversions) => `${n} ${conversions ? 'conversions' : 'downloads'} in progress`,
  },

  followed: {
    title: 'Followed playlists', checkAll: 'Check all for new videos', checking: 'Checking…', check: 'Check for new videos', stop: 'Stop following',
    help: 'With “Automatic”, new videos are downloaded each time the app opens. Files you already have are never touched, even if a video leaves the playlist.',
    empty: "You don't follow any playlist any more. Paste a playlist link, then turn on “Follow this playlist”.",
    inProgress: 'Checking…', failed: (error) => `The last check failed. ${error}`,
    news: (n) => `${n} new video${s(n)}`, upToDate: 'Up to date', checkedAt: (when) => `Up to date, checked ${when}`,
    auto: 'Automatic', autoFor: (title) => `Automatically download new videos from ${title}`,
    download: (n) => (n > 1 ? `Download ${n} new videos` : 'Download the new video'),
  },

  settings: {
    title: 'Settings', notSaved: (error) => `This setting couldn't be saved: ${error}`,
    saving: 'Saving files', videoDir: 'Video folder', audioDir: 'Audio folder', change: 'Change', changeWhat: (what) => `Change: ${what}`,
    fileName: 'File names', names: { title: 'Title', author: 'Channel and title', date: 'Date and title' },
    downloading: 'Downloading', parallel: 'Downloads at the same time', less: 'One less', more: 'One more',
    speed: 'Maximum speed', speedHelp: 'For each download, except clips', noLimit: 'No limit',
    account: "Access to your account's videos", accountHelp: 'For private, members-only or age-restricted videos',
    accounts: { off: 'Off', firefox: 'Firefox session', file: 'Cookies file' }, choose: 'Choose', noFile: 'No file chosen',
    presets: 'Presets', deletePreset: (name) => `Delete ${name}`,
    noPreset: 'To create one, choose a format on a video’s screen, then “Save this choice”.',
    conversion: 'Conversion', gpu: 'Convert with the graphics card', gpuChecking: 'Checking the graphics card…', gpuOff: 'The processor does all the work, more slowly',
    gpuNone: 'No compatible graphics card: the processor will do the work', gpuFor: (codecs) => `Used for ${codecs}`,
    cpuFor: (codecs) => `, the processor for ${codecs}`, gpuFailed: "Couldn't check",
    app: 'App', language: 'Language', theme: 'Theme', system: 'Same as Windows', dark: 'Dark', light: 'Light',
    clipboard: 'Notice copied links', clipboardHelp: 'Suggests the link when you come back to the app',
    notify: 'Tell me when a file is ready', notifyHelp: "Windows notification, only when you're in another window",
    appUpdates: 'Look for new versions of the app', appUpdatesHelp: 'When it opens. Nothing is installed without your say-so',
    version: (version) => `Version ${version}`, checkUpdate: 'Check for updates', searching: 'Checking…',
    appUpToDate: 'The app is up to date.', engineUpToDate: 'yt-dlp is up to date.', engineInstalled: (version) => `yt-dlp ${version} is installed.`,
    engines: 'Engines', enginesChecking: 'Checking the engines…', enginesFailed: (error) => `Couldn't check: ${error}`, engineMissing: 'Not found',
    engineUpdates: 'Update yt-dlp automatically', engineUpdatesHelp: 'Once a day. Useful when YouTube changes its site',
    cookies: 'Cookies',
    support: 'Support', supportText: 'Support the app and its creator', donate: 'Donate',
    supportHelp: "A donation helps keep the updates coming. It's optional: the app stays free and complete",
  },
};
