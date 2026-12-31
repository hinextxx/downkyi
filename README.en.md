<p align="center"><a href="README.md">简体中文</a> &nbsp;·&nbsp; <strong>English</strong> &nbsp;·&nbsp; <a href="README.ja.md">日本語</a></p>
<p align="center"><img src="docs/images/mark.svg" width="80" alt=""></p>
<h1 align="center">DownKyi Native</h1>
<p align="center"><strong>A lightweight, native Bilibili downloader for macOS, Windows and Linux</strong><br>Built with Rust and NSH. Paste a link or select videos from your library to download video, audio, subtitles and danmaku together.</p>

<p align="center">
  <a href="https://github.com/hinextxx/downkyi/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/hinextxx/downkyi?color=1674ce"></a>
  <a href="https://github.com/hinextxx/downkyi/releases"><img alt="Total release asset downloads" src="https://img.shields.io/github/downloads/hinextxx/downkyi/total?color=087e8b"></a>
  <a href="https://github.com/hinextxx/downkyi/actions/workflows/build.yml"><img alt="Desktop build status" src="https://github.com/hinextxx/downkyi/actions/workflows/build.yml/badge.svg?branch=main"></a>
  <a href="#installation"><img alt="macOS · Windows · Linux" src="https://img.shields.io/badge/macOS-Windows%20%7C%20Linux-445774"></a>
  <a href="https://github.com/longbridge/nsh"><img alt="Rust + NSH" src="https://img.shields.io/badge/Rust-NSH-087e8b?logo=rust"></a>
  <a href="LICENSE"><img alt="GPL-3.0-only" src="https://img.shields.io/badge/license-GPL--3.0--only-525b70"></a>
</p>

<p align="center">
  <strong><a href="https://github.com/hinextxx/downkyi/releases/latest">Download ↓</a></strong>
  &nbsp;·&nbsp; <a href="#gallery">Screenshots</a>
  &nbsp;·&nbsp; <a href="#installation">Installation</a>
  &nbsp;·&nbsp; <a href="https://github.com/hinextxx/downkyi/releases">Releases</a>
  &nbsp;·&nbsp; <a href="docs/development.md">Developer guide</a>
  &nbsp;·&nbsp; <a href="https://github.com/hinextxx/downkyi/issues">Report an issue</a>
</p>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/en/tasks-dark.png">
  <img src="docs/images/en/tasks-light.png" width="100%" alt="Six downloads grouped by series, with progress, transfer speeds, time remaining and controls for each episode">
</picture>

## Highlights

| Feature | What you can do |
| --- | --- |
| **Native desktop UI** | [NSH](https://github.com/longbridge/nsh) uses native controls and refreshes progress as needed to keep the interface responsive during batch downloads. |
| **Personal library** | Sign in to browse Favorites, Watch later, History and Following. You can also paste a link to a creator’s profile or a favorites folder. |
| **Batch selection** | Paste multiple links or IDs, one per line, or select videos across library pages. Choose a quality and codec (AVC, HEVC or AV1) for an entire series or adjust individual episodes. |
| **Select gaps** | Compare download records with local files to find new episodes and missing files. Skip existing tasks or download another copy while keeping the original. |
| **Transfer controls** | Resume interrupted transfers, set global and per-download speed limits, and pause, start, retry or remove a group or selection. Move waiting items to the front of the queue. |
| **Download history** | Search all downloads while loading one page at a time. Enable completion notifications in **Settings → General** to get one alert when several downloads finish together. |
| **Media and extras** | Save DASH or DURL media, audio-only files, SRT subtitles and danmaku in XML or ASS. Embed cover art in MP4 files and play interactive stories offline. |
| **Organized files** | Group episodes by title or customize folders and filenames. DownKyi pads episode numbers and adds a suffix to duplicate names. Save NFO metadata with the media or on its own. |
| **Local toolbox** | Inspect media, extract audio, split or merge tracks, switch between MP4 and MKV containers and convert BV and AV IDs offline. |
| **Network proxy** | In **Settings → Transfers**, use system settings, connect directly or test a custom HTTP, HTTPS, SOCKS5 or SOCKS5H proxy before saving. |
| **Themes and languages** | Use platform-specific controls, follow the system appearance or pick light or dark mode. Switch between Simplified Chinese, Traditional Chinese, English and Japanese. |
| **Tools and updates** | FFmpeg and ffprobe come with the app. DownKyi checks the update signature, prefers a smaller delta when available and can install the update when you quit. |

<a name="gallery"></a>

## Screenshots

Captured on macOS with sample titles, accounts and transfer data. Select an image to open it at full size.

<table>
  <tr>
    <td width="50%" align="center"><strong>New download · Quality and codec</strong><br>
      <a href="docs/images/en/episodes-light.png"><img src="docs/images/en/episodes-light.png" width="100%" alt="New download · Quality and codec"></a>
    </td>
    <td width="50%" align="center"><strong>Batch selection · Multiple videos</strong><br>
      <a href="docs/images/en/selection-dark.png"><img src="docs/images/en/selection-dark.png" width="100%" alt="Batch selection · Multiple videos"></a>
    </td>
  </tr>
  <tr>
    <td width="50%" align="center"><strong>Favorites · Created and saved folders</strong><br>
      <a href="docs/images/en/favorites-light.png"><img src="docs/images/en/favorites-light.png" width="100%" alt="Favorites · Created and saved folders"></a>
    </td>
    <td width="50%" align="center"><strong>History · Viewing progress</strong><br>
      <a href="docs/images/en/history-dark.png"><img src="docs/images/en/history-dark.png" width="100%" alt="History · Viewing progress"></a>
    </td>
  </tr>
  <tr>
    <td width="50%" align="center"><strong>Watch later · Select videos</strong><br>
      <a href="docs/images/en/later-light.png"><img src="docs/images/en/later-light.png" width="100%" alt="Watch later · Select videos"></a>
    </td>
    <td width="50%" align="center"><strong>Following · Available episodes</strong><br>
      <a href="docs/images/en/anime-dark.png"><img src="docs/images/en/anime-dark.png" width="100%" alt="Following · Available episodes"></a>
    </td>
  </tr>
  <tr>
    <td width="50%" align="center"><strong>File naming · Organize by creator and series</strong><br>
      <a href="docs/images/en/naming-light.png"><img src="docs/images/en/naming-light.png" width="100%" alt="File naming · Organize by creator and series"></a>
    </td>
    <td width="50%" align="center"><strong>Toolbox · Merge local video and audio</strong><br>
      <a href="docs/images/en/toolbox-dark.png"><img src="docs/images/en/toolbox-dark.png" width="100%" alt="Toolbox · Merge local video and audio"></a>
    </td>
  </tr>
</table>

<details>
<summary><strong>More screenshots · Creator videos, sign-in, settings, toolbox, updates and interactive playback</strong></summary>

<table>
  <tr>
    <td width="50%" align="center"><strong>Creator videos · Browse uploads</strong><br>
      <a href="docs/images/en/space-light.png"><img src="docs/images/en/space-light.png" width="100%" alt="Creator videos · Browse uploads"></a>
    </td>
    <td width="50%" align="center"><strong>Bilibili account · QR code or cookie</strong><br>
      <a href="docs/images/en/account-light.png"><img src="docs/images/en/account-light.png" width="100%" alt="Bilibili account · QR code or cookie"></a>
    </td>
  </tr>
  <tr>
    <td width="50%" align="center"><strong>Download defaults · Media and extras</strong><br>
      <a href="docs/images/en/defaults-dark.png"><img src="docs/images/en/defaults-dark.png" width="100%" alt="Download defaults · Media and extras"></a>
    </td>
    <td width="50%" align="center"><strong>Transfers · Proxy, connections and speed limits</strong><br>
      <a href="docs/images/en/network-light.png"><img src="docs/images/en/network-light.png" width="100%" alt="Transfers · Proxy, connections and speed limits"></a>
    </td>
  </tr>
  <tr>
    <td width="50%" align="center"><strong>General · Appearance, language and folders</strong><br>
      <a href="docs/images/en/general-light.png"><img src="docs/images/en/general-light.png" width="100%" alt="General · Appearance, language and folders"></a>
    </td>
    <td width="50%" align="center"><strong>Software update · Release notes</strong><br>
      <a href="docs/images/en/update-dark.png"><img src="docs/images/en/update-dark.png" width="100%" alt="Software update · Release notes"></a>
    </td>
  </tr>
</table>

<p align="center"><strong>Interactive video · Choose a branch offline in your browser</strong><br>
  <a href="docs/images/en/player-dark.png"><img src="docs/images/en/player-dark.png" width="84%" alt="Interactive video · Choose a branch offline in your browser"></a>
</p>

<sub>The screenshot previews the update dialog introduced in v0.7.1. Once installed, it appears centered the next time an update is available. The offline player shows an original sample clip.</sub>

</details>

<a name="installation"></a>

## Download and install

Choose one file from the [latest release](https://github.com/hinextxx/downkyi/releases/latest) for your operating system and processor. FFmpeg is included.

| Platform | Download | Installation |
| --- | --- | --- |
| macOS 14+ · Apple Silicon | [DMG · ARM64](https://github.com/hinextxx/downkyi/releases/latest/download/DownKyi-macos-arm64.dmg) | Open the DMG, drag DownKyi to Applications, then eject the disk image. |
| macOS 14+ · Intel | [DMG · x86_64](https://github.com/hinextxx/downkyi/releases/latest/download/DownKyi-macos-x86_64.dmg) | Open the DMG and drag DownKyi to Applications. |
| Windows · x64 | [ZIP](https://github.com/hinextxx/downkyi/releases/latest/download/DownKyi-windows-x86_64.zip) | Extract the whole ZIP. Keep the contents together and run `DownKyi.exe`. |
| Linux · x64 | [TAR.GZ](https://github.com/hinextxx/downkyi/releases/latest/download/DownKyi-linux-x86_64.tar.gz) | On Ubuntu 24.04 Desktop, extract the archive and run `./DownKyi/DownKyi`. Requires GTK 4. |

> [!IMPORTANT]
> The macOS builds have ad hoc signatures and have not been notarized by Apple. The Windows build is unsigned. Your system may block the first launch. To verify the download, use `SHA256SUMS` on the same release page.

## Quick start

1. Open **New download**, paste a video, series or course link, or enter a BV or av ID. Select **Get details**. For a link on the clipboard, select **Paste and resolve**.
2. Pick the episodes and files you want, or use **Select gaps** to include new episodes and missing files. Choose a quality and codec under **All episodes**, then adjust individual episodes if needed.
3. Select **Add to downloads**. In **Downloads**, press `⌘F` on macOS or `Ctrl+F` on Windows and Linux to search. Select **Reveal** to locate a finished file in your file manager.

Saved proxy settings apply to Bilibili sign-in, link resolution and new downloads. Include a port, as in `http://127.0.0.1:7890`. Proxy authentication is unsupported. Pause and resume active downloads to switch. NSH manages app updates separately.

**Download from your library.** Sign in under **Bilibili account**, open a list, select videos and click **Choose parts & quality**. Filters and Select all apply to the current page. Your selection carries over between pages until you change the source or account. If you select one History item, DownKyi preselects the part or episode you watched.

### Organize files and process media

In **Settings → File naming**, enter `{author}/{title}/{index} {episode}` to preview `Nature/Planet Earth/01 Islands.mp4`. Save to apply the template to new downloads. Leave it blank for the original rules, with numbering from `1` for eight episodes or `01` for fifteen. Select **NFO metadata** to save details for a media library.

In **Toolbox**, choose an operation and local files. Splitting, merging and changing containers preserve the original codecs and source files. Try MKV if MP4 does not support your codecs.

For troubleshooting, export diagnostics under **Settings → General**. The local JSON file includes only the version, platform, transfer settings, task counts and up to 200 recent events from this session. Review the report before sharing it.

### Automatic updates

Go to **Settings → General → About DownKyi → Check for updates…**. By default, DownKyi checks at startup once downloads and merges are idle. To download and install future updates automatically, enable that option in the update window.

In-app updates are available from v0.3.0. DownKyi prefers a delta from the previous release and can fall back to the full archive. Choose to install on quit, then reopen the app. Keep the complete app in a writable location. If you use an older version, install the latest release manually first.

## Frequently asked questions

<details>
<summary>Why is a quality option missing?</summary>

Available qualities, audio tracks and subtitles depend on the source and your account. **All episodes** lists options shared by every selected episode. Adjust episodes individually or enable automatic fallback under **Settings → General**.

</details>

<details>
<summary>How do I save my preferences or limit bandwidth?</summary>

Save your quality, codec, audio and extras under **Settings → Download defaults**. They apply to the next link you open. **Settings → Transfers** accepts total and per-download limits in KiB/s. Use `0` for unlimited bandwidth. Saved limits apply to active transfers immediately.

</details>

<details>
<summary>I confirmed the QR code on my phone. Why was the sign-in callback rejected?</summary>

If you use v0.6.0 or earlier, update to v0.6.1 or later and generate a new QR code. Version 0.6.1 fixed a problem with certain Bilibili Games callbacks. If the error persists, report the version and error text without sharing the QR code, callback URL or cookies.

</details>

<details>
<summary>Why do I need to sign in again after restarting?</summary>

If the system credential store is unavailable, sign-in lasts only for the current session. Unlock the store and make sure a Secret Service provider is running on Linux. Go to **Bilibili account** to check the saved login or sign in again.

</details>

<details>
<summary>How do I play interactive videos offline?</summary>

Open `index.html` in your browser and keep the `videos` folder beside it. Branches share a single copy of each common segment. For broader browser compatibility, choose AVC when downloading.

</details>

Only download content you have the right to access and save.

## Technology and local storage

Rust handles downloads. The interface uses [NSH](https://github.com/longbridge/nsh) and [shadcn-nsh](https://github.com/aningdev/shadcn-nsh). Tasks and settings live in an embedded [Turso](https://github.com/tursodatabase/turso) database on your device. Sign-in credentials use macOS Keychain, Windows Credential Manager or Linux Secret Service.

## Run from source

On macOS, install Xcode Command Line Tools, a stable toolchain that supports Rust 2024 and [NSH 0.12.0](https://github.com/longbridge/nsh/releases/tag/v0.12.0).

```sh
git clone \
  https://github.com/hinextxx/downkyi.git
cd downkyi
./scripts/dev check
./scripts/build-ffmpeg
./scripts/dev run
```

The [developer guide](docs/development.md) (in Chinese) covers the workspace, UI tests, builds and publishing. When [reporting an issue](https://github.com/hinextxx/downkyi/issues), include your OS version and steps to reproduce it. Remove personal paths, cookies and other sign-in information.

## Star History

[![Star History](https://api.star-history.com/chart?repos=hinextxx/downkyi&type=date)](https://star-history.com/#hinextxx/downkyi&type=date)

## Credits and license

Thanks to 哔哩下载姬, [DownKyiCore](https://github.com/crazysmile-PhD/downkyicore) and their contributors. DownKyi Native is a rewrite in Rust and NSH. Its protocol handling and download behavior draw on [this upstream revision](https://github.com/crazysmile-PhD/downkyicore/commit/b89d4a21fac7c489c902253c9d46a81829190683). The offline interactive player is adapted from DownKyiCore.

Released under [GPL-3.0-only](LICENSE). See [third-party notices](THIRD-PARTY-NOTICES.md) for dependencies, media tools and upstream credits.
