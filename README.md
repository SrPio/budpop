<p align="center">
  <img src="docs/images/hero.webp" alt="BudPop: your earbuds' battery, the way your phone shows it, now on Windows" width="100%" />
</p>

<p align="center">
  <a href="https://github.com/SrPio/budpop/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/SrPio/budpop?style=flat-square&color=6366f1" /></a>
  <img alt="Windows 10 and 11" src="https://img.shields.io/badge/Windows-10%20%7C%2011-3b82f6?style=flat-square" />
  <a href="LICENSE"><img alt="MIT license" src="https://img.shields.io/github/license/SrPio/budpop?style=flat-square&color=7c3aed" /></a>
  <img alt="Built with Rust and Tauri" src="https://img.shields.io/badge/built%20with-Rust%20%2B%20Tauri-f97316?style=flat-square" />
</p>

<p align="center">
  <b><a href="https://github.com/SrPio/budpop/releases/latest">Download for Windows</a></b>
</p>

A small Windows app that pops up a notification with the battery of your wireless earbuds when they connect, the way phones do.

<table>
  <tr>
    <td width="38%" align="center"><img src="docs/images/popup-animation.webp" alt="The large popup sliding in while the case opens" /></td>
    <td>

- **Compact popup**: sits in the bottom right corner like a regular Windows notification, with a still render of the earbuds and the battery of each bud and the case.
- **Large popup**: same corner, with an animated 3D model (the case opens, the buds lift out, the model turns slowly) and battery rings.
- **Tray menu**: right-click the tray icon to see the battery of every connected headset; click one to show its popup again.
- **Taskbar indicators**: the battery of each device next to the tray icons, always in sight. Earbuds show a single level, the one of the bud with less battery; click an indicator to show its popup. Can be turned off in the dashboard.
- **Dashboard** (left-click the tray icon): live battery of connected earbuds, popup settings, low battery alert, launch at sign-in.
- **Game controllers**: the same popup, tray entry and low battery alert for [supported controllers](#supported-controllers).
- **English and Spanish**: follows the Windows display language; English is used for any other language.
- Runs in the system tray, never steals keyboard focus, and closes itself after a few seconds.
- Stays out of the way of full-screen games and apps: no popup shows while one is in the foreground.

</td>
  </tr>
</table>

## Screenshots

**Two popup styles**, both in the corner above the taskbar:

![Compact and large popups above the taskbar](docs/images/popups.webp)

**Dashboard** with live battery and settings:

![BudPop dashboard with two connected headsets](docs/images/dashboard.webp)

**Detailed 3D models** for each kind of headset:

![3D models for AirPods Pro, AirPods 4, AirPods, stemless buds and headphones](docs/images/models.webp)

## Download

**[Download the latest release](https://github.com/SrPio/budpop/releases/latest)** and run `BudPop_<version>_x64-setup.exe` (an `.msi` is also available for managed installs).

The installers are not code signed yet, so Windows SmartScreen may show "Windows protected your PC": click **More info › Run anyway**.

## Supported earbuds

| Family | How battery is read | Detail |
|---|---|---|
| AirPods, AirPods Pro, AirPods Max, Beats | Apple proximity broadcast (BLE) | Left, right, case, charging, in-ear, lid |
| Earbuds with Google Fast Pair (many Redmi/Xiaomi, Pixel Buds, Sony, JBL...) | Fast Pair battery broadcast (BLE) | Left, right, case, charging |
| Redmi / Xiaomi models with their own broadcast | Xiaomi broadcast (BLE) | Added per model from captures, see below |
| Any other Bluetooth headset | Battery level reported by Windows | One combined level |

## Supported controllers

| Controller | Connection | Detail |
|---|---|---|
| GameSir Nova Lite 2 | 2.4 GHz receiver (`3537:1098`) or USB cable (`3537:100f`) | One level, charging |
| Xbox One, Series X\|S, Elite Series 2, Adaptive | Bluetooth | Level known to Windows, if any |
| Xbox and other XInput controllers | Xbox Wireless Adapter or Xbox 360 receiver | Empty, low, medium or full |
| DualSense, DualSense Edge, DualShock 4 | USB cable, or Sony's adaptor for DualShock 4 | Level in steps of 10%, charging |
| DualSense, DualSense Edge, DualShock 4 | Bluetooth | The same, after turning on a setting (see below) |

Xbox and PlayStation support follows public documentation and the Linux and SDL drivers, but has not been tried on real controllers yet. Reports are welcome.

**PlayStation over Bluetooth**: these controllers leave the battery out of their reports until a program switches them to their full mode. In that mode, games that use DirectInput may stop detecting the buttons until the controller is turned off and on, so BudPop only does it if you turn on **PlayStation battery over Bluetooth** in the dashboard. If a game or Steam has already switched the controller, the battery shows up without the setting.

**Xbox with a cable**: Windows reports wired controllers as having no battery, so they are not listed.

**GameSir**: the receiver looks like a wired Xbox 360 controller to Windows, which therefore always sees a full battery. BudPop asks the controller for the real level over its vendor HID channel instead. While charging the controller hides its level, so the last known one is shown.

### Adding a headset that is not detected

Open the dashboard, go to **Teach BudPop a new headset** and press **Start recording**. Follow the steps (close the case, open it, take the buds out...). BudPop records what nearby devices broadcast into a `.jsonl` file under `%APPDATA%\app.budpop.desktop\captures`, with Bluetooth addresses anonymised. Note the battery levels your phone shows during the recording; together with the file they are enough to add the format to `crates/budpop-bt/src/protocols/xiaomi.rs` and a test in `crates/budpop-bt/tests/fixtures`.

You can also start a 60 second recording from the command line:

```powershell
budpop.exe --capture
```

## Requirements

- Windows 10 (1809) or newer, Bluetooth 4.0+ adapter with BLE.
- Earbuds paired in **Settings › Bluetooth & devices**.

## Building from source

Tools: [Rust](https://rustup.rs) (MSVC toolchain), Visual Studio Build Tools with the C++ workload, Node.js 20+ and [pnpm](https://pnpm.io).

```powershell
cd crates/budpop
pnpm install
pnpm tauri dev      # run in development mode
pnpm tauri build    # MSI and NSIS installers in target/release/bundle
```

Tests for the protocol parsers and the headset tracker:

```powershell
cargo test --workspace
```

Useful flags while developing (a second launch forwards them to the running instance):

| Flag | Effect |
|---|---|
| `--preview`, `--preview=compact`, `--preview=large` | Show a sample popup |
| `--capture` | Record advertisements for 60 seconds |
| `--minimized` | Start in the tray (used by launch at sign-in) |

> If Windows **Smart App Control** is on, it blocks the unsigned executables that `cargo` builds. Development needs it turned off, and release builds should be code-signed.

## Project layout

```
crates/
  budpop-bt/            Bluetooth core (Rust, no UI)
    src/protocols/      Apple, Fast Pair and Xiaomi advertisements; GameSir, PlayStation and Xbox controllers
    src/tracker.rs      Matches connected headsets with nearby advertisements
    src/gamepad.rs      Connection and battery changes of game controllers
    src/catalog.rs      Brand, model and shape from the Windows device info
    src/capture.rs      Anonymised advertisement recorder
    src/win/            Windows Runtime watchers (BLE, paired devices, battery, controllers)
  budpop/               Desktop app (Tauri 2 + Vue 3 + three.js)
    src-tauri/          Engine thread, popup window placement, taskbar indicators, tray, settings
    src/popup/          Popup window
    src/dashboard/      Dashboard window
    src/shared/         3D scene, battery components, types
```

The 3D models are detailed GLB files in `crates/budpop/public/models/`, per model line (AirPods Pro, AirPods 4, DualSense) or per family: earbuds with a stem, stemless earbuds, over-ear headphones and game controllers. They are third party models under CC BY 4.0, credited in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md). If a file is missing, a generic shape built in code (`src/shared/scene.ts`) is used. See [docs/3d-models.md](docs/3d-models.md) to add or replace models.

## Disclaimer

BudPop is an independent project. It is not affiliated with, endorsed or sponsored by Apple, Xiaomi, Google, GameSir, Microsoft, Sony or any other device maker. AirPods, Beats, Redmi, Xiaomi, Fast Pair, GameSir, Xbox, PlayStation, DualSense and DualShock are trademarks of their respective owners and are used only to describe compatibility.

## License

[MIT](LICENSE). Third party components are listed in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
