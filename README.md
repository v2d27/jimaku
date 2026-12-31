# Jimaku

Live Vietnamese subtitles for Japanese, English, Korean and Chinese speech: videos, calls and games on your computer, or
people near your microphone. Everything runs on your own processor, no sound and no text is sent anywhere. For Ubuntu, macOS and
Windows, in English and Vietnamese.

![Vietnamese subtitles over the desktop](docs/images/desktop.png)

| Dark | Light |
|---|---|
| ![Subtitles, dark](docs/images/subtitles-dark.png) | ![Subtitles, light](docs/images/subtitles-light.png) |
| ![Appearance, dark](docs/images/appearance-dark.png) | ![Appearance, light](docs/images/appearance-light.png) |
| ![Translation, dark](docs/images/translation-dark.png) | ![Translation, light](docs/images/translation-light.png) |
| ![Transcript, dark](docs/images/transcript-dark.png) | ![Transcript, light](docs/images/transcript-light.png) |
| ![Settings, dark](docs/images/settings-dark.png) | ![Settings, light](docs/images/settings-light.png) |
| ![About, dark](docs/images/about-dark.png) | ![About, light](docs/images/about-light.png) |

The pictures show sample sentences, translated with **Best**.

## Install

One command. No administrator and no password needed. Run the same command again for a newer version.

**Ubuntu** 24.04 or newer (GNOME), in the terminal:

```bash
curl -fsSL https://github.com/v2d27/jimaku/releases/latest/download/install.sh | bash
```

**macOS** 14.6 or newer, in the terminal:

```bash
curl -fsSL https://github.com/v2d27/jimaku/releases/latest/download/install.sh | bash
```

**Windows** 10 or 11, 64-bit, in PowerShell:

```powershell
irm https://github.com/v2d27/jimaku/releases/latest/download/install.ps1 | iex
```

It chooses the right package by itself, for Intel/AMD (x64) or ARM processors, and checks it. When there is a new version,
**Restart to upgrade** appears in the sidebar.

To uninstall on Ubuntu or macOS, put `-s remove` at the end. For Windows and for downloads by hand, see the
[reference](docs/reference.md#install-upgrade-and-remove).

## Use

1. Open **Jimaku** from the applications.
2. Choose the **language spoken**. The first time, press **Download**: 181 MB for Japanese, about 120 MB for each further
   language.
3. Press **Start** and play something.

Subtitles stay above other windows, also in fullscreen, and the mouse goes through them. When you close the window, Jimaku
goes on with its icon at the top of the screen, on Windows beside the clock:

- **Left click** starts and stops the subtitles (on Ubuntu after you have logged out and in once). A green dot means it
  listens.
- **Right click** opens the menu: start, stop, language spoken, open the window, quit.

Your microphone and speakers are not touched, so you can talk in a meeting while Jimaku listens to the others.

| Page | For |
|---|---|
| **Subtitles** | Language spoken, start and stop, computer or microphone, how often new text appears |
| **Appearance** | Place, width, text size, colours, font, background, original text. Drag the example with the mouse to put it anywhere |
| **Translation** | **Light** is quick and small, **Best** is more correct and needs 1.6 GB of memory |
| **Transcript** | Every start is a conversation of its own. They are still there after a restart, only on this computer, until you delete them. Mark and copy any text, or save it as Markdown or as a subtitle file |
| **Settings** | Language, theme, start by itself, new versions |

## Cost

While somebody speaks without a break, on an Intel i5-10400 (100% is one of its 12 threads):

| | Processor | Memory |
|---|---|---|
| Light, new text at pauses | 35% | 285 MB |
| Light, normal | 66% | 295 MB |
| Light, fast | 79% | 285 MB |
| Best, normal | 185% | 1.6 GB |
| Nothing is playing | 0.2% | as above |
| Stopped | 0% | 30 to 55 MB |

This is for Japanese. Chinese and Korean need about the same, English about a quarter less.

Memory does not grow: it was the same after six hours of speech, played ten times as fast.

Words appear while the person speaks. The finished sentence is there 1 to 2.5 seconds after its end with Light, 2 to 5
seconds with Best.

Machine translation makes mistakes that sound right, Light more often than Best. Do not rely on it for medical, legal or
money matters.

More: [all settings, commands and how it works](docs/reference.md)

## License

[PolyForm Noncommercial 1.0.0](LICENSE): you may use, change and share Jimaku for free, but not for commercial purposes.
The libraries in it have their own licences, `THIRD-PARTY.txt` in every package lists them. The models for the
translation are downloaded separately and have [their own](docs/reference.md#translation) too.

[![Made with Slint](https://raw.githubusercontent.com/slint-ui/slint/master/logo/MadeWithSlint-logo-whitebg.png)](https://slint.dev)
