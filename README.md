<div align="center">

<img src="ui/icon.svg" width="88" alt="Icon of Jimaku">

# Jimaku

**Live Vietnamese subtitles for everything your computer plays.**<br>
Japanese, English, Korean and Chinese speech, translated on your own computer.

[![Release](https://img.shields.io/github/v/release/v2d27/jimaku?label=release&color=336799)](https://github.com/v2d27/jimaku/releases/latest)
[![CI](https://github.com/v2d27/jimaku/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/v2d27/jimaku/actions/workflows/ci.yml)
[![Ubuntu, macOS, Windows](https://img.shields.io/badge/for-Ubuntu%20%7C%20macOS%20%7C%20Windows-336799)](#install)
[![Runs on the CPU, no GPU needed](https://img.shields.io/badge/runs%20on-CPU%20only-336799)](#runs-on-the-cpu-only)
[![License: PolyForm Noncommercial](https://img.shields.io/badge/license-PolyForm%20Noncommercial-336799)](LICENSE)

[Install](#install) · [Use](#use) · [Screenshots](#screenshots) · [CPU and memory](#runs-on-the-cpu-only) · [Reference](docs/reference.md)

![Vietnamese subtitles over the desktop](docs/images/desktop.png)

</div>

## Features

- **Works with everything:** videos, calls and games on your computer, or people near your microphone.
- **Private:** no sound and no text leaves your computer. No account, no cloud.
- **Made for meetings:** your microphone and speakers are not touched, so you can talk while Jimaku listens to the others.
- **Out of the way:** subtitles stay above other windows, also in fullscreen, and the mouse goes through them.
- **Nothing gets lost:** every conversation is kept on your computer until you delete it. Copy it, or save it as Markdown
  or as a subtitle file (SRT).
- **CPU only:** no graphics card needed, see [why](#runs-on-the-cpu-only). Memory does not grow, also after many hours.
- **Your style:** place, size, font and colours of the subtitles, a dark and a light window, in English and Vietnamese.

## Install

| System | Version | Intel or AMD (x64) | ARM (arm64) |
|---|---|:---:|:---:|
| **Ubuntu** with GNOME | 24.04 or newer | ✅ | ✅ |
| **macOS** | 14.6 or newer | ❌ | ✅ Apple chips |
| **Windows** | 10 or 11 | ✅ | ❌ |

One command, without administrator rights. It chooses the right package for your computer and checks it.

**Ubuntu** and **macOS**, in the terminal:

```bash
curl -fsSL https://github.com/v2d27/jimaku/releases/latest/download/install.sh | bash
```

**Windows**, in PowerShell:

```powershell
irm https://github.com/v2d27/jimaku/releases/latest/download/install.ps1 | iex
```

**Upgrade:** when there is a new version, press **Restart to upgrade** in the sidebar.

**Uninstall** on Ubuntu and macOS:

```bash
curl -fsSL https://github.com/v2d27/jimaku/releases/latest/download/install.sh | bash -s remove
```

For Windows, and for downloads by hand, see the [reference](docs/reference.md#install-upgrade-and-remove).

## Use

1. Open **Jimaku** from the applications.
2. Choose the **language spoken**. The first time, press **Download**: 181 MB for Japanese, about 120 MB for each further
   language.
3. Press **Start** and play something.

When you close the window, Jimaku goes on with its icon at the top of the screen, on Windows beside the clock:

- **Left click** starts and stops the subtitles. On Ubuntu, log out and in once after the installation for this.
- **Right click** opens the menu.
- A **green dot** means that it listens.

## Screenshots

The pictures show sample sentences, translated with **Best**.

| Subtitles | Appearance |
|---|---|
| <picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/subtitles-dark.png"><img src="docs/images/subtitles-light.png" width="420" alt="Page Subtitles"></picture> | <picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/appearance-dark.png"><img src="docs/images/appearance-light.png" width="420" alt="Page Appearance"></picture> |
| Language spoken, start and stop, computer or microphone | Drag the example to put the subtitles anywhere |

| Translation | Transcript |
|---|---|
| <picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/translation-dark.png"><img src="docs/images/translation-light.png" width="420" alt="Page Translation"></picture> | <picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/transcript-dark.png"><img src="docs/images/transcript-light.png" width="420" alt="Page Transcript"></picture> |
| Quick and small, or more correct | Every start is a conversation of its own |

| Settings | About |
|---|---|
| <picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/settings-dark.png"><img src="docs/images/settings-light.png" width="420" alt="Page Settings"></picture> | <picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/about-dark.png"><img src="docs/images/about-light.png" width="420" alt="Page About"></picture> |
| Language, theme, start by itself | Version, upgrades and links |

## Light or Best

| | Light | Best |
|---|---|---|
| Translation | Quick, with more mistakes | More correct |
| Finished sentence after | 1 to 2.5 seconds | 2 to 5 seconds |
| Memory | about 290 MB | 1.6 GB |
| Download | 181 MB for Japanese | 1.4 GB more |

> [!IMPORTANT]
> Machine translation makes mistakes that sound right, Light more often than Best. Do not rely on it for medical, legal or
> money matters.

## Runs on the CPU only

Speech recognition, translation and the window all run on the **CPU**. Jimaku never uses the **GPU**, also when there is one:

- **Works on ordinary computers**, also on laptops without a graphics card.
- **Nothing to set up:** no graphics driver, no CUDA.
- **The GPU stays free** for your game, video or call.
- **Small:** the program is a download of about 10 MB, without the big libraries for GPUs.

While somebody speaks Japanese without a break, on an Intel i5-10400. 100% is one of its 12 threads:

| | CPU | Memory |
|---|---|---|
| Light, new text at pauses | 35% | 285 MB |
| Light, normal | 66% | 295 MB |
| Light, fast | 79% | 285 MB |
| Best, normal | 185% | 1.6 GB |
| Nothing is playing | 0.2% | as above |
| Stopped | 0% | 30 to 55 MB |

Chinese and Korean need about the same, English about a quarter less.

## Help and ideas

Something is missing or does not work? [Open an issue](https://github.com/v2d27/jimaku/issues). All settings, commands and
how it works are in the [reference](docs/reference.md), also how to [build and test](docs/reference.md#build-and-test) it.

## License

[PolyForm Noncommercial 1.0.0](LICENSE): use, change and share Jimaku for free, but not for commercial purposes.

Speech recognition by [TinyASR](https://github.com/dkaraush/tinyasr), translation with
[CTranslate2](https://github.com/OpenNMT/CTranslate2), window with [Slint](https://slint.dev). Their licences are in
`THIRD-PARTY.txt` in every package. The models are downloaded separately and have
[their own licences](docs/reference.md#translation).
