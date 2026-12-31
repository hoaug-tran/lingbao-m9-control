# Changelog

All notable changes to this project are written here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.1.0] - 2027-01-01

First public release, for the LingBao LB-M9 PRO Max on Windows 10 and 11.

### Added

- Battery percentage while charging or in use, in the window and the system tray.
- Battery history for 24 hours and 7 days, estimated time left, low and full alerts, and a health test for each battery.
- Six DPI stages with light colors, polling rate up to 8000 Hz, lift-off distance, button delay, Motion Sync, angle snapping and sleep time.
- Mouse, keyboard, media, DPI, rapid fire and macro actions for six buttons.
- Macro recorder with a timeline editor and five playback modes.
- Profiles with import and export, also available from the tray menu.
- Checks for faulty double clicks, measured polling rate, dropped connections and USB problems.
- Backup, read back and automatic restore for every save to the mouse.
- A 3D mouse in black, white or red that you can turn by dragging.
- English, Vietnamese and Simplified Chinese.
- Update check at startup, which can be turned off. Updates are never installed on their own.
- Installers and portable zips for x64 and ARM64.

### Known issues

- The installer is not code signed, so SmartScreen may show a warning.
- The ARM64 build passes the tests on GitHub but has not been used with a mouse on an ARM64 PC.
- Saving to the mouse was tested over 2.4 GHz. Saving over the cable was not.

[Unreleased]: https://github.com/hoaug-tran/lingbao-m9-control/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/hoaug-tran/lingbao-m9-control/releases/tag/v0.1.0
