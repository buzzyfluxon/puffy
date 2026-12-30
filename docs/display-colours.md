# Display colours

Grades every monitor on its own. The page is in the Utility section under
Monitor; the code is `crates/core-color` (backend) and
`frontend/src/components/displaycolor` (page).

## How it works

| Setting | How it reaches the screen |
| --- | --- |
| Brightness, contrast, gamma (all, red, green, blue), temperature, tint, shadows, midtones, highlights, black level | The gamma ramp of the monitor (`SetDeviceGammaRamp` on a device context made for that monitor) |
| Digital vibrance, hue | The graphics driver: `nvapi64.dll` (NVIDIA) or `atiadlxx.dll` (AMD), loaded from System32 only when needed |

A grade is turned into a table of 3 x 256 values (`grade.rs`) and laid on top of
the ramp the monitor had before, so a calibration stays. A neutral grade gives the
original back exactly. No setting can push a level more than 30 % from where it
was, so the picture can't become black or unreadable, and the order of the levels
never turns round.

A monitor is known by its model and the port it is on, the same key the widgets
use (`core_system::displays`). No administrator rights are needed.

## Keeping and putting back

Two files in the app's data folder:

- `display-colours.json`: your grades (with their on/off switch) and presets.
- `display-colours-original.json`: the exact ramp and driver values each monitor
  had before the first change. It is written before anything is changed. **Reset**
  or switching a monitor off writes them back. If the file is damaged, nothing is
  changed at all.

Every change that stays (applied, kept, gone back, switched, reset) is in the audit
log. The steps of a slider being moved are not.

A strong change (a level moved by more than about a fifth, vibrance by more than
30, hue by more than 45 degrees) is only kept after **Keep colours**. Otherwise it
goes back after 12 seconds. The backend counts, so this also works if the window
is closed.

## The watcher

While a grade is on, the app looks every 5 seconds at each graded monitor and
compares the ramp (and vibrance and hue, if set) with what it wrote. Games,
drivers, sleep and display changes drop them; the next look puts them back. With
no grade on, the thread sleeps and wakes for nothing.

Measured on a PC with two monitors and an NVIDIA card: about 2 ms per look, about
11 ms when vibrance or hue are set (0.04 % and 0.2 % of one processor core). The
driver library adds about 3 MB of memory once it is loaded, which happens when the
page is opened or a grade uses vibrance or hue.

## Limits

- **The app has to run** (the tray is enough). If it is not running, nothing puts
  the colours back after a restart, sleep or a game. Turn on *Start with Windows*.
  Vibrance and hue set in the driver stay until something changes them, so use
  **Reset** before removing the app.
- **HDR and automatic colour management**: Windows ignores or breaks gamma ramps
  then. The page says so for the monitor concerned and leaves its ramp alone.
- **Windows limits how far a ramp may go** (`GdiIcmGammaRange`). The app stays well
  inside the default and never changes that registry value. If Windows still
  refuses, the page says so.
- **Remote sessions and some drivers** allow no ramps at all.
- **Intel graphics** (and others) have no vibrance or hue for apps. Those two
  sliders are off, with the reason.
- **Other colour tools** (the NVIDIA app, calibration loaders, f.lux and the like)
  write the same settings. While a grade is on, this app wins within 5 seconds.
  Windows' Night light works separately and adds to the grade.
- **The preview** uses the same maths for the ramp; vibrance and hue are only close,
  as the drivers don't say how they do it. A screen that is already graded shows
  both sides of the preview with its grade.
- **AMD** support follows the SDK but has not been tried on an AMD card.

## Tests

The engine is tested against a fake screen and driver; no test changes the real
picture. `cargo test -p core-color -- --ignored reads_this_pc --nocapture` reads
the ramps and driver values of the PC it runs on and measures the cost.
