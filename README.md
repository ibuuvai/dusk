# dusk

**Walk away from your PC without putting your downloads on hold.**

dusk is a small Windows tray app written in Rust. It notices when you stop using your keyboard, mouse or controller. Choose the apps to keep open. When the timer expires, dusk asks the other windows to close and can switch power plans until you return.

[Download the Windows x64 beta](https://github.com/ibuuvai/dusk/releases/tag/v1.0.0-beta.1) · [Keep open](docs/keep-open.png) · [Build from source](#build-from-source)

![The dusk overview showing an example 30-minute timer and a keep list](docs/overview.png)

## Try it

1. Run `dusk-1.0.0-beta.1-windows-x64-setup.exe`. Installation is per user. Starting with Windows is optional. This beta is unsigned.
2. Open **keep open** and add anything that should keep running, such as your downloader and chat app. The list starts empty.
3. In **overview**, choose a delay and press **resume**. Check the warning before enabling automation. The screenshot shows an example. On first launch dusk is paused and forced exit is off.
4. Close the settings window. The tray helper keeps running. Click its sunset icon to reopen settings or right-click to pause, reset the timer or exit.

The timer starts over when you interact with the PC. If you choose an idle power plan, dusk restores the previous plan on return unless you have already switched plans yourself. Closed apps stay closed.

**Windows sleep settings still apply.** If you need downloads to continue, check the sleep timeout on both power plans. Video playback and background transfers alone don't count as input.

## One list

dusk protects every process matching a name in **keep open**. It asks other eligible windows to close after the idle timer expires. A regular close request allows apps to show save prompts, refuse to quit or minimize to the tray.

**Force exit after 60s** is optional. It can end an unprotected process that received a close request and is still running a minute later. It applies to the whole process, including other windows and documents in it.

**Forced exit can discard unsaved work, including open save prompts.** dusk requests a Windows notification a minute before closing. Windows can hide notifications. Input cancels pending actions but cannot undo a close request that has already been sent.

Only visible, titled, unowned app windows in your session are eligible. Some system processes, dialogs, tool windows and installers are excluded. Elevated apps can reject requests. Recheck your list if an app changes its executable name.

## Privacy and removal

The helper checks elapsed time since input and controller state. It doesn't record keystrokes, collect hardware telemetry or require an online account. Settings, power plan recovery data and a rotating activity log live under `%LOCALAPPDATA%\dusk-idle`. They can include executable names. Review them before sharing.

To uninstall, close the panel, exit from the tray and remove **dusk** under Windows **Installed apps**. Preferences and logs stay in your local app data folder for reinstalls.

## Build from source

Use stable Rust on x64 Windows with a working Windows linker. The panel uses Win32 and GDI+. It runs in its own process only while open.

```powershell
cargo build --release --locked --bins
Copy-Item .\dusk.ico .\target\release\dusk.ico
.\target\release\dusk.exe
```

Keep `dusk.exe`, `dusk-ui.exe` and `dusk.ico` together. Use `dusk.exe --tray` to start without opening the panel.

### Tests and packaging

```powershell
cargo fmt --check
cargo test --locked --all-targets
New-Item -ItemType Directory -Force dist
makensis installer.nsi
```

The integration test opens disposable windows on a Windows desktop. The ignored fixture runs as a child of that test. Packaging uses NSIS 3 and writes to `dist`. The installer includes the license files and dependency notices.

To preview matching processes without sending any close requests, run `cargo run --locked --features console --bin dusk -- --preview`.

## Contributing

Bug reports and small pull requests are welcome. For an idle detection issue, include your Windows version, input device, timer settings and what happened. Please leave personal logs and settings out of public issues.

## License

Choose either [MIT](LICENSE-MIT) or [Apache 2.0](LICENSE-APACHE). Contributions are offered under the same terms unless explicitly stated otherwise. See [third-party notices](THIRD-PARTY-NOTICES.txt).
