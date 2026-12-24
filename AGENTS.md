# TaDock

## What this is
A very light Windows desktop widget that turns screenshots into reminders, converts files, and keeps files and text within reach. It should suit people who aren't developers too. For Pau's own use first; Android later.

## Stack
- Language: Rust
- UI: Slint, drawn without the graphics card, inside our own see-through window
- Database: SQLite, on the laptop
- OCR: Windows' built-in OCR, Tesseract as backup (starts in D5)
- Hosting: none, the app works offline
- Builds: GitHub builds the Windows app (`.github/workflows/build.yml`)

## How to run
Pau doesn't need Rust on her laptop. Push to `main`, wait for the build on GitHub's Actions page, then download `TaDock.exe` from it.

For whoever writes the code:
```
# on Windows: makes target/release/TaDock.exe
cargo build --release

# on any computer: draws every screen into the folder "pictures"
cargo run --example pictures

# the same, at 125% zoom
cargo run --example pictures -- 1.25

# on any computer: tests the dates, the reminders and saving (GitHub runs this before every build)
cargo test -p tadock-core

# on any computer: clicks and types in every screen. Run it before sending a change
cargo test -p tadock
```

## Structure
- `app/ui/`: the screens, in Slint.
  - `look.slint`: every colour. `cat.slint`: the cat. `parts.slint`: buttons, icons, switches and fields.
  - `tadock.slint`: the notch, its sizes and what shows when.
  - `list.slint`: quick add and the list. `edit.slint`: the edit screen with the date picker. `cards.slint`: due, missed, saved, and settings.
  - `data.slint`: everything the screens show and ask for.
- `app/src/reminders.rs`: connects the screens to the saved reminders. No Windows code, so it can be tested anywhere.
- `app/src/window.rs`: the see-through window, mouse, keyboard, sliding and full screen.
- `app/src/computer.rs`: what TaDock asks Windows for: the time, the alarm, the sound, starting with Windows.
- `app/src/picture.rs`: the picture in memory that Slint draws into.
- `app/src/clipboard.rs`: copy and paste.
- `app/tests/screens.rs`: the click and type tests.
- `app/fonts/`: Geist and its licence.
- `core/`: the logic. No UI and no Windows code here, so the phone app can use it later.
- `core/src/reading.rs`: turns "pasa report bukas 3pm" into a name, a day, a time and a repeat.
- `core/src/store.rs`: saves reminders, the history and settings, with a daily backup.
- `core/src/clock.rs`, `repeat.rs`, `say.rs`: days and times, what repeats, and how a time is written.
- `core/tests/phrases.md`: every phrase TaDock understands. It's also the test, so add a row to teach it something new.

## People
| Person | Owns |
|---|---|
| Pau | Everything: planning, testing and final decisions |

## Status
- **Done:** D1, repo and docs; D2, the empty notch, tested on Pau's laptop (3.2 MB of memory, 0.0% CPU asleep); D3, look F locked and `DESIGN.md` written
- **In progress:** D4, reminders. Built, waiting for Pau's test on her laptop. Left for later in D4: the history screen ("3 done today" is only a number for now) and changing the shortcut
- **Pending:** D5 to D10 (see `docs/scope.md`)

## Project rules
- Keep it light. Check memory, CPU and app size against the targets in `docs/scope.md` before adding any library.
- No rotation, stretching or frosted glass in the UI. The light way of drawing can't do them.
- Nothing runs on a timer while she naps. Wait for Windows to say something instead.
- A reminder never disappears by itself. If it was missed, it waits for the user.
- Must run on Windows 10 and 11 office laptops with 8 GB RAM, offline and without admin rights.
- Never work around a company's IT restrictions.
- Screenshots and reminders stay on the laptop.
- Never save a reminder from a screenshot without the user confirming it.
- Never overwrite the original file when converting.
- Clearing the shelf never deletes or moves the user's original files.
- Snippets are not for passwords. Say so in the app.
- Reminders about pending work cover this project only.
- UI: no coloured strip on the left side of cards, no gradients, no icon tiles, no colour-coding everything.
- UI references: use `docs/ui-references.md` for rules and ideas only. This file and `DESIGN.md` win over any reference.
- Don't copy Sipot's look: its fonts (Inter, JetBrains Mono), colours, dot shapes or black pill.
- Before copying any code from a reference, check its license and tell Pau. Never copy code from open-swiftui-animations (no license), LiveBridge (GPL-3.0) or isola-notch (GPL-3.0).
- Don't install anything without asking Pau. Explain what it changes first.
- Commits: short messages, the user's own git identity, no AI attribution.
- Explain every command one step at a time.

## Docs
- Scope and plan: `docs/scope.md`
- Design: `DESIGN.md`. Boards: https://claude.ai/artifact/Rc1UN26a2WHdPuSRhPsqTH
- UI references: `docs/ui-references.md`, plus isola-notch and agent-island
