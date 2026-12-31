# dusk

A minimal, native Rust tray utility for people who leave their PC on. Designed for lower power consumption and cooler temperatures—when you step away, dusk closes open apps cleanly and switches to the **dusk** idle power plan, keeping only the apps you choose open.

No Electron. No WebView2. No telemetry. No logging. No bloat. Free and open source.

**[Download for Windows x64](https://github.com/ibuuvai/dusk/releases)** · [First run](docs/onboarding.png) · [Add apps](docs/add-app.png) · [Settings](docs/settings.png)

<p align="center">
  <img src="docs/keep-open.png" width="620" alt="Apps to keep open with real application icons">
</p>

## Built for always-on PCs

If you rarely shut your PC down, leaving a game on a pause screen or heavy desktop apps open overnight wastes power and keeps your GPU and CPU running hot. dusk keeps your machine cool and quiet automatically:

- **Walk away without worrying:** finish playing, head to bed, or let kids walk away from a couch PC. Once keyboard, mouse, and controller input stop, dusk closes everything left open except the apps you chose to keep—like Steam or Epic downloading games in the background while you sleep.
- **Keep AI tools ready at lower power:** add your AI app or coding agent to **Apps to keep open** and select the **dusk** idle power plan. While you're away, forgotten apps close, displays sleep after 1 minute, and the CPU drops boost clocks to stay cool and low-wattage while still keeping 100% max state available for background work. The moment you move your mouse, type, or pick up a controller, your normal power plan returns immediately.

## Why dusk

- **Does one thing well:** tracks keyboard, mouse, and controller activity (Xbox, PlayStation, Switch, and HID gamepads), warns you one minute before idle, sends a normal close request to open apps, and switches Windows power plans cleanly.
- **Fast and tiny:** pure Rust + Win32. The background tray process (`dusk.exe`) is ~410 KB with a crisp HiDPI dark tray menu.
- **Real apps, background detection, and all launchers:** detects both open windows and background/tray apps (like Steam, ChatGPT, and Discord) plus installed apps and titles across Steam, Riot, Epic Games, Battle.net, EA App, Ubisoft Connect, GOG, Xbox, and Rockstar—all with their real Windows icons inside **Add app**.
- **Smart Windows sleep check:** reads your active Windows power plan directly—showing **Already off** when automatic sleep is already disabled, or offering a one-click **Turn off sleep** button if Windows would otherwise put your PC to sleep.
- **Private by design:** runs 100% locally. No network requests, no telemetry, no analytics, no activity logs, no keystroke recording, no background monitoring.

## Install or run portable

Open **Assets** on the [releases page](https://github.com/ibuuvai/dusk/releases) and pick one:

| Version | How to start |
| --- | --- |
| **Installer** · `-setup.exe` | Adds dusk to your Start menu. Optional checkboxes for **Install the dusk idle power plan** and **Start in the tray when I sign in**. |
| **Portable** · `-portable.zip` | Extract the ZIP to a writable folder and run `dusk.exe`. Keep the files together, including `portable.flag`. |

Unsigned beta builds may trigger a Windows SmartScreen warning. Verify your download against `SHA256SUMS.txt` in the release assets.

## Quick setup

1. Pick your **Idle delay** (`5` to `60` minutes). Keyboard, mouse, and controller input reset the timer automatically.
2. Confirm or switch your **Normal power plan** (the Windows plan used while you're at your PC).
3. Choose your **Idle power plan**, or install the **dusk** power plan for lower idle wattage and cooler temperatures.
4. Check **Automatic sleep**: if Windows is already set to never sleep on AC, dusk shows **Already off**; otherwise click **Turn off sleep** so your PC stays awake for downloads or AI tasks.
5. Click **Add app** to pick any running, tray, or installed app—such as Steam, ChatGPT, or Discord—that you want kept open.
6. Click **Enable** or **Finish paused**. Closing the window leaves dusk in the system tray—click the crescent icon to reopen it, or right-click for the dark tray menu to pause, resume, or exit.

<p align="center">
  <img src="docs/add-app.png" width="620" alt="Add apps modal with running and background apps and real icons">
</p>

> [!IMPORTANT]
> **Save before you step away.** Windows can hide the one-minute warning, and some apps quit without asking to save. Right-click the tray icon and choose **Pause dusk** before a long cutscene or movie.

## What closes and what stays open

When the idle timer expires, dusk sends a standard [Windows close request (`WM_CLOSE`)](https://learn.microsoft.com/en-us/windows/win32/winmsg/wm-close)—the same as clicking **×**. Apps can save, prompt, or ignore it. dusk never kills or force-terminates processes.

Every open app—games, desktop apps, and launchers alike—receives the close request unless it is:
- On your **Apps to keep open** list (matched by `.exe` name)
- A protected Windows system component
- A background helper, overlay, or anti-cheat subprocess

<details>
<summary>Supported launchers in Add app discovery</summary>

dusk reads local install metadata (no accounts or network calls) to surface your installed titles with their real icons and names:

- **Steam** (all library drives via `libraryfolders.vdf` and `appmanifest_*.acf`)
- **Riot Games** (VALORANT, League of Legends, and more via Riot metadata)
- **Epic Games** (installed manifests)
- **Battle.net**, **EA App**, **Ubisoft Connect**, **GOG Galaxy**, **Xbox / Game Pass**, **Rockstar Games**
- **Standard Windows installed apps**, **open windows**, and **background/tray apps**

</details>

## Power and temperature while you're away

Switch your **Normal power plan** anytime right inside dusk, and pick **dusk** (or any Windows power plan, or **Keep current power plan**) for **Idle power plan**.

The **dusk** power plan is a separate Windows power plan—your usual plan stays untouched. dusk switches to it when idle and switches back as soon as you return. If you manually change plans while away, dusk respects your choice. dusk never touches GPU clocks, voltage limits, or driver settings—closing idle 3D apps lets your GPU drop to its natural idle state on NVIDIA, AMD, and Intel alike.

<details>
<summary>What the dusk power plan configures</summary>

dusk duplicates Windows Balanced (or your active plan if Balanced is missing) and updates plugged-in (AC) settings on that copy only:

| Plugged-in setting | dusk plan |
| --- | --- |
| Display timeout | 1 minute |
| Automatic sleep | Never |
| [Minimum processor state](https://learn.microsoft.com/en-us/windows-hardware/customize/power-settings/options-for-perf-state-engine-minperformance) | 1% |
| Maximum processor state | 100% |
| [Energy preference](https://learn.microsoft.com/en-us/windows-hardware/customize/power-settings/options-for-perf-state-engine-perfenergypreference) | 100 (efficiency bias on supported CPUs) |
| [Processor boost](https://learn.microsoft.com/en-us/windows-hardware/customize/power-settings/options-for-perf-state-engine-perfboostmode) | Disabled where supported |

A 1% minimum processor state with boost disabled keeps idle wattage and CPU temperatures down without capping maximum state—background downloads and excluded AI tools keep running smoothly without thermal spikes, and full turbo boost returns the moment you come back.

</details>

## Data, privacy, and removal

Settings live in a plain-text `dusk.ini` file (`%LOCALAPPDATA%\dusk-idle` for installed builds, or `data\` beside `dusk.exe` for portable builds). During a power plan switch, `restore.txt` stores the original and idle plan GUIDs so dusk recovers cleanly after any interruption.

<details>
<summary>Update or remove dusk</summary>

Right-click the tray icon and choose **Exit dusk** first.

- **Installed:** run the new installer to update, or uninstall via **Windows Settings → Apps → Installed apps**.
- **Portable:** keep your `data` folder when updating, or delete the extracted folder to remove everything.
- **Optional power plan:** switch to your usual plan in **Control Panel → Power Options**, then delete **dusk** if you no longer want it.

</details>

<details>
<summary>Build and test from source</summary>

Requires stable Rust on Windows x64:

```powershell
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked --all-targets
cargo build --release --locked --bins
Copy-Item .\dusk.ico .\target\release\dusk.ico
.\target\release\dusk.exe
```

Keep `dusk.exe`, `dusk-ui.exe`, and `dusk.ico` in the same folder. Pass `--tray` to `dusk.exe` to start minimized to the tray.

With Cargo and NSIS 3 (`makensis.exe`) on your `PATH`, run `.\package.ps1` to generate the installer, portable ZIP, and `SHA256SUMS.txt` in `dist\`.

</details>

## License

Dual-licensed under [MIT](LICENSE-MIT) or [Apache 2.0](LICENSE-APACHE), at your choice. See [THIRD-PARTY-NOTICES.txt](THIRD-PARTY-NOTICES.txt).
