<p align="center">
  <img src="docs/logo.png" width="144" alt="LingBao Control icon">
</p>

<h1 align="center">LingBao Control</h1>

<p align="center">
  An unofficial, open source control app for the LingBao LB-M9 PRO Max mouse on Windows.
</p>

<p align="center">
  <a href="https://github.com/hoaug-tran/lingbao-m9-control/releases/latest"><img src="https://img.shields.io/github/v/release/hoaug-tran/lingbao-m9-control" alt="Latest release"></a>
  <a href="https://github.com/hoaug-tran/lingbao-m9-control/actions/workflows/ci.yml"><img src="https://github.com/hoaug-tran/lingbao-m9-control/actions/workflows/ci.yml/badge.svg" alt="CI status"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-Apache--2.0-blue" alt="Apache 2.0 license"></a>
</p>

![The Buttons page with a macro on the back button](docs/images/buttons.png)

LingBao Control changes the settings stored in the mouse, shows the battery level while it charges, and keeps a history of it. It talks to the mouse directly, so the maker's app does not have to be installed.

## Features

- Battery percentage in the window and the system tray, including while charging. History for 24 hours and 7 days, an estimate of the time left, alerts, and a health test for each of your batteries.
- Six DPI stages with their light colors, polling rate up to 8000 Hz, lift-off distance, button delay, Motion Sync, angle snapping and sleep time.
- All six buttons can run mouse, keyboard, media or DPI actions, rapid fire, or a macro.
- Macros recorded from the keyboard and mouse, then edited on a timeline.
- Profiles you can save, switch from the tray, export and import.
- Checks for faulty double clicks, the measured polling rate, dropped connections and USB problems.
- Every save makes a backup first and reads the settings back afterwards. If they differ, the old settings are restored.
- English, Vietnamese and Simplified Chinese, in a light or dark theme.

| Sensor | Battery |
|---|---|
| ![DPI stages and sensor settings](docs/images/performance.png) | ![Battery level over 24 hours](docs/images/battery.png) |
| **Macro** | **Settings** |
| ![A macro on the timeline](docs/images/macros.png) | ![Language, theme and alerts](docs/images/settings.png) |

## Requirements

| | |
|---|---|
| Mouse | LingBao LB-M9 PRO Max, by cable or the 2.4 GHz receiver. Bluetooth is not supported. |
| Windows | Windows 10 version 1903 or later, or Windows 11 |
| Processor | x64 or ARM64. There is no 32-bit build. |

Other LingBao mice are not supported. The app checks the USB IDs and the sensor before it changes anything.

## Install

Download a file from the [latest release](https://github.com/hoaug-tran/lingbao-m9-control/releases/latest):

| File | For |
|---|---|
| `LingBaoControl-<version>-x64-setup.exe` | Most PCs, with an Intel or AMD processor |
| `LingBaoControl-<version>-arm64-setup.exe` | Windows on ARM, such as Snapdragon laptops |
| `LingBaoControl-<version>-<arch>-portable.zip` | Running without installing |

The installer does not need administrator rights. It is not code signed yet, so SmartScreen may show a warning the first time. Choose **More info**, then **Run anyway**. You can check the download first:

```powershell
Get-FileHash .\LingBaoControl-0.1.0-x64-setup.exe
```

The hash must match the line in `SHA256SUMS.txt`. With the GitHub CLI you can also confirm that the file was built by this repository:

```powershell
gh attestation verify .\LingBaoControl-0.1.0-x64-setup.exe --repo hoaug-tran/lingbao-m9-control
```

Quit the maker's app, including its tray icon, before you save to the mouse. The two apps cannot write at the same time.

## Documentation

- [User guide](docs/user-guide.md)
- [Troubleshooting](docs/troubleshooting.md)
- [Architecture](docs/architecture.md)
- [HID protocol](docs/protocol.md)
- [Contributing](CONTRIBUTING.md)
- [Changelog](CHANGELOG.md)

## Build from source

You need [Rust](https://rustup.rs) and the Visual Studio Build Tools with the C++ workload. The right toolchain is installed on the first build.

```powershell
git clone https://github.com/hoaug-tran/lingbao-m9-control.git
cd lingbao-m9-control
cargo run --release
```

To look around without a mouse, start the demo:

```powershell
cargo run --release -- --preview
```

## Limits

- Macros cannot be read back from the mouse. The app keeps its own library and uploads the ones you assign.
- Firmware updates are left out on purpose, because a failed one can leave the mouse unusable.
- Settings were tested on a real mouse over 2.4 GHz. Saving over the cable and the ARM64 build have not been tested on real hardware yet. [Reports](https://github.com/hoaug-tran/lingbao-m9-control/issues) are welcome.

## Privacy

There is no account and no telemetry. The only network request asks GitHub for the latest version, and you can turn it off in Settings. Profiles, macros and battery history stay in `%APPDATA%\LingBaoControl`.

## License

Copyright 2026 Trần Kính Hoàng. Released under the [Apache License 2.0](LICENSE).

This project is not affiliated with or endorsed by LingBao. The LingBao name and logo belong to their owner, are used here only to identify the supported mouse, and are not covered by the license. See [NOTICE](NOTICE).
