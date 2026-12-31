# dusk

Leave a game running at the main menu? After 30 minutes away, dusk asks it to quit. Your launcher can keep downloading, and you can choose which games stay open.

![The dusk Exclusions tab with four example games and the Add game button](docs/keep-open.png)

## Download for Windows x64

| 1.0.0 beta 1 | Getting started |
| --- | --- |
| **[Installer (.exe)](https://github.com/ibuuvai/dusk/releases/download/v1.0.0-beta.1/dusk-1.0.0-beta.1-windows-x64-setup.exe)** | Run setup to add dusk to your Start menu. You can also choose to start it when you sign in. |
| **[Portable (.zip)](https://github.com/ibuuvai/dusk/releases/download/v1.0.0-beta.1/dusk-1.0.0-beta.1-windows-x64-portable.zip)** | Extract the whole ZIP to a folder you can write to, then open `dusk.exe`. Keep the files together, including `portable.flag`. |

This beta is unsigned. Windows may show an unknown publisher warning. [Release notes](https://github.com/ibuuvai/dusk/releases/tag/v1.0.0-beta.1) · [SHA-256 checksums](https://github.com/ibuuvai/dusk/releases/download/v1.0.0-beta.1/SHA256SUMS.txt)

## First run

1. Set **Idle delay**. The default is 30 minutes without keyboard, mouse or supported controller input.
2. Leave **Idle power plan** on **Keep current power plan**, or choose a Windows plan for when you’re away. dusk switches back when you return. No custom plan is required.
3. For overnight downloads, turn on **Prevent automatic sleep**. While dusk is enabled, it asks Windows to keep the PC awake. The screen can still turn off.
4. Hosting a game for friends? Use **Add game** to keep it running. You can leave the list empty.
5. Choose **Enable dusk** to start, or **Finish paused** to save your choices for later.

[See first-run setup](docs/onboarding.png) · [See Settings](docs/settings.png)

Close the window whenever you like. Click the sunset icon beside the clock to reopen dusk. You can change the delay and power options under **Settings**.

## Keep a game open

Go to **Exclusions → Add game**. Select the running game or browse to its `.exe` file. Pick the game itself, even if you normally start it through a launcher.

The exclusion applies to every game with that file name. Click the bin beside a game to remove its exclusion. This leaves the game files alone.

## What happens when you step away?

- **One minute before the delay ends**, dusk requests a Windows notification. Windows may hide it. Use the keyboard, mouse or controller to restart the timer.
- **At the end of the delay**, dusk sends each recognized, unexcluded game a normal Windows close request, like clicking **×**. The game decides whether to quit, ask for confirmation or ignore it. dusk never forces it to quit.
- **When you return**, the timer starts over. Games that closed stay closed.

**Save before you step away.** Some games quit without prompting. For a long cutscene or queue, right-click the sunset icon and choose **Pause dusk**. To resume, open dusk and switch **Paused** back on.

## Which games does it recognize?

dusk checks local install records for Steam, Epic Games, GOG, Ubisoft Connect, the EA app, Battle.net, Xbox and Riot. Rockstar support covers some Grand Theft Auto and Red Dead Redemption installs.

Detection varies by game. A game might stay open if dusk can’t identify it, Windows blocks the request or a save prompt needs your attention. A tool installed inside a game folder can look like a game too. Add its `.exe` to **Exclusions** to keep it open.

## Privacy and removal

Everything runs locally. While enabled, dusk checks the time since your last input and whether a supported controller is in use. It doesn’t record keystrokes, keep an activity history or send telemetry.

Your choices are saved in `dusk.ini`. If you switch power plans with dusk, it temporarily saves the plan IDs in `restore.txt` so it can recover after an interruption.

Before updating or removing dusk, close the window and choose **Exit dusk** from the sunset icon’s right-click menu.

- **Installed** · Remove dusk under **Windows Settings → Apps → Installed apps**. Your settings stay in `%LOCALAPPDATA%\dusk-idle` for reinstalls.
- **Portable** · Keep the `data` folder beside `dusk.exe` when updating. Delete the extracted folder to remove the portable copy and its settings.

## Build from source

<details>
<summary>Windows build, tests and packaging</summary>

Use stable Rust on x64 Windows with a Windows linker. The Win32 interface runs in its own process while the window is open.

```powershell
cargo fmt --check
cargo test --locked --all-targets
cargo build --release --locked --bins
Copy-Item .\dusk.ico .\target\release\dusk.ico
.\target\release\dusk.exe
```

Keep `dusk.exe`, `dusk-ui.exe` and `dusk.ico` together. Use `dusk.exe --tray` to start in the tray.

To build the installer and portable ZIP in `dist`, put Cargo and NSIS 3 (`makensis`) on your PATH, then run this from the repository root.

```powershell
powershell -ExecutionPolicy Bypass -File .\package.ps1
```

</details>

## Feedback and license

[Report a problem](https://github.com/ibuuvai/dusk/issues) with your Windows version, game, launcher and what happened. For timer issues, include the delay and controller or other input device you used.

Choose either [MIT](LICENSE-MIT) or [Apache 2.0](LICENSE-APACHE). Contributions are offered under the same terms unless explicitly stated otherwise. See [third-party notices](THIRD-PARTY-NOTICES.txt).
