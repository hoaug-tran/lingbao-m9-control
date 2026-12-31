# User guide

- [Getting started](#getting-started)
- [Buttons](#buttons)
- [Sensor](#sensor)
- [Macro](#macro)
- [Battery](#battery)
- [Checks](#checks)
- [Profiles](#profiles)
- [Settings](#settings)
- [Keyboard shortcuts](#keyboard-shortcuts)
- [Command line](#command-line)
- [Where your data is kept](#where-your-data-is-kept)
- [Update and uninstall](#update-and-uninstall)

## Getting started

1. Quit the maker's app, including its tray icon.
2. Connect the mouse by cable, or plug in the receiver and set the switch under the mouse to 2.4G.
3. Open LingBao Control. The battery percentage appears in the header once the mouse answers.

Changes stay in the app until you choose **Save to mouse**. **Undo** goes back to the settings on the mouse.

When you save, the app writes a backup, sends the settings, reads them back and compares them. If they do not match, it restores the old settings and tells you.

Closing the window keeps the app in the system tray so that it can go on recording the battery. To stop it, choose **Quit** in Settings or in the tray menu.

## Buttons

Select a button on the drawing or by its label, then choose what it does. The button under the mouse is **Bottom button**. Selecting it turns the drawing over.

| Tab | Actions |
|---|---|
| Mouse | Clicks, back, forward, DPI up, DPI down, next DPI stage, rapid fire |
| Keyboard | One key, with Ctrl, Shift, Alt or Win if you like |
| Shortcuts | Copy, paste, undo and other common shortcuts |
| Media | Volume, playback and browser keys |
| Macro | A macro from your library |

At least one button has to stay left click.

Drag the mouse to turn it around. Double-click it to lay it flat again.

## Sensor

![DPI stages and sensor settings](images/performance.png)

| Setting | What it does |
|---|---|
| DPI stages | Up to six speeds from 100 to 26000 DPI. The light on the mouse takes the color of the active stage. |
| Polling rate | How often the mouse reports to the PC, set separately for wireless and cable. 8000 Hz uses the most battery. |
| Lift-off distance | How high you can lift the mouse before the cursor stops |
| Button delay | Raise it if one press counts as two clicks |
| Motion Sync | Lines up sensor readings with the reports sent to the PC |
| Angle snapping | Straightens your movement. Best left off for shooters. |

## Macro

![A macro on the timeline](images/macros.png)

Choose **Record**, then type and click as usual. **Esc** stops recording. Do not record passwords, because macros are stored as plain text.

Each bar on the timeline is one key or button being held. Select a bar to set when it starts and how long it is held, or to delete it.

Assign the macro to a button and pick how it plays:

| Playback | Behavior |
|---|---|
| Once | One press plays the whole macro |
| Loop while held | Repeats while you hold the button and finishes the last run when you let go |
| Toggle | Press to start looping, press again to stop |
| Stop on release | Stops in the middle as soon as you let go |
| Set count | Plays the number of times you set |

Only macros assigned to a button are uploaded. The mouse has 3072 bytes for all of them, which is about 750 key presses and releases.

The app cannot read macros that the maker's app stored on the mouse. They keep working while you change other settings. Before you upload your own macros, assign those buttons again.

## Battery

![Battery level over 24 hours](images/battery.png)

The chart shows the last 24 hours or 7 days. Green marks charging, and gaps are times when the app was closed or the mouse was off. The time estimate appears after a few readings.

If you swap between two batteries, give each one a name and select the one in the mouse. History and health tests are kept for each battery.

For a health test, charge the battery fully, choose **Start test**, and use the mouse until it is empty. The result shows how much charge it gave and how long that took, so you can compare your batteries.

**Save battery** sets sleep after 5 minutes and 1000 Hz polling.

Just after you plug in the cable the mouse can report 0% for up to 15 minutes. The app shows the last level it trusts during that time.

## Checks

![Click counts and connection checks](images/diagnostics.png)

Click and scroll inside the window. Two clicks of the same button within 50 ms count as a fault, which usually means a worn switch. Move the mouse without stopping to measure the polling rate.

The page also lists the disconnections of the day and what it knows about the receiver, the USB port and Windows power saving. **Copy report** puts all of it on the clipboard for a bug report.

## Profiles

A profile holds DPI, buttons and macros. Open the list with **Profiles** in the header. Opening a profile saves it to the mouse, after asking if you have unsaved changes. The tray menu can switch profiles too.

Exported profiles are `.json` files that you can share.

## Settings

Choose the language, theme, mouse color, startup with Windows, battery alerts and the update check. The last row shows the version and the license.

The mouse does not tell the PC which color it is, so pick yours under the drawing.

## Keyboard shortcuts

| Keys | Action |
|---|---|
| Ctrl+1 to Ctrl+6 | Open a page. 6 is Settings. |
| Ctrl+, | Open Settings |
| Ctrl+S | Save to the mouse |
| Ctrl+Z | Undo unsaved changes |
| Ctrl+T | Switch between light and dark |
| Tab, Enter | Move between controls and use them |
| Esc | Cancel or close |

## Command line

| Option | Effect |
|---|---|
| `--tray` | Start in the tray without a window |
| `--page <1-6>` | Open a page |
| `--theme light` or `--theme dark` | Use a theme for this run |
| `--lang en`, `vi` or `zh` | Use a language for this run |
| `--preview [file]` | Start the demo, with an optional snapshot file |
| `--quit` | Ask the running copy to quit |

## Where your data is kept

`%APPDATA%\LingBaoControl`

| Name | Contents |
|---|---|
| `settings.json` | App settings and battery names |
| `profiles` | One file for each profile |
| `macros.json` | Macro library |
| `battery.csv` | Battery readings from the last 7 days |
| `backups` | Settings read from the mouse before each save |
| `app.log`, `crash.log` | Connection events and the last crash |

If one of these files is damaged, the app sets it aside under a new name and starts with a fresh one.

## Update and uninstall

The app asks GitHub for a newer version at startup and shows a **Download** button when there is one. Run the new installer over the old version. Your data is kept.

Uninstall it from **Settings > Apps** in Windows. This removes the program, its shortcuts and its startup entry, then asks whether to delete your profiles, macros and history as well. They are kept unless you say yes. The settings stored in the mouse do not change.

To remove the portable version, turn off **Start with Windows**, quit the app and delete its folder. Delete `%APPDATA%\LingBaoControl` too if you do not need your data.
