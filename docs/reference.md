# Jimaku reference

For a first start, see the [README](../README.md). This page explains the details.

## Install, upgrade and remove

| | Ubuntu | macOS | Windows |
|---|---|---|---|
| Goes to | `~/.local/bin/jimaku` | `Jimaku.app` in the applications | `%LOCALAPPDATA%\Programs\Jimaku` |
| Settings | `~/.config/jimaku` | `~/Library/Application Support/jimaku` | `%APPDATA%\jimaku` |
| Conversations | `~/.local/state/jimaku/transcripts` | the same, `transcripts` | `%LOCALAPPDATA%\jimaku\transcripts` |
| Models | `~/.local/share/jimaku` | the same, `speech`, `light`, `best` | `%LOCALAPPDATA%\jimaku` |

**Upgrade:** once a day, Jimaku asks GitHub for the number of the newest version. Nothing about you or your computer is
sent. When there is a newer one, **Restart to upgrade** appears in the sidebar: it runs the installer of that version and
opens Jimaku again. If it was listening, it goes on listening, as a new conversation. Switch the daily look off in
**Settings > About**.

**Remove:** settings, conversations and models stay. Delete the folders in the table to remove them too.

```bash
curl -fsSL https://github.com/v2d27/jimaku/releases/latest/download/install.sh | bash -s remove
```

```powershell
& ([scriptblock]::Create((irm https://github.com/v2d27/jimaku/releases/latest/download/install.ps1))) remove
```

**By hand:** every [release](https://github.com/v2d27/jimaku/releases) has four packages: Ubuntu for x64 (Intel and AMD)
and arm64, macOS for arm64 (Apple chips), Windows for x64, and their checksums in `SHA256SUMS`. A browser marks what it
downloads, so macOS and Windows warn before the first start, because the program is not signed with a paid certificate:
on macOS go to **System Settings > Privacy & Security > Open Anyway**, on Windows press **More info > Run anyway**. With
the one command there is usually no such warning.

## How it works

1. **Sound:** Jimaku records what the speakers play, or the microphone: with `pw-record` of PipeWire on Ubuntu, and with
   the functions of the system on macOS and Windows. The sound is not stored.
2. **Pauses:** a tiny model (Silero VAD) tells speech from silence and music. Silence is skipped, so waiting costs next to nothing.
3. **Speech recognition:** [TinyASR](https://github.com/dkaraush/tinyasr) reads one sentence at a time. Its live
   mode would cost several times as much.
4. **Vietnamese:** [CTranslate2](https://github.com/OpenNMT/CTranslate2) runs the translation on the processor.
5. **Screen:** Slint draws the subtitles, also on the processor. A new sentence moves in from below and pushes the older ones
   up. Nothing is drawn while nothing changes.

Every sentence has a line of its own, on the screen and in the transcript. It ends after a pause of 0.4 to 0.9 seconds, the
longer it is the sooner. When somebody speaks on without a pause, it ends as soon as the next one has gone on for a second.
Until then the text is a draft: it gets better while the person speaks. A sentence of more than 14 seconds is cut at a
comma or between two words.

Very fast speech is hard to recognise. When there is speech without words, Jimaku reads that part again, more slowly. What
was on the screen stays in the transcript, also when a later reading does not find it again. When the translator cannot
keep up, the newest sentences come first and the others follow.

Sound without words, for example music, shows nothing. Songs and several people speaking at once are recognised badly.

## Subtitles

| Setting | Result |
|---|---|
| **At pauses** | New text when the speaker takes a breath. Least processor time |
| **Normal** | Also every 2 seconds while somebody speaks, less often in a long sentence |
| **Fast** | Every second, a little less often in a long sentence |

With **Best**, the original text follows this setting, the Vietnamese one comes at pauses only.

## Translation

| | Light | Best |
|---|---|---|
| Models | To English: [FuguMT](https://huggingface.co/staka/fugumt-ja-en) for Japanese, OPUS-MT for [Korean](https://huggingface.co/Helsinki-NLP/opus-mt-ko-en) and [Chinese](https://huggingface.co/Helsinki-NLP/opus-mt-zh-en). Then [OPUS-MT](https://huggingface.co/Helsinki-NLP/opus-mt-en-vi) to Vietnamese | [NLLB 1.3B](https://huggingface.co/facebook/nllb-200-distilled-1.3B) of Meta, directly |
| Download | 181 MB for Japanese, speech recognition included; a further language about 120 MB, English less | 1.4 GB more, for all languages |
| Licence | CC BY-SA 4.0 (Japanese), CC BY 4.0 (Chinese), Apache 2.0 (the others) | CC BY-NC 4.0: not for commercial use |

How well it works, with sentences of the [FLEURS](https://huggingface.co/datasets/google/fleurs)
collection, 25 recordings in each language. The translation is compared with one made by a person (chrF, higher is
better; 90 sentences with Light, 30 with Best):

| Language | Wrong characters in the original text | Light | Best |
|---|---|---|---|
| English | 3.6% | 47 | 55 |
| Chinese | 5.5% | 39 | 48 |
| Japanese | 7.1% | 39 | 43 |
| Korean | 7.7% | 38 | 41 |

Names and rare words are the weak point of both. Light makes mistakes in about every second longer sentence, and amounts of
money are often wrong or missing, most of all in Korean.

The files come from Hugging Face, always the same version, and are checked (SHA-256) before use. An interrupted download
goes on where it stopped. They are in `~/.local/share/jimaku`, on macOS in
`~/Library/Application Support/jimaku`, on Windows in `%LOCALAPPDATA%\jimaku`; delete `best` or `light` there to free the space.
After the download, Jimaku uses the internet only to look for a new version.

## Meetings

With **Computer**, Jimaku listens at the way out to your speakers. It does not open the microphone, does not change any
volume or device, and plays nothing. Your voice is not translated, because it does not come out of your speakers. Other
programs use the microphone as always, also with **Microphone**, because the system shares it.

Ubuntu may show its sign for a used microphone while Jimaku listens. It shows it for every recording, also for this one.

## Icon at the top of the screen

| Action | Result |
|---|---|
| Left click | Starts and stops the subtitles |
| Right click | Opens the menu |
| Middle click | Like the left one |

Faint: off. Orange dot: the models are being loaded. Green dot: it listens.

Ubuntu opens the menu on a left click and does not let the app change that. `install.sh` therefore adds a small GNOME
extension (`packaging/gnome-extension`). GNOME loads it at the next login; without it the left click opens the menu too,
and a double click starts and stops.

Closing the window ends Jimaku only when it has not listened since it was opened. Otherwise choose **Quit Jimaku** in the
menu.

The menu also changes the language spoken. While Jimaku listens, that starts a new conversation.

## macOS and Windows

Jimaku works in the same way there, with these differences:

| | macOS | Windows |
|---|---|---|
| Needs | A Mac with an Apple chip, macOS 14.6 or newer. Not made for Intel Macs | Windows 10 or 11 on x64 (Intel or AMD). Not made for Windows on ARM |
| Icon | In the bar at the top. No symbol in the Dock | Beside the clock, maybe behind the arrow |
| Permission | Asks once whether Jimaku may record the sound of the computer, or the microphone. A new version asks again | None for the sound of the computer |

## Transcript

Every start is a new conversation, with date and time in the list. Changing a setting while it listens continues the same
one, only another language begins a new one. Mark text with the mouse and press Ctrl+C, use the right button, or the button beside a sentence, which copies both
languages.

**Save as Markdown** and **Save as SRT** write the open conversation to your Documents folder. Video players can show SRT
files.

**Kept on this computer:** every sentence is written into a file as soon as it is over, so conversations are still there
after a restart, a crash or an upgrade. They are text files that only you can read, one for each conversation, and are never
sent anywhere. Jimaku does not delete them by itself: press **Delete** twice on the page. Only the current conversation and
the open one are in memory, each with its last 20,000 sentences, which is more than a day of speech.

## Many hours

Jimaku can listen the whole day: every list has a limit, and memory stays the same (measured over six hours of speech,
played ten times as fast).
Silence costs next to nothing. When the processor is busy, text that would be replaced soon is left out first, so the
subtitles stay with the speaker. When the recording breaks off, for example because the sound service was restarted, it
starts again by itself.

## Commands

A second `jimaku` talks to the one that is running, so these work in a keyboard shortcut (Ubuntu Settings > Keyboard >
Custom shortcuts):

| Command | Result |
|---|---|
| `jimaku` | Opens the window |
| `jimaku start`, `stop`, `toggle` | Switches the subtitles |
| `jimaku status` | `on` or `off` |
| `jimaku quit` | Ends the program |

## Settings file

`~/.config/jimaku/config.toml`, on macOS `~/Library/Application Support/jimaku/config.toml`, on Windows
`%APPDATA%\jimaku\config.toml`. The window writes it; edit it while Jimaku is not running. Everything is optional.

```toml
spoken = "japanese"        # or "english", "korean", "chinese"
source = "computer"        # or "microphone"
quality = "light"          # or "best"
updates = "normal"         # or "pauses", "fast"
language = "auto"          # or "en", "vi"
theme = "dark"             # or "light"
start_listening = false    # start the subtitles with the program
check_updates = true       # ask GitHub once a day for a new version
sidebar_collapsed = false  # only symbols in the sidebar

[look]
size = 30                  # Vietnamese text, 14 to 96
color = "#ffffff"
bold = true
outline = true             # dark edge around letters
font = ""                  # empty: the usual one of the system
original = true            # show what was said too
original_size = 60         # percent of size
original_color = "#ffd866"
background = "#000000"
opacity = 55               # percent, 0 is no background
lines = 2                  # sentences at once, 1 to 5
width = 60                 # percent of the screen
place = "bottom"           # or "top", "free"
margin = 8                 # percent of the screen, from the edge
x = 0                      # for "free": middle of the lower edge
y = 0
hide_after = 6             # seconds without speech, 0 is never
```

## Build and test

On Ubuntu, `./install.sh` builds this copy and installs it into `~/.local`. It needs no administrator: when `cmake` is missing, it
goes into `.tools` of this folder. The translation engine takes most of the first build.

| Command | For |
|---|---|
| `cargo test --release` | Tests without sound and screen |
| `cargo test --release -- --ignored` | Downloads the models (set `XDG_DATA_HOME` to a test folder) |
| `tools/test-session.sh SCRIPT` | Runs the program in a hidden desktop of its own, with a sound file instead of real sound |
| `tools/make-screenshots.sh` | Takes the pictures of the README again |

`tools/package.sh` makes the package for the computer it runs on. On GitHub, there are three workflows:

| Workflow | When | What |
|---|---|---|
| `ci.yml` | Every change of the program | Tests on Ubuntu |
| `release.yml` | A tag from `tools/release.sh`; without a release when the libraries change, or by hand | Builds and tests all four packages, and publishes them |
| `try.yml` | By hand | Uses the program on macOS or Windows like a person would, and keeps the pictures (`tools/try`) |

Scripts for the hidden desktop are in `tools/session`:

| Script | Checks |
|---|---|
| `measure.sh` | Processor time and memory |
| `film.sh` and `flicker.py` | Films the subtitles and looks at every picture for flicker and jumps |
| `soak.sh` | Memory over many hours, ten times as fast as real time |
| `meeting.sh` | That microphone, speakers and volumes are not affected |
| `sound.sh` | Recording through a private sound server |
| `tray.sh`, `copy.sh`, `window.sh`, `pages.sh` | Icon and menu, copying and saving, mouse and fullscreen, every page |
| `restart.sh` | That conversations are still there after a crash and a restart |
| `quit.sh` | That it ends cleanly in the middle of a translation |

`lost.py` compares a text that was read aloud with the transcript, see there.
