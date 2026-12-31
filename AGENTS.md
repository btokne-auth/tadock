# TaDock

## What this is
A very light Windows desktop widget that turns screenshots into reminders, converts files, and keeps files and text within reach. It should suit people who aren't developers too. For Pau's own use first; Android later.

## Stack
- Language: Rust
- UI: Slint, drawn without the graphics card, inside our own see-through window
- Database: SQLite, on the laptop
- OCR: the text reader that comes with Windows, through Microsoft's own `windows` library. It reads Taglish with its English. Tesseract is the backup if it turns out too weak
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

# on any computer with ffmpeg: makes the pictures in README.md again, in about 10 minutes. With a name after --, only that one
cargo run --example readme

# on any computer: lists the libraries inside the app with their licences, in docs/libraries.md. Run it after a library was added or updated
cargo run --example libraries

# on any computer: tests the dates, snaps, letter case, converting, reminders and saving (GitHub runs this before every build)
cargo test -p tadock-core

# on any computer: clicks and types in every screen. Run it before sending a change
cargo test -p tadock

# only on Windows, after a build: draws a few chats and lets Windows read them (GitHub runs these three too)
cargo run --release --example reading

# only on Windows, after a build: converts a few files with TaDock
cargo run --release --example converting

# only on Windows, after a build: moves the mouse, drags a file onto the cat, and pins a snap
cargo run --release --example dragging
```

## How to make a release
1. Every release has its own version, in `app/Cargo.toml` and `core/Cargo.toml`. Raise it for the next one, and build once so `Cargo.lock` follows. Then change `RELEASE` in `app/src/reminders.rs`: the same version, and the day it comes out. Settings shows both, and a test fails if they don't match.
2. Push, wait for the build, and try its `TaDock.exe`. The build's page has to say "Everything it needs is inside".
3. On GitHub, open Releases and draft a new one: a new tag on `main` like `v0.1.0`, short notes, and that `TaDock.exe`. The files on a build's page are deleted after 14 days, but a release keeps them.

## Structure
- `.cargo/config.toml`: puts Microsoft's own pieces inside `TaDock.exe`, so it also opens on a laptop that doesn't have them.
- `app/ui/`: the screens, in Slint.
  - `look.slint`: every colour, also the ones of the six cats. `cat.slint`: the cat, the markings of each kind, and its paw. `parts.slint`: buttons, icons, switches and fields.
  - `tadock.slint`: the notch, its sizes and what shows when.
  - `list.slint`: quick add and the list. `history.slint`: what was finished, by day. `edit.slint`: the edit screen with the date picker, the picture, the file or the link of a reminder, and the row for the user's own calendar. `ask.slint`: the question with the paw after something changed that is also in there, and the line on top that says what to press. `cards.slint`: due, missed, saved, the snap cards, and settings. `notices.slint`: the banner for something that is due while TaDock is in use, and the Notifications page.
  - `drawer.slint`: snippets, the screen to add or change one, and letter case. `shelf.slint`: the shelf, and the screen for a snap or a text that is open.
  - `convert.slint`: converting a file, and the card for a file that is dropped on the cat. `saving.slint`: picking the folder for new files.
  - `about.slint`: the end of the settings: the cat in its box, the version, and Check for updates. `badge.slint`: the badge that Slint's free licence asks for. It shows there and has to stay.
  - `tour.slint`: "How to use TaDock". The scenes are made of the same parts as the real screens, so change them when a screen changes.
  - `pin.slint`: a pinned picture with its buttons, the box for cropping and the pens, and the small cat or paw at the side of the screen. Also the arrows for a pinned PDF, the list for a right-click, and the colours of a pen. Each pin, the list and the colours are windows of their own. `note.slint`: a text as a page of paper.
  - `data.slint`: everything the screens show and ask for.
- `app/src/reminders.rs`: connects the screens to the saved reminders and the snaps. No Windows code, so it can be tested anywhere.
- `app/src/drawer.rs`: the same for snippets and letter case. `app/src/shelf.rs`: the same for the shelf. `app/src/history.rs`: the same for what was finished. All three lists use `rows.rs`.
- `app/src/viewer.rs`: what a reminder is about: its picture, its file or its link, on the edit screen, on the card when it's due, and on the banner. Looking at it never answers the reminder. The picture of a snap that is open on the shelf goes the same way.
- `app/src/calendar.rs`: the user's own calendar: what its row says, when TaDock asks, and the steps after a yes. It opens a page or makes a file, and remembers what the user says they did there.
- `app/src/convert.rs`: the same for converting files, and for the card when something is dropped on the cat.
- `app/src/saving.rs`: the same for the folder that new files go in.
- `app/src/workshop.rs`: where files are converted: a second copy of TaDock that closes right after, like the reader. The windows to choose a file or a folder, opening one, and the Recycle Bin also run there.
- `app/src/office.rs`: lets Word and Excel do their part. `app/src/pages.rs`: PDF pages as pictures, and reading scanned ones, with the PDF tools of Windows. `app/src/photos.rs`: the same for images, with its picture tools.
- `app/src/drop.rs`: hears it when files, links or text are dragged over the cat. `app/src/drag.rs`: the other way, from the shelf to another app.
- `app/src/window.rs`: the see-through window, mouse, sliding, staying on top, and what the eyes follow. `app/src/keyboard.rs`: typing, in that window and in pins.
- `app/src/full_screen.rs`: knows when an app really uses the whole screen, so TaDock hides only then.
- `app/src/aim.rs`: the frozen screen that a box is dragged on.
- `app/src/pin.rs`: the window of a pin: moving, resizing, cropping, drawing, naming, making it small, turning its pages, its list, and the colours of its pens.
- `app/src/pinned.rs`: what is in that window: the picture, the part that shows, what was drawn, and picking a colour. `app/src/book.rs`: the pages of something from the shelf, each with its own crop and lines, and what the shelf remembers of them. `app/src/note.rs`: a text as pages of paper. No Windows code in these three. `app/src/turned.rs`: lays the drawing of the cat on its side, for a small pin.
- `app/src/show.rs`: opens a picture or a PDF for a pin in a second copy of TaDock, which hands over one page at a time and closes a little later, or right away if there's only one.
- `app/src/reader.rs`: lets Windows read the text in a snap. It runs in a second copy of TaDock that closes right after, so the memory it needs is given back.
- `app/src/computer.rs`: what TaDock asks Windows for: the time and the time zone, the alarm, starting with Windows, and saving and reading its own pictures.
- `app/src/sound.rs`: plays the sound of a reminder, and turns a file that the user picked into a short WAV, with the media tools of Windows. That part runs in the second copy.
- `app/src/picture.rs`: the picture in memory that Slint draws into, and how it gets on the screen.
- `app/src/clipboard.rs`: copy and paste, also of files.
- `app/tests/screens.rs`: the click and type tests. `app/examples/reading.rs`, `converting.rs` and `dragging.rs`: the checks that need a real Windows. `converting.rs` also tries the sounds in `app/examples/sounds/`, and opening files for a pin.
- `app/examples/readme/`: makes the pictures in README.md. A mouse and a keyboard use the real screens in front of a simple desktop (`stage.slint`), and `film.rs` takes the pictures. `app/examples/pretend/` is the computer without Windows that it shares with `pictures.rs`.
- `docs/pictures/`: those pictures, in light and in dark. When a screen changes, make them again.
- `docs/libraries.md`: the libraries inside the app and their licences, which have to go along with it. `app/examples/libraries.rs` makes it.
- `app/fonts/`: Geist and its licence.
- `core/`: the logic. No UI and no Windows code here, so the phone app can use it later.
- `core/src/reading.rs`: turns "pasa report bukas 3pm" into a name, a day, a time and a repeat.
- `core/src/store.rs`: saves reminders, snippets, the shelf, the history and settings, with a daily backup. To add a table, add a step to `STEPS`, so older files are updated by themselves. A copy from before that update stays next to it, because an older TaDock can't open the new one.
- `core/src/clock.rs`, `repeat.rs`, `say.rs`: days and times, what repeats, and how a time is written.
- `core/src/calendar.rs`: what TaDock put in the user's calendar for a reminder, what is different now, and the steps that make both the same again. Also the link for Google and the file for any other one. `zone.rs`: the time zone, because a calendar also shows on other devices.
- `core/src/snap.rs`: finds the name, the day and the time in the text of a snap.
- `core/src/sound.rs`: TaDock's own sounds, how loud a sound is, and the part of the user's own that plays. The chime and the bell are made by code. The meow is in `core/sounds/`, with where it's from.
- `core/src/keys.rs`: which keys can be a shortcut, and what they're called.
- `core/src/pinned.rs`: the numbers behind a pin: the box, the lines that are drawn, a free place at the side of the screen, and what the shelf keeps of it: `Details` for a snap, `Bookmark` for a file or a text.
- `core/src/colour.rs`: a colour as a hue, how strong and how light it is.
- `core/src/letters.rs`: how wide the letters of Geist are, to cut a long name in the middle and to break a text into lines.
- `core/src/view.rs`: how large the picture of a reminder shows, and where.
- `core/src/resize.rs`: makes a picture smaller or bigger without making its text unreadable.
- `core/src/fold.rs`: keeps a picture in less memory while nobody needs its pixels.
- `core/src/case.rs`: changes the case of letters, and leaves names, links and short forms like DTR alone.
- `core/src/convert/`: reads and writes documents. Everything becomes the same simple blocks first (`doc.rs`: headings, text, lists, tables, code), and those are written as another kind.
  - `docx_in.rs`, `docx_out.rs`: Word. `xlsx_in.rs`: Excel. `md_in.rs`: Markdown and plain text. `pdf_out.rs`: writes a PDF, with `font.rs`.
  - `pdf_in.rs`: finds the lines, columns, lists and tables on a PDF page, from the letters that `pdf_file.rs`, `pdf_fonts.rs` and `pdf_ink.rs` read.
  - `pack.rs` and `xml.rs`: opening and packing the files inside a DOCX or XLSX.
  - `picture.rs`: writes a PNG, puts pictures in a PDF, and turns a photo the right way up. `gif.rs`: reads and writes GIF, also one that moves. `colours.rs`: finds the 256 colours for it.
- `core/src/files.rs`: names for new files, and their order. Never on top of another one.
- `core/tests/files/`: documents to test with, and next to each one what should come out.
- `core/src/typed.rs`: a time that is typed in the name or the note of a reminder that is open. Only what was typed counts.
- `core/tests/phrases.md`, `core/tests/snaps.md` and `core/tests/cases.md`: every phrase, every kind of screenshot and every kind of text TaDock understands. They are also the tests, so add a row or a box to teach it something new.

## People
| Person | Owns |
|---|---|
| Pau | Everything: planning, testing and final decisions |

## Status
- **Done:** D1, repo and docs; D2, the empty notch, tested on Pau's laptop (1.4 MB of memory asleep, 0.0% CPU); D3, look F locked and `DESIGN.md` written
- **Done:** D4, reminders, D5, snap, D6, pin a snap, and D7, snippets and letter case: all work on Pau's laptop. Left for later: the small bounce when something is due
- **Done:** the changes after Pau's tests on Dec 24 (`d7b.patch`): a pin can be resized from every side and corner, the text in letter case stays until it's cleared, only Copy copies it, and Unpin leaves the keyboard with the app in use. All work on Pau's laptop
- **Done:** D8, converting documents: MD to PDF, PDF to TXT, PDF pages as pictures, and the PDF button for a real Word and a real Excel file all work on Pau's laptop
- **Done:** D9, converting images, the shelf, and Keep. All of it works on Pau's laptop, also dragging a file from a folder and text from Opera, Keep on a snap, and the Recycle Bin
- **Done:** the changes after her tests on Dec 25 (`d9b.patch`). On Pau's laptop these work: a file and text dragged onto the cat, the clearer Convert, a GIF that moves, a wide Excel sheet on one page, text on the shelf, Undo for a new name, and the setting for Case
- **Done:** getting ready for the first release (`d10b.patch`): clean GIFs, everything inside `TaDock.exe`, and Slint's badge. On Pau's laptop TaDock takes 4.0 MB of memory asleep, and 0% of the processor
- **Done:** what Pau asked for after that (`d11.patch`). All of it works on her laptop, except that she hasn't said anything about "How to use TaDock" yet:
  - What was finished, by day: find it, copy a week, put it back, do it again, or remove it
  - Keep in Case, a snap that keeps its text, and text on the shelf that can be changed or saved as TXT
  - A lighter outline around fields, settings in groups, a smaller badge, and another sample every time
  - Days and times that don't exist are never saved, and small typing mistakes in the names of days and months don't matter
- **Done:** six cats to pick from in the settings, a name for the cat, neutral words for it everywhere, and "gam" in a snap is read as 9am (`d12.patch`)
- **Done:** D10. `v0.1.0` was released on Dec 25, 2026, and the repo is public
- **Done:** `v0.1.2`, released on Dec 26, 2026, with everything Pau asked for after the first release (`d13.patch` to `d18.patch`): own shortcuts, notifications, the folder for new files, pulling things off the shelf, hiding from screen sharing, and everything for pins. It works on Pau's laptop. Pulling a file off the shelf into another app and hiding from screen sharing work on GitHub's Windows, and weren't heard from her laptop yet
- **Done:** everything for `v0.1.3` (`d19.patch`): pinning pictures, PDFs and texts from the shelf, any colour for the pens, 10 pins at a time, settings in four groups, Clear all on the page with the finished reminders, better names for long files and links, and the guide and the README for all of it. The details are in `docs/scope.md`. On her laptop these work: pinning a PDF, a photo, a text and a snap, turning pages, drawing with a colour of her own, a new name for a pin, and the small cat at the side. Not heard yet: ten pins at a time, the settings in four groups, and Clear all
- **Done:** what goes back to the shelf stays what it is, with the drawings on their pages (`d20.patch`), and a pin takes less memory while nobody touches it (`d21.patch`). Both work on her laptop: a page of a PDF went from 10 MB to 2
- **Done:** a page of a PDF comes in the right size at any zoom of the screen (`d22.patch`). At 125% it had 56% more pixels than it needs. Pinned PDFs work with it on Pau's laptop
- **Done:** after "Hide for 1 hour" the cat comes back by itself, with the reminders that came due meanwhile, and Quit also closes an open window to pick a file or a folder (`d23.patch`). Pau says it's fine
- **Done:** `v0.1.3`, released on Dec 27, 2026, with the `TaDock.exe` from build #23
- **Agreed on Dec 30 for `v0.1.4`** (asked by Pau, after someone else tried TaDock). Four patches, and everything they check is in `docs/scope.md` under "For v0.1.4". How it looks is on the boards that start with H:
  - `d24.patch`: a reminder made from a snap keeps its picture, and can show it when it's due. One from a file or a link can open it
  - `d25.patch`: the shelf opens a snap as a picture first, Remind me on the shelf and on pins, and the end of the settings with the cat in a box and Check for updates
  - `d26.patch`: Google Calendar or another calendar app, without any sign-in in TaDock. When a reminder that was added there changes, TaDock asks if the calendar should change too, with the look that Pau picked: the paw
  - `d27.patch`: the guide, the README with its pictures, the docs and the version
- **Tested by Pau on Dec 31:** `d24.patch` to `d27.patch`. What worked: the picture with a reminder, links, adding to Google Calendar. What didn't: a time in the name or the note wasn't heard, what she typed was gone after a click in another window, not every row on the shelf had the same buttons, a snap couldn't be saved as a picture, and the steps for the calendar opened many tabs and left doubles
- **Built, waits for Pau's test:** `d28.patch`, for all of that. The calendar is hidden in `v0.1.4` (`Settings.calendars` is false, and only the tests turn it on). All of its code stays
- **Agreed on Dec 31 for `v0.1.5`:** Google Calendar with one sign-in, so TaDock adds, changes and removes by itself. The question with the paw stays, "Other" goes, and the list shows what is in there. A sketch comes first
- **Later, maybe:** a box in Draw that covers names or numbers before a snap is shared
- **Next:** the release of `v0.1.4`, as soon as Pau says that it works. Android after that

## Project rules
- Keep it light. Check memory, CPU and app size against the targets in `docs/scope.md` before adding any library.
- What just sits on the screen keeps as little in memory as it can. Large pictures are folded, or made again when someone needs them (`Sheet::rest`).
- No rotation, stretching or frosted glass in the UI. The light way of drawing can't do them.
- Nothing runs on a timer while the cat naps. Wait for Windows to say something instead.
- A reminder never disappears by itself. If it was missed, it waits for the user. The card of one that is due comes back until it's answered, whatever the user does in between.
- Whatever hides TaDock for a while also sets the alarm that brings it back. The alarm is only set again when a reminder changes, or when it's set by hand. Setting it never puts off a reminder that is due right then and didn't ring yet (`next_wake`).
- Must run on Windows 10 and 11 office laptops with 8 GB RAM, offline and without admin rights.
- Never work around a company's IT restrictions.
- Screenshots and reminders stay on the laptop.
- Never save a reminder from a screenshot without the user confirming it.
- Never overwrite the original file when converting.
- Clearing the shelf never deletes or moves the user's original files.
- What comes from the shelf goes back to its own row and stays what it was. Never make a new row out of it (asked by Pau, Dec 26).
- The picture of a reminder is its own copy. It's not a pin and not a thing on the shelf, so none of their rules may apply to it (asked by Pau, Dec 30).
- What someone typed is never thrown away because another window came up. What isn't saved, added or answered stays open, then waits on the line at the top (`Reminders.waits`), and only Back or the x drops it, with Undo (asked by Pau, Dec 31).
- Every row on the shelf has the same buttons in the same places. What can't be done is grey (asked by Pau, Dec 31).
- Looking at the picture, the file or the link of a reminder never answers it. Only Done, Snooze or a new time does (asked by Pau, Dec 30).
- TaDock never changes the user's calendar by itself. It asks first, and only says that something is in there after the user said so (agreed with Pau, Dec 30).
- Only the name, the time and the repeat of a reminder go in a calendar. Never its picture, its text or the name of a file.
- Snippets are not for passwords. Say so in the app.
- The cat is neutral: "the cat", "it", or the name the user gave it. Never she or he, also not in comments (asked by Pau, Dec 25).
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
