# HID protocol

Notes on how the LingBao LB-M9 PRO Max stores its settings, written for interoperability. They come from USB traffic captured on one mouse and from tests on the same mouse.

> **Warning:** Send only the commands marked as used below. The mouse accepts others whose effect is unknown, and a wrong one could leave it unusable. Firmware commands are left out of this document on purpose.

Numbers starting with `0x` and command names such as `05` are hexadecimal. Offsets start at zero. `LE16` is an unsigned 16-bit integer with the low byte first.

- [Device](#device)
- [Report](#report)
- [Commands](#commands)
- [Descriptor](#descriptor)
- [Battery](#battery)
- [Settings](#settings)
- [Key map](#key-map)
- [Macros](#macros)
- [Writing safely](#writing-safely)
- [Examples](#examples)
- [Unknown parts](#unknown-parts)

## Device

| | Value |
|---|---|
| Vendor ID | `320F` |
| Product ID | `2299` by cable, `22A0` for the 2.4 GHz receiver |
| Usage page | `FF1C`, usage `92` |
| Report | ID `04`, 64 bytes in each direction |

The receiver is present even when the mouse is asleep or switched off. Only a valid reply proves that the mouse is reachable.

## Report

| Byte | Request | Reply |
|---|---|---|
| 0 | `04` | `04` |
| 1-2 | LE16 sum of bytes 3 to 63 | The same sum as the request |
| 3 | Command | The same command |
| 4 | Payload length | The same length |
| 5-6 | LE16 offset | The same offset |
| 7 | `00` | `00`, or `FF` and `FE` if the mouse cannot be reached |
| 8-63 | Payload, padded with zeros | Payload. Bytes past the length can be left over from an earlier reply. |

Send one request at a time and check every field of the reply. Longer data is split into chunks of 56 bytes by cable and 24 bytes over the receiver.

One reply is different. Over the receiver, the battery command returns zeros in the sum and length bytes: `04 00 00 1A 00 00 00 00`. The six payload bytes still start at byte 8.

## Commands

| Command | Purpose | Length | Offset | Used by the app |
|---|---|---|---|---|
| `01` | Begin a write | 0 | 0 | Yes |
| `02` | End a write | 0 | 0 | Yes |
| `03` | Read the descriptor | 34 | Chunk | Yes |
| `05` | Read the selector, then the settings | 1, then 74 | `0`, then `96 * selector` + chunk | Yes |
| `06` | Write the settings | 74 | Chunk | Yes |
| `07` | Read the factory key map | 36 | Chunk | Yes |
| `08` | Read the current key map | 36 | Chunk | Yes |
| `09` | Write the key map | 36 | Chunk | Yes |
| `15` | Write macros | Stream length | Chunk | Yes |
| `1A` | Read the battery | 6 | 0 | Yes |
| `AA` | Ask if the mouse is linked | 0 | 0 | Yes |

## Descriptor

| Byte | Example | Meaning |
|---|---|---|
| 0-1 | `AA 55` | Marker |
| 5 | `0C` | Number of key map slots, 12. The map is three times as long. |
| 6 | `18` | Macro memory in units of 128 bytes, 3072 in total |
| 9-10 | `95 33` | LE16 sensor ID `3395`, which identifies the M9 PRO Max |

The other bytes are unknown.

## Battery

| Byte | Meaning |
|---|---|
| 0 | Percentage, 0 to 100 |
| 1 | `00` in use, `01` charging, `02` full |
| 2-5 | Unknown |

A payload of only zeros is not a valid reading. After the cable is plugged in, the mouse can report 0% while charging for up to 15 minutes.

## Settings

A block of 74 bytes.

| Byte | Meaning |
|---|---|
| 0 | Selector. Only `00` is supported. |
| 1-9 | Lighting fields shared with other products. This mouse has no lighting to set apart from the DPI light, so keep them as they are. |
| 10 | Wireless polling rate |
| 11 | Wired polling rate |
| 12 | Active DPI stage, 0 to 5 |
| 13 | Lift-off distance, `00` for 1 mm and `01` for 2 mm |
| 14-67 | Six DPI stages of 9 bytes |
| 68-69 | LE16 sleep time in seconds: 0 for off, 180, 240, 300, 600, 900 or 1200 |
| 70 | Button delay in milliseconds: 1, 2, 4, 6, 8 or 10 |
| 71 | Motion Sync, `00` or `01` |
| 72 | Angle snapping, called linear calibration by the maker, `00` or `01` |
| 73 | Unknown |

Polling rate codes:

| Code | `02` | `03` | `04` | `05` | `06` |
|---|---|---|---|---|---|
| Hz | 500 | 1000 | 2000 | 4000 | 8000 |

Each DPI stage:

| Byte | Meaning |
|---|---|
| 0 | `01` on, `00` off |
| 1 | Unknown |
| 2-3 | LE16 horizontal DPI |
| 4-5 | LE16 vertical DPI |
| 6-8 | Light color as red, green, blue |

## Key map

Three bytes for each slot.

| Slot | Button | Factory value |
|---|---|---|
| 0 | Left | `10 01 00` |
| 1 | Right | `10 02 00` |
| 2 | Wheel | `10 04 00` |
| 3 | Back | `10 08 00` |
| 4 | Forward | `10 10 00` |
| 5 | Under the mouse | `13 03 00` |
| 6-11 | Not connected to a button | Keep as read |

| Bytes | Action |
|---|---|
| `10 mask 00` | Mouse button: `01` left, `02` right, `04` middle, `08` back, `10` forward |
| `13 n 00` | DPI: `01` up, `02` down, `03` next stage |
| `14 ms count` | Rapid fire. The delay and the count are 1 to 255. |
| `20 mod key` | Keyboard. Modifiers are `00` none, `01` Ctrl, `02` Shift, `04` Alt and `08` Win. The key is a HID keyboard usage. |
| `20 10 key` | Office shortcut presets: `12` open, `11` new, `1D` undo, `16` save, `06` copy, `1B` cut, `19` paste, `09` find, `04` select all |
| `30 lo hi` | Media key as a LE16 HID consumer usage, such as `30 E9 00` for volume up |
| `40 n 00` | `01` shut down, `02` sleep, `04` wake |
| `70 slot mode` | Macro: `00` once, `01` loop while held, `02` toggle, `03` stop on release |
| `71 slot count` | Macro repeated 1 to 255 times |

## Macros

Command `15` sends one stream with every macro in use. The slot number in the key map is the position in this stream.

| Byte | Meaning |
|---|---|
| 0-1 | `AA 55` |
| 2-3 | LE16 total length |
| 4-5 | LE16 number of macros, `N` |
| 6-15 | Unknown, sent as zeros |
| 16 onward | `N` LE16 offsets, counted from the start of the stream |

Each offset points to a record with a LE16 event count, two unknown bytes and four bytes for each event:

| Byte | Meaning |
|---|---|
| 0-1 | LE16 delay in milliseconds |
| 2 | Kind. `80` is added for a press. |
| 3 | Value |

| Kind | Value |
|---|---|
| `01` | Mouse button mask, as in the key map |
| `09` | Modifier mask: left Ctrl, Shift, Alt, Win are `01 02 04 08`, right ones are `10 20 40 80` |
| `0A` | HID keyboard usage |
| `04`, `05` | Movement along one axis, 1 to 255 |

The stream may not be longer than the macro memory in the descriptor. There is no known command to read macros back.

## Writing safely

1. Make sure that the maker's app is not running.
2. Read the descriptor, the settings and the key map, check the sensor ID, and save a copy.
3. Send `01`, the new data, then `02`.
4. Read everything back and compare. The mouse sometimes answers with the old data right after a write, so read again after 50, 150 and 400 ms before treating it as an error.
5. Restore the copy if it still differs.

These writes were tested on 2027-01-01 over 2.4 GHz, read back and then undone: every DPI field, polling rate, sleep time, button delay, lift-off distance, Motion Sync, angle snapping, keyboard, media, rapid fire and DPI actions, and a macro upload. Playing the macro and writing over the cable were not tested.

## Examples

Trailing zeros are left out. Every report is 64 bytes long.

Read the battery by cable. The reply means 54%, charging:

```text
> 04 20 00 1A 06 00 00 00
< 04 20 00 1A 06 00 00 00 36 01 00 00 00 90
```

Read the descriptor:

```text
> 04 25 00 03 22 00 00 00
< 04 25 00 03 22 00 00 00 AA 55 00 00 01 0C 18 00 01 95 33 32 90 65 64 00 01 06 01 06
```

More captured replies are in `crates/lingbao-protocol/tests/capture.rs`.

## Unknown parts

- The marked bytes in the descriptor, battery payload, settings and macro stream.
- A key map value that disables a button.
- What selectors other than `00` do.
- Whether vertical DPI can differ from horizontal DPI in practice. The app writes the same value to both.
