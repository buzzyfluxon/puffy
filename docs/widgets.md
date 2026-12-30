# Widgets

The third section of the app, next to Utility and Driver Booster: a floating
glass bar, home panel, Start and search, quick settings, clipboard list and
window switcher in place of the Windows ones.

## What they are

The widgets are a program of their own, `utility-widgets.exe`, which comes with
the app. It is built from the source in `vendor/smooth`:
[Smooth](https://github.com/fursonek/smooth) 0.6.0 with parts of 0.7.0, an open-source
desktop shell by [fursonek](https://github.com/fursonek), with our own changes
(`vendor/smooth/CHANGES.txt`, which also says what of 0.7.0 is not in it yet).

Smooth is licensed under the GPL-3.0, this app under the Apache License 2.0.
Both can be shipped together as separate programs. Linking Smooth's code into
the app would put the whole app under the GPL, so that must not be done: the app
starts the program and talks to it through its command line and settings file.
The installer and the portable zip carry Smooth's license as
`WIDGETS-LICENSE.txt`.

All options are listed once in `frontend/src/components/widgets/settings.ts`: where
they are, what they are called, what they need. The pages, the search of the app and
the defaults are made from that list, and `settings.test.ts` checks that none is
missing or there twice. A new option needs an entry there, in `types/widgets.ts`,
`widgetDefaults.ts` and `options.rs`.

The pictures in the Widgets pages are the real widgets too. The program paints
them into files, without opening a window, in the chosen theme and accent
(`crates/core-widgets/src/preview.rs`), and the page lays them out on your
wallpaper. The names, events and numbers in them are sample data.

## Windows versions

| Windows | Works | Notes |
|---|---|---|
| 11 (x64) | Yes | What Smooth is made for. Its authors have tested it mainly on build 26300 |
| 10 (x64) | Partly | It starts, but the glass is a still picture of the wallpaper instead of live blur. Not supported by its authors; the app says so |
| on ARM | Unknown | Never tried by its authors; the app says so |

## Laptops and desktop PCs

The app and the widgets ask Windows whether there is a battery. On a laptop or
tablet the bar and quick settings show the charge, the time left and power
saving. On a desktop PC all of that is left out, including the Power tile.

## What each control does

| Control | Effect |
|---|---|
| Try beside the taskbar | Runs the program with `--try`: no keys taken, nothing hidden |
| Turn on | After asking once, runs it in place of the taskbar. It takes the Windows key, Alt+Tab, Win+A, Win+B and Win+V |
| Turn off, Bring it back | `--quit`. If the taskbar is still hidden a few seconds later, `--restore` |
| Minimal control, Advanced control | How much is shown, kept in the app (`controlLevel.ts`). Minimal control has presets and the options most people change (`Minimal.tsx`, `presets.ts`), Advanced control a page for each area. Switching changes no option |
| Any option | Changes only the chosen value in `%LOCALAPPDATA%\Smooth\config.toml`, then `--reload`: running widgets show it at once. The file as it was before the first change is kept as `config.before-utility.toml` |
| Undo last change, Reset to default | The app remembers the last 30 changes made in it until it is closed (`widgetsStore.ts`). Defaults come from `widgetDefaults.ts`; what belongs to the user (town, calendars, name, lists of apps and screens, and whether copied things are remembered) is kept (`PERSONAL` in `settings.ts`) |
| Which windows (Window glass) | File Explorer, Settings, classic right-click menus, Notepad, Calculator, Terminal and every other app, each with its own switch; below Every other app, one for each app that is or was open. The apps that come with Windows and are on the PC (Paint, Snipping Tool, Photos, Store, Edge and others, `windows_apps.rs`) have a list of their own that works without Every other app: `look.glass_also`. Those that always run as administrator, such as the Registry Editor, are missing there. Puts a window with live blur behind each of their windows and makes that window a little see-through, as much as Tint says; so text stays easy to read. Never games (by their folder, their engine or what Windows knows), anything full screen or a program that runs as administrator. Windows 11 only; on for all of them until you choose. The newer right-click menu of the desktop is not among them: Windows gives it glass of its own, and changing it takes code inside Explorer |
| Springy opening (Window glass) | Moves a new window up to its place with the spring of the panels while it fades in. Lets go as soon as you or the program move the window. Closing is not animated: Windows removes the window first |
| Your own apps (Window glass) | The programs that had a window open while the app ran, noted every 20 seconds, also from the tray: file name and what the program calls itself, in `programs.json` in the app's folder. Closed ones can be taken off the list |
| Show new tray icons by themselves (Bar) | `bar.tray_auto`: every icon that comes to the tray is pinned, as long as the Tray icons island is on the bar. Those taken off are kept in `bar.tray_off` and stay off, also when a program gives its icon another number with every start |
| Make room for all widgets (Bar) | `bar.shrink`: the size at which all islands fit, not below 70 %, for the bar and everything that opens from it, on each screen for itself. Counted with usual widths (`bar_needs` in `core/src/layout.rs`, the same in `fit.ts`), so the bar doesn't change with every number. The app asks before it switches it on. Off: what is furthest from the pill is left out, as in the original |
| What shines through (Window glass) | The blurred wallpaper (`look.glass_behind`, default), painted once per screen, or live blur of what is behind the window. Either way a window has glass only while it rests: when it moves, is resized, minimised or maximised it is made solid and the glass is hidden at once, so nothing has to follow it, and comes back 0.3 seconds after the last movement. A window that others cover has none |
| Search | Besides apps, files and the web: every entry of the settings app and the control panel (`tasks.rs`). The names come from the lists of Windows (`ImmersiveControlPanel\\Settings`, All Tasks), so they are in the language of Windows. Read once a week and kept in `settings-list.txt`; nothing leaves the PC |
| Device batteries (Bar) | An island like the others (`batteries.rs`). Windows is asked about Bluetooth devices; those with a receiver of their own are asked in the language of their maker: CompX (the list in `battery_ids.rs`), Logitech HID++, Razer, SteelSeries, HyperX, Xbox and PlayStation. Only questions are sent, only to devices on the lists, every 90 seconds and only while the island or its panel is shown. The name is the one the device gives; a mouse of ATK, VXE or VGN gives two numbers instead, and `mouse_names.rs` says which model that is. A device that sleeps keeps its last value |
| Motion island (its own page) | `[notch]` in the settings file: a pill at the top of the screen for what goes on right now. What it shows leaves the bar and the pill, and the notification island as well. See `motion-island.md` |
| Combined widgets (Bar) | `bar.combine`, `bar.groups`: islands that share one glass. They stand side by side in `bar.order` (`Bar::gather`), keep their own surface, clicks and panel, and only their glass is hidden. The panel is glass below them that takes in their row as its foot (`layout::around`); neighbours give way as far as they have to |
| Notification island (Notifications) | `alerts.island`: a notification comes down from the top of the screen instead of into the pill, except over full-screen programs. It drops as a small round icon, opens, and leaves the same way (`notes.rs`). Others wait their turn: up to five, 3 seconds each until the last |
| Shadow (Look) | `look.shadow` and `look.shadow_strength`, 0 to 1.5 |
| Text on the glass (Window glass) | How much a window with glass lets through: `look.glass_text`. The window in use lets through a little less. The glass behind a dark window is not lightened (except with More glass) and is chosen by looking at the window itself, not at the theme of the widgets |
| Style of the window switcher (Desktop & lock screen) | `switcher.style`: `grid` (as in the original), `flip` or `cover`; `switcher.reflections` for the floor of the last one. The two 3D styles have a window of their own over the screen in use, only while they are open (`hall.rs`). Where each window belongs is plain arithmetic (`views/switch3d.rs`), how cards move and pass each other as well (`compose/src/space.rs`), and `compose/src/stage.rs` hands both to DirectComposition: live pictures of the windows, each with an animated 4 x 4 matrix, so the program itself sleeps while they move. The background is the blurred wallpaper kept for the glass, one eighth of the size of the screen. The stack shows 12 windows, the row 5 on each side; the others come in as one goes on. Pointing chooses nothing here, since every choice moves the windows under the pointer; a click does. If Windows doesn't hand out live pictures this way, the grid opens instead. `--render switcher-flip` and `switcher-cover` paint them with sample windows, also in the middle of a movement: `do=open at=120` |
| Time format (Weather & accounts, Minimal control, the clock card) | `general.clock`: `auto` is as in Windows, `h24` 16:29, `h12` 4:29 PM. For the bar, the island, Home, the cards and the lock screen; the previews get it as `clock=` |
| Widgets on the desktop, On the lock screen, too (Desktop & lock screen) | `desktop.on`, `desktop.lock` and the cards in `desktop.items`: clock, calendar, to-dos, notes and more on the wallpaper. See `desktop-cards.md` |
| Start opens (Panels & search) | Above the apps, out of the clock pill (as in the original), or at the left, middle or right |
| Screens (Bar) | `bar.all_screens` and `bar.screens_off`: which screens have no bar, by model and connector, so the choice stays when Windows numbers them anew. They keep the Windows taskbar, as the user has set it up. The last connected screen can't be switched off. Windows shows a taskbar on other screens only if that is on in its settings; the app says so |
| Task Manager (Bar) | An island like the others. What it shows is read only while it is open: processes with one question to Windows, graphics through the display driver, services and startup entries as Windows lists them. The network use of single programs is missing, because Windows tells it only to administrators. Ending a program asks first, and is not offered for processes Windows can't do without. Entries and services for everybody are changed by Windows' own tools (`reg.exe`, `net.exe`), for which Windows asks for an administrator. How a startup entry was marked before the first change is kept in `startup-before.txt` |
| Glass behind the whole bar (Bar) | A sheet of glass under the islands across the screen, in the strip that maximised windows leave free. While a window on that screen is maximised (default), while any is open there, always or never; its strength is `bar.shelf_strength`. Also in the menu of the bar. Not over full-screen programs; clicks go through it |
| Colour of the bar (Bar) | `bar.shelf_colour`: `app` (default), empty for the wallpaper, or `#rrggbb`; `bar.shelf_tint` is how much of it covers the blurred wallpaper. At full strength the bar has exactly that colour, without the bright line glass has around it. *Like the app* looks at a line of 2 pixels of that window beside the bar when another window gets there and about every 2 seconds after (14 ms on a thread of its own), and takes the colour most of it has. Widgets on the bar get the same colour, or stay as the theme has them where their text could not be read |
| Keep the apps in the middle (Bar) | The app icons stay in the middle of the screen while the rest grows outwards, panels included. What has no room on its side is shown at the end of the other side, the outermost first (`balanced` in `core/src/layout.rs` and `fit.ts`); the saved order stays as it is. Off: the row is centred as a whole, as in the original |
| Accent (Look) | *Wallpaper*: the colour one sees in the picture, weighted by how much of it there is, how strong and how bright it is (`accent` in `shapes/src/color.rs`, the same in `useWallpaper.ts` for the preview). *Windows*: the shade Windows uses itself, from its accent palette: lighter on dark, darker on light |
| The widgets' own window (Home) | Which tray icons are pinned, connecting Claude Code, names of devices and the place of each AI account need the widgets themselves; a button opens their own settings window |
| On from the start | The first start of a new installation (Windows 11 on x64, by the setup, no sign of earlier widgets) turns them on and shows a window with *Turn off* (`turn_on_first`, `WidgetsAreOn.tsx`). Never after an update, in the portable copy or once somebody has turned them off |
| Start with Windows | A Run entry named Smooth, set up when the widgets are turned on. Windows gets to such entries late (Shell-Core event 9707 showed 60 to 95 seconds on a busy PC), so when the app itself is started at sign-in it runs the same command as soon as there is a taskbar (`come_up`); the entry then finds them running. It runs `--signin`, which starts them only if they were on when the PC was turned off: turning them off leaves `turned-off.txt` in their folder. Switching it off only marks the entry disabled, as Task Manager does, and turning the widgets on again leaves it off. An entry somebody has deleted is not made again (`starts-with-windows.txt` says it was there once) |

## Voice chat, search button and private windows

### Voice chat

Switch on *Voice chat* under The bar. The island takes no room until a voice program
(Discord, Discord Canary and PTB, TeamSpeak, Microsoft Teams, Zoom, Skype, Slack)
records from a microphone, which Windows reports by itself (`platform/src/voice.rs`,
the capture sessions that `privacy.rs` already watches). Discord's own local RPC only
talks to apps that Discord has approved, so it is not used. Nothing is polled while
there is no call; levels are read at most eight times a second and only while the
island or its panel can be seen.

What this can and cannot know:

- **Muted or deafened inside Discord** is told only by Discord's own icon in the
  notification area, which the bar has anyway: a microphone struck through in red
  while muted, headphones while deafened (`Mark::Deaf`, told apart by their width), a full
  bright green disc while you speak, a pale one with a dark rim while the microphone is
  open and silent, white without a call (`voice::mark`, by its colours; a red dot in the
  corner only means messages). The island draws the same four signs. From the first such sign in a call on, the island goes by
  the icon and not by the level of the microphone. Discord keeps recording while you are
  muted, so the island stays. If Discord has no icon there, or for other programs, the
  level of the microphone decides who speaks, and *muted* means muted in Windows.
- *Mute microphone* does the same as the switch in the Sound settings, for every program.
- The time counts from when the call was first noticed, so from the start of the
  widgets if a call already ran.
- A program that records outside a call, such as Discord's microphone test, looks
  like a call.

### Search button

| On the button | What happens |
| --- | --- |
| Click | Opens or closes the panel. While the small browser window is open, brings it forward, or minimises it if it is in front |
| Middle click | The browser's small window: opens it, or brings it forward or minimises it |
| Right click | The browsers, a private window, *Close the search window*, *Search* (the panel), Settings |

The panel (`views/widgets.rs`, `find`) uses Start's search (`search.rs`) and Start's
list: typing finds apps, settings, commands, sums, files (if *Find files* is on), open
windows and the web, with the arrow keys, Enter, Ctrl + Enter as administrator and the
same right-click menus. Esc clears what is typed, then closes. With nothing typed it
shows *Open <browser>*, *Change browser* and up to four of the apps pinned in Start.
Web results open in the chosen browser's small window (a new tab if it is open);
everything else behaves as in Start. The question which browser to use appears only when
the web is first needed.

The browsers are the ones Windows lists (`Clients\StartMenuInternet`, `App Paths`).
The choice is `search.browser` in `config.toml` (empty: ask), the size of the window
`search.window` (`small`, `medium`, `large`, `full`). The window is an ordinary window
of the browser, with tabs and address bar, started with `--new-window` (Firefox:
`-new-window`) and then placed, because a browser that already runs ignores a size on its
command line. It comes up with a short rise and fade unless animations are off in
Windows. Only an `https` address made by the widgets is put on a command line.

#### The browser keeps your window size

A browser gives its next window the size and place of the one it saw last, which would be
the small one. Three things put that right (`core/placement.rs`, `shell/web.rs`):

1. Before the small window is started, the ordinary shape is noted: from an open window
   of that browser, else (Chromium browsers) from `browser.window_placement` in the
   profile's `Preferences`, which is only read. It is kept in `browser-windows.json` in
   the widgets' folder. Nothing is ever written into a browser's profile.
2. *Close the search window* in the button's menu lets the window sink and fade, gives it
   the noted shape while it cannot be seen, and then asks it to close, so the browser
   remembers that shape. A window that asks a question first (several tabs) comes back.
3. Closed with its own button, the window cannot be caught in time. Instead, a new window
   of that browser that comes with the small window's size and height is moved to the
   noted shape as it appears, so it may be seen small for a moment. With nothing noted it
   is maximised. This also mends what an earlier version left behind.

Limits: the third step needs the widgets to be running. A window of your own with exactly
that size, at that height above the bar, would be moved too. Firefox and its kind are not
read from their profile, so with none of their windows seen yet the first mend maximises.
The other way, an app window (`--app=`), keeps a placement of its own in Chromium, but has
no tabs or address bar and Firefox has no such mode, so it was not used.

### Private windows

| Browser | Command line | Menu says |
| --- | --- | --- |
| Edge | `--inprivate` | New InPrivate window |
| Chrome, Chromium, Brave, Vivaldi, Yandex, Thorium, Iridium, Cent, Comet | `--incognito` | New Incognito window |
| Opera, Opera GX | `--private` | New private window |
| Firefox, LibreWolf, Waterfox, Zen, Floorp, Mullvad, Pale Moon | `-private-window` | New private window |
| SeaMonkey | `-private` | New private window |

Arc has no documented switch on Windows, so it has no entry. Firefox's switch is in
its documentation; Pale Moon, the other Firefox forks and the smaller Chromium
browsers follow their parent and have not each been tried.

### Testing on a real desktop

1. Bar settings: switch on *Voice chat* and *Search button*. The button appears left of
   the pill; the voice island does not appear yet.
2. Join a Discord voice channel: the round island appears within a second. A pale green disc.
   Speak: it turns bright green. Mute in Discord: a crossed microphone. Deafen: crossed headphones.
   Leave the channel: it goes.
3. Click the island: check name, running time, meter, volume slider (Discord's volume in
   the Windows mixer follows), *Mute microphone* (Sound settings show the microphone
   muted; the island shows a crossed microphone), *Unmute*, *Open Discord* (also with
   Discord closed to the tray).
4. Try Teams: it records through a web view, and should show as Microsoft Teams.
5. Search button: the panel opens with the field focused. Type the name of an app and
   press Enter; try a sum, a setting, a file, and Ctrl + Enter. Esc twice closes it.
6. Type words and choose the web result with no browser chosen yet: the browsers are
   listed; pick one and the search opens in a small window above the button.
7. Maximise a normal browser window, close the whole browser, open the small window,
   close it with its own X, then start the browser: it must be maximised again (after a
   blink). Repeat with a window of your own size, and close the small one with *Close the
   search window*: the browser must open in your size with no blink.
8. Repeat with Firefox, with the bar at the top, on a second screen with another scale,
   with several tabs open in the small window, and with animation effects off.
9. Click while the small window is open: it minimises; again: it comes back. Middle click
   does the same, and opens it when there is none. Right-click: the menu.
10. Right-click a browser on the bar and in Start: the private entry opens a private window.

## Safety

- **The taskbar stays as you set it.** A hidden taskbar keeps its place on the
  screen, and the bar takes over that place: Explorer reserves the higher of the two. Where
  that would leave an empty strip (the bar at the top, hiding by itself or lower
  than the taskbar) the program switches "Automatically hide the taskbar" on in
  Windows while it runs, and never again once you switch it off (`taskbar.rs`).
- **The taskbar comes back.** The program notes the taskbar's state before it
  hides it, and a second small process (under 1 MB) restores it when the first one ends or
  crashes. That is why Windows lists the program twice. The app checks after every stop and has its own button for it.
- **Other programs stay as they are.** Nothing is loaded into them. Their windows
  get a standard Windows style from outside and a mark, by which the program, the
  second process (also during a trial) or the next start puts them back. A window that another program
  already made transparent, or that does not respond, is left alone.
- **Never as administrator.** The program file lies in the folder of the
  installed app, which any program of the user can change. Started by the
  elevated app it would inherit administrator rights, which would be a way
  around UAC. The app therefore creates it as a child of Explorer
  (`core-system/src/user_process.rs`), and closes it again if it turns out to be
  elevated anyway.
- **Shortcuts over programs that run as administrator.** While such a program is in
  front, Windows shows the keys to nobody with fewer rights, so that a password typed
  there can't be read. The widgets would miss Alt+Tab and the Windows key, and the
  switcher of Windows would open. While the app itself runs as administrator, it helps
  (`crates/core-widgets/src/keys`) with a small process of its own, the app's program
  started with `--widget-keys`; Task Manager shows it a second time. That process hears
  from Windows which window comes to the front, and only while one of such a program is
  there does it look at the keys. It hands
  over Tab with Alt held, the keys of the open switcher until Alt is let go, the Windows
  key and what is pressed with it, and the volume keys, each only if its option is on;
  over a game in full screen only Alt+Tab.
  Whether Shift and Ctrl are held goes along with these. Everything else, so everything
  that is typed, stays with the program (`filter.rs`), and nothing about keys is logged
  or stored. There is no hook at any other time and none
  on the lock screen or when Windows asks for permission. If the app is closed or runs
  without those rights, Windows' own switcher and Start open there, as before.
- **Why a process of its own.** The app reads raw input for the keyboard overlay, and
  Windows calls no keyboard hook at all, not even those of others, while a window is in
  front whose process does both. So the app has no hook and the helper no raw input. It
  takes about 2 MB of memory (measured, not shared with other programs). The
  helper is there only while the widgets want keys, and ends with them and with the app,
  also when the app is killed. It works only if the app has started it: same program, with
  administrator rights. If it crashes, it is started again, at most three times in ten
  minutes.
- **Never two switchers for one press.** The helper asks the widgets first, and they act
  only when it confirms that their answer came in time. On a busy PC it may not; then the
  key is for Windows alone, and so is every Tab until Alt is let go. The widgets do the
  same with keys that reach them too late.
- **What another program could do with that.** The two talk through window messages, and
  Windows doesn't say who sent one. A program of yours could pretend to be the app, but
  the widgets listen only while a program that runs as administrator is in front, and a
  forged key does what a real one does: open a panel, or act on a window as the switcher
  does. It could also ask the app to bring a visible window to the front, but only in the
  1.5 seconds after a shortcut that was handed over. It never gets a key that was typed.
- **Audit log.** Starting, stopping and changing are recorded.

## When the grid shows instead of Flip 3D or Cover flow

If Windows refuses something these styles need, they are tried a second time at once,
and only then does the grid stand in, for that one time. What went wrong is written to
`switcher.txt` in the widgets' folder (`%LOCALAPPDATA%\Smooth`): when, which style, how
many windows, which step and the error code of Windows, never which windows. The last 20
are kept.

## When the switcher of Windows opens instead

Other programs can keep the keys from the widgets, and Windows stops asking a program that
was slow, without telling it. So the widgets and the helper start watching the keys anew
whenever another window comes to the front, once more 1.5 seconds later, and then every 3
seconds while somebody uses the PC, as a program can also do that while you are in it. If the
switcher of Windows opens nevertheless while Alt + Tab is switched on for the widgets,
they do so at once, so that the next Alt + Tab is theirs, and write a line to
`switcher.txt`: the time, whether the program in front ran as administrator and whether the
app was there to help. That one switcher stays with Windows: it could only be closed by
pressing keys for you.

## Privacy

There is no account and no telemetry. What you copy is remembered in a folder on
the PC, which can be switched off under Keys & privacy. Weather, calendars and
GitHub activity use the network only once you set them up. Looking for
your town sends the name you type to Open-Meteo (`towns.rs`). The program does not
look for new versions of itself.

The app keeps a list of the programs you open, for choosing which of them get
glass: only file names and what the programs call themselves, never when or how
long. It stays on the PC.

## Steam

The Steam widget shows the installed games, then every other one the user has played, paler
and with a small arrow. Games that were bought and never started can't be told from those
somebody has only looked at in the shop, so they are not shown. All of it comes from files and registry values
of Steam on this PC (`platform/src/steam.rs`): `appmanifest_*.acf` for the games,
`appcache/librarycache` for the covers, `localconfig.vdf` of the signed-in user for when a
game was played last, and `ActiveProcess` for whether somebody is signed in. Nothing is
written there and nothing is asked on the network; the name and number of the account are
not shown or kept.

The list is read when the panel opens. While the widget is on the bar, one thread sleeps
until Windows says that somebody has signed in or out; without the widget there is none. A
click on a cover opens `steam://rungameid/…`, or for one that is not installed its page in
the library, `steam://nav/games/details/…`, and the buttons `steam://open/downloads`,
`bigpicture` and `main`, so Steam does the rest.

## Downloads

The Downloads widget, what it knows of each launcher and browser, and what it
costs: see [downloads.md](downloads.md).

## Updating and removing

New versions come with the app. Windows does not let a running program be
overwritten, so the setup and Utility Updater rename the old file; the app then
restarts the widgets from the new one, in the mode they were in.

Version 1.4.0 of the app downloaded the original Smooth and installed it. The
first start of a later version removes that copy, its shortcut and its entry in
Installed apps, and carries on with the built-in program. Settings, notes and
lists stay, because both use the same folder. A Smooth that you installed
yourself is left alone.

The app's uninstaller ([utility-uninstaller.md](utility-uninstaller.md)) ends the widgets, brings the taskbar back and removes the
program and its Run entry. Settings, notes and the clipboard list stay unless
you choose to delete them.

## Moving to a newer Smooth

1. Compare the new source with the one in `vendor/smooth` and read what changed.
2. Replace it, apply what `CHANGES.txt` lists again, and note the new commit and
   date in `README.txt` and `CHANGES.txt`.
3. Update `SMOOTH_VERSION` in `crates/core-widgets/src/lib.rs`, and compare the
   names and defaults in `options.rs` with `vendor/smooth/crates/core/src/config.rs`.
4. Let the live test run on CI (`crates/core-widgets/tests/widgets_live.rs`).

## Building

```
cd vendor/smooth
cargo build --release -p smooth-shell
```

A development build of the app uses that file directly.
