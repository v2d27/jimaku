# Jimaku: rules and decisions

Live Vietnamese subtitles for Japanese, English, Korean and Chinese speech on Ubuntu GNOME, macOS and Windows. Rust and
Slint, window in English and Vietnamese, public at https://github.com/v2d27/jimaku. The format follows https://github.com/v2d27/resguard.

**New computer:** clone, run `tools/setup.sh` once, then `./install.sh`.

## Must follow

1. Commits are made as `v2d27` with the GitHub noreply address. No Claude co-author line.
2. This is a personal project. Never mention the owner's employer, its customers or a work email address anywhere.
3. Never put real data of the owner's computer into pictures, tests or documents.
4. As little memory and processor time as possible. Measure with `tools/session/measure.sh` before and after a change of
   `src/engine.rs`, `src/cutter.rs` or `src/translate.rs`, and correct the table in the README.
5. No sound and no text leaves the computer. Only the models are downloaded, pinned by version and checksum, and once a day
   GitHub is asked for the number of the newest release.
6. The repository is public. The private words are in `.git/info/private-words`, checked by `.githooks/commit-msg`. If that
   file is empty, ask the owner. Never put them here.
7. Never merge with `gh pr merge` or the button on GitHub: it writes the private email address into the commit.
   Fast-forward `main` instead.
8. The licence is PolyForm Noncommercial. No library under the GPL: it would forbid that. Slint is used under its
   Royalty-free licence, which asks for the `AboutSlint` sign on the page About. `tinyasr` on crates.io is still GPL, the
   Apache-2.0 version is in `vendor`.

## The product

- **Subtitles** stay above everything, let the mouse through, and are gone when nobody speaks. Only on the Appearance
  page they can be dragged.
- **Smooth:** a new sentence comes in at the bottom and pushes the older ones up. The window of the subtitles keeps its
  size, because resizing it flickers; check with `tools/session/film.sh` and `flicker.py`.
- **Meetings:** listening to the computer never opens the microphone and changes no volume or device. Check with
  `tools/session/meeting.sh`.
- **Icon at the top of the screen:** left click starts and stops, right click opens the menu. Closing the window while it
  listens, or after it has listened, hides it there.
- **Transcript:** every start is a conversation of its own, never one long list. They are kept on the disk and still there
  after a restart or a crash (`src/store.rs`); check with `tools/session/restart.sh`. Text can be marked and copied. Nothing is
  deleted without asking once more.
- **All day:** six hours and more without growing memory. Check with `tools/session/soak.sh`.
- **Language spoken** is chosen before listening, never guessed. Another one while listening begins a new conversation.
- **Nothing that was said gets lost:** every sentence has a line of its own, and what was on the screen is in the
  transcript, also when somebody speaks very fast. Check with the ignored test `hears` and `tools/session/lost.py`.
- **Light** is the default because it is small. **Best** is offered, never downloaded without a click.
- **Install** with one command on every system (`install.sh`, `install.ps1`), upgrade with one click like in Resguard.
- **Window:** sober and flat like Resguard, "Settings" and the version at the bottom of the sidebar.
- **Texts:** simple words and short sentences. Every text has a Vietnamese one in `translations/vi`; a test fails otherwise.
- README short, for new users. Everything else is in `docs/reference.md`.

## How it is built

- Threads: window; `listen` (sound, speech recognition); `translate`. The queue between them keeps only the newest
  draft, but every finished sentence.
- The recognizer reads whole sentences, not live: a tenth of the cost. `src/cutter.rs` decides when,
  `src/sentences.rs` which words are a finished sentence. That one is cut off at once: with several sentences in one
  sound, or a long one, the recognizer leaves parts out.
- Drafts while somebody speaks are translated with a quick search (`quick`), sentences at a pause with a thorough one.
- The small models lose sentences when they get several at once, and turn yen into dollars: see `split` and `keep_currency`.
- `src/system`, `src/tray` and `src/sound` have the differences between the systems. `vendor/softbuffer` is changed for
  transparent subtitles on macOS and Windows.
- `ci.yml` tests every change on Ubuntu. Changes of only `.md` files start no workflow. `release.yml` builds the packages: for a tag of `tools/release.sh`, and on main
  only when the libraries change, which also fills the cache for the next release. Keep both quick: the translation
  engine takes ten minutes, so it has to come out of the cache.
- A release is for Ubuntu on x64 and arm64, macOS on arm64 and Windows on x64. The owner does not want Intel Macs and
  Windows on ARM (the engine built for it needs a minute for a sentence). Versions are the time of the release:
  `YYYYMMdd-HHmm`. This is free only while the repository is public. In a private one, macOS and Windows cost a lot of
  money: do not start them there without asking. Changes are checked on Linux first.
- On Ubuntu, subtitles need X11 (XWayland): a Wayland window cannot place itself or stay on top.
- `src/overlay.rs` keeps a row per sentence, so that it can move; `ui/overlay.slint` has the movements.
- The program ends with `system::end`, because tidying up the translation engine in the middle of a sentence crashes it.
- Models are freed on stop. Every growing list has a limit.
- Tests never touch the real desktop, its settings or its sound: use `tools/test-session.sh`.
