# TaDock: scope and plan

Last updated: Dec 31, 2026
Status: `v0.1.3` is out since Dec 27, with all 9 features (D4 to D9) and everything Pau asked for until then. The next one, `v0.1.4`, is built in five patches, `d24.patch` to `d28.patch`, see "For v0.1.4".

## Name
TaDock = Taurus + dock, and it sounds like "ta-da!".

## What it is
A very light Windows desktop widget for daily use. It turns a screenshot into a reminder, converts files, and keeps quick actions within reach. Mobile (Android) comes later.

For Pau's own use first. The repo is public since Dec 25.

## One-day build
Pau has one day and is aiming for all 9 features. Build in this order, so whatever is finished always works. Each step must work before the next one starts.

- D1. Create the private repo and add the docs.
- D2. Set up GitHub to build the Windows app, then test an empty notch: see-through around the cat, stays on top, memory, CPU, and whether Windows warns about it.
- D3. Lock look F and write a short `DESIGN.md`.
- D4. Reminders and quick add, with missed reminders and starting with Windows, because without those two a reminder can't be relied on. Save the time each reminder is finished from the first version, so the history has data from day one.
- D5. Snap: capture, read the text, suggest a reminder, copy the text.
- D6. Pin a screenshot.
- D7. Snippets and letter case converter.
- D8. Convert documents: MD and TXT, PDF, Word, then Excel.
- D9. Convert images, then the shelf.
- D10. Final check on Pau's laptop, and a short README.

If time runs short, these move to after the one-day build first: the history screen (its data is still saved from day one), the shelf, converting images, repeating reminders, changing the shortcuts. Android always comes after. The stages further down stay as the full plan.

Why this order: Isola (github.com/Scriptily/isola-notch), a free Windows notch app, already has a shelf, image conversion, typed reminders and copying text from the screen. TaDock builds what Isola doesn't have first: screenshot to reminder, Taglish dates, document conversion, pinned screenshots, snippets and letter case. Isola is GPL-3.0, so its code is never copied.

GitHub builds the app, so Pau does not need to install Rust or the C++ Build Tools on her laptop.

## v1 features (Windows only)
1. **Snap to reminder:** press a shortcut, drag a box on the screen, and the app reads the text and suggests a title, date and time. The user always confirms before it saves.
2. **Reminders:** list, snooze, done, repeat, a history of what was finished, and catch-up for reminders missed while the laptop was off.
3. **Quick add:** type something like "pasa report bukas 3pm" (English and Taglish).
4. **Copy text from screen.**
5. **Convert files:** see the table below.
6. **Shelf:** park files, links, text or screenshots, then click one to copy it and paste it anywhere. See "Shelf rules" below.
7. **Pin a screenshot:** it floats on top of other windows until closed.
8. **Snippets:** a searchable list of saved text with one-click copy. Each one has a name and its text, and there is no limit on how many.
9. **Letter case converter:** UPPERCASE, lowercase, Sentence case and Title Case. Copy text, pick a case, then paste.

## Shelf rules (proposed defaults)
- Items stay for 7 days, even after a restart, then clear by themselves. Settings: 1 day, 7 days, or until removed.
- Any item can be kept, so it never clears.
- Each item shows how long it has left.
- There is no limit on how many items it holds. See "How many snippets and shelf items" below.
- Files on the shelf are links to the original. Clearing one never deletes or moves the real file.
- Screenshots that exist only on the shelf go to the Recycle Bin when they clear.

## Conversions
| From | To | How |
|---|---|---|
| DOCX, XLSX | PDF | The laptop's own Word or Excel |
| PDF | PNG | Windows' own PDF tools |
| PDF | TXT, MD | Built in; scanned pages use OCR |
| PDF | DOCX | Word; complex layouts will shift |
| DOCX | TXT, MD | Built in |
| MD, TXT | DOCX, PDF | Built in, simple layout |
| XLSX | TXT, MD | Built in, as tables |
| PNG/JPG | PDF, JPG/PNG, GIF, TXT | Built in, with Windows' own picture tools; TXT uses OCR |
| WEBP, BMP, HEIC | PNG, JPG, PDF, TXT | The same, if Windows can open them |
| GIF | PNG | Built in, one image per frame |
| A few pictures | GIF that moves, PDF | Built in, up to 100 at a time |

- DOCX or XLSX to PDF, and PDF to DOCX, need Office installed. Without it, the app says so instead of producing a messy file.
- Pairs that don't make sense (like GIF to XLSX) are not shown.
- Choosing or dropping a file never converts it by itself, and neither does picking a type. Only the green button does, and it says what will happen: "Convert to PDF" (changed after Pau's test, Dec 25). Until then the file can still be changed.

As built after Pau's tests of D8 and D9 (Dec 25):
- **What can become what** shows on the screen before a file is chosen. After that, one line says what the new file is good for, like "Only the words, without the design".
- **A few pictures at once** become one moving GIF, or one PDF with a picture on every page. Choose them together, or drop them on Convert together. They go in the order of their names, so "Photo 2" comes before "Photo 10".
- **The moving GIF** has the size that most of the pictures have, at most 1280 on the longer side. The others sit in the middle of a white sheet. Every picture shows for 0.2, 0.5, 1 or 2 seconds, and it starts over at the end. If the file gets larger than 25 MB, which is what most mail and chat apps take, the pictures get smaller.
- **The colours of a GIF:** it can have 256 at most, and TaDock finds the best ones itself. Paper, grey boxes and other flat colours stay exactly the same, and only photos get fine dots for the colours in between. Before Pau's test, Windows did this and put dots in every grey box.
- **Excel to PDF:** a sheet that is wider than the page used to be cut into pieces. Now it gets smaller until it fits, and a much wider one lies on its side. It never gets smaller than about 40%, because nobody could read that. If someone already set up how a sheet prints, that stays. Nothing of this is saved in the original. On Pau's laptop, the sample budget went from 5 pages to 2 (Dec 25).
- **PDF to TXT and MD:** a block of code keeps its lines in order, also when it's in two columns. **MD to PDF:** long lines of code get slightly smaller letters before they wrap.
- **Excel to TXT and MD:** a title or a note above the table stays a line of text, and doesn't become the names of the columns.

As built in D9 (images):
- **JPG to PDF** puts the photo in as it is, so nothing gets lost. The page has the shape of the picture and is as wide as the paper, or smaller for a small picture.
- **A photo taken sideways** comes out the right way up. Newer phones add a note about what the colours mean, and TaDock follows it (not tested with a real one yet).
- **GIF to PNG:** a moving one gives every frame, the way it shows, in a folder called "Party frames".
- What is see-through becomes white in a JPG or a PDF.
- PNG to JPG, JPG to PNG, and WEBP, BMP and HEIC weren't in the first plan. Windows' tools can do them at no extra weight, and pictures saved from a website are often WEBP. (Proposed)

As built in D8:
- **Which file:** Choose file opens the window of Windows, and TaDock folds while it's open. Or drag a file onto the cat, or anywhere on the Convert screen. One file at a time, except pictures. A file that wasn't converted yet is still there the next time.
- **Where the new one goes:** next to the original, or to Downloads, or to any folder the user picks (asked by Pau, Dec 26). "Save in" on the Convert screen says which, and a click there changes it. Only the last three folders stay in the list, so it never gets long: a fourth takes the place of the oldest. The x under the mouse takes one off sooner, with Undo. That never touches the folder itself. It's the same setting as in Settings, so it stays until it's changed. If that name is taken, it becomes "Report (2).pdf". If the folder isn't there anymore, or Windows doesn't allow saving there, or the file was opened from inside a zip, it goes to Downloads. The card always says where it is.
- **PDF to PNG:** 200 dots per inch, at any zoom of the screen (since `d22.patch`; before, it was 250 at 125%). One page is one picture. More pages go in a folder, "Report pages".
- **Word and Excel** work in the background, with one of their own: nothing shows, macros are off, and the original is only read. What is already open in them isn't touched. If the user opens a document while they work and Windows hands it to that one, TaDock leaves it open.
- **PDF to DOCX:** Word may first ask about converting the PDF. TaDock brings that message to the front and says "Word has a question for you". It doesn't change a setting in Word to hide it.
- **Protected files** aren't opened. That includes a PDF that can be read but not copied from; only its pages can become pictures.
- **What the simple layout keeps:** headings, bold, italic, lists, tables, links and code. Pictures, page headers and text boxes are left out. Excel to text gives every sheet that isn't hidden, with the last results of the formulas.
- **Stop** works at any moment, also while Word is busy. Files over 300 MB are refused, and after 10 minutes TaDock gives up.
- **If something fails:** the card says why. `converting.txt` in TaDock's folder (`%LOCALAPPDATA%\TaDock`) keeps the last 40 problems in more detail, without the names of the files or what is in them, and it never leaves the laptop.
- **Works with** the real Word and the real Excel on Pau's laptop (Dec 25).
- **Memory:** converting happens in a second copy of TaDock that closes right after. A PDF of 1,600 pages took 2 seconds and 350 MB there, and TaDock itself stayed the same.
- **Remind me** on a dropped file starts a reminder with its name, for tomorrow at 9 AM unless another time is picked. When it's due, the card can open that file (since `d24.patch`). **Keep** puts it on the shelf.

## Not in v1
Accounts, sync, cloud AI, mobile, and audio or video conversion.

## Later, in this order
1. Blur private information before sharing a screenshot
2. Remove location data from photos
3. Compress images, and merge or split PDFs
4. QR reader and file hash checker
5. Clipboard history that skips passwords
6. CSV and JSON conversion

Moved out of v1 (proposed, Dec 24):
- Dragging a file out of the shelf. Windows needs separate code for it, so v1 copies the file instead. (Built after the release, see below.)
- Snippet starter packs: Excel formulas, Windows shortcuts, common replies, and Git and terminal commands. None on by default.
- camelCase, snake_case and kebab-case in the letter case converter.

Other ideas, not ordered: clean paste, work modes, focus timer, keep awake, laptop and network info.

## Limits to design for
- Windows 10 and 11, office laptops with 8 GB RAM
- Works offline and installs without admin rights
- Screenshots and reminders stay on the laptop
- If a company blocks apps its IT hasn't approved, the app needs IT's okay. It does not work around the block.

Measured on Pau's laptop on Dec 24, 2026 (Windows 11 26H2, 125% zoom), with the empty notch:

| | Target | Measured |
|---|---|---|
| Memory while resting | under 30 MB | 1.4 MB |
| Memory with the window open | under 100 MB | 2.6 to 3.2 MB |
| Installer | under 20 MB | no installer yet, the app is 6.3 MB |
| CPU when idle | about 0% | 0.0% |

With all features (Dec 25): 4.0 MB of memory while the cat sleeps and 0% of the processor on Pau's laptop, and an app of 10.8 MB. The app of `v0.1.4` is 13.1 MB, still under the target of 20.

Memory of pins on Pau's laptop, from her screenshots of the Task Manager (Dec 27). The first column was too much, so `d21.patch` makes a pin lighter while nobody touches it:

| | `d20.patch` | `d21.patch` |
|---|---|---|
| The cat asleep, nothing pinned | 4.8 MB | 4.5 MB |
| A small snap, with a line on it | 5.1 MB | |
| A page of a PDF, with lines on it | 15.1 MB, a small one | 6.7 MB, a large one |
| The same page as a small cat at the side | | 5.2 MB |
| A text, with a line on it | 6.7 MB while drawing | 6.3 MB, and 6.9 while drawing |
| A photo, half as wide as the screen | | 9.8 MB, and 16.4 while drawing |
| Everything back on the shelf | | 5.7 MB |
| The second copy that opens a PDF, until it closes | 28.6 MB, 20 seconds | 20.6 MB, 10 seconds |

## Stack
| Part | Choice | Status |
|---|---|---|
| Language | Rust | Decided |
| UI | Slint, a notch at the top of the screen, drawn without the graphics card | Decided |
| Window | Our own see-through window that Slint draws into, with no extra window library | Works on Pau's laptop |
| Storage | SQLite, on the laptop | Decided, built in D4 |
| Text reading (OCR) | Windows' built-in OCR, Tesseract as backup | Built in D5. GitHub's build page shows how well it reads |
| Date reading | Our own English and Taglish rules (`core/tests/phrases.md`) | Decided, built in D4 |

The app's logic goes in its own Rust core, separate from the UI, so the UI can be swapped and Android can reuse it.

**Why without the graphics card:** another small Windows tray app made with Slint reports 21 MB when idle that way, and 91 MB with the graphics card (https://dev.to/hofknecht/rewriting-a-c-winforms-tray-app-in-rust-and-slint-for-windows-macos-and-linux-18ob). TaDock itself uses 4.0 MB on Pau's laptop, with every feature in it. This way of drawing has limits: nothing can rotate or stretch, and there is no frosted glass. So the panel is a solid colour, and the tail wag is a few drawn frames.

**Credit:** Slint's free licence allows giving the app to others if it shows the "AboutSlint" badge on a screen that opens from the main menu, or if the badge is on a public web page, best where the app can be downloaded. TaDock has it in the settings, and in the README.

**Everything inside:** a Windows app made with Rust needs `VCRUNTIME140.dll`, which not every laptop has. It's inside `TaDock.exe` since Dec 25, and GitHub checks that after every build.

## Risks to test first
- **OCR:** Microsoft's docs limit the built-in OCR to desktop apps with "package identity" (a certain type of installer), but Microsoft's own PowerToys uses it without one. Filipino isn't one of its languages, so Taglish is read with English. It works on Pau's laptop, and read a Taglish chat without a mistake (Dec 24).
- **Memory:** fine so far, but that is the empty notch. Check again after each stage.
- **See-through window:** the space around the cat must be see-through and let clicks reach the app behind it. D2 uses our own window for this. The see-through part works on Pau's laptop. Clicks beside the cat are still to confirm there.
- **Where things are saved:** `%LOCALAPPDATA%\TaDock` on the laptop, with one backup a day beside it.
- **Windows warnings:** the app isn't signed, so Windows may warn the first time it opens, and a laptop with Smart App Control on may block it. It opens on Pau's laptop.
- **Drag and drop:** works on Pau's laptop, from a folder and from Opera (Dec 25). GitHub also drags a file onto the cat with a real mouse on a real Windows after every build, and says how it went. Google Drive keeps its files inside the page, so those can't be dragged to any app. Windows 11 has a bar of its own for dragged files at the top of the screen (Settings, System, Nearby sharing, Drag Tray), which could sit in the way. Pulling things off the shelf into other apps is built since Dec 26, and still to confirm on Pau's laptop.
- **Office conversions:** they depend on the Word or Excel version on the laptop. Both work on Pau's laptop (Dec 25). Hard cases, like a password or a question from Word, were only tested with a pretend Word and Excel.
- **Notch:** it stays on screen, so it must stay light and keep out of the way of full-screen apps.

## Stages and tasks
**Stage 0: Setup and risk check**
1. Create the private repo and add these docs.
2. Set up GitHub to build the app, so nothing has to be installed on Pau's laptop.
3. Test OCR on 10 real screenshots, including Taglish chats.
4. Test an empty Slint notch: see-through window, memory and CPU.
5. Test Word to PDF on Pau's laptop.
6. Decide: continue with Slint or switch to Tauri.

**Stage 1: Design**

7. Compare 2-3 notch looks side by side; Pau picks one.
8. Write `DESIGN.md`.

**Stage 2: Reminders**

9. Tray icon, shortcut and main window.
10. Reminder storage and list.
11. Timing, notifications, snooze and catch-up.
12. Quick add with date reading.

**Stage 3: Snap**

13. Drag-to-select capture, including multiple monitors.
14. OCR and copy text.
15. Suggested reminder and confirm screen.
16. Pin a screenshot on top.

**Stage 4: Shelf and text tools**

17. Shelf: drop in, copy, and open.
18. Shelf timing: time left, keep, and clearing.
19. Snippets with search.
20. Letter case converter.

**Stage 5: Convert**

21. Images, started from the shelf.
22. PDF.
23. Word, MD and TXT.
24. Excel.

**Stage 6: Release**

25. Settings, start with Windows, and memory check.
26. Polish, installer and README.
27. One week of daily use, then fixes.

**Stage 7: Android**

28. Share a screenshot to the app.
29. Phone notifications.

Stages 2 to 5 each end with a version Pau can install and use.

## The notch (chosen)
A small notch at the top edge of the screen instead of a normal window. It grows and shrinks like a phone's dynamic island, with TaDock's own look.

Design boards: https://claude.ai/artifact/Rc1UN26a2WHdPuSRhPsqTH (F. Try it, F. TaDock, F. On a dark screen, for pinned snaps the ones with G, and for `v0.1.4` the ones with H)

- Resting: only the cat, asleep on a small ledge, so it doesn't cover browser tabs or a title bar. The cat always goes back to that by itself, however soon the next reminder is (changed after Pau's test, Dec 24). The pill with the next reminder shows while the mouse is on the cat. Ten minutes before something is due it also comes out for 8 seconds, without a sound
- Place: drag the cat to slide TaDock left or right along the top. It remembers the spot and always stays inside the screen. With two monitors it sits on the main one (proposed)
- Full screen: TaDock hides while an app really uses the whole screen, like a video, a game or a slideshow, for more than half a second. A window that is only maximized doesn't count, and neither do Alt + Tab, the Start menu, the desktop or the screenshot tool. A reminder that comes due then only plays its sound, and shows as soon as the app leaves full screen (proposed)
- On top: TaDock moves above every window that opens or comes to the front. Only Windows' own screens, like Alt + Tab and the Start menu, can still cover it for a moment. No app can go above those
- If it hides when it shouldn't: `hidden.txt` in its folder on the laptop (`%LOCALAPPDATA%\TaDock`) lists the last 40 times it hid, with the time, the program and the size of its window. It has no window titles, and it never leaves the laptop
- Right-click the cat: Hide for 1 hour, Settings, Quit. While hidden, reminders wait quietly and show when it's back (proposed)
- Colours: light and dark. The panel is solid, and the cat has a thin edge so it still shows on a window of its own colour
- Keyboard: opening TaDock takes the keyboard, and closing it gives the keyboard back to the app that had it. Pointing at the cat never takes it
- Reminder due: it grows to show the reminder with Done and Snooze, then shrinks back
- Click or shortcut: opens to Quick add, the reminder list (it scrolls), Snap, Convert, Snippets, Case and Shelf. Click the cat or anywhere else to close
- Drag a file onto it: choose convert, remind me, or keep on the shelf

## Choosing a time (as designed in look F)
- **Typing:** today, tomorrow, bukas, makalawa, weekdays (friday, sa lunes), dates (dec 28) and "in 20 min". No time typed: offer two quick times that follow the clock, plus a calendar button.
- **Picker:** one big line always shows the result, like "Mon, Dec 28, 4:30 PM", and how far away it is. You can type over it ("fri 4:30pm"). Below it, the next 7 days starting today, then the whole day as one bar: slide the cat's paw, or click a spot or an hour. Dragging moves in 15-minute steps, the arrows in 5. Clicking the month name opens a full month for far dates.
- **Picker, helpful details:** dots show reminders already set that day, night hours are shaded, and time that has passed is blanked out and can't be picked. It warns when another reminder is less than 15 minutes away.
- **Where it opens:** the calendar button in Quick add, the name or time of any reminder, Edit after a snap, Remind me on a dragged file, and Snooze until.
- **Snooze:** 10 min, 30 min, 1 hour or 3 hours in one click, or "Snooze until" for any day and time. It can always be undone.

## Missed and repeating reminders (as designed in look F)
- **Laptop was off or asleep:** one card shows on return, like "3 missed", with Later and See them. In the list they are labelled Missed. Opening one suggests the next full hour.
- **Ignored while the laptop was on:** it waits at the top as "Missed 3:00 PM" until it is ticked, snoozed or changed. A reminder never disappears by itself.
- **Several due at the same time:** show the first and say how many more. (Rule only, not in the demo.)
- **Due while someone is busy in TaDock:** the sound plays, and a small banner comes up below the open panel, with Snooze (ten minutes) and Done. Typing goes on. If nobody answers, the large card comes up when the panel is closed (changed on Dec 26: before, nothing showed until then, so a user saw it too late). It's the same for what was missed while a panel was left open.
- **Heads-up:** the pill comes out for a few seconds before something is due. 10 minutes at first, or 5, 30, or never.
- **Ringing again:** off at first. A reminder that nobody ticked, snoozed or changed can ring again every 5 or 15 minutes, for an hour at most.
- **Sound:** the one Windows uses for reminders, or TaDock's own chime, bell and meow, or a file of the user's own, or none. All with their own volume. The chime and the bell are made by its code (`core/src/sound.rs`). The meow is a stock sound that Pau picked on Dec 26, and `core/sounds/README.md` says where it's from and what its licence allows.
- **A sound of the user's own** (WAV, MP3, M4A, WMA, FLAC and what else Windows can play): the user picks the part that plays, from 0.3 to 15 seconds (asked by Pau, Dec 26). It starts with the first 5. Only that part is saved as a WAV, so it still plays when the first file is gone. To pick another part, the file has to be where it was. If it isn't, TaDock says so, and the part from before stays.
- **Nobody touches the card for a minute:** the card closes, but the cat keeps its eyes open until the reminder is ticked, snoozed or changed. Pointing at the cat says "Missed 3:00 PM". If nobody touched the laptop in that minute, the card waits until someone is back. It also waits while the picture of the reminder is open (since `d24.patch`).
- **Repeat:** Once, Every day, Weekdays, weekly on that day (Every Fri), or monthly on that date (Every 25th). Set it with the Repeat button in the edit screen, or type it: "every friday 5pm", "araw-araw 9am", "tuwing linggo", "weekdays".
- Finishing a repeating reminder makes the next one. If it was missed for several days, it shows once, not once per day.
- A month without that date uses its last day, then goes back to the original date the month after. Save the original date, or a reminder on the 31st slowly turns into the 28th.
- Check the clock again when the laptop wakes up or its time changes.

## Editing names, notes and files (as designed in look F)
- **Reminder name and note:** both sit at the top of the same screen as the date and time. Clicking a name opens it with the name selected. A cleared name goes back to the old one. The note shows in the list, and up to four lines of it when the reminder is due. Opening the reminder shows all of it, up to ten lines before it scrolls.
- **Snap:** the text it read is saved as the note, so the original message stays with the reminder. Since `d24.patch` its picture stays, too, see "For v0.1.4".
- **Converted file:** click its name to rename the new file. The original is never renamed. Undo gives the old name back, for as long as the card is there.
- **Shelf:** renaming a file renames the real file on the laptop (decided by Pau, Dec 24). "File renamed" and Undo show for 2 minutes, also after TaDock was closed. If Windows refuses because the file is open in another app, or a file with that name already exists, say so and change nothing. Renaming a web link changes only its label.
- The file type (.pdf, .docx) can't be changed while renaming, and characters Windows doesn't allow are left out. Enter saves, Escape cancels.

## What a snap can give (as designed in look F)
- **Text with a time:** suggests the reminder, ready to confirm or edit.
- **Text with no time:** suggests the name, and Remind me asks for the time.
- **Only a picture:** no text to copy, but it can still be pinned, kept or used for a reminder.
- **Keep** puts the picture on the shelf (D9). **Pin** floats it on top of other windows.

As built in D5:
- Ctrl + Alt + W or the Snap button freezes and dims the screen, on every monitor. Drag a box, or press Esc, right-click, Cancel or the shortcut again to stop. TaDock steps aside while the box is drawn.
- It also works over a full screen app, like a slideshow. TaDock shows until the snap is done, then hides again.
- The card never takes the keyboard, and closes by itself after a minute. Remind me can be undone, and then the card comes back.
- In a chat, the newest message with a time wins. "3pm pala" or "sa Monday na lang" changes the plan above it. A time like 2:07 PM with nothing beside it is when the message was sent, so it's skipped.
- What it understands is listed in `core/tests/snaps.md`.
- Windows sometimes reads a 9 as a small g. So "gam" is 9am, and "g:30" is 9:30 (seen on Pau's laptop, Dec 25).
- If Windows can't read the text at all, the card still comes up, so the picture can be pinned or used for a reminder.

As built in D6:
- **Pin** on the card of a snap closes the card, and the picture stays on the screen right where the box was. There can be ten at a time (since `v0.1.3`).
- Drag the picture to move it, and drag any side or corner to resize it. It keeps its shape, and the opposite side stays where it is (every side since Pau's test, Dec 24). It never takes the keyboard from the app in use.
- A very large snap starts smaller, at three quarters of the screen at most.
- **Unpin** takes it off, with Undo for 5 seconds. There's no Undo while TaDock is busy with something else or hidden.
- It stays on top until Unpin, also over full screen videos and games, and while TaDock is hidden for an hour. (Proposed)
- A pin on the screen isn't saved. It's gone when TaDock quits or the laptop restarts. The shelf is for keeping it. (Proposed) Since `v0.1.3`, what came from the shelf goes back there by itself.
- "Hide from screen sharing" covers pins too (built Dec 26).

As built for pins on Dec 26 (asked by Pau):
- **A name:** at first the one on the card of the snap. A click on it changes it, up to 80 letters. Without anything in it, the old name stays.
- **Crop:** the whole snap comes back with a box on it. Its sides, its corners and all of it can be pulled, and it never gets outside of the picture or too small to hold. What's cut off isn't lost, so it can be changed again.
- **Draw:** red, black, white, and a yellow marker, or any other colours (see below). The arrow or Ctrl + Z takes back one line at a time. A line that goes over the edge of the picture just ends there.
- **Small:** with the arrow, or by pulling the pin against the left or the right side of the screen. It keeps clear of the other small ones. A click opens it where it was, and pulling it off the side opens it under the mouse. If a monitor is unplugged, it goes to the one that is left.
- **Right-click:** Copy picture (as it looks, with the drawing), Copy text, Crop, Draw, Rename, Make it small, Keep on the shelf, Unpin.
- **On the shelf:** drop a pin on the cat, or pick Keep on the shelf. Its row says Pin, and a click brings it back the way it was. Undo puts it back on the screen. A pin that is on the screen and on the shelf at the same time is only updated, never listed twice. Its x also puts it back, with what was drawn on it since then (Dec 26).
- **What is saved for that:** the picture as it looks, and next to it the whole snap, if it was cropped or drawn on. Copying, or pulling it off the shelf, only ever gives the first one, so nobody gets to see what was cut off by accident. Removing it from the shelf puts both files in the Recycle Bin.
- **The keyboard:** a pin only takes it for a name, a crop, a drawing or its list, and gives it back to the app from before.

As built for `v0.1.3` (Dec 26, asked by Pau):
- **From the shelf:** Pin on the row puts a picture, a PDF or a text on the screen, and it stays on the shelf, too. A picture works like a snap. Of a moving GIF, the first picture shows. A PDF shows one page at a time. A text is a page of paper with up to 20 lines, and a long one has more pages. Links, folders and other files have no Pin. Word and Excel files can be converted to PDF, and that can be pinned.
- **Pages:** the arrows on the page or the mouse wheel turn them. Every page keeps its own crop and its own lines. If a taller page has to move the pin up, the next one goes back to the old place.
- **Back on the shelf** it's the same thing as before, in its own row (changed after Pau's test, Dec 26). Before, only the page that showed went there, as a pin called "Report, page 2", next to the file. Now the row remembers all of it: the crop and the lines of every page, the page that was open, the size, the place, and the name of the pin. Pinned again, it looks like that. Dropping it on the cat, Back to the shelf in its list, and its x all do the same, with Undo. When TaDock quits or the laptop restarts, it also goes back. If its row was taken off meanwhile, the x only closes it, and the cat puts it on the shelf again.
- **The file never changes.** Cropping, drawing and a new name only change the pin. A click on the row copies the file without them. Copy picture in the list of the pin gives a page with them. Only a text without a file gets its new name from the pin.
- **A snap from Keep** stays a snap with the drawing of a picture in front of it, and a click copies it. It's TaDock's own picture, so what is drawn on it is in that copy, like for a pin.
- **Sharp at any size:** when a small part of a page is made larger than it is, TaDock opens the file again and makes that page larger, up to 8 million pixels.
- **Light:** a second copy of TaDock opens the file and hands over one page. It closes 10 seconds after the last page was turned, and right away for a photo or a PDF with a single page. Nothing runs in between, and a PDF of 100 pages takes as much as one with a single page.
- **Even lighter while nobody touches it** (changed after Pau's test, Dec 27): a page is made as large as the screen, also for a small pin, so it's sharp when someone pulls it larger. That took 3 MB, and twice as much with a line on it. Now it's folded as soon as nobody pulls it or draws on it: a page of text to about 4% of that, a photo to about two thirds. Opening it again takes a few milliseconds, and nothing of it gets lost. A small one at the side keeps no large picture at all. It's the same for snaps.
- **The right size at any zoom** (Dec 27): Windows makes a page of a PDF larger than it's asked for, by the zoom of the screen. At 125% that was 56% more pixels, and at 200% it would be four times as many. TaDock now looks at that first, and asks for less.
- **Clicking Pin again** brings the pin that is there to the front. If the file can't be opened, the row says why: "It has a password", "Not found".
- **Ten at a time,** open and small ones together. At the next one, Pin says "10 pins already. Unpin one first." Nothing is taken off by itself, Keep still works, and Undo can always bring one back.
- **Colours:** a click on the pen that is already picked opens twelve colours, and Any colour. The new one takes the place of the old one, on every pin, until it's changed again. The marker has lighter ones and never hides what is below it, whatever its colour. Lines that are drawn already keep theirs, also on a pin that was kept with an older TaDock.

## How many snippets and shelf items (as designed in look F)
- **No limit on either.** Both lists show about five rows, then scroll, and both can be searched.
- **Keeping it light:** snippets are only text, and files on the shelf are only links, so they take almost no space. Draw only the rows on screen. Test with 1,000 snippets (D7) and 500 shelf items (D9) and check the memory target still holds.
- **Screenshots that exist only on the shelf are real pictures**, so they do take space. They clear after 7 days unless kept. If the kept ones pass 500 MB in total, TaDock says so and lets the user choose what to remove. It never deletes them by itself. (Proposed)
- **Snippets:** click to copy, pencil to change or delete. Typing a new name and pressing Add starts a new one. The add screen stays open while the user copies text from another window. With no name, the first words of the text become the name.
- **Shelf:** Add opens the Windows file picker, same result as dragging a file in. Click a row to copy the file itself, ready to paste into an email or a folder. The pencil renames it. Pointing at a row shows Pin, Open and an x. The x only takes it off the shelf and never touches the real file. Adding the same file twice moves it to the top instead of listing it twice.
- Delete and Remove can be undone for 5 seconds.

As built in D9 (the shelf):
- **What goes on it:** files and folders with Add (more than one at a time) or by dropping them on the cat and letting go on Keep. Links and text can be dragged from a browser or a document the same way. Keep on the card of a snap puts its picture there, under the name on the card.
- **Text:** a text file, a CSV or a log, and text that was dropped, can be read right in TaDock with Open. There it can be copied or added to the snippets, and Copy text in the row does it in one click (asked by Pau, Dec 25). Up to 100,000 letters. Dropped text can also go straight to a new snippet.
- **Keep in Case** puts the text there on the shelf, just as it is (asked by Pau, Dec 25).
- **A snap keeps its text**, too (asked by Pau, Dec 25). The picture and the text are one thing on the shelf: a click copies the picture, Copy text copies the text, and the search finds it by its words. Save as TXT makes a real file of the text, in Downloads or in the folder picked at "Save in" below it. That can be a new folder, and the text waits there with everything that was typed (asked by Pau, Dec 26).
- **Changing a text:** text that TaDock keeps itself, also the one in a snap, can be changed right there. It's saved on the way out, and the row offers Undo for 2 minutes. With nothing in it, the old text stays. A real text file only changes in its own app.
- **Pictures from a web page** are kept as the picture itself. If the page doesn't hand it over, its address is kept.
- **If the shelf never clears**, there is no time left and no Keep button.
- **Copying:** a click copies the file itself, and TaDock closes. Ctrl + V then puts a copy in a folder, an email or a chat. The original is never moved. A link or a text is copied as text.
- **Text that says when:** dropped on Remind me, "Meeting bukas 3pm" fills in the time by itself. The user still saves it.
- **Time left** shows in days, and in hours on the last day. Keep makes it stay. Taking that back starts its time again.
- **Clearing** happens when the shelf opens, at midnight, and when the laptop starts or wakes up. Changing the setting never clears anything at that moment.
- **Screenshots** that are only on the shelf are in `%LOCALAPPDATA%\TaDock\shelf`. When they clear or are removed, they go to the Recycle Bin. If the kept ones take more than 500 MB, the search field says how much.
- **Pulling something out** (built Dec 26): press on a row, move, and let go in a folder or another app. A file goes as a copy of the file, a snap as its picture, and a link or a text as text. Only "copy" and "link" are offered to the other app, never "move", so the original always stays. TaDock never takes back its own: letting go on the cat only opens the shelf again.
- **A file that was moved or deleted** says "Not found". It can only be removed. On a drive of another computer, TaDock doesn't check, because that could take half a minute.
- **Renaming a file** renames the real file. The ending stays, another file is never replaced, and Undo gives the old name back.
- Tested with 500 things on a stand-in for Windows: about 1 MB more memory while it's open, and about 12 ms per typed letter.

As built in D7:
- **Finding one:** typing looks in the names and the texts, and names come first. The arrow keys move through the list, and Enter copies the one that is lit. If nothing was found, Enter starts a new snippet with that name.
- **After copying**, the app from before gets the keyboard right away, so Ctrl + V works at once. TaDock shows "Copied" for a moment and closes by itself.
- **The add screen** stays open next to other windows. If it gets closed before saving, what was typed is still there the next time TaDock opens. A reminder that is due goes first. In the text, Enter makes a new line and Ctrl + Enter saves.
- The empty text field says that snippets aren't for passwords, because they're saved as plain text.
- Tested with 1,000 snippets on a stand-in for Windows: about 0.5 MB more memory than with none, and a search takes about 10 ms per typed letter. Still to check on a real laptop.

## Wrong input (checked Dec 25, asked by Pau)
- **Days and times that don't exist**, like "feb 30", "every 32nd", "25:00" or "3:75pm": TaDock says "There’s no Feb 30" where the time would be, and Enter saves nothing. The calendar button is still there. The same goes for the big line in the edit screen.
- **Small typing mistakes** in the longer names of days and months are understood: "wensday", "firday", "febuary". Names and words that only look like a day aren't: "Frida", "Sundar", "sundae". "330pm" is 3:30 PM.
- **A whole message pasted into quick add:** its first 80 letters become the name, and all of it goes in the note.
- **Names:** a reminder without one keeps the old one, a snippet gets the first words of its text, and a file says "It needs a name" or "Windows can’t use that name".
- **Nothing, or only spaces:** Add, Save, Copy and Keep do nothing.
- **Very long text:** 100,000 letters is the most that can be pasted at once. Every field was tried with that many.
- What TaDock understands is listed in `core/tests/phrases.md`, and `wrong_input` in `app/tests/screens.rs` types all of this into the real screens.

## Letter case (as built in D7)
- **The text stays until the user clears it**, also after TaDock closes and whatever is copied in the meantime (asked by Pau, Dec 24). The x in the field clears it. It's never saved, so it's gone when TaDock quits.
- An empty field starts with the text that was copied last. What was just cleared doesn't come back by itself, but Paste brings it back with one click. Text that a password manager marked as secret stays out.
- **UPPER, lower, Sentence or Title only changes the text.** Another one starts from the original text again, and the same one again brings the original back.
- **A setting makes it faster**, off at first (asked by Pau, Dec 25): "Picking a case also copies it". Then Case starts with the text that was copied last, and one click on a case copies the result. TaDock stays for as long as the mouse is on it, so another case can still be picked.
- **Only Copy copies it**, and closes TaDock. Ctrl + Enter does the same. Before Pau's test, picking a case also copied right away, which was confusing: it said "Copied" without anyone pressing Copy.
- With Sentence and Title, links, emails and short forms like PDF, DTR and HR stay as they are. Units after a number and names like GitHub get their right capitals: "2.4 mb" becomes "2.4 MB". Names keep their capitals if the text was typed normally. In a text that is all capitals, TaDock can't know what a name is, so Sentence only keeps the ones it knows, like days and months.
- What it understands is listed in `core/tests/cases.md`.
- TaDock takes up to 100,000 letters at a time, which is about 40 pages. It says so if there's more.

## History of finished reminders (built Dec 25, as designed in look F)
- **Where it is:** a line under the list, like "3 done today", opens it. When the list is empty, that line sits beside "Nothing left to do", and the resting notch shows it too. On a day with nothing done yet it says "5 done this week" or "What you finished", so there's always a way in.
- **What it shows:** finished reminders grouped by day, with the time each one was finished. It can be searched by name, note or day ("yesterday", "monday").
- **Copy week** copies the last 7 days as plain text, ready to paste into a report. One day can be copied on its own, and after a search it copies only the matches.
- **Put back** returns a reminder ticked by mistake while its time is still ahead. **Do again** makes a new reminder from an old one and asks for a new time; the old entry stays in the history.
- **A click on its name** opens the same screen as Do again, so its note can be read there too.
- **How long it stays:** until the user removes it, one by one or all at once. It is only text and stays on the laptop. Clear all is at the bottom of the page itself, with Undo for 5 seconds (it moved there from the settings on Dec 26).
- Tested with 10,000 of them: every step takes a few milliseconds.
- **Left out on purpose:** streaks, points and charts.
- A reminder ticked just before adding another one must still reach the history.

## Your cat (asked by Pau, Dec 25)
- **Six to pick from** in Settings: Black, Tilapia, Orange tabby, Calico, Tuxedo and Siamese. Black is there from the start. What they look like is in `DESIGN.md`.
- One click changes the cat right away. The icon of `TaDock.exe` stays black, because Windows takes it from the file.
- **A name:** up to 20 letters, saved while it's typed. It shows where nothing is left to do: "Nothing left to do, Mochi". The pill gets as wide as it needs for that.
- The cat is never called she or he, not in the app and not in the README.

## Settings (as designed in look F)
| Setting | Starts as |
|---|---|
| Your cat | Black |
| Name of the cat | Empty |
| Small pins | Cat; or Paw |
| Start with Windows | On |
| Notifications: sound | The one Windows uses; or Chime, Bell, Meow, a file, or Off |
| Notifications: volume | 100%, which is as loud as Windows plays it |
| Notifications: part of an own sound | The first 5 seconds |
| Notifications: heads-up before | 10 min; or 5, 30, or Off |
| Notifications: ring again until it's done | Never; or every 5 or 15 min |
| Hide from screen sharing | Off, because it also hides TaDock from screenshots |
| Look | Auto, which follows Windows; or Light, or Dark |
| Shortcut to open | Ctrl + Alt + Q |
| Shortcut to snap | Ctrl + Alt + W |
| Save new files in | Same folder as the original; or Downloads, or a folder of the user's own |
| Your calendar (hidden in `v0.1.4`) | None; or Google, or Other |
| Shelf clears after | 7 days; or 1 day, or Never |
| Picking a case also copies it | Off |
| Colours of the four pens | Red, black, white and a yellow marker. Changed on the pin itself, and not in the settings |

- They are in groups (agreed with Pau, Dec 26): Your cat (the six cats, Name), General (Start with Windows, Look, Hide from screen sharing), Shortcuts (Open TaDock, Snap), and Tools (Notifications, Small pins, Save new files in, Your calendar, Picking a case also copies it, Shelf clears after). Notifications and Save new files in open a page of their own. Since `d25.patch` a fifth one, About, is at the end.
- **How to use TaDock** is the first row (asked by Pau, Dec 25). It's a tour in nine topics: the basics, Reminders, Snap, Pins, Convert, Snippets, Case, Shelf, and Make it yours. Each has two to five short pages, and every page shows what to do in a small moving scene. The arrow keys turn the pages, Esc goes back, and Try it opens the real thing.
- "Start with Windows" points to where `TaDock.exe` was last opened, so keep the app in one folder.
- **Both shortcuts can be changed** (built Dec 26, after someone's other app already used them). Click the keys, then press new ones. It takes at least two of Ctrl, Alt and Shift, or the Windows key, or one of them with an F key, because a shortcut stops working in every other app. If the keys can't be used, the reason shows and it goes on waiting. Esc keeps the old ones, and Turn off frees the keys completely.
- **Hide from screen sharing** (built Dec 26) leaves TaDock and its pins out of everything that shares or records the screen, and only the user sees them. That includes screenshots, so it's off at first. It needs Windows 10 version 2004 or newer. An older one would show a black box instead, so there the switch stays off and says why.

## After v0.1.0 (asked by Pau, Dec 26)
In this order, one patch each:
1. **Own shortcuts, and a snap that can be taken again or removed.** Built (`d13.patch`)
2. **Notifications:** a reminder that comes due while someone is busy in TaDock shows right there instead of waiting unseen. Choose the sound (TaDock's own, Windows' own, or a file), how loud it is, the heads-up before, and if it rings again. Built (`d14.patch`)
3. **Where files are saved:** the user picks the folder for converted files and for Save as TXT. Built (`d15.patch`)
4. **Pinned snaps:** crop, draw on it, give it a name, and make it small: a cat or a paw at the side of the screen that is half see-through, peeks out under the mouse and opens with a click. Or drop it on the cat, which keeps it on the shelf and can pin it again. Pau picked both looks from board G on the design boards, so it's a setting. Built (`d17.patch`)
5. **Dragging files out of the shelf.** Built (`d16.patch`)
6. **Hide TaDock while the screen is shared.** Built (`d16.patch`)
7. **The part of an own sound that plays, and a real meow.** Built (`d17.patch`)
8. **A folder for a text, right where it's saved:** "Save in" is on the page of a text from the shelf too. A folder can be taken off the list, and the page says that it keeps the last three. Built (`d18.patch`)

## For v0.1.3 (agreed with Pau on Dec 26, built the same day)
1. **Pin files from the shelf:** pictures, PDFs and texts. Built (`d19.patch`). They stay whole when they go back, with the drawings on their pages (`d20.patch`)
2. **10 pins at a time**, open and small ones together. Built (`d19.patch`). Measured in Wine: a snap of about a third of Pau's screen takes 4 MB, and ten of them 44 MB.
3. **Own pen colours:** always four pens, because a narrow pin has no room for more. They're changed on the pin and not in the settings, because that's where they're needed. Built (`d19.patch`)
4. **Settings in four groups.** Before, a 1080p laptop at 125% zoom had to scroll to see the shortcuts. Built (`d19.patch`)
5. **Clear all** on the page with the finished reminders, because clearing isn't a setting. Built (`d19.patch`)
6. **Two small fixes:** a link that is saved as TXT keeps its words apart in the name ("github.com btokne-auth"), and a name that is cut in the middle has no gap after the dots. Built (`d19.patch`)

## For v0.1.4 (planned with Pau on Dec 30)
Someone who tried TaDock wanted to see the picture again when the reminder comes, and not only its text. How it looks: the boards that start with H on the design boards. Two of them can be clicked: "The picture stays, try it" and "Your calendar, try it".

In four patches, so Pau can test each one:

`d24.patch`, built on Dec 30
1. **A reminder made from a snap keeps the picture**, as its own copy.
2. **The calendar screen shows it next to the time** (C on the board). The right side is the screen as it was, with the text. A low, wide snap goes above the text, and so does every picture on a narrow screen. A click shows it large in the panel.
3. **The due card has View picture.** It opens inside the card, and Pin makes a real pin of it. Reminders from files and links have Open file and Open link. The small banner gets the picture too.

`d25.patch`, built on Dec 31

4. **The shelf opens a snap as a picture first**, with its text one click away.
5. **Remind me on the shelf and on pins**, so nothing has to be snapped again.
6. **The end of the settings:** the user's cat in a box with its name on it, the version, and Check for updates, which opens the releases page in the browser. After a month the button turns green. TaDock never goes online itself, so it only knows how old it is.

`d26.patch`, built on Dec 31

7. **Your calendar:** None, Google or Other in the settings. Then every reminder has Add. Google opens in the browser with everything filled in, and the user presses Save there. Other makes a calendar file, which Outlook and most calendar apps can open.
8. **TaDock asks when an added reminder changes** (asked by Pau, Dec 30): "Update it in your Google Calendar too?" after a change, and "Remove it from your Google Calendar too?" when it's deleted or done early. TaDock can't reach into the calendar, so it opens the right page and stays on top as one line that says what to press. She picked its look on the boards: the paw.

`d27.patch`, built on Dec 31

9. **Guide, README with its pictures, docs, version.** "How to use TaDock" has three new pages: "The picture stays with it" in Snap, "Have it in your calendar, too" in Reminders (hidden with the calendar), and "Open a snap again" in Shelf. The README shows the same, with a clip of the paw and the steps in the calendar.
10. **What is due always rings** (found while testing). Every time something is saved, TaDock sets its alarm again. If that happened in the very moment in which a reminder was due, the alarm moved on to the next one, and the first stayed quiet until then. It was like that since the first version, but it needed the right hundredth of a second.

`d28.patch`, built on Dec 31 after Pau's test

11. **A time works wherever it's typed.** In the name it changes the big line right away, and the words leave the name when it's saved. In the note TaDock offers it, because notes often have other times in them. Only what was typed counts, not what was in there already.
12. **Nothing goes away until it's answered.** What isn't saved, added, copied or answered stays open when another window comes up. After a minute it's a small line at the top, and a click on that brings it back. The same goes for a snap and for a reminder that was missed. Back and the x still drop it, with Undo.
13. **The same buttons everywhere.** Six on every row of the shelf. Snaps, pins and the pictures of reminders can be saved as PNG, in the folder that the user picks.
14. **Passed days say so:** "Dec 28, 5 PM has passed" on the card of a snap, where it said "No time in this one".
15. **The calendar is hidden** until TaDock can change Google Calendar by itself, in `v0.1.5`. Nothing of it was removed.

Edge cases of 11 and 12, each with a test:
- Picked by hand after a time in the name: the hand wins, and the words still leave the name. After Undo they stay as text.
- "in 2 min" that is saved later counts from then. A time that has passed, or a day that doesn't exist, changes nothing.
- Two things that weren't saved both wait, the last one first. If the time of one has passed when it's opened again, it says so and suggests the next hour.
- If a reminder is done or deleted meanwhile, what was typed for it goes, too.
- A snap that isn't saved yet gets its own picture right away, so the next snap can't change it. A snap that still waits goes on the shelf when a new one is made, or when TaDock closes.
- "Snooze until" remembers what was picked there for as long as the reminder is due.
- What wasn't saved only waits while TaDock runs. After Quit or a restart it's gone, because TaDock never saves a reminder that nobody confirmed.

Not in it: a separate button for Outlook. Its links are different for private and work accounts, they can't repeat, and they stopped working for some people before.

**For `v0.1.5`: a connected Google Calendar**, so changes and deletes follow by themselves (Pau asked for this on Dec 30, and agreed on Dec 31). TaDock would get a calendar of its own in there, called TaDock, and only change that one. Google has a permission just for this, `calendar.app.created`, so TaDock never sees the user's other events. It needs a sign-in to Google, and TaDock going online for it. If Google has to review the app first isn't clear: other developers say both, and Google's console shows it when the permission is added. Until such a review is done, at most 100 people can use it. TaDock stays the one that counts: what is changed in the calendar doesn't come back. The question stays the same then, and TaDock does the steps itself.

### What it checks (asked by Pau, Dec 30)
Every line gets a test before its patch goes out.

The picture:
- The reminder has its own copy. Clearing the shelf, taking off a pin or changing another reminder never touches it.
- The reminder is saved first. If the picture can't be saved, the reminder stays, and the small card says "Saved, but without its picture. The disk is full."
- Without a picture there's no View picture, and the calendar screen looks as before. Reminders from before `v0.1.4` have none.
- If the picture is gone or broken, the card says "Picture not found". Everything else works.
- It shows at its real size at most, and is never stretched. A snap of the whole screen gets smaller until the buttons fit on the screen.
- Undo after Done or Delete also brings the picture back. 7 days after a reminder is done, its picture goes to the Recycle Bin, and the text stays with what was finished. A repeating one keeps it for as long as it repeats. Do again takes it along.
- Before the saved file is updated for this, TaDock makes a copy of it.

When it's due:
- Only Done, Snooze or a new time answers it. View, Hide, Pin and Open never do. Without an answer it's missed, the same way as before.
- The minute waits while the picture is open. For a file or a link it starts again at the click, because TaDock can't see when they're closed.
- If two are due together, the next one starts with its picture closed, so nothing private pops up.
- With ten pins up, Pin says "10 pins already. Unpin one first.", and the picture stays open.
- Hide from screen sharing also covers the picture, because it's inside the card.

Files and links:
- A file that was moved or deleted says "Report.pdf not found". It works again when the file is back.
- Only web addresses (http and https) open as a link.

As built in `d24.patch`:
- **The reminder's picture is not a pin and not a thing on the shelf** (asked by Pau, Dec 30). The pictures are in a folder of their own, `%LOCALAPPDATA%\TaDock\reminders`, so no rule of the shelf or of pins can reach them.
- **The text of the snap** is still in the note, and it's also kept with the picture. As long as nobody changed the note, the list and the card don't show it, because the picture says the same. If the picture is gone, the card shows the text.
- **In the list** a small sign after the name says what a reminder is about: a picture, a file, a folder or a link.
- **A few files from one folder** have Open folder. A picture from a web page has Open link, because the page is where it's from. The note stays free for the user's own words.
- **A pin from a reminder** goes below TaDock, or beside it if there's no room, so the two don't cover each other. It's a snap like any other, and Copy text works. Pressing Pin again brings the one that is there to the front.
- **A file that gets another name on the shelf** has it in its reminders, too.
- **The saved file:** an older `TaDock.exe` can't open it after this one updated it. The copy from before is right beside it, `tadock-before-update.db`. If that copy can't be made, for example because the disk is full, TaDock changes nothing and says why.
- **If the saved list gets damaged,** the pictures of the reminders that were lost go on the shelf.
- **Typing always goes into the field.** If the mouse moved while the panel was still opening, the field could lose the keyboard. It only happened if the field was far from where the panel starts: next to a wide picture, but also below a long note, or in a snippet that wasn't finished. The last two are in `v0.1.3`, too.
- **Memory:** the same as `v0.1.3` after the same steps. Asleep after three snaps it's 37.8 MB in Wine, and 38.0 with `v0.1.3`. The calendar with a picture takes 0.6 MB more, for as long as it's open. 0 ms of work asleep.

As built in `d25.patch`:
- **Open on a snap** shows the picture, never larger than it is, and small enough that every button fits on the screen. Its text has a tab beside the name, with everything that could be done with it before. Copy picture gives the picture itself, for a chat or a document. A click on the row still copies the file.
- **A picture from a web page** shows the same way if TaDock can read it. What is see-through in it shows as white. Any other kind, and a really large one (over 33 million pixels), opens in the user's own app, like before.
- **A damaged picture** never leaves an empty screen: its text shows, with Open picture beside its name. Without a text, its own app opens it. If it was deleted, its row says "Not found".
- **Remind me on the shelf:** the calendar on a row, or the button next to an open snap and an open text file. It stays on the shelf. Back goes to where it was pressed. A file or a folder gives Open file, a link gives Open link, a text goes in the note, and a snap gives its picture. The reminder gets that picture as its own copy when it's saved, so clearing the shelf never touches it.
- **The time comes from the text,** if there's one in it that is still ahead. "Bukas" means the day after the text was new, and not the day after today. TaDock looks at when the picture was made for that, because a snap can be on the shelf for days, or be pinned in between. With only a day it's that day at 9 AM. "Every friday" never gets old. Otherwise it's tomorrow at 9 AM. The same goes for text that is dropped on Remind me.
- **Remind me on a pin** is in the list for a right-click, also for a small one. A snap goes into the reminder the way it looks, cropped and with the drawing. A pinned file or text from the shelf gives the file or the text itself, because the pin only shows it. The pin stays on the screen.
- **While a reminder is due,** its card makes room for the calendar and shows as the banner below it. After that it's back, because nobody answered it.
- **Check for updates** opens the releases page once, also after a double click. The version and its day are together in `RELEASE` in `app/src/reminders.rs`, and a test fails if only the version was raised.
- **Memory** in Wine: 3 to 4 MB more while a snap is open, and nothing of the picture stays after that.

The calendar:
- None at first, so nothing changes for people who don't use one.
- Add saves the reminder first, so nothing gets lost without internet. A double click opens one page.
- Only the name, the time and the repeat go there. Never the picture, its text or the name of a file.
- Signs like & and #, emoji and ñ arrive the way they were typed. The & and the time work on Pau's laptop (tried with a link on Dec 30).
- The time is right, also if the calendar is set to another time zone.
- Every repeat of TaDock comes out the same there. One on the 31st uses the last day of a shorter month.
- If the browser isn't signed in to Google, the sign-in comes first and the reminder is still filled in after it. The plain link loses it then: it ends on Google's page about its calendar (tried on Dec 30, up to the sign-in).
- While the calendar is open, one line on top says "Press Save in the calendar". "I saved it" makes it Added, and the x leaves it at Add. So TaDock never says Added just because a page opened.
- An added reminder has Open, which shows that day in the calendar (the link works on Pau's laptop, Dec 30), and an x, "It's not in my calendar". With the x TaDock forgets about it and Add is back, for when nothing was saved there or it was deleted by hand.
- In the calendar a line says "Added from TaDock on Dec 30. Changes in TaDock don't show up here by themselves."
- Other: the calendar file goes in the folder for new files, and never on top of another one. If no app can open it, that folder opens, and the line says "Import Dentist.ics into your calendar".

The question about the calendar (idea by Pau, Dec 30):
- **How it looks** (asked by Pau, because the first one was only text): the paw, picked by her on Dec 30 from three looks on the board "H. The calendar question, three looks". The card has a small calendar with the old and the new time. When it opens, the paw brings the event to its new time. With the mouse on Not now it goes back. For Remove the paw pulls it out. The title is the question, and below it "Saved", "Deleted" or "Done" with the name, and Undo beside it. Then the two buttons.
- **What TaDock knows:** a list of what it put into the calendar for each reminder: the name, the day, the time, the repeat, and which calendar. It can't look inside, so it shows what it added last.
- **It saves or deletes in TaDock first.** The question is only about the calendar, and Undo is right there: it brings the reminder back, and the calendar was never touched.
- **It asks** when the name, the day, the time or the repeat isn't what was added. And when the reminder is deleted, or done before its time.
- **It doesn't ask** when only the text changed, when it's the same as in the calendar again, when the old time has passed, after a snooze (the calendar has already reminded), when a repeating one is ticked, when it was never added, and when the setting is None.
- **Not now:** nothing is lost. The reminder says "Added for 2 PM" with Update, until both are the same. A later Save only asks again if the name, the time or the repeat changed that time. For a deleted one the button is Keep it there, and that's the end of it, because no reminder is left to say it.
- **It waits for an answer.** A click somewhere else doesn't close it, Esc means Not now, and opening TaDock does, too. A double click on Save, Delete or the tick never answers it by accident, and neither does Enter pressed twice.
- **Update it there:** first the new one, filled in, and the user presses Save. Then the day of the old one, and the line shows what to press there: its time and name, then a trash can. The new one comes first, so there's never a moment without one. Only when both would be at the same time of the same day (just the name or the repeat changed), the old one goes first, so there are never two that look the same.
- **The line** sits at the very top, over the tabs and the address, and doesn't cover the page. In Pau's two browsers the page starts at 76 and 81, and the line ends at 78. It never takes the keyboard. It shows the things to press as small pictures of them, and a paw print for every step. Its green button says "I saved it" or "I deleted it", because TaDock can't see what happened there.
- **Stopped halfway,** the calendar closed, or the laptop turned off: TaDock knows how far they got. The reminder says "The old one is still there" with Remove. If it's changed once more after that, every old one gets its own step. If it's changed back to the old time, only the other one has to go.
- **Something else is due** in the middle: that card comes first, and the line or the question comes back after it.
- **It repeats:** Google asks which ones to delete. After the trash can the line shows All events, because those go to Google's trash and can be brought back. If some of its days have passed already, it shows This and following events, so the old days stay in the calendar. Google can't bring those back, but TaDock still has the reminder.
- **Another calendar app:** a change is a new calendar file with the same ID and a higher number. Some apps then change the old one, others add a second one. So the second step says "Delete 2:00 PM (the name) if it's there", with "I looked" as its button. For a delete TaDock can't open that app at the right day, so the line says the day, too.
- **The setting changes later:** what was added to Google stays with Google. With None there are no rows and no questions.
- **Do again** on a finished reminder takes along what TaDock knows about the calendar.
- **No internet, signed out, or another Google account:** nothing gets lost in TaDock. The x on the line stops, and the reminder still says what's left.
- The pages it opens stay open in the browser. TaDock can't close them.

As built in `d26.patch`:
- **The row** is on the calendar screen of every reminder, also of a new one, a snap or something from the shelf. Not on Snooze until, because a snooze never goes in the calendar.
- **In the calendar** it's 30 minutes long, because a reminder has no end. Google adds the notification that the user picked there. A calendar file rings at the time itself.
- **The link** goes through Google's sign-in page, because the plain one forgets everything if nobody is signed in. Someone who is signed in goes straight on. A web address can have 2,000 letters, so a very long name loses its end.
- **The time zone** is the one from Windows, with its summer time. Something that comes once is the same moment everywhere. What repeats follows the clock of the place where it was made.
- **Every repeat**, in the link and in the file, was compared with two calendar libraries for six time zones, at more than 11,000 times.
- **What TaDock knows** is saved with the reminder, and with one that was done early. So Put back and Do again take it along. The saved file was updated for this, and an older `TaDock.exe` can't open it anymore. The copy from before is right beside it.
- **The reminder changes while the line is open**, for example because the time was wrong: TaDock can't know which one the user saved there. So it compares them after the last step, and asks once more if they aren't the same: "Changed meanwhile: Interview".
- **Its time comes while TaDock asks:** the question goes away, because the calendar has reminded by then, too. Only if an old time in there is still to come, TaDock asks about that one. It's the same after Done on the card: if a reminder was moved from 4 PM to 2 PM and the calendar still has 4 PM, TaDock asks if it should go.
- **One that repeats every day or on weekdays:** moving only its next day isn't a change for the calendar, because its days there stay the same.
- **A question that was left alone** doesn't open the list after its answer, and never takes the keyboard when it comes back.
- **The line** also shows over a browser that takes the whole screen.
- **Something was due before:** it stays on the small banner below the question. The line has no banner, because the page with the button to press is right below it. After that, its card comes back. The same goes for everything else that ends with a small card, like a new reminder from the shelf. Before this, the card stayed away, and the reminder only waited in the list.
- **The calendar file** stays where it was saved. TaDock doesn't delete it.

The end of the settings:
- Check for updates only opens the releases page of TaDock.
- A long name loses its end on the box. Without a name there's a paw.
- If the clock of the laptop is wrong, no age shows.

## Before the repo goes public
- Choose a licence for TaDock.
- Done: `docs/libraries.md` has the licences of all libraries in it. Most of them ask for that.
- Check trademarks and domains, see below.

## Open questions
- Check trademarks and domains before any public release. Similar names already exist, such as TDock and TaraDock, which are also Windows dock tools.
