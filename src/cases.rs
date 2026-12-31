use super::*;
use std::{
    fs,
    os::windows::process::CommandExt,
    process::{Child, Stdio},
    thread,
    time::{Duration, Instant},
};
#[test]
fn desktop_scope_is_opt_in_and_respects_exclusions() {
    let libraries = Libraries::empty();
    let editor = r"c:\apps\editor.exe";
    let games_only = Settings::default();
    assert!(!eligible(&games_only, &libraries, editor));

    let mut apps = Settings::parse("close_apps=1");
    assert!(eligible(&apps, &libraries, editor));
    assert!(!eligible(&apps, &libraries, r"c:\apps\steam.exe"));
    assert!(!eligible(&apps, &libraries, r"c:\apps\qbittorrent.exe"));
    assert!(!eligible(&apps, &libraries, r"c:\windows\explorer.exe"));
    apps.extra.push("editor.exe".into());
    assert!(!eligible(&apps, &libraries, editor));
}

#[test]
fn protected() {
    let cfg = Settings::parse("keep=DownLoader.exe");
    assert!(cfg.keeps(r"c:\bin\downloader.exe"));
    assert!(cfg.keeps(r"c:\windows\system32\example.exe"));
    assert!(cfg.keeps(r"c:\bin\dusk.exe"));
    assert!(!cfg.keeps(r"c:\bin\editor.exe"));
    assert!(!cfg.enabled);
}
// Executed only by the child processes created by the integration test below.
#[test]
#[ignore]
fn fixture() {
    if env::var_os("DUSK_FIXTURE").is_none() {
        return;
    }
    unsafe {
        let hw = CreateWindowExW(
            0,
            w!("STATIC"),
            w!("Test"),
            WS_OVERLAPPEDWINDOW,
            0,
            0,
            30,
            30,
            null_mut(),
            null_mut(),
            GetModuleHandleW(null()),
            null(),
        );
        assert!(!hw.is_null());
        ShowWindow(hw, SW_SHOWMINNOACTIVE);
        let mut msg: MSG = zeroed();
        SetTimer(hw, 1, 15000, None);
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            if msg.message == WM_TIMER {
                break;
            }
            if msg.message == WM_CLOSE {
                fs::write(
                    env::current_exe().unwrap().with_extension("requested"),
                    "close",
                )
                .unwrap();
                if env::var("DUSK_FIXTURE").unwrap() == "normal" {
                    break;
                }
                continue;
            }
            DispatchMessageW(&msg);
        }
        DestroyWindow(hw);
    }
}
struct Children(Vec<Child>);
impl Drop for Children {
    fn drop(&mut self) {
        for c in &mut self.0 {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}
#[test]
fn isolated_game_exit() {
    let root = dir().join(format!("fixtures-{}", std::process::id()));
    let games = root.join("games");
    let desktop = root.join("desktop");
    for folder in [&games, &desktop] {
        fs::create_dir_all(folder).unwrap();
    }
    let libraries = Libraries::fixture(&games);
    let mut jobs = Children(Vec::new());
    for (folder, name, mode) in [
        (&games, "Player", "normal"),
        (&games, "Renderer", "refuse"),
        (&games, "ExcludedGame", "normal"),
        (&desktop, "Editor", "normal"),
        (&games, "qbittorrent", "normal"),
    ] {
        let file = folder.join(format!("{name}.exe"));
        fs::copy(env::current_exe().unwrap(), &file).unwrap();
        jobs.0.push(
            Command::new(file)
                .args(["--ignored", "--exact", "targets::cases::fixture"])
                .env("DUSK_FIXTURE", mode)
                .stdout(Stdio::null())
                .creation_flags(CREATE_NO_WINDOW)
                .spawn()
                .unwrap(),
        );
    }
    let cfg = Settings {
        enabled: true,
        onboarded: true,
        extra: vec!["excludedgame.exe".into()],
        ..Default::default()
    };
    let until = Instant::now() + Duration::from_secs(5);
    loop {
        let candidates = unsafe { find(&cfg, &libraries) };
        if candidates.len() == 2 {
            assert!(candidates
                .iter()
                .all(|t| [jobs.0[0].id(), jobs.0[1].id()].contains(&t.pid)));
            break;
        }
        assert!(
            Instant::now() < until,
            "Expected game windows did not appear"
        );
        thread::sleep(Duration::from_millis(50));
    }
    let mut input = Input::new();
    request_games(&cfg, &mut input, &libraries);
    assert!(!games.join("Player.requested").exists());
    input.pretend_idle();
    request_games(&cfg, &mut input, &libraries);
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        if games.join("Player.requested").exists() && games.join("Renderer.requested").exists() {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "Windows did not receive close requests"
        );
        thread::sleep(Duration::from_millis(50));
    }
    assert!(jobs.0[0].wait().unwrap().success());
    for child in &mut jobs.0[1..] {
        assert!(child.try_wait().unwrap().is_none());
    }
    assert!(!games.join("ExcludedGame.requested").exists());
    assert!(!desktop.join("Editor.requested").exists());
    assert!(!games.join("qbittorrent.requested").exists());
    drop(jobs);
    for (folder, file) in [
        (&games, "Player"),
        (&games, "Renderer"),
        (&games, "ExcludedGame"),
        (&desktop, "Editor"),
        (&games, "qbittorrent"),
    ] {
        let _ = fs::remove_file(folder.join(format!("{file}.exe")));
        let _ = fs::remove_file(folder.join(format!("{file}.requested")));
    }
    for folder in [&games, &desktop, &root] {
        let _ = fs::remove_dir(folder);
    }
}
