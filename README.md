# dusk

dusk is a Windows tray app for anyone who leaves their PC on overnight. When enabled, it asks recognized games to quit after 30 minutes without input by default. Your launcher can keep downloading while your screen is off.

**[Download the Windows x64 beta](https://github.com/ibuuvai/dusk/releases)** · [First run](docs/onboarding.png) · [Settings](docs/settings.png) · [Dark menus](docs/dropdown.png)

<p align="center">
  <img src="docs/keep-open.png" width="620" alt="Apps to keep open with example exclusions and the Add app button">
</p>

## Install or run from a folder

Open **Assets** on the [releases page](https://github.com/ibuuvai/dusk/releases) and choose one file.

| Version | How to start |
| --- | --- |
| **Installer** · `-setup.exe` | Run setup to add dusk to your Start menu. **Install the efficient idle power plan** and **Start in the tray when I sign in** are optional. |
| **Portable** · `-portable.zip` | Extract the whole ZIP to a writable folder and open `dusk.exe`. Keep the files together, including `portable.flag`. |

This beta is unsigned, so Windows may show an unknown publisher warning. You can check your download against `SHA256SUMS.txt` in the same release.

## Set it up for tonight

1. Set **Idle delay**. Keyboard, mouse and supported controller input restart the timer automatically.
2. Leave **Close when idle** on **Games only** or select **Apps and games** to include ordinary desktop windows.
3. Hosting a game for friends? Choose **Add app** under **Apps to keep open**. Pick the running game or browse to its `.exe`. Every copy with that file name stays open. You can edit the list later in **Exclusions**.
4. For overnight downloads, turn on **Prevent automatic sleep**. This asks Windows to stay awake while dusk is enabled, even before the timer ends.
5. Choose **Enable** or **Finish paused**. Closing the window leaves dusk in the tray. Click the crescent beside the clock to reopen it.

> [!IMPORTANT]
> **Save before you step away.** Windows can hide the one-minute warning, and some apps quit without asking to save. For a long cutscene or movie, right-click the crescent and choose **Pause dusk**.

## What closes and what stays open?

dusk sends a [normal Windows close request](https://learn.microsoft.com/en-us/windows/win32/winmsg/wm-close), like clicking **×**. The app can quit, show a prompt or ignore the request. dusk never forces a process to quit. Apps that close stay closed when you return.

Both modes skip your keep-open list, protected Windows components, known launchers and helpers, Discord and qBittorrent. Background services keep running. In **Apps and games**, add any other downloader or browser you rely on before you leave.

<details>
<summary>How does Games only recognize a game?</summary>

dusk checks local installation records and game folders for Steam, Epic Games, GOG, Ubisoft Connect, the EA app, Battle.net, Xbox and Riot. Rockstar detection covers some Grand Theft Auto and Red Dead Redemption installs.

Detection varies by title and install location. A game may stay open if dusk can't identify it, Windows blocks the request or a confirmation needs your attention. Tools installed inside a game folder can also match. Use **Add app** to protect them.

</details>

## Power while you're away

Leave **Idle power plan** on **Keep current power plan**, choose another Windows plan, or select **Settings → Install idle plan**. The portable version has the same options.

**Efficient idle** is a separate Windows plan. Installing it selects it for idle time and leaves your usual plan untouched. dusk switches plans when the timer ends and switches back when you use the keyboard, mouse or a supported controller. If you manually changed plans while away, dusk keeps your choice.

**NVIDIA, AMD and Intel graphics** use the same approach. Closing a game stops it rendering in the background. dusk leaves GPU clocks, power limits and driver settings alone. Savings depend on your hardware and what's still running.

<details>
<summary>What does Efficient idle change?</summary>

dusk copies Windows Balanced, or your current plan if Balanced is missing. It changes only the plugged-in settings on that copy. Battery settings come from the copied plan.

| Plugged-in setting | Efficient idle |
| --- | --- |
| Display timeout | 1 minute |
| Automatic sleep | Never |
| [Minimum processor state](https://learn.microsoft.com/en-us/windows-hardware/customize/power-settings/options-for-perf-state-engine-minperformance) | 1% |
| Maximum processor state | 100% |
| [Energy preference](https://learn.microsoft.com/en-us/windows-hardware/customize/power-settings/options-for-perf-state-engine-perfenergypreference) | 100, favoring efficiency on supported CPU classes |
| [Processor boost](https://learn.microsoft.com/en-us/windows-hardware/customize/power-settings/options-for-perf-state-engine-perfboostmode) | Disabled where supported |

The 1% setting lets Windows request a low performance state. It doesn't cap CPU usage. A busy download or update can still use the whole CPU.

</details>

## Privacy and removal

Everything runs locally. dusk checks time since input and controller activity to run the timer. It reads window and executable information to apply your choices. It keeps no activity logs, records no keystrokes, reads no GPU sensors and sends no telemetry.

Settings live in `dusk.ini`. During a plan switch, `restore.txt` saves the two power plan IDs so dusk can recover after an interruption.

<details>
<summary>Update or remove dusk</summary>

Close the window, then right-click the tray icon and choose **Exit dusk**.

- **Installed** — Run the new installer to update. To remove dusk, go to **Windows Settings → Apps → Installed apps**. Settings stay in `%LOCALAPPDATA%\dusk-idle` for reinstalls.
- **Portable** — Keep the `data` folder when updating. Delete the extracted folder to remove dusk and its settings.
- **Optional power plan** — The plan stays in Windows after you remove either version. To delete it, switch to your usual plan in **Control Panel → Power Options**, then choose **Change plan settings → Delete this plan** for **Efficient idle**.

</details>

<details>
<summary>Build and test from source</summary>

Use stable Rust and a Windows linker on x64 Windows. Run these commands from the repository root with Cargo's default target directory.

```powershell
cargo fmt --check
cargo test --locked --all-targets
cargo build --release --locked --bins
Copy-Item .\dusk.ico .\target\release\dusk.ico
.\target\release\dusk.exe
```

Keep `dusk.exe`, `dusk-ui.exe` and `dusk.ico` together. The panel runs in a separate process while open. Pass `--tray` to `dusk.exe` to start without opening the panel.

With Cargo and NSIS 3 (`makensis.exe`) on your PATH, run `.\package.ps1` to build the installer, portable ZIP and checksums in `dist`.

</details>

[Report a problem](https://github.com/ibuuvai/dusk/issues) with your Windows version, the app or game, its launcher and what you expected to happen.

Licensed under [MIT](LICENSE-MIT) or [Apache 2.0](LICENSE-APACHE), at your choice. Contributions use the same terms unless explicitly stated otherwise. [Third-party notices](THIRD-PARTY-NOTICES.txt).
