<img src="crates/app/assets/iridane.png" width="96" align="right">

# Iridane

One app for the lights in your PC: fans, coolers, strips, motherboard, keyboard, mouse. Windows 10 and 11, 64 bit.

![Lights](docs/lights.png)

## Install

Download `iridane-setup.exe` from the [latest release](https://github.com/MEzombiOfficial1/iridane/releases/latest) and press Install. It installs for your user only and doesn't ask for admin rights. Windows may show a SmartScreen warning because the file isn't signed.

Close iCUE, Armoury Crate, MSI Center and similar apps first. Two programs writing to the same controller makes it flicker.

## What it does

- 97 effects, with your own colors, speed, size and direction. Save the ones you like.
- One look for everything, or a different one for each fan
- Paint single LEDs, or play a picture or GIF across the lights
- A layout page where you place your devices like they sit on your desk, so effects flow across all of them
- Lights that follow your screen, your music, or CPU, memory and GPU load
- Screen matching for the monitor you pick. Colors take as much room on your lights as they do on the screen, dark scenes stay dark, and movie bars are skipped.
- Your health, death and wins in Counter-Strike 2, Dota 2 and League of Legends, plus flashbangs, fire and the bomb timer in CS2
- Profiles that switch when a program starts, playlists that change on a timer
- Routines: a hotkey, a time, a program, idle or a locked PC can change the profile, the brightness or turn the lights off
- One switch for all lights, and one for each fan, strip or device. Everything goes dark when the PC shuts down or sleeps.
- Temperatures of your graphics card and drives, with a graph. The CPU shows up while MSI Afterburner, Core Temp or HWiNFO is running.
- Color tuning per device, for strips that look too green or too pink next to the rest
- Dark and light theme, FPS lock, tray, start with Windows
- Updates itself in the background. Press Restart To Update when it's ready.

![Layout](docs/layout.png)

![Automation](docs/automation.png)

## Setting up fans

Fans on a motherboard header can't tell the board how many LEDs they have, so you enter it once.

1. Open Devices and find the header your fans are plugged into.
2. Add one entry per fan, cooler or strip, in the order they are chained.
3. Set the LED count of each. The entry blinks red, green, blue while you change it, so raise the number until the whole fan blinks.
4. If the blinking starts with another color, change RGB until it goes red, green, blue. Parts on the same header can have different orders.

Fans on a splitter count as one, because they all get the same signal.

If a header flickers wildly on moving effects but looks calm on Static, try Flicker fix 1, 2 and 3 on it. Some fans read the signal a few bits late, and this sends it early to match.

![Devices](docs/fan-setup.png)

## Hardware

| | |
|---|---|
| MSI | Mystic Light motherboards with the 185 byte protocol, 86 models |
| ASUS | Aura USB motherboards and hubs |
| Gigabyte | RGB Fusion 2 USB motherboards |
| Corsair | Lighting Node Core and Pro, Commander Pro, LS100, LT100, 1000D, Spec Omega |
| NZXT | Hue 2, Smart Device V2, RGB & Fan Controller, Kraken X3 and Elite |
| Lian Li | Uni Hub SL V2 and AL V2 |
| Razer | 180 keyboards, mice, headsets and mats |
| Logitech | HID++ 2.0 keyboards, mice and headsets with RGB |
| Keyboards | QMK boards with VIA |
| Windows | Anything that supports Dynamic Lighting |
| Network | WLED |
| OpenRGB | Everything a running OpenRGB server knows, including RAM and graphics cards |

So far only an MSI B550-A PRO has been tested on real hardware. The other drivers follow the known protocols but need people to try them. If yours misbehaves, open an issue with the output of `cargo run --example probe -p iridane-engine`.

Iridane doesn't control fan speed.

If something still glows after a shutdown, it went back to its own built-in effect. Turning on ErP in the BIOS cuts its standby power.

If some LEDs keep an old color, check that no other RGB app or its background service is still running.

## Anti-cheat

The apps that get people in trouble usually install a kernel driver to reach the SMBus. Iridane doesn't have one. It runs as a normal user program, talks to USB devices through the Windows HID API, and never opens, reads or injects into a game. Game events come from the official Game State Integration in the Valve games and Riot's local Live Client API. Screen sync uses the Windows desktop duplication API.

That's also why Iridane can't read the CPU temperature alone. The programs it gets it from do use drivers, so close them before playing if you worry about it.

Nobody but the anti-cheat vendor can promise you won't be banned. OpenRGB itself does use a driver for RAM and graphics cards, so leave that switch off if you worry about it.

## Build it yourself

You need a few GB of free disk space. No Visual Studio, no admin rights for the build itself.

**1. Install Git, Rust and MinGW.** Open PowerShell and run:

```powershell
winget install Git.Git
winget install Rustlang.Rustup
winget install BrechtSanders.WinLibs.POSIX.MSVCRT
```

Close PowerShell and open it again so it finds the new programs.

**2. Pick the GNU toolchain.** It uses the MinGW linker, so Visual Studio isn't needed.

```powershell
rustup default stable-x86_64-pc-windows-gnu
```

Check that both of these print a version:

```powershell
cargo --version
windres --version
```

If `windres` isn't found, add the `mingw64\bin` folder from the WinLibs package to your PATH.

**3. Get the source.**

```powershell
git clone https://github.com/MEzombiOfficial1/iridane
cd iridane
```

**4. Run it.**

```powershell
cargo run --release -p iridane
```

The first build takes a few minutes. The finished program is `target\release\iridane.exe` and works on its own, you can copy it anywhere.

**5. Build the installer**, if you want one:

```powershell
powershell -ExecutionPolicy Bypass -File package.ps1
```

You'll find it at `release\iridane-setup.exe`.

**Tests**

```powershell
cargo test --workspace
```

No RGB hardware? This starts the app with a fake board, keyboard and mouse. The window opens off screen unless `IRIDANE_SHOWN` is set.

```powershell
$env:IRIDANE_DEMO = 1; $env:IRIDANE_SHOWN = 1
cargo run --release -p iridane --features trace
```

## Finding your way around

| Folder | |
|---|---|
| `crates/engine` | Devices, effects, screen, sound and games. No UI in here. |
| `crates/engine/src/drivers` | One file per brand |
| `crates/app` | The window, drawn with egui |
| `crates/setup` | The installer |

To add a device, implement `Driver` from `device.rs` and add it to `survey` in `drivers/mod.rs`. A driver only has to list its zones and write colors to them.

Settings are kept in `%APPDATA%\iridane`.

## License

[MIT](LICENSE). Work from others is listed in [THIRD-PARTY.md](THIRD-PARTY.md).
