# Design: TaDock

Look F, locked by Pau on Dec 24, 2026.
Boards: https://claude.ai/artifact/Rc1UN26a2WHdPuSRhPsqTH (F. Try it, F. TaDock, F. On a dark screen, for pins G. Pinned snaps, and for what a reminder is about and the calendar the ones with H)

## Direction
A small cat peeks over a panel at the top edge of the screen. It sleeps when nothing is near, and the panel opens under its paws when needed.

It should feel calm, quick and a little alive. The cat brings the personality, so the panel itself stays plain: one green, no decoration. The arrow tail is the nod to Sagittarius, and the name is the nod to Taurus.

## Colour
| Role | Light | Dark |
|---|---|---|
| Panel | `#f5f6f7` | `#2b2d30` |
| Text | `#1b1c1e` | `#f1f3f4` |
| Muted text | `#55585e` | `#a7adb4` |
| Hint inside a field | `#65686e` | `#9aa0a7` |
| Green fill: main button, ticks, picked day (white text on it) | `#0b7a5b` | `#108264` |
| Green text: links, "Copied" | `#0b7a5b` | `#55cfa6` |
| Soft green: time buttons | green at 12%, text `#086349` | light green at 18%, text `#86e2c3` |
| Plain button | black at 7% | white at 10% |
| Field | white at 72% | white at 7% |
| Field border | black at 14% | white at 16% |
| Divider | black at 12% | white at 13% |
| Line around the field in use | `#0b7a5b`, 1 px | `#55cfa6`, 1 px |
| Menu | `#ffffff` | `#383b3f` |

- The cat is black from the start, and the user can pick another one. See "The six cats" below.
- Green means "main action", "picked" or "you are typing here". Nothing else gets a colour. Missed and due are said in words.
- The pens for drawing on a pin are ink, not part of the look, so they don't count as accents. They start as red `#d92d20`, black `#1b1c1e`, white `#ffffff`, and a yellow marker `#ffd65c` that lets the text below it show. The user can give each of them any other colour (asked by Pau, Dec 26). The twelve to pick from are strong for a pen and light for the marker, like on real ones. They're in `core/src/pinned.rs`. The line of a pen is 3.5 wide on the screen, the marker 16.
- A text that is pinned looks like paper: `#fbf7ec`, with the usual dark text. It stays light in the dark look, too, because it's the same paper.
- The box for cropping is white with a thin dark edge (`#4c4f55`), so it shows on every picture. What gets cut off is dimmed.
- There is no glow around a field. It made the outline look heavy, and one field is always in use (changed after Pau's test, Dec 25).
- In the question about the calendar, an event is grey (`#e4e7e9`, dark `#4b4f55`), and soft green where it should be (`#d8eae4`, dark `#35524a`). The place that it leaves is empty.
- In code, colours live in `app/ui/look.slint`. Other files never write a colour of their own.

### The six cats
Asked by Pau, Dec 25. The panel and the green stay the same for every cat.

| Cat | Main fur | Markings | Eyes |
|---|---|---|---|
| Black, from the start | `#1a1b1d` | none | `#ffd65c` |
| Tilapia | `#8f928d` | `#3a3c3b` stripes, `#eceae4` muzzle | `#ffd65c` |
| Orange tabby | `#e0893a` | `#b5601f` stripes on the forehead | `#ffd65c` |
| Calico | `#f6f1e8` | `#e0893a` patch on one ear, `#2a2829` on the other | `#ffd65c` |
| Tuxedo | `#1a1b1d` | `#f6f1e8` muzzle and paws | `#ffd65c` |
| Siamese | `#eadfcb` | `#4b382e` ears, middle of the face, paws and tail | `#6fb1e0` |

- All six have the same head, paws, arrow tail, moods, eye movement and wag. Only colours and markings differ.
- Flat colours with clear edges, no gradients. Three stripes on the forehead at most, wide and with space between them, so they still show at nap size. The two short stripes on Tilapia's cheeks blur there, so they only show when TaDock is open.
- The panel hides the lower half of the face. So a muzzle is a light patch between the eyes, and the dark middle of the Siamese is a stripe there.
- **Lines on the face:** dark on light fur, in the colour of the eyes on dark fur. Open eyes on light fur have a thin dark line around them, because yellow on cream is hard to see.
- **The thin edge:** always the opposite of the fur, so every cat shows on every window. Light, at 60%, around dark fur. Dark, at 70%, around the Calico and the white paws of the Tuxedo. Brown around the light fur of the Siamese. It's the same width all around.
- The paw on the time bar has the colours of the cat, too.

## Type
- Geist (free licence, packed inside the app) in three weights: 400, 500 and 600.

| Size | Used for |
|---|---|
| 26 | The time of the next reminder |
| 17, weight 600 | Main line on a card, next reminder |
| 16 | Text in a field |
| 15 | List rows, settings |
| 14 | Buttons, the resting pill |
| 13 | Second lines, dates, the names of groups and days |
| 12 | Tool names |

- Sentence case everywhere. Short and plain: "Missed 3:00 PM", "Nothing left to do".
- The cat is "the cat", "it", or the name the user gave it. Never she or he (asked by Pau, Dec 25). What the app does, TaDock does: "TaDock reads what's in it".

## Spacing and layout
Sizes are in px at 100% zoom, width x height.

| State | Size | Corner | Gap above |
|---|---|---|---|
| Nap (only the cat and its ledge) | 64 x 20 | 10 | 28 |
| Pill | 272 x 36, up to 400 wide for the name of the cat | 18 | 30 |
| Open list, what was finished, Convert, Snippets, Case, Shelf, a text from the shelf | 424 wide, height fits | 22 | 48 |
| Settings | 424 x 864, less on a small screen | 22 | 48 |
| Notifications, a page of the settings | 424 x 298, or 382 with a sound of the user's own | 22 | 48 |
| Save new files in | 424 wide, 118 high and 48 for every folder | 22 | 48 |
| Banner, below a panel that is in use | as wide as the panel, 56 high. 82 more than its picture, and that is 320 high at most | 18 | 8 below the panel |
| Add or change a snippet | 424 wide, height fits | 22 | 48 |
| Edit and date picker | 480 x 408, higher with a longer note. 45 higher with a file or a link, and with the row for the user's calendar. That row is 55 once it's in there | 22 | 48 |
| The same with a picture | beside it: 28 wider than the two together, and the picture is 440 wide at most. Above the note: higher by the picture and 24, and the picture is 140 high at most | 22 | 48 |
| The picture of a reminder, large | 56 wider and 146 higher than the picture, 480 wide at least | 22 | 48 |
| How to use: the topics, and one page | 424 x 424, 424 x 362 | 22 | 48 |
| Cards: due, missed, snap, dropped file, can't convert | 372 to 392 wide | 24 | 52 to 58 |
| The due card with its picture | 40 wider than the picture, which is 760 wide at most. Higher by the picture and 24 | 24 | 52 |
| A pin over the cat: one place to let go | 300 x 76 | 24 | 58 |
| Making a file, and the new file | 324 x 62, 364 x 62 | 22 | 48 |
| One line: saved, "Drag a box around anything" | 384 x 44, or 62 high with a second line | 22 | 34 |
| The question about the calendar | 392 x 184, and 44 more for every other line in it | 24 | 52 |
| The line that says what to press there | 44 high, as wide as its words | 22 | 34 |
| Pinned picture | the picture, plus 8 around it and 36 below | 18 | sits where the snap was |
| Small pin | a head of 60 x 60, a third of it outside of the screen. 68 from the middle of one to the next | | at the side, 22 from the corners at least |
| The list of a pin | 176 wide, lines of 32 | 12 | at the mouse |
| The colours of a pen | 184 x 113, or 184 x 237 with all of them | 12 | 6 below the pin, or above the pens if there's no room |
| A page of text, pinned | 150 to 380 wide, 20 lines of 22 at most | | in the middle of the screen, 28 aside for the next one |

- Things sit 10 px from the panel's edge. Cards use 12, with text at 18.
- Thin lines are always whole pixels, so they look the same at 125% as at 100%.
- Heights: field 44, button 36, small button 32, first reminder 56, other rows 40, tools 52.
- Corners: field 12, button 10, small button 8, group 14, menu 12.
- A wide panel always moves back inside the screen, 8 px from the side.

## Components
- **Cat:** sits on the panel's top edge, left side, paws in front. Moods: asleep (resting), awake (open, something is coming up, or something was missed), happy (saved, done, copied), curious (a file is over it), worried (a problem).
- **The eyes** follow what is dragged, anywhere on the screen, and the mouse before a box is drawn for a snap (asked by Pau, Dec 25). Only the pupils move, by 3 of the 96 units that the head is wide. A napping cat opens its eyes for it and does nothing else, so nothing gets covered. Then the space around it counts too, 72 px to each side of its middle, so a file is easier to drop.
- **Tail:** only when open. Three quick wags when something is saved or done.
- **Buttons:** one green button at most on a screen. The rest are plain. Darker while pressed.
- **Field:** hints go inside it, never below it. The button that goes with it sits inside, on the right. A field that keeps its text for later has a small x there to clear it, and a Paste button once it's empty.
- **The sample in the first field** is another one every time TaDock opens, never on a timer (asked by Pau, Dec 25). Every sample is a line that really works, whatever day it is.
- **What was finished:** opens from the line "3 done today" under the list, which always has an arrow at its end. The arrow in front of the field goes back. Days are small bold names, closer to what is below them than to what is above, with how many were done on the right. A green tick in front of each reminder, and the time it was finished behind it. With the mouse on it, that time makes room for Put back or Do again, and Remove. With the mouse on a day, Copy. Below the list is one small line: "Kept until you clear them", with Clear all as a small grey button on the right. After a click the names stay crossed out for 5 seconds, and it says "Cleared", with Undo in green in the same place. During a search it's gone, so nobody clears more than they see (agreed with Pau, Dec 26).
- **A shortcut** in the settings is a button with its keys on it. While it waits for new ones it says "Press new keys" in green, with Turn off beside it. Why some keys can't be used stands left of the button, in grey.
- **The banner:** something is due while TaDock is in use. It comes up below the open panel, with the name, "Due now, 3:00 PM", Snooze and Done. It never takes the keyboard, so typing goes on, and it has no green button, because the panel above it may have one. Snooze is ten minutes. What was done stays for 5 seconds, with Undo, and then the next one shows. On a small screen it covers the end of a long panel (asked by Pau, Dec 26, after a reminder came up too late). It's also there below the question about the calendar, but not below the line that says what to press, because it would cover the page.
- **Notifications** in the settings is a row with the picked sound on it, and it opens a page of its own: Sound (six choices side by side, the volume, and a file of the user's own) and Timing (heads-up before, ring again). A click on a sound plays it, and the volume plays when the mouse lets go. Try it, at the top right, shows the banner.
- **Part that plays:** under a sound of the user's own, all of it as a row of thin bars. The part that plays is green, with a white handle at each end. Pull a handle to make it longer or shorter, or the green part to move it. Beside the name it says how long it is and where it starts, and it plays when the mouse lets go (asked by Pau, Dec 26).
- **A slider** is a thin line with a round knob. Green up to the knob, in steps of 5, with the number on the right.
- **The card of a snap** has three small icons at the top right: save it as a picture (Dec 31), take it again, and remove it (asked by Pau, Dec 26). After saving, its line says where: "Saved in your Downloads".
- **Settings** are in five groups with a small name above each: Your cat, General, Shortcuts, Tools, and About at the end (the first four agreed with Pau on Dec 26, About picked by her on Dec 30). A setting with more to it is a row that says what is picked and opens a page, with an arrow at its end. A tool that needs more than one row gets such a page, so the list stays short. How to use TaDock stays on top, by itself (asked by Pau, Dec 25). On a small screen the groups scroll, always by a whole one.
- **About**, the last group: a card of 108 with "TaDock 0.1.4" and the day it came out, Check for updates and Slint's badge (28 high, it has to stay). On the right the user's cat naps in a cardboard box that stands on the edge of the card, with its name on it. A long name loses its end, and without a name there's a paw print. With the mouse on the button the cat wakes up and looks at it, and the line says "Opens in your browser". After a month the button is green, the cat is awake, and the line says "5 weeks old. There may be a newer one." The box has a colour of its own, because it's a drawing like the cat.
- **Lists:** five whole rows, then scroll. Actions for a row show when the mouse is on it. Only one row is ever lit: the one under the mouse, or the one that was reached with the arrow keys. Enter uses that one. A row that was just added or changed lights up green for a moment, and the list scrolls to it.
- **A place for a file:** a thin dashed line with the button inside it. While a file is over it, the line is green and it says "Drop it here".
- **Your cat**, the first group: all six side by side, as big as they are while they nap. The picked one is awake on a grey background, and the others nap. One opens its eyes when the mouse is on it, and the kind of that one shows on the right, above them. A click changes the cat right away, with a wag, and the settings stay open. Below them is the field for its name, up to 20 letters, saved while it's typed (asked by Pau, Dec 25).
- **The name of the cat** shows where nothing is left to do: "Nothing left to do, Mochi". Without a name, only the first part.
- **A file, link or text over the cat:** three big places to let go, side by side: Convert, Remind me and Keep. For text, the first one is Snippet. The one under the mouse is green, and what can't be done with it is greyed out. The whole card counts, so nobody has to aim well. They also come up while Convert is open, if what is dragged isn't for Convert. TaDock never refuses something without showing why (changed after Pau's test, Dec 25).
- **What a file becomes:** first the place for a file, and below it a short list of what can become what. Then the file, one line that says what the new one is good for, the kinds side by side, and one green button that says exactly what will happen: "Convert to PDF". Picking a kind starts nothing. Only the button does (changed after Pau's test, Dec 25: it wasn't clear when it converts, and to what). Below that, a quiet row says where the new file goes: "Save in" on the left, the folder and an arrow on the right (asked by Pau, Dec 26).
- **Save new files in** is a page of its own: Same folder, Downloads, and the last three folders, each with its path below its name and a green tick on the picked one. "Keeps your last 3 folders" is at the top right. A long path loses its middle, because its end says which folder it is. One click picks and goes back. The user's own folders show an x under the mouse, and while the mouse is on the x the line says that only the list changes. After that "Off the list" and a green Undo are at the top right, until the page closes. Below the folders one button, "Choose another folder". Opened from a text it has no Same folder, because a text has no original.
- **Making a file:** its name and a thin bar that never goes back. Stop shows when the mouse is on the card. Then the new name, where it is, and Open. The name lights up under the mouse, because a click on it changes it.
- **When it can't:** what couldn't be made, why, and one button with what works instead.
- **Tools along the bottom:** the one that is open has a grey background, and its icon and name are green. Pressing it again goes back to the reminders.
- **A row on the shelf:** a small grey drawing that says what it is (file, folder, picture, link or text), the name, how long it stays, and Keep in green. With the mouse on it, the time makes room for the same six on every row, always in the same places: a pencil, a pin, a calendar for Remind me, two sheets for copy, Open, and an x that takes it off the shelf. What a row can't do is lighter grey and does nothing (asked by Pau, Dec 31, because some rows had no calendar). The two sheets copy the text in it, if it has one. A click on the row copies the file or the picture. Kept has a soft green background. If the shelf never clears, there is no time and no Keep. Whatever happens to a row is said right there, where the time was: "Copied", "File renamed", or why it didn't work.
- **Pulling something off the shelf:** press on a row and move. While the mouse is still on the panel, letting go changes nothing. As soon as it leaves the panel, TaDock folds and makes room for what is behind it, and the eyes follow. If nobody takes it, the shelf opens again. It's always a copy, and it stays on the shelf (asked by Pau, Dec 26).
- **A snap from the shelf** opens as a picture first (asked by someone who tried TaDock, Dec 30), the same way as on the edit screen: on a grey mat, never larger than it is. Beside its name are two small tabs, Picture and Text, if there's a text in it. Below are Back, a pin, a calendar, Save as PNG, and Copy picture in green, and under those the "Save in" row. Its text has the same row, with Save as TXT and Add to snippets. The panel is as wide as the picture needs, and just as wide for its text, so the tabs stay under the mouse. In a wide panel the green button stays a button, 240 at most. A click on the picture opens it in the user's own app.
- **A text from the shelf:** opens right in the panel, ready to type in. Below it Back, a pin, a calendar, Save as TXT, Add to snippets, and Copy text in green, and under those the same "Save in" row as in Convert. If it belongs to a file, its name is above the text, with Open file on the right. A real file can't be changed here, so its field has no green line. A change is saved on the way out, without a Save button, and the row says "Text changed" with Undo.
- **Keep** always does the same, wherever it is: the thing goes on the shelf, and the small card says so, with Undo. Undo goes back to where it was pressed.
- **Something typed that can't be:** TaDock says what's wrong right in the field, in grey words, never in red: "There’s no Feb 30", "9 AM has passed", "It needs a name". Until it's right, the green button is off and Enter saves nothing.
- **Long file names** lose their middle, never their end, so the kind of file always shows. There's no gap beside the dots: "Notes from the site visit…ion.txt".
- **Renaming:** the name becomes a field in the same place, with everything selected. The ending, like .docx, stays beside it in grey.
- **Note:** grows with its text, up to ten lines, and fewer on a small screen. Then it scrolls. The due card shows four lines, and joins short ones with a dot.
- **Never half a line or half a row.** When there's more, a thin bar on the right shows it, and it scrolls by whole lines (changed after Pau's test, Dec 24). Long text always opens at its first line.
- **Copied:** the word "Copied" in green, right where it was clicked, and the cat looks happy. TaDock then closes by itself, and the app from before already has the keyboard. Nothing is ever copied, and nothing says "Copied", before the user clicks something that promises it: a snippet, Copy or Copy text (changed after Pau's test, Dec 24). The one exception is a setting, off at first: "Picking a case also copies it". Then TaDock also stays open for as long as the mouse is on it, so another case can be picked.
- **The big time always shows completely.** The hint beside it gets the room that is left, and is cut first. Only what's wrong with a typed time comes before the time.
- **Edit screen buttons:** Back, Delete, repeat, then the green one. Delete only shows when changing a reminder that exists. The boards don't have it (added Dec 24).
- **The picture of a reminder** on the edit screen is beside the calendar, in a box like the one with the text, so both show at once (picked by Pau, Dec 30). A low and wide one is above the text, on a grey mat. It has corners of 8 and a thin dark line around it (16%), so a white one has an end, too. It's never larger than it is, so it's exactly as sharp as on the screen. With the mouse on it the line is green, and a click shows it as large as it fits, with its name, Back, Pin and Save as PNG.
- **A time in the name** changes the big line right away, with Undo in green at its end (asked by Pau, Dec 31). A time in the note only offers it there: "Use today, 7:32 PM", or "Use it" if there's no room.
- **The line at the top** stays for as long as something waits: "Not saved yet", "Your snap", "Not added yet", or "Missed 3:00 PM". The cat is awake then. A click on the line opens that again, and a click on the cat opens the list, or what isn't saved. Back says "Not saved" with Undo, on the small banner or the small card.
- **A file or a link** there is a line below the text, with Open file, Open folder or Open link on the right.
- **The user's calendar** (hidden in `v0.1.4`, see `Settings.calendars`) is the last row in the box with the text: its name, and a button that says what it does: Add, Open, Update or Remove, with an arrow because that opens outside of TaDock. Below the name is what TaDock knows: "Added", "Added for 2 PM", "Added with the old name", "The old one is still there". The x next to it means "it isn't in there". The row is only there if a calendar is picked in the settings.
- **The question about the calendar** (picked by Pau, Dec 30: the paw): the question is the title, and below it is what happened already, "Saved: Interview", with Undo. Then a small calendar with the old and the new time. The cat's paw comes in, takes the event, and puts it at its new time. The old time is crossed out. For Remove it pulls the event halfway out, and all the way after a yes. With the mouse on Not now, everything goes back. The cat watches the paw. Not now or Keep it there on the left, and the green button on the right.
- **The line that says what to press** sits at the top, over the browser: "Press Save in the calendar". What to press is drawn the way it looks there, and a small mouse pointer goes over it three times. A click on it opens the page again. With more than one step, a paw print for each is in front. The green button is what the user did, "I saved it", and the x stops. It never takes the keyboard.
- **The small card after that** has no Undo, because TaDock can't take it back in there: "In your calendar too", "4 PM in both", "Gone in both".
- **What a due reminder is about** has a row of its own on the card, below the text: a small drawing, and View picture, Open file, Open folder or Open link in green. The picture opens inside the card, because it's a part of the reminder. Only a pin floats by itself (asked by Pau, Dec 30). Then the row says Hide picture, with a small Pin on the right, and Snooze and Done are below the picture. On the banner there's only the small drawing, as a button.
- **In the list** the same drawing is small and grey, after the name.
- **What isn't there anymore** is said in the same place, in grey: "Picture not found", "Report.pdf not found".
- **The small card, if something didn't work:** a second line in grey, like "Saved, but without its picture. The disk is full." It stays for 10 seconds.
- **Delete, remove, rename:** happen right away, with Undo. No "are you sure?". Undo stays for 5 seconds, and for 2 minutes after a new name or a changed text on the shelf, also if TaDock was closed in between, because people first go and look at the file (changed after Pau's test, Dec 25).
- **Snap:** the whole screen dims to 58%. The part inside the box stays bright, with a plain white line of 1.5 px around it.
- **Pinned picture:** a thin frame in the panel's colour, with its name and a small resize mark below the picture. The mark is a hint: every side and corner can be dragged, and the mouse pointer changes there. The picture starts at its real size, exactly as sharp as on the screen. An open pin has no cat, because it can be on the screen for hours.
- **Its buttons** only show with the mouse on it: crop, draw, make it small, and take it off. A click on the name changes it, right there. Everything else is in the list for a right-click: Copy picture, Copy text, Remind me, Crop, Draw, Rename, then a line, Make it small, Keep on the shelf, Unpin (asked by Pau, Dec 26). For something that is on the shelf, the last two are one: Back to the shelf.
- **Crop:** the whole snap comes back, with the box where the part is that shows now. Show all on the left, Done on the right in green. **Draw:** the four pens and an arrow that takes the last line back, and Done. A small arrow in the picked pen says that there's more: a click on it opens its colours. Both close with Done or Enter. Esc leaves a crop the way it was.
- **The colours of a pen** are twelve round spots in two rows, and then Any colour, which opens a field with every shade and a thin bar with all hues. That field is the only place with a gradient, because it shows what can be picked. One click on a spot picks it and closes them. In the field the pen follows the mouse, and they stay open until something else is clicked. The new colour takes the place of the old one, on every pin, until it's changed again (asked by Pau, Dec 26).
- **Something from the shelf, pinned:** the same frame, the same buttons. If there's more than one page, "2 of 5" is on the page with an arrow on each side, in the middle of the bottom, only while the mouse is on the pin. The mouse wheel turns the pages, too. It opens in the middle of the screen: a picture takes half of it at most, and a page three quarters. While it opens, its row says "Opening", and TaDock closes when it's there. If that doesn't work, the row says why (asked by Pau, Dec 26).
- **What comes from the shelf goes back there,** to its own row, and stays what it is: a PDF is still one PDF with the drawing of a file, a snap is still a snap, a note is still a note. The x, the cat and Back to the shelf all do that, and the small card says "Back on your shelf", with Undo. Pinned again, it has the same size, the same place and the same page, with everything that was drawn on any of them. The first version put only the page that showed on the shelf, as a pin of its own, and nobody asked for that (changed after Pau's test, Dec 26).
- **At ten pins** the card of the snap or the row says "10 pins already. Unpin one first." for a few seconds, and nothing else happens (asked by Pau, Dec 26).
- **A small pin** is a cat that looks out from the side of the screen, asleep and at 60%. With the mouse on it, it wakes up, comes out a little more, and its name shows beside it. A click opens it. The user can have a paw instead, which pulls out a small picture with the name below it (picked by Pau, Dec 26: both, in the settings). It has the colours of the user's cat. The arrow sends it to the side that is closer, and so does pulling a pin against a side. Several never cover each other.
- **A pin over the cat** shrinks to a card in the hand, and TaDock opens with one place to let go: Keep on the shelf, or Back to the shelf if it came from there. On the shelf, a snap that was pinned has a pin in front of its name. A click, Enter or Pin brings it back at the same size, in the same place, and with everything that was drawn. Copy is one of its buttons.
- **How to use** (asked by Pau, Dec 25): a list of nine topics, then short pages. A page has a scene of 400 x 176, a title, at most two lines of text, and Back and Next. The last page of a topic also has Try it, and its green button names the next topic. A topic has five pages at most, so nobody gets lost in it.
- **A scene** shows what to do, step by step: the mouse, the keys, and the same cat and panels as in the real app, only smaller. One step takes about half a second. It starts over at the end, and stops after twelve rounds. Without animations it shows its most telling step.
- **Shadow:** soft and wide when open. Small at rest and on a pinned picture, so it never blocks clicks on the app behind.

## Motion
- Opening, closing and resizing: 300 ms, `cubic-bezier(0.23, 1, 0.32, 1)`. Fast at first, then it settles.
- Hover, fades and rings: 130 ms.
- A small pin slides in from outside of the screen, and comes out further under the mouse, with the same 300 ms.
- A small bounce only for "reminder due" and "file ready", because those should catch the eye.
- The paw in the question takes 340 ms for each way, with a quarter of a second between them. Without animations it shows the end right away.
- Everything follows "Animation effects" in Windows. When that is off, changes are instant.
- Nothing moves while the cat naps, so TaDock uses no processor.
- The cat always goes back to its nap by itself, half a second after the mouse leaves. Nothing stays out for longer than it has something to say.

## Don'ts
- No coloured strip on the side of a card, no gradients (except in the field with all colours), no icons in coloured squares, no colour-coding.
- No frosted glass, and nothing that rotates or stretches. The light way of drawing can't do them. The wag is five drawn steps, and the cat at the side of the screen is a drawing that lies on its side.
- No streaks, points or charts.
- No second accent colour.
- Nothing borrowed from Sipot: not its fonts, colours, dots or black pill.
