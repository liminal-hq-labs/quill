# The try pages: one player, fewer buttons

A redesign of the two pages that run Quill in the browser, `site/try-reactos/` (ReactOS in v86) and `site/try/` (FreeDOS in js-dos), so a first-time visitor sees Quill and a Start button, and everything else waits until it is needed. Written on 2026-11-30 against `main` at `7e0b1ff`, after the owner's note on the ReactOS demo: "the UI layout in the browser is now cluttered with buttons". The clickable prototype, its screenshots and the before shots are in `~/Documents/Liminal HQ/Quill/Web demo/try-pages-ui/`. Decisions are SITE-130 to SITE-139; where this plan and [decisions.md](../decisions.md) disagree later, the decisions win.

## Table of contents

- [The problem](#the-problem)
- [Who comes, and what for](#who-comes-and-what-for)
- [Principles](#principles)
- [Where every control goes](#where-every-control-goes)
- [The layout](#the-layout)
- [The toolbar](#the-toolbar)
- [The popovers](#the-popovers)
- [The screen and its cover](#the-screen-and-its-cover)
- [The status strip and the link](#the-status-strip-and-the-link)
- [The clipboard, made obvious](#the-clipboard-made-obvious)
- [Tips](#tips)
- [Settings and Help](#settings-and-help)
- [The debug view](#the-debug-view)
- [Copy](#copy)
- [Keyboard, focus and screen readers](#keyboard-focus-and-screen-readers)
- [Motion, themes and touch](#motion-themes-and-touch)
- [Against the launch plan](#against-the-launch-plan)
- [Shared components and CSS](#shared-components-and-css)
- [Page weight](#page-weight)
- [What depends on the pages today](#what-depends-on-the-pages-today)
- [Decisions to record](#decisions-to-record)
- [Rules for every package](#rules-for-every-package)
- [Order](#order)
- [Work packages](#work-packages)
- [Owner decisions](#owner-decisions)
- [Found while planning](#found-while-planning)
- [Risks](#risks)
- [What was not verified](#what-was-not-verified)

## The problem

Measured on the live copies (8101 and 8102) in headless Chromium at 1280 by 900 and at 390 by 844 (phone), shots in `try-pages-ui/before/`:

- **ReactOS, running, desktop:** fifteen controls in three rows above the screen (Start, Full screen, Reset, Stop, Sound on, a volume slider, Microphone, a clipboard chip, Copy from ReactOS, Paste into ReactOS, a Share the clipboard checkbox, Shut down the PC, Insert the Host Link Kit CD, Eject the CD), every one the same outlined button, so nothing says which matters. Below the screen, seven bullet tips, then a six-bullet copy and paste section, then a *Builder and diagnostics* panel of thirteen fields, eleven readout rows, four sharing checkboxes and five more buttons.
- **ReactOS, phone:** the controls wrap to nine rows; the top of the screen is below the first 844 pixels. The page has no site header or footer, so it is not part of the Quill site at all.
- **DOS, phone:** the heading and three paragraphs fill the first screen; the display choice (a fieldset of three long radio labels) and the player come after. Running, the screen is followed by a mouse fieldset and eight key buttons, then about 600 words of explanation.
- **Words:** "Clipboard: connected. Click the screen to start sharing", "guest helper not found", "bridge: on, D: written 56 ms, date 11-28-2026" are the machinery talking. A visitor does not know what a guest helper is, and needs no instruction to click a screen they were going to click anyway.

## Who comes, and what for

| Visitor | Wants | Needs from the page |
|---|---|---|
| **First visit** (most people, from the home page or a post) | See Quill running, type a letter, open a menu | One Start, a picture of what will appear, how big the download is, and then nothing between them and the screen. One hint at a time |
| **Second visit** | Sound, copy and paste across, the PC's own controls (shut down, the CD), full screen, a different display on DOS | Each of those one click away, named in plain words, grouped so they can be found without reading |
| **Builder** (the owner, an agent, a harness) | RAM, disk and state URLs, readouts, Save state, Cold boot, the link's counters, the log | All of it, but only when asked for with `?debug=1`. Nobody meets it by accident |

## Principles

1. **The screen is the page.** The emulated screen is the largest thing in view on every width; the controls frame it, they do not stack above it.
2. **One primary action at a time.** Start before the PC runs, Turn on after it shuts down, Try again after an error. Everything else is quiet.
3. **Group by what the visitor is doing, not by module.** Power, Sound, Clipboard, CD, View. Each group is one button with a small panel, not a row of buttons.
4. **Show a control only when it can work.** A group the page lacks (Sound and Clipboard on DOS) or cannot use yet (anything but Start before the PC runs) is not drawn. Inside a panel, an item that needs the helper is greyed with a one-line reason.
5. **Plain words, from the visitor's side.** "the PC", "your computer", "Copy from the PC". No *guest*, *helper*, *link*, *credit*, *bridge* or *manifest* outside `?debug`.
6. **Progressive help.** One tip under the screen, after Start, dismissible. The long explanations fold into *How it works* below the player.
7. **The same player on both pages.** One shell, one stylesheet, one icon set; each page fills in the groups it has.
8. **Nothing a harness needs disappears.** Every data hook keeps its job or is changed on purpose in the package that changes it (see [What depends on the pages today](#what-depends-on-the-pages-today)).

## Where every control goes

| Control today | Page | New place | Shown when |
|---|---|---|---|
| Start / Start Quill (`[data-start]`) | both | Toolbar, primary (Start, Try again, Turn on); also the big button on the screen's cover | Off, error, shut down |
| Stop (`[data-stop]`) | ReactOS | Power panel, last item | Running, shut down |
| Reset (`[data-reset]`) | ReactOS | Power panel: **Restart** | Running, shut down |
| Restart (`[data-restart]`) | DOS | Power panel: **Restart Quill** | Running |
| Shut down the PC (kit) | ReactOS | Power panel, first item, with its confirm inline | Running; greyed with a reason without the helper's power module |
| Full screen (`[data-fullscreen]`) | both | Toolbar, View group | Running |
| Sound on / off (`[data-sound]`), volume (`[data-volume]`) | ReactOS | Sound panel | Running |
| Microphone (`[data-mic]`), its note | ReactOS | Sound panel; a red **Microphone on** pill beside the Sound button while on | Running |
| Muted in the PC badge (kit) | ReactOS | Sound panel, a line with an **Unmute the PC** button, and an amber dot on the Sound button | The guest muted itself |
| Clipboard chip, Copy, Paste, Share (`[data-clip-*]`) | ReactOS | Clipboard button with a state dot; its panel holds the state line, Copy from the PC, Paste into the PC, Share the clipboard | Running |
| The paste dialog (`[data-clip-dialog]`) | ReactOS | Inside the Clipboard panel, replacing its items while open | Paste could not read the clipboard (phones) |
| Insert the Host Link Kit CD, Eject the CD (kit) | ReactOS | CD panel, with the drive's state as its first line | Running |
| Display radios (`[data-modes]`) | DOS | View group: **Display** panel | Always (before Start it picks the first display) |
| Key row (`[data-keybar]`) | DOS | Under the screen, toggled by **Keys** in the View group | Running on a touch device (on by default there) |
| Mouse Follow / Capture, Pointer speed (`[data-mouse-*]`, `[data-speed*]`) | DOS (ReactOS gains it) | Settings drawer, *Mouse* | Always |
| Screen scaling (`?scale=`) | ReactOS | Settings drawer, *Screen* (the address still wins) | Always |
| What the PC may share (kit switches) | ReactOS | Settings drawer, *What the PC's helper may do* | Always (greyed until the helper says hello) |
| Keep the PC's volume in step | ReactOS | Settings drawer, same section | Always (greyed without the audio module) |
| Seven hint bullets, the copy and paste bullets, the DOS mouse, wheel and keys text | both | One tip at a time; Help tab; *How it works* folds below | — |
| Builder and diagnostics, readouts, Play a test sound, Screenshot, Save state, Cold boot, the log | ReactOS | The debug view | `?debug=1` |
| Bridge line (`[data-bridge-state]`), pointer debug line, Save pointer trace | DOS | The debug view | `?debug=1` (and `?pointer=debug` as now) |
| Build line and Force fresh copy (`[data-build]`, `[data-fresh]`) | both | The site footer (the DOS page has it there already) | Always |
| Mouse hint (`[data-mouse-hint]`) | DOS | Status strip, second line | When it has something to say |

## The layout

Both pages use the site header and footer (the ReactOS page gains them, SITE-139). Between them: a heading row, the player, *How it works*.

### Desktop (from 40rem up)

```text
┌ site header: Quill · Home  Screenshots  Where it runs  Try it · Dark ─────────────┐
│                                                                                   │
│ Quill on ReactOS                                            ( ReactOS | DOS )     │
│ Quill, a small word processor written in Rust, on ReactOS in a PC emulated in     │
│ this tab. Type in the letter and try the menus. Nothing is uploaded.              │
│ ┌──────────────────────────────────────────────────────────────────────────────┐  │
│ │ ⏻ Power▾ ◖ Sound▾ ●Mic ▤ Clipboard●▾ ◎ CD▾ ⛶ Full screen   ? Help ☰ Settings │  │
│ ├──────────────────────────────────────────────────────────────────────────────┤  │
│ │                                                                              │  │
│ │                         the screen, 4 by 3, max 64rem                        │  │
│ │                                                                              │  │
│ └──────────────────────────────────────────────────────────────────────────────┘  │
│ Running. Select the screen to type.                              ● PC connected   │
│ ┌ Tip: Select the screen to type. Esc gives your mouse back.                   ┐  │
│ └    Tip 1 of 4 · Next tip · Hide tips                                         ┘  │
│                                                                                   │
│ How it works                                                                      │
│ ▸ Copy and paste   ▸ Sound and the microphone   ▸ The PC's own controls  …        │
└ site footer: links, licences, Build … · Force fresh copy ─────────────────────────┘
```

Before Start the toolbar holds only **Start** at the left and **Help** and **Settings** at the right (DOS adds **Display**). The screen shows the cover (below).

### Phone (under 40rem)

```text
┌ Quill                          Dark ┐
│ Quill on ReactOS                    │
│ ( ReactOS | DOS )                   │
│ Quill, … Nothing is uploaded.       │
│ ┌─────────────────────────────────┐ │
│ │          the screen             │ │
│ └─────────────────────────────────┘ │
│ ┌─────────────────────────────────┐ │
│ │  ⏻     ◖     ▤●    ◎    ⛶    ☰  │ │
│ │Power Sound Clipbd CD  Full  More│ │
│ └─────────────────────────────────┘ │
│ Running. Select the screen to type. │
│ ● PC connected                      │
│ [F10 menu][Esc][Enter][Tab] (DOS)   │
│ [ ↑ ][ ↓ ][ ← ][ → ]                │
│ Tip: one tip                        │
└─────────────────────────────────────┘
```

- The toolbar moves **under** the screen, where a thumb reaches it, as a bar of icons over short labels (at least 44 by 44 CSS pixels each). Help folds into **More**, which opens the drawer on its Settings tab with a Help tab beside it.
- Panels open as bottom sheets; the drawer is a bottom sheet up to 85 % of the height.
- The heading shrinks to about 1.6rem and the lede to one short sentence, so the top of the screen is within the first 420 CSS pixels at 390 by 844 (it is below 1,700 today).

### The DOS page

The same frame. Its toolbar: **Power** (Restart Quill, Stop), **View** (Display, Keys on touch, Full screen), Help, Settings. No Sound (js-dos's own volume is not wired; owner decision below) and no Clipboard or CD (js-dos has no channel for them). The *How it works* folds carry today's Mouse and touch, Keys, The displays and What is running text, shortened. *The displays* figure pair moves into its fold.

## The toolbar

`role="toolbar"`, `aria-label="Player controls"`, one tab stop with arrow keys moving between buttons (roving `tabindex`), Home and End to the ends.

| Group | Button | Icon | Label (wide) | Phone label | Tooltip | Kind |
|---|---|---|---|---|---|---|
| Power | `[data-start]` | play / power / restart | Start · Turn on · Try again | same | Start the emulated PC · Turn the PC on again, at the saved desktop · Start again | Primary button |
| Power | `[data-power-menu]` | power | Power ▾ | Power | Shut down, restart or stop | Panel button |
| Sound | `[data-sound-menu]` | speaker / speaker with a cross | Sound ▾ · Muted ▾ | Sound | Sound and microphone | Panel button |
| Clipboard | `[data-clip-menu]` | clipboard + state dot | Clipboard ▾ | Clipboard | Copy and paste with the PC | Panel button |
| CD | `[data-disc-menu]` | disc | CD ▾ | CD | The PC's CD drive | Panel button |
| View | `[data-display-menu]` (DOS) | monitor | Display ▾ | Display | Graphics or text | Panel button |
| View | `[data-keys-toggle]` (DOS, touch) | keyboard | Keys | Keys | Show the keys row | Toggle (`aria-pressed`) |
| View | `[data-touch-keyboard]` (ReactOS, touch) | keyboard | Keyboard | Keyboard | Type with your phone's keyboard | Button (SITE-46, owned by WP-LAUNCH-1) |
| View | `[data-fullscreen]` | four corners | Full screen | Full screen | Full screen (Esc to leave) | Button |
| — | `[data-help]` | question mark | Help | (in More) | Keys and tips | Opens the drawer |
| — | `[data-settings]` | sliders | Settings | More | Mouse, screen and sharing | Opens the drawer |

- **Accessible names** are the visible labels; the phone layout keeps the label text (smaller), so names never depend on the tooltip. A panel button's name carries its state where it has one: "Clipboard: shared", "Clipboard: the PC copied something", "Sound: muted".
- **Tooltips** appear after 500 ms of hover or on keyboard focus, never on touch, and never while their panel is open. They add, they never replace.
- **Groups** are separated by a 1-pixel rule; a group with nothing to show is removed along with its rule.

### States of every control

| Control | Off (not started) | Starting | Running | Shut down | Error |
|---|---|---|---|---|---|
| `[data-start]` | **Start**, enabled | **Starting…**, disabled | hidden and disabled | **Turn on**, enabled | **Try again**, enabled |
| Power ▾ | hidden | hidden | enabled | hidden (Turn on is the action; Stop moves to the cover) | hidden |
| Shut down the PC | — | — | enabled with the helper's power module and the Power switch on; otherwise greyed: "Waiting for the PC to answer." or "This desktop has no helper. Use Start > Shut Down in the PC." | — | — |
| Restart / Restart Quill | — | — | enabled | on the cover as **Restart** | — |
| Stop | — | — | enabled | on the cover, a quiet link | — |
| Sound ▾ | hidden | hidden | enabled; label **Muted** when muted; amber dot when the browser held the sound back or the PC muted itself | hidden | hidden |
| Microphone on pill | — | — | shown while the microphone is on | — | — |
| Clipboard ▾ | hidden | hidden | enabled; dot green (shared), grey (off, or no helper), amber (connecting, or a copy waiting) | hidden | hidden |
| CD ▾ | hidden | hidden | enabled; items greyed without the helper's kit support | hidden | hidden |
| Display ▾ (DOS) | enabled | disabled | enabled (a change restarts Quill, said in the panel) | — | enabled |
| Keys (DOS) | hidden | hidden | shown on touch, pressed by default | — | — |
| Full screen | hidden | hidden | enabled; if refused: status "This browser kept full screen for itself." | hidden | hidden |
| Help, Settings | enabled | enabled | enabled | enabled | enabled |

"Hidden" controls stay in the document with `hidden` (and `disabled` where today's harness asserts *disabled*), so a script can always find them.

## The popovers

A panel button has `aria-expanded` and `aria-controls`; its panel is a non-modal `role="dialog"` with an `aria-label`, placed under the button (a bottom sheet on a phone). Opening moves focus to the first enabled item; Esc or a click outside closes it and returns focus to its button; only one is open at a time. They are disclosure panels, not ARIA menus, because they hold switches and a slider (SITE-133). Panel titles are styled labels, not headings, so `check-site.py`'s heading order holds.

| Panel | Contents, top to bottom |
|---|---|
| **Power** (ReactOS) | Shut down the PC — "Closes ReactOS the way Windows does." (its confirm appears in place: "Shut the PC down now? Programs in it may ask to save their work." **Shut down** · **Cancel**); Restart — "Back to the saved desktop. What you typed is not kept."; rule; Stop — "Turns the emulator off and frees its memory." |
| **Power** (DOS) | Restart Quill — "Boots the PC again in the chosen display. Saved files are lost."; rule; Stop |
| **Sound** | **Sound on** / **Sound off** toggle; Volume slider with its percentage; the PC-muted line when it applies ("The PC has muted its own sound." **Unmute the PC**); rule; **Microphone** toggle — "Lets a program in the PC hear you. Off until you turn it on."; its note when it has one ("The microphone is blocked. Allow it for this site in your browser's settings, then try again."); the line "The microphone's sound stays in this tab. It turns off when you stop, restart or leave." |
| **Clipboard** | State line with its dot (`[data-clip-chip]`, see below); progress and **Cancel** while a transfer runs; **Copy from the PC** — "Puts what the PC last copied on your computer's clipboard."; **Paste into the PC** — "Sends your clipboard to the PC. Then paste there as usual."; rule; **Share the clipboard** switch; "Ctrl+C and Ctrl+V work across too, while the screen has the keyboard. Nothing leaves this tab." |
| **CD** | Drive line ("Empty", "Inserting…", "Host Link Kit CD in drive D:"); **Insert the Host Link Kit CD** — "The PC's helper programs, for this desktop or another."; **Eject the CD**; after inserting: "Open it in My Computer and run WIN32\SETUP.EXE." |
| **Display** (DOS) | Three radios: Graphics, 256 colours (640 by 480, the default) · Graphics, 16 colours (the plain VGA mode) · Text (80 by 25, the blue DOS screen); "Changing it while Quill runs starts Quill again. Saved files are lost." |

## The screen and its cover

The stage keeps its 4 by 3 shape and its label ("The emulated PC's screen. Select it to give it the keyboard and the mouse."). It is `tabindex="-1"`, not `0` (SITE-140): the PC takes every key, Tab included, so a screen in the tab order would stop the Tab order there. Start gives it the focus when the PC runs; **Shift+Esc** moves the keyboard between the page and the PC. A cover sits over it in every state but Running; it is a centred card on a dimmed still of the running page (`site/img/shots/try-reactos.jpg`, new, at most 110 KB; the DOS page keeps `try-graphics.png`).

| State | Cover |
|---|---|
| **Off (first visit)** | "Quill on ReactOS" (or "Quill on FreeDOS"); the big **Start**; "Downloads about 16 MB, then the desktop is up in a few seconds." (DOS: "Downloads about 3 MB. Quill opens its sample document."); "Runs only in this tab. Nothing is uploaded." |
| **Starting** | "Starting the PC"; a progress bar with "6 of 16 MB" while bytes are counted, an indeterminate bar after; no button |
| **Shut down** | "The PC is off"; "ReactOS was shut down."; **Turn on**; quiet **Restart** and **Stop** links |
| **Error** | "The PC could not start"; one plain reason (table below); **Try again**; **Show the details** when there is more (opens the debug view's panel for that visit) |
| **No WebAssembly** | "This browser can't run the PC. A current Firefox, Chrome, Edge or Safari will." and a link to the screenshots; no Start |

The cover's Start carries `data-start-cover`, not `data-start`, so `[data-start]` keeps matching one element (the harness clicks it in Playwright's strict mode).

## The status strip and the link

One line under the screen, `role="status"`, polite: today's `[data-status]` (ReactOS) and `#player-status` (DOS). It also echoes the panels' short results ("Copied to your computer.", "The Host Link Kit CD is in drive D:.", "Microphone on. Only the PC in this tab hears it."), because a live region inside a closed panel is not announced. The DOS mouse hint is its second line.

At its right, on ReactOS only, the link's state in three plain forms (SITE-137):

| Internal state | Dot | Words |
|---|---|---|
| connected, versions agree | green | PC connected |
| waiting for hello, or credit stalled under 10 s | amber | Connecting to the PC… |
| no helper, or a different protocol | grey | Copy, paste and shut down need a newer desktop |
| link off (`?clipboard=off` and every switch off) | none | (nothing) |

The protocol, modules, byte counts, credit and error codes stay in the debug view's *Link* row.

Error lines in plain words (the cover's reason, the status line's sentence):

| Cause | Words |
|---|---|
| Manifest missing, unreadable or invalid (the demo paused) | "The ReactOS demo is not available right now. The DOS demo is at Try Quill." (the launch plan's words, with a link) |
| State made by a different emulator build | "The site is being updated. Try again in a few minutes." |
| Emulator file missing | "Part of the emulator did not download. Check your connection and try again." |
| Disk part failed to download | "The disk did not finish downloading. Check your connection, then try again." |
| DOS: bundle or player failed | "Quill could not start: the player did not load. Check your connection and try again." |

The exact technical message goes to the debug view and the console.

## The clipboard, made obvious

- **No instruction to click the screen.** Sharing still starts on the first press on the screen (the browser needs a gesture, and it is the privacy line), but the page does not ask for it: every visitor clicks the screen to type. Before that click the state line says "Shared with the PC" and the dot is green; a copy made in the PC before it shows the amber state below.
- **States** of the dot and the line (`[data-clip-chip]`, `data-state` kept):

| `data-state` | Dot | Line |
|---|---|---|
| connected | green | Shared with the PC |
| off | grey | Off. Nothing crosses. |
| waiting | amber | Waiting for the PC |
| absent | grey | Not on this desktop |
| busy | amber | Sending to the PC… 40 % · Copying from the PC… 40 % (with Cancel) |
| note (waiting copy) | amber | The PC copied something. Choose **Copy from the PC** to bring it here. |
| note (transient, 2 s) | green | Copied to your computer · Pasted into the PC · Cancelled. Nothing was changed in the PC. |
| note (refused) | amber | That copy is too large to share (a picture of 6.2 MB; the limit is 4 MB). |

- **The amber dot is the call to action.** When the PC copied something the browser would not let the page write (no recent gesture), the Clipboard button's dot turns amber and its name says "Clipboard: the PC copied something"; the status line says the same once. One click opens the panel with **Copy from the PC** focused.
- **Phones** use the two items; when reading the clipboard is refused, the panel turns into the paste box ("Paste your text here, then send it to the PC" and **Send to the PC**), as `[data-clip-dialog]` does now.
- The library's notes name the buttons ("Copy from ReactOS"); the page passes its own labels to the library, or maps the two strings until it can (WP-SITE-UI-5).

## Tips

One card under the status strip, from the first Running state, never before Start (SITE-135). It shows one tip, "Tip 1 of 4", **Next tip** and **Hide tips**. Hiding is remembered per browser (`quill-try-tips`, guarded); Settings has **Show the tips again**. The order is fixed, and a tip may wait for its moment:

| Page | Tip | Shown |
|---|---|---|
| ReactOS | Select the screen to type. Esc gives your mouse back. | First |
| ReactOS | Copy in the PC with Ctrl+C and paste on your computer. It works the other way too. | After the first click on the screen |
| ReactOS | The Sound button has the volume, and the microphone if a program in the PC needs one. | Next |
| ReactOS | Restart under Power puts the saved desktop back. Nothing you typed is kept. | Next |
| ReactOS | The Windows 3.x, slow icon runs inside WineVDM, emulation inside emulation, so it takes a few seconds. | Last |
| DOS | Select the screen to type. F10 opens the menus. | First |
| DOS | The wheel over the screen scrolls the document, not the page. | Next (desktop) |
| DOS | On a phone, drag to move Quill's pointer and tap to click. The keys row stands in for a keyboard. | Next (touch) |
| DOS | Display changes between 256 colours, 16 colours and text. It starts Quill again. | Last |

The card is a `group` labelled "Tip" (a `complementary` landmark cannot sit inside the player's region, SITE-141); Next and Hide are real buttons; it is not a live region (the status line announces what changes).

## Settings and Help

One native `<dialog>`, opened modal by **Settings** or **Help** (on a phone, **More**), with two tabs (SITE-133). It traps focus, closes on Esc, a click on the backdrop or its close button (named "Close"), and returns focus to the button that opened it.

- **Settings:** *Mouse* (Follow or Capture with one line each, Pointer speed with its value, "Speed applies in Capture and on touch."); *Screen* (ReactOS: Fit, Whole sizes, Sharp pixels; `?scale=` still wins for the visit); *What the PC's helper may do* (ReactOS: Share the clipboard, Play sound through the page, Shut down from the page, Send its system details and log, Keep the PC's volume in step with the slider); *Tips* (Show the tips again). With `?debug=1`, a last line links to the debug view.
- **Help:** *Start here* (two lines), *Keys in Quill* (a short list: Alt + letter, F10, Ctrl+B and Ctrl+I, F7, Ctrl+F10 on DOS), *If something is off* (keys do nothing, an Alt shortcut does nothing, no sound). Links to the *How it works* folds for the rest.

## The debug view

`?debug=1` on either page (SITE-134). The markup stays in the page (`[data-diag]` and its form, readouts and buttons; the DOS bridge line, pointer line and trace button) because `try-reactos.js` reads its configuration from the form and the harness reads the readouts; without the flag it is `hidden`. With the flag a section **Builder and diagnostics** follows the player, open, and the Settings drawer links to it. `?pointer=debug` on DOS shows the pointer line and the trace button as now (and implies the view for them). On a start failure the page still sets `[data-diag].open`, and **Show the details** on the cover unhides it for that visit.

The harness adds `debug=1` in `harness/lib.ts`'s `pageUrl` unless it asks for the `plain` page, so the checks that read readouts keep working.

## Copy

Site voice: Canadian English, sentence case, short, from the visitor's side. Old strings the harness matches are listed in the dependency table; each package changes them on purpose.

| Today | New |
|---|---|
| Quill on ReactOS (h1) | unchanged (the launch plan keeps it) |
| Try Quill (h1, DOS) | unchanged |
| Not started. The first start downloads about 16 MB, then the desktop is up in a second or two. | Not started. (the size moves to the cover) |
| Running. Select the screen to give it the keyboard and the mouse. | Running. Select the screen to type. |
| Starting ReactOS. This takes a while: there is no saved desktop to load. | Starting ReactOS from its disk. This takes a few minutes. |
| ReactOS has shut down. Turn on loads the saved desktop again. | The PC is off. Turn on brings the saved desktop back. |
| Stopped. Writes to the guest disk are gone. | Stopped. What you typed is gone. |
| Sound on / Sound off (button) | Sound on / Sound off (toggle in the Sound panel) |
| Microphone (button) | Microphone (toggle in the Sound panel) |
| Clipboard: connected. Click the screen to start sharing | Shared with the PC |
| Clipboard: guest helper not found | Not on this desktop |
| Clipboard: guest not ready | Waiting for the PC |
| Copy from ReactOS / Paste into ReactOS | Copy from the PC / Paste into the PC |
| Share the clipboard (checkbox) | Share the clipboard (switch) |
| Your clipboard is in ReactOS: paste there (Ctrl+V, or Edit then Paste). | Your clipboard is in the PC. Paste there. |
| Shut down the PC / Insert the Host Link Kit CD / Eject the CD | unchanged, inside Power and CD |
| Muted in the PC (badge) | The PC has muted its own sound. **Unmute the PC** |
| Start Quill (DOS) | Start |
| Running in graphics, 256 colours. Move the mouse over the screen, or on a touch screen drag to move the pointer and tap to click. | Running in graphics, 256 colours. Select the screen to type. |
| bridge: on, D: written 56 ms, date 11-28-2026 | (debug view only) |

## Keyboard, focus and screen readers

- **Order:** skip link, header, heading, system switch, toolbar (one tab stop, arrows inside), screen, status, tip, *How it works*, footer. Opening a panel moves focus into it; closing returns it.
- **The screen** takes the keyboard only after a click or Enter on it (today's rule); Tab out is not possible while the PC has the keyboard (the PC needs Tab), so the status line says "Press Esc, then Tab, to leave the screen." the first time, and Esc releases it as now.
- **Screen readers:** the toolbar and its buttons are named; panel buttons announce expanded and collapsed; toggles use `aria-pressed` (Sound on, Microphone, Keys) or `role="switch"` with `aria-checked` (the sharing switches); the volume slider's `aria-valuetext` stays "70 percent, muted"; the status line is the one polite live region; the microphone pill is text, not colour alone; the clipboard dot is mirrored in the button's name.
- **Focus** is the site's 3-pixel `--focus` outline everywhere, including inside panels and on the stage.

## Motion, themes and touch

- **Reduced motion:** no transitions on panels, the drawer, switches or tooltips; the progress bar does not animate an indeterminate stripe (it pulses its text instead).
- **Themes:** every colour is a site token (`site.css`, D70); the player adds `--tool-bg`, `--tool-hover`, `--tool-pressed`, `--live`, `--live-bg` and `--scrim` in both themes. The ReactOS page gains the theme toggle and the early theme script the DOS page has. The cover card is the same dark ink in both themes, because it sits on a dimmed picture.
- **Touch:** targets at least 44 by 44 CSS pixels; the toolbar sits under the screen; panels are bottom sheets with the safe-area inset; no hover-only information; `touch-action: manipulation` on the toolbar and keys, `none` on the stage as now.

## Against the launch plan

[first-demo-launch.md](first-demo-launch.md)'s *The page at launch* is WP-LAUNCH-1's contract for the ReactOS page. This plan gives each of its items a place, and WP-LAUNCH-1 fills them in on the new frame instead of the old one:

| Launch item | Where it lands here |
|---|---|
| Title *Quill on ReactOS*, a two-sentence lede, the "unofficial remaster … Not made, endorsed or supported by the ReactOS Project." line | The heading row; the remaster line is the lede's last line (small type) |
| `noindex` off and the home page's *Try it on ReactOS* link in the pin pull request | Unchanged; SITE-139's switch is already there |
| The measured download size and the memory line | The cover |
| Help under the screen | Tips (the first moments), the Help tab (keys) and *How it works* (the rest) |
| Privacy, one short section | A *Privacy* fold in *How it works*, open by default on the first visit |
| Accessibility, said plainly | An *Accessibility* fold in *How it works* |
| Touch keyboard button (SITE-46) | The View group on touch devices: **Keyboard** |
| Licences link in the footer | The site footer the page gains |
| Demo paused wording | The cover's error state (table above); the builder's words stay in the debug view |

Print to PDF's *From the PC* list and the file drop, when they land, take a **Files** group between Clipboard and CD with the same panel pattern.

## Shared components and CSS

| File | What | Loaded by |
|---|---|---|
| `site/css/player.css` (new) | Toolbar, groups, panels, cover, status strip, tip, drawer, keys row; phone layout; the new tokens | Both pages, after `site.css` |
| `site/js/player.js` (new) | A classic script setting `QuillPlayer`: the icon sprite (injected once), `toolbar(root)` (roving tab stop, panels, outside click, Esc, empty-group hiding), `drawer(dialog)` (tabs, focus return), `tips(card, list, storageKey)`, `status(el)` (one line, echo), `cover(stage)`. No DOM querying outside the root it is given; no framework; no build step | Both pages, `defer`, before the page's own script |
| `site/css/try.css` | Keeps only the DOS page's own rules (keys row specifics, licences table, displays figure); the player rules move to `player.css` | DOS page (and the ReactOS page, until WP-SITE-UI-2 stops loading it) |
| `site/try-reactos/try-reactos.css` | Keeps the v86 canvas rules, the local cursor, the debug view's form and readouts | ReactOS page |

Each page's script calls `QuillPlayer.toolbar(...)` once and toggles state with attributes (`data-power` on the player, `hidden`, `disabled`, `aria-*`); the shell never knows about v86 or js-dos. `player.js` is a classic script, so both stampers already cover its `?v=` tag (`stamp-try.py` and `stamp-web.py` stamp every `href` and `src` in their `index.html`).

## Page weight

Measured when this was planned, uncompressed, before Start (HTML, CSS and the scripts loaded at start-up, not the emulator, the disk or the state): ReactOS about 217 KB (12 HTML, 32 CSS, 173 JS, the vendored link library 40 of it), DOS about 108 KB (16 HTML, 27 CSS, 65 JS). Budgets (SITE-138), with 1 KB counted as 1,024 bytes. Measured again when the budget gate landed, the pages had grown to what the folds, tips, the link library and the kit need: ReactOS 277,863 B (271.4 KB), DOS 138,157 B (134.9 KB), so the page figures were raised to what the pages need today, rounded up to the next KB, with about 1 KB of room; nothing was cut to meet the first numbers.

| Item | Budget | Today |
|---|---|---|
| `player.css` | 10 KB | 10,089 B |
| `player.js` with the icon sprite | 14 KB | 14,309 B |
| ReactOS `index.html` | 22 KB (planned 16) | 21,075 B |
| DOS `index.html` | 19 KB (planned 16) | 17,642 B |
| ReactOS before Start, all of the above | 273 KB (planned 260) | 271.4 KB |
| DOS before Start | 140 KB | 134.9 KB |
| The cover still | 110 KB (JPEG or PNG-8) | 108.0 KB (ReactOS), 24.7 KB (DOS) |
| Web fonts, frameworks, icon fonts | none | none |

`scripts/check-page-weight.py` (WP-SITE-UI-8) follows each page's `link`, `script` and static `import` lines, sums the bytes and fails over budget; the budgets live in the script's header table, one place.

## What depends on the pages today

Everything outside the two pages' HTML that reads their structure, from a full read of the consumers. Each row says what the rebuild does with it.

### The page scripts

| Consumer | Depends on | Rebuild |
|---|---|---|
| `try-reactos.js` | `[data-player]`, `[data-start]` (text Start / Turn on, disabled), `[data-stop]`, `[data-reset]`, `[data-fullscreen]`, `[data-status]`, `[data-stage]` (`data-power`, cursor, fullscreen), `[data-screen]` (canvas), `[data-local-cursor]`, `[data-cold-boot]`, `[data-config]` (fields `ram vga acpi jit cpuid boot disk chunk cdrom state audio speed lock cursor run`), `[data-readout]`, `[data-build]`, `[data-fresh]`, `[data-diag]` (`.open`), `[data-shot]`, `[data-save-state]`, `#nowasm`; `window.tryReactos` | Kept, same attributes on their new homes; Start also learns **Try again**; `[data-shot]` becomes `[data-screenshot]` so `site.js`'s lightbox (`a[data-shot]`) never meets it once the page loads `site.js` |
| `host-link.js` | `[data-clip-bar]` (hidden without a link), `[data-clip-chip]` (`data-state`), `[data-clip-toggle]`, `[data-clip-copy]`, `[data-clip-paste]`, `[data-clip-cancel]`, `[data-clip-progress]`, `[data-clip-dialog]`, `[data-clip-dialog-text]`, `[data-clip-dialog-send]`, `[data-link-readout]`, `[data-clip-readout]`, `[data-stage]`; creates `textarea[data-clip-box]` | Kept: `data-clip-bar` on the Clipboard group, the rest inside its panel; strings change (WP-SITE-UI-5) |
| `kit-link.js` | Fills `[data-kit-bar]` (badge, Shut down the PC with `.kit-confirm`, CD buttons, notes) and `[data-kit-diag]`; uses `[data-volume]`, `[data-diag]` toggle, optional `[data-sound-badge]` | Renders into three slots instead: `[data-kit-power]` (Power panel), `[data-kit-disc]` (CD panel), `[data-kit-sound]` (Sound panel); `[data-kit-diag]` stays in the debug view (WP-SITE-UI-6) |
| `sound.js` | `[data-sound]` (text, `aria-pressed`, title, disabled), `[data-volume]`, `[data-sound-readout]`, `[data-mic]`, `[data-mic-live]` (text "Microphone on"), `[data-mic-note]` | Kept inside the Sound panel; `[data-mic-live]` becomes the toolbar pill, same text |
| `kit.js` | `[data-diag]`, `[data-audio-readout] dd`, `[data-sound-badge]` | Both missing today (see Found while planning); WP-SITE-UI-6 adds `[data-audio-readout]` to the debug view and makes `[data-sound-badge]` the Sound panel's PC-muted line |
| `manifest.js` | `[data-config]` `disk` and `state` fields; `?manifest=` | Unchanged |
| `power.js`, `kit-rules.js` | No DOM; `kit-rules.js` holds the kit's strings | Strings updated with the copy table (WP-SITE-UI-6) |
| `try.js` | `[data-player]` (`data-state`), `[data-start]`, `[data-restart]`, `[data-fullscreen]`, `#player-status`, `[data-stage]`, `[data-dos]`, `[data-keybar]` with `[data-key]` values, `input[name=mode]` (order maps to FreeDOS menu keys 1 to 3), `[data-speed]`, `[data-speed-input]`, `[data-mouse-hint]`, `[data-mouse-controls]`, `[data-mouse-mode]`, `input[name=mouse]`, `[data-pointer-debug]`, `[data-trace]`, `[data-build]`, `[data-fresh]`, `#nowasm` | Kept; the radios keep their order and names inside the Display panel and the drawer |
| `bridge.js` | `document.currentScript`'s `data-module`, `[data-bridge-state]`, `[data-dos]` | Kept; `[data-bridge-state]` moves to the debug view |
| `site.js` | `[data-mobile-nav]`, `[data-theme-toggle]`, `[data-theme-label]`, `[data-icon-moon]`, `[data-icon-sun]`, `meta[name=theme-color]`, `a[data-shot]` lightbox | The ReactOS page gains the header markup and loads `site.js` |
| `pointer.js` | The stage element it is given; storage `quill-try-pointer.*` | Unchanged |

### Stampers, checks and CI

| Consumer | Depends on | Rebuild |
|---|---|---|
| `scripts/stamp-try.py` | `?v=` on `href`, `src` and `data-module` in `site/try/index.html` | New tags carry `?v=` and are stamped automatically |
| `site/try-reactos/tools/stamp-web.py` | `?v=` on `href` and `src` in `index.html`; `from "./…?v="` in `kit-link.js`, `host-link.js`, `sound.js`, `try-reactos.js` | Same; `player.js` is a tag, not an import. `test_stage_web.py` asserts nothing is stale |
| `scripts/check-try.sh` | `bridge.js?v=` and `data-module="lib/dos-bridge.js?v=` in `index.html`; `cache: "no-store"`, `opfsRoot`, `window.quillBridge.attach(arg)` and one `quillBridge` in `try.js`; no bundle name in either | Kept: WP-SITE-UI-3 must not add a second `quillBridge` mention to `try.js` |
| `scripts/check-site.py` | `lang`, `title`, `description`, `alt` on every `img`, one `h1`, no skipped heading level, every local link and fragment, canonical under `http://labs.liminalhq.ca/quill/` | Panel titles are not headings; the drawer's `h2` follows the `h1`; the ReactOS page's new header links resolve; it keeps `noindex` and no canonical until launch |
| `.github/workflows/ci.yml` | `check-site.py`, `check-v86-host-link.sh`, `node --test scripts/pointer/*.test.mjs`, `check-try.sh`, `test_stage_web.py`, `bun test kit-link.test.js` and `kit.test.js` | Gains `node --test scripts/player/*.test.mjs` and `check-page-weight.py` (one job each) |
| `pages.yml` | `site/**`, `stamp-try.py`, `build-try.sh --build`, `check-site.py --external` | Unchanged |
| `reactos-demo.yml`, `reactos-qagrr.yml` | `build-state.ts`, `check-state.ts` (click `[data-start]`) | Unchanged |

### The harness (`site/try-reactos/harness/`)

| Script | Depends on | Rebuild |
|---|---|---|
| `lib.ts` | `pageUrl(run, params, {plain})`, `window.tryReactos` | Adds `debug=1` unless `plain`; gains `control(page, selector)`, which opens the panel or drawer that holds a control before clicking, checking or filling it |
| `check-clean.ts` | `[data-build]` ("Build: loading", then `/^Build \d{4}-/`), `[data-config] [name=disk\|state]`, `[data-start]`, `[data-diag]` (`.open` on a bad manifest), `[data-status]` (`/no saved desktop/`, `'Could not start'`, `/different build of the emulator/`) | Status regexes follow the new error words; the technical text is asserted in the debug view |
| `check-power.ts` | `[data-start]` text and disabled, `[data-reset]`, `[data-stop]`, `[data-fullscreen]`, `[data-cold-boot]` disabled; `[data-status]` (`/^ReactOS has shut down/`, `/^Running\./`, `/^Stopped\./`, `/^Starting ReactOS\. This takes a while/`); `[data-stage].dataset.power`; `[data-sound-readout] dd`, `[data-sound]`; `[data-clip-bar]` hidden, `[data-clip-chip]` (`/^Clipboard: connected/`), `[data-clip-readout] dd`; `.screen-canvas` filter | The state table above keeps *disabled* where it was; the status and chip regexes change with the copy; uses `control()` |
| `check-clipboard.ts` | `[data-clip-chip]` (`/connected/`, `/Click the screen/`, `/Copy from ReactOS/`, `/Sending/`, `/too large/`, `/limit is 1 MB/`, `/off/`, `/guest helper not found/`), `[data-clip-readout] dd`, `[data-clip-copy\|paste\|toggle]`, `[data-clip-box]`, `[data-clip-bar]`; storage `quill.try-reactos.clipboard` | Regexes follow the clipboard table; storage key kept |
| `check-kit-link.ts` | `[data-kit-diag]` rows "System" and "PC sound", its Play a test sound button, the Keep in step and Power switches (`.kit-switches label`); `[data-kit-bar] button` "Shut down the PC", "Insert the Host Link Kit CD", text `/Host Link Kit CD is in/`, `.kit-confirm`; `[data-sound-badge]`; `[data-volume]`; screenshots of `[data-diag]`, `[data-player]`, `[data-kit-bar]` | Switches move to Settings (selectors follow); bar selectors become the three slots; screenshots of the player and the panels |
| `check-kit-audio.ts` | `[data-audio-readout] dd`, `[data-sound-badge]` ("Muted in the PC", title `/Volume Control/`), `[data-diag] > summary` | Fixed by WP-SITE-UI-6 (both attributes exist again) |
| `check-mic.ts` | `[data-mic]` (disabled, `aria-pressed`, title), `[data-mic-live]` (`/Microphone on/`), `[data-mic-note]` (`/blocked\|Waiting for your browser/`, `/No microphone\|cannot give\|could not be started/`, `/HTTPS/`); no `mic` key in storage | Kept inside the Sound panel; uses `control()` |
| `check-sound.ts`, `sound-lib.ts` | `[data-sound]` (text "Sound on" / "Sound off", `aria-pressed`, title `/holding the sound back/`, `/cannot play the sound/`), `[data-volume]` ("70", "30"), storage `quill-try-reactos-sound`, `[data-sound-readout] dd` | Kept; uses `control()` |
| `check-vendored-link.ts`, `vendor-lib.ts` | `[data-build]`, `[data-start]`, `[data-diag]`, `[data-link-readout] dd` (`/HOSTLINK/`, `/protocol 1, offers clip/`, `/modules HLAUDIO/`), `[data-stage]` | Kept (debug view) |
| `check-host-link.ts`, `host-link-boot.ts`, `host-link-nohelper-state.ts`, `build-state.ts`, `check-state.ts`, `chunk-session.ts`, `desktop-shot.ts`, `explore.ts`, `watch.ts`, `measure*.ts`, `mouse-*.ts`, `run-in-guest.ts`, `shots.ts` | `[data-start]`, `[data-stage]`, `[data-reset]`, `[data-status]`, `[data-build]`, `window.tryReactos.*`, query `state disk ram boot cdrom chunk run statename mouse speed lock cursor` | Kept; `shots.ts` gains the new evidence set |
| `check-dos-bridge.ts` | `/try/`, `?bridge=off`, `input[name=mode][value=…]` (checked), `[data-start]`, `[data-restart]`, `[data-dos] canvas`, `[data-bridge-state]` (`/^bridge: on, D: written \d+ ms, date 12-25-2026$/`, hidden with `bridge=off`) | Opens the Display panel through `control()`; adds `debug=1` |
| `try-pointer.ts`, `try-wheel.ts`, `try-dialog-clicks.ts`, `jsdos-units.ts` | `input[name=mode]`, `[data-start]`, `[data-dos] canvas`, `[data-stage]`, `[data-trace]`, `[data-pointer-debug]`, `[data-speed-input]`; `?mouse=`, `?pointer=debug`, `lockstub` | Use `control()` for the radios and the speed slider |
| `serve.ts`, `run-all.sh`, `run-phase2.sh`, `qagrr/build-state.sh`, `qagrr/check-state.sh` | URLs and `--param` names | Unchanged |

### Elsewhere

| Consumer | Depends on | Rebuild |
|---|---|---|
| v86-host-link `page/src/clip/state.ts` (vendored as `vendor/v86-host-link/host-link.js`) | Its notes name Quill's buttons "Copy from ReactOS" and "Paste into ReactOS" | WP-SITE-UI-5 opens a v86-host-link change adding a `labels` option; until it is vendored, the page maps the two strings |
| v86-host-link `harness/from-quill/host-link.js`, `docs/from-quill/host-link-kit.md` | A reference copy of the old glue and the planned `data-audio-readout` markup | Not run against Quill; the kit doc gets a note pointing at this plan |
| `site/index.html` | Links `try/` four times; nothing links `try-reactos/` | Unchanged until the owner launches the ReactOS demo (owner decision) |
| `docs/plans/first-demo-launch.md` | *The page at launch* section (WP-LAUNCH-1 owns the page's launch copy) | Its items are placed in [Against the launch plan](#against-the-launch-plan); the launch plan is not edited here |
| Query parameters | ReactOS: the config fields, `manifest`, `statename`, `mouse`, `speed`, `lock`, `cursor`, `scale`, `clipboard`; DOS: `mouse`, `speed`, `pointer`, `bridge` | All kept; `debug` is new on both |
| Storage keys | `quill.try-reactos.clipboard`, `quill-try-reactos-sound`, `quill-theme`, `quill-try-mode`, `quill-try-pointer.*`; OPFS `quill-try-<hash>` | Kept; `quill-try-tips` is new (and `quill-try-reactos-scale` if the owner keeps the Screen setting) |

## Decisions to record

Reserved block SITE-130 to SITE-139 (`docs/id-ranges.toml`). Each package adds its rows to `docs/decisions.md` when it opens its pull request.

| Id | Decision | Package |
|---|---|---|
| SITE-130 | One player shell for both try pages: a toolbar framing the screen, `site/css/player.css` and `site/js/player.js` (a classic script, no framework, no build), the icons in the script | WP-SITE-UI-1 |
| SITE-131 | Toolbar groups in a fixed order (Power, Sound, Clipboard, CD, View, then Help and Settings at the end); a group the page lacks or cannot use yet is not drawn; icon and label on wide screens, icon over a short label under the screen on a phone | WP-SITE-UI-1 |
| SITE-132 | Before Start the screen shows a dimmed still with one Start, the download size and the privacy line; starting, error and shut down use the same cover | WP-SITE-UI-2 |
| SITE-133 | Panels are disclosure popovers (non-modal), not ARIA menus; Settings and Help share one modal drawer, a bottom sheet on a phone | WP-SITE-UI-1 |
| SITE-134 | Builder and diagnostics, the DOS bridge line, the pointer line and the trace button appear only with `?debug=1`; their markup stays in the page and the harness adds the flag | WP-SITE-UI-2 |
| SITE-135 | Tips: one at a time after Start, fixed order, Next tip and Hide tips, hiding remembered in `quill-try-tips` | WP-SITE-UI-7 |
| SITE-136 | The clipboard is one button with a state dot and a panel; sharing starts on the first press on the screen without asking for it; a copy that needs a gesture shows an amber dot and plain words | WP-SITE-UI-5 |
| SITE-137 | The visitor sees the host link as three plain states; protocol, modules, credit and codes only in the debug view | WP-SITE-UI-5 |
| SITE-138 | Page weight budgets, checked in CI by `scripts/check-page-weight.py` | WP-SITE-UI-8 |
| SITE-139 | The ReactOS page joins the site (header, footer, theme toggle, build line in the footer) and the two pages switch between each other; *Try it* stays the DOS page until the ReactOS demo launches | WP-SITE-UI-2 |

## Rules for every package

- **One package, one branch, one worktree** under `~/source/worktrees/quill/<topic>`, from `origin/main`; `~/source/experiments/quill16` is used only for `git fetch` and `git worktree add` and `remove`. Never `git add -A`.
- **Owned files only.** A package touches the files it owns; anything else is a note in its report.
- **Keep the hooks.** A data attribute, id, query parameter or storage key in [What depends on the pages today](#what-depends-on-the-pages-today) is kept on the element that does the same job, or changed in the same pull request as every consumer that reads it.
- **Copy** comes from this plan's tables; a new string follows the site voice (Canadian English, sentence case, real em dashes in prose, no machinery words outside `?debug`).
- **No new dependency** in the page. The harness may add `axe-core` as a dev dependency (WP-SITE-UI-8).
- **Evidence** goes to `~/Documents/Liminal HQ/Quill/Web demo/try-pages-ui/<package>/`: desktop (1280 by 900) and phone (390 by 844) shots of each state the package touched, light and dark, with a README saying what each shows and does not verify.
- **Gates:** `python3 -I scripts/check-site.py`, `bash scripts/check-headers.sh`, `bash scripts/check-try.sh` (DOS), `python3 -I -m unittest discover -s site/try-reactos/guest -p 'test_*.py'` (stampers), `bun test` for the kit tests, `node --test scripts/player/*.test.mjs`, markdownlint in Docker, and the package's harness scripts in headless Chromium and Firefox. No cargo build is needed by any package here.

## Order

| # | Package | Starts when | Runs beside |
|---|---|---|---|
| 1 | WP-SITE-UI-1 Player shell | Now | — |
| 2 | WP-SITE-UI-2 ReactOS page frame | WP-SITE-UI-1 merged | WP-SITE-UI-3 |
| 3 | WP-SITE-UI-3 DOS page on the shell | WP-SITE-UI-1 merged | WP-SITE-UI-2 |
| 4 | WP-SITE-UI-4 Sound panel | WP-SITE-UI-2 merged | WP-SITE-UI-5, WP-SITE-UI-6 |
| 5 | WP-SITE-UI-5 Clipboard panel and the link's words | WP-SITE-UI-2 merged | WP-SITE-UI-4, WP-SITE-UI-6 |
| 6 | WP-SITE-UI-6 The PC's controls in Power, CD and Sound | WP-SITE-UI-2 merged | WP-SITE-UI-4, WP-SITE-UI-5 |
| 7 | WP-SITE-UI-7 Tips, Help and the folded text | WP-SITE-UI-2 to 6 merged | — |
| 8 | WP-SITE-UI-8 Budget gate, accessibility pass, evidence | WP-SITE-UI-7 merged | — |

With the cap of three builders: one, then two, then three, then one, then one. WP-SITE-UI-2 creates every slot in `site/try-reactos/index.html` that 4, 5 and 6 fill, so those three never edit it.

## Work packages

Sizes: **S** under about 300 changed lines, **M** 300 to 800, **L** over 800. All are estimates for the package to measure.

### WP-SITE-UI-1 Player shell

- **Finish line:** `QuillPlayer` drives a fixture page with every group, panel, the drawer, the cover, the status strip and the tip card, at desktop and phone width, in both themes, with the keyboard alone; the prototype's behaviour without the prototype bar.
- **Owns:** `site/css/player.css`, `site/js/player.js`, `scripts/player/fixture.html`, `scripts/player/*.test.mjs` (node, a fake DOM like `scripts/pointer/`), `site/try-reactos/harness/player-shell.ts` (Playwright on the fixture through `scripts/pointer/serve.mjs`), `site/README.md` (a *The player* section).
- **Must not touch:** either page, `try.css`, `try-reactos.css`, any page script.
- **Budget:** `player.css` 10 KB, `player.js` 14 KB with icons.
- **Tests:** roving tab stop, panel open and close (Esc, outside click, focus return, one at a time), empty groups hidden, drawer tabs and focus trap, tips order and storage (guarded), reduced motion; `player-shell.ts` in Chromium and Firefox at both widths, no horizontal scroll.
- **Decisions:** SITE-130, SITE-131, SITE-133. **Size:** M.

### WP-SITE-UI-2 ReactOS page frame

- **Finish line:** the ReactOS page has the site header and footer, the toolbar with Power and View, the cover in its five states, the status strip with the link line, the build line in the footer, the debug view behind `?debug=1`, and empty slots for Sound, Clipboard and CD that keep today's elements working inside them (`[data-sound]`, `[data-volume]`, `[data-mic*]`, `[data-clip-*]`, `[data-kit-power]`, `[data-kit-disc]`, `[data-kit-sound]`, `[data-sound-badge]`, `[data-audio-readout]`). The new still `site/img/shots/try-reactos.jpg` (captured by `shots.ts`, at most 110 KB).
- **Owns:** `site/try-reactos/index.html`, `site/try-reactos/try-reactos.css`, `site/try-reactos/try-reactos.js`, `site/img/shots/try-reactos.jpg`, `harness/lib.ts`, `check-clean.ts`, `check-power.ts`, `shots.ts`, `site/try-reactos/README.md` (its page section).
- **Must not touch:** `sound.js`, `host-link.js`, `kit-link.js`, `kit.js`, `kit-rules.js`, `site/try/`, `site/css/try.css`.
- **Tests:** `check-clean.ts`, `check-power.ts`, `check-vendored-link.ts`, `check-state.ts` (unchanged), `test_stage_web.py`, `check-site.py`; evidence of the five cover states at both widths.
- **Decisions:** SITE-132, SITE-134, SITE-139. **Size:** L (mostly markup moved; split the debug view into a second pull request if it passes 800 lines).

### WP-SITE-UI-3 DOS page on the shell

- **Finish line:** the DOS page with the same frame: Power (Restart Quill, Stop), View (Display, Keys, Full screen), Help, Settings with Mouse; the cover; the mouse hint in the status strip; the bridge and pointer lines in the debug view; the intro cut to one sentence and the rest in *How it works*.
- **Owns:** `site/try/index.html`, `site/try/try.js`, `site/css/try.css`, `try-pointer.ts`, `try-wheel.ts`, `try-dialog-clicks.ts`, `jsdos-units.ts`, `check-dos-bridge.ts`, `site/README.md` (its Try Quill section).
- **Must not touch:** `bridge.js` beyond the line's placement, `try/lib/`, `try/packages/`, the js-dos vendor folder, the ReactOS page.
- **Tests:** `check-try.sh` (one `quillBridge` in `try.js` still), `check-dos-bridge.ts`, `try-pointer.ts`, `try-wheel.ts`, `try-dialog-clicks.ts` in Chromium and Firefox, `check-site.py`.
- **Decisions:** within SITE-130 to SITE-134. **Size:** M.

### WP-SITE-UI-4 Sound panel

- **Finish line:** the Sound panel as specified: toggle, slider, the microphone and its notes, the Microphone on pill, the amber dot when the browser held the sound back, the toolbar label Muted.
- **Owns:** `site/try-reactos/sound.js`, `check-sound.ts`, `sound-lib.ts`, `check-mic.ts`.
- **Must not touch:** `index.html` (slots exist), `kit-link.js`.
- **Tests:** `check-sound.ts`, `check-mic.ts` (no `mic` key in storage still).
- **Decisions:** none new. **Size:** S.

### WP-SITE-UI-5 Clipboard panel and the link's words

- **Finish line:** the Clipboard button and panel with the states table, the amber call to action, the phone paste box inside the panel, the link line's three states, status echoes; the library's two button names replaced (a `labels` option in v86-host-link, vendored, or the page's mapping until then).
- **Owns:** `site/try-reactos/host-link.js`, `check-clipboard.ts`, `check-host-link.ts` (strings only); in v86-host-link, its own pull request for `labels` (`page/src/clip/state.ts`, its tests), vendored by `check-v86-host-link.sh`'s refresh when merged.
- **Must not touch:** `index.html`, `try-reactos.js`.
- **Tests:** `check-clipboard.ts` in Chromium and Firefox, `check-vendored-link.ts`, v86-host-link's own tests.
- **Decisions:** SITE-136, SITE-137. **Size:** M.

### WP-SITE-UI-6 The PC's controls in Power, CD and Sound

- **Finish line:** `kit-link.js` renders Shut down the PC (with its inline confirm) into the Power panel, the CD items and drive line into the CD panel, the PC-muted line into the Sound panel (`[data-sound-badge]`), the sharing switches and Keep in step into the Settings drawer, and its diagnostics into the debug view with `[data-audio-readout]`; greyed items carry a reason.
- **Owns:** `site/try-reactos/kit-link.js`, `kit.js`, `kit-rules.js`, `kit-link.test.js`, `kit.test.js`, `check-kit-link.ts`, `check-kit-audio.ts`, the `kit` blocks of `try-reactos.css`.
- **Must not touch:** `index.html` (slots exist), `sound.js`, `host-link.js`.
- **Tests:** `bun test kit-link.test.js kit.test.js`, `check-kit-link.ts`, `check-kit-audio.ts` (passing again).
- **Decisions:** none new. **Size:** M.

### WP-SITE-UI-7 Tips, Help and the folded text

- **Finish line:** both pages' tips (the table above), the Help tab, *How it works* folds replacing the bullet walls and the DOS explanations, the heading and lede copy, and the switch between the pages.
- **Owns:** the prose in `site/try/index.html` and `site/try-reactos/index.html` (nothing structural), the tips lists in `try.js` and `try-reactos.js`, `site/try/licences.html` (links only).
- **Tests:** `check-site.py` (headings, links), a tips walk in the harness (Next, Hide, Show again), screen-reader names spot-checked in the accessibility tree.
- **Decisions:** SITE-135. **Size:** S.

### WP-SITE-UI-8 Budget gate, accessibility pass, evidence

- **Finish line:** `scripts/check-page-weight.py` and its CI job; `axe-core` clean on both pages in every state the harness can reach; a keyboard-only walk (Start, every panel, the drawer, full screen and back) recorded; the full evidence set (both pages, five states, desktop and phone, light and dark, reduced motion); the owner's check list below run on real browsers where the owner can.
- **Owns:** `scripts/check-page-weight.py`, `scripts/test_check_page_weight.py`, `.github/workflows/ci.yml` (one job), `site/try-reactos/harness/a11y.ts`, `site/try-reactos/harness/package.json` (`axe-core`), `docs/testing.md` (a line).
- **Tests:** the script's own tests; `a11y.ts` in Chromium and Firefox.
- **Decisions:** SITE-138. **Size:** S.

### The owner's check list

1. Open each page cold at desktop width: only Start (and Display on DOS), Help and Settings above the screen.
2. Start, click the screen, type; open each panel; Esc closes it.
3. Copy in the PC and paste in a local editor; copy locally and paste in Notepad; copy from a menu and use the amber Copy from the PC.
4. Turn the microphone on and off; the pill shows and goes.
5. Shut down from Power; Turn on; Restart; Stop.
6. On a phone: the toolbar under the screen, panels as sheets, the keys row on DOS.
7. `?debug=1`: the builder panel is there and every field still works.

## Owner decisions

Each default is taken so no package waits; the last column is where to swap it.

| Question | Default taken | Where to swap |
|---|---|---|
| Builder and diagnostics: a `?debug=1` view on the same page, or a separate builder page | Same page, `?debug=1` (the form drives the emulator) | SITE-134; WP-SITE-UI-2 |
| Toolbar above the screen on desktop and under it on a phone, or under it everywhere | Above on desktop, under on a phone | `player.css`, one media query |
| "the PC" or "ReactOS" in the controls (Copy from the PC, Paste into the PC) | "the PC"; ReactOS is named in the heading's switch, the lede and *How it works* | The copy table; `host-link.js` labels |
| Heading of the ReactOS page | "Quill on ReactOS", as [first-demo-launch.md](first-demo-launch.md) has it (not "on Windows": ReactOS is not Windows); the DOS page keeps "Try Quill"; the switch reads *ReactOS* and *DOS* | `index.html` |
| Which page *Try it* opens, and when the home page links the ReactOS page | *Try it* stays the DOS page; the ReactOS page stays `noindex` and unlinked from the home page until the owner launches it (WP-LAUNCH) | `site/index.html`; the page's robots meta |
| A Sound group on the DOS page | None (js-dos's volume is not wired) | WP-SITE-UI-3; a later package |
| Choosing the DOS display before Start on the cover, or only in the Display panel | Only in the Display panel (the default is graphics, 256 colours) | WP-SITE-UI-3 |
| Tips once per browser, or every visit | Until hidden, remembered | `quill-try-tips`; SITE-135 |
| Stop in the Power panel at all | Kept, last, with "frees its memory" | WP-SITE-UI-2 |
| Screen scaling in Settings, or only `?scale=` | In Settings, remembered | WP-SITE-UI-2 |
| The helper's permission switches in Settings, or only in the debug view | Settings (they are the visitor's privacy controls) | WP-SITE-UI-6 |
| The keys row on a phone, shown by default | Shown on touch, Keys hides it | WP-SITE-UI-3 |

## Found while planning

- **`[data-audio-readout]` and `[data-sound-badge]` are not in the ReactOS page.** `kit.js` and `kit-link.js` cope, but `harness/check-kit-audio.ts` reads both throughout and cannot pass, and `check-kit-link.ts` calls `.hidden` and `.click()` on the badge, which throws on null. `kit.test.js` fakes both, so CI does not see it. The `.sound-badge` rules in `try-reactos.css` style nothing. WP-SITE-UI-6 puts both back; v86-host-link's `docs/from-quill/host-link-kit.md` planned them.
- **`kit-rules.js`'s `T.switchesNote` and `T.closed` are never used.** WP-SITE-UI-6 uses or removes them.
- **The pointer form fields `speed`, `lock` and `cursor`** in the builder form do nothing: the pointer reads those from the address once at load. WP-SITE-UI-2 labels them "(from the address)" or removes them from the form.
- **`docs/plans/pointer.md` mentions `?pointer=spike`**, which no code reads.
- **`button[data-shot]` on the ReactOS page** would clash with `site.js`'s lightbox (`a[data-shot]`) once the page loads `site.js`; WP-SITE-UI-2 renames it.
- **`kit-link.js` fetches `./vendor/v86-host-link/kit/hostlink-kit.iso` without `?v=`**, so a returning visitor can get a cached CD after an update. Not this plan's job; noted for the kit's owner.

## Risks

- **Harness churn.** Many scripts click controls that move into panels; `control()` in `lib.ts` keeps each change to one line, but every harness run in WP-SITE-UI-2 to 6 must be run, not assumed.
- **Hidden live regions.** A status inside a closed panel is not announced; the status line echo covers it, and WP-SITE-UI-8 checks it with the accessibility tree, not by eye.
- **Focus versus the emulator.** v86 and js-dos take keys from the document while the screen has focus; a panel opened by the mouse while the PC has the keyboard must take focus away, and closing it must not hand the PC a stray Esc. WP-SITE-UI-1's fixture cannot prove this; WP-SITE-UI-2 and 3 test it on the real pages.
- **Full screen** of the stage alone hides the toolbar. Full screen stays the screen only (as now); Esc leaves it. A toolbar inside full screen is a later idea, not in scope.
- **The vendored library's strings** change only with a v86-host-link release; the page mapping is a stopgap that a library update could silently break, so `check-clipboard.ts` asserts the visible words.

## What was not verified

- Nothing here was built into the real pages; the prototype is a static page with a still picture for the screen, no emulator, no harness and no real clipboard, microphone or full screen.
- The prototype was looked at in headless Chromium only (desktop 1280 by 900, phone 390 by 844, light and dark, reduced motion); not in Firefox, Safari, a real phone, with a screen reader or with a keyboard walk beyond a few presses.
- The page weights are byte counts of the files in the repository, uncompressed; not measured over the network or gzipped.
- Whether the Settings switches for the helper map one to one onto the kit's four switches (the kit names them Clipboard, Audio, System and log, Power): taken from `kit-link.js`'s labels, not run.
- The download sizes on the cover (about 16 MB and about 3 MB) are today's page and plan figures, not re-measured.
