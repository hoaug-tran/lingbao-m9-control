# Architecture

The workspace has five crates. Each one depends only on those above it in this table, and only the app knows about the interface.

| Crate | Role |
|---|---|
| `lingbao-protocol` | Encodes and decodes HID reports, settings, key maps and macros. No input or output. |
| `lingbao-device` | Finds the mouse, reads it, writes to it and runs the background thread |
| `lingbao-core` | Battery history, estimates, alerts, profiles, settings, diagnostics and storage |
| `lingbao-i18n` | Language choice and translations |
| `lingbao-app` | GPUI interface, tray, notifications and Windows integration |

`lingbao-i18n` depends on no other crate and can be used by any of them.

```mermaid
flowchart LR
    UI[Interface thread] -- commands --> Device[Device thread]
    Device -- snapshots and results --> UI
    Device --> HID[(Mouse)]
    UI --> Files[(Data folder)]
```

## Reading

One thread owns the mouse, so a read and a write can never overlap. It reads the battery every 3 seconds and the full settings every 60 seconds or after a change. It sends a `Snapshot` to the interface. A failed read becomes a snapshot with an error, so the interface always shows the last known state and what went wrong.

`Transport` hides the HID connection. The real one uses `hidapi`. `FakeTransport` replays a captured mouse for tests and for `--preview`.

## Writing

`crates/lingbao-device/src/writer.rs` is the only place that changes the mouse:

1. Stop if the maker's app is running or the device is not supported.
2. Read the current settings and write them to a backup file.
3. Send the new settings.
4. Read them back, with short waits, because the mouse can answer with old data right after a write.
5. If they differ, restore the previous settings and report the result.

Bytes with an unknown meaning are copied from the last read and never changed.

## Files

Files are written to a temporary name and then renamed, so a crash cannot leave half a file. Damaged files are set aside, never overwritten. Sizes are limited before parsing.

## The 3D mouse

`crates/lingbao-app/src/ui/mouse` draws the mouse on the CPU. GPUI has no 3D scene, and a separate renderer would add a large dependency for one object.

| File | Role |
|---|---|
| `shape.rs` | Outline, roof and base curves from the published size of 124.69 x 62.71 x 39.1 mm |
| `mesh.rs` | Turns the curves into sheets of points |
| `art.rs` | Loads the SVG drawings that are wrapped around the mesh |
| `gaps.rs` | Thin lines between the parts |
| `render.rs` | Finds the visible triangle for each sample, then colors it, on eight threads |
| `motion.rs` | Turning, dragging and color changes |
| `hits.rs` | Button areas for the pointer |

A frame is drawn only when the pose, color, light or size changes. A mouse at rest costs nothing.

## Text

`tr("...")` takes English text and returns the current language. `trf!` also fills in values. A test reads the source files and compares every string with the catalogs.

## Windows integration

`crates/lingbao-app/src/platform` holds all Win32 code: the tray icon, notifications, startup entry, single instance check, polling rate measurement, USB details and the update check.
