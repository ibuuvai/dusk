use super::*;
use crate::settings::Exclusion;
use std::{
    fs,
    os::windows::process::CommandExt,
    process::{Child, Stdio},
    thread,
    time::{Duration, Instant},
};

#[test]
fn idle_scope_closes_apps_and_respects_exclusions_and_helpers() {
    let mut cfg = Settings::default();
    let editor = r"c:\apps\editor.exe";
    let game = r"c:\games\cs2.exe";
    let steam = r"c:\program files (x86)\steam\steam.exe";

    assert!(eligible(&cfg, editor));
    assert!(eligible(&cfg, game));
    assert!(eligible(&cfg, steam));
    assert!(!eligible(
        &cfg,
        r"c:\program files (x86)\steam\bin\cef\steamwebhelper.exe"
    ));
    assert!(!eligible(
        &cfg,
        r"c:\riot games\riot client\ux\riotclientuxrender.exe"
    ));
    assert!(!eligible(&cfg, r"c:\windows\explorer.exe"));

    cfg.extra.push(Exclusion::from_exe("editor.exe"));
    cfg.extra.push(Exclusion::from_exe("steam.exe"));
    assert!(!eligible(&cfg, editor));
    assert!(!eligible(&cfg, steam));
}

#[test]
fn protected_and_keep_list() {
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
fn isolated_app_exit() {
    let root = dir().join(format!("fixtures-{}", std::process::id()));
    fs::create_dir_all(&root).unwrap();
    let mut jobs = Children(Vec::new());
    for (name, mode) in [
        ("Player", "normal"),
        ("Renderer", "refuse"),
        ("ExcludedApp", "normal"),
        ("steamwebhelper", "normal"),
    ] {
        let file = root.join(format!("{name}.exe"));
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
        extra: vec![Exclusion::from_exe("excludedapp.exe")],
        ..Default::default()
    };
    let expected_pids = [jobs.0[0].id(), jobs.0[1].id()];
    let until = Instant::now() + Duration::from_secs(5);
    loop {
        let candidates = unsafe { find(&cfg, Some(&root)) };
        if candidates.len() == 2 {
            assert!(candidates.iter().all(|t| expected_pids.contains(&t.pid)));
            break;
        }
        assert!(
            Instant::now() < until,
            "Expected fixture windows did not appear"
        );
        thread::sleep(Duration::from_millis(50));
    }
    let mut input = Input::new();
    request_apps(&cfg, &mut input, Some(&root));
    assert!(!root.join("Player.requested").exists());

    input.pretend_idle();
    request_apps(&cfg, &mut input, Some(&root));
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        if root.join("Player.requested").exists() && root.join("Renderer.requested").exists() {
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
    assert!(!root.join("ExcludedApp.requested").exists());
    assert!(!root.join("steamwebhelper.requested").exists());
    drop(jobs);
    for file in ["Player", "Renderer", "ExcludedApp", "steamwebhelper"] {
        let _ = fs::remove_file(root.join(format!("{file}.exe")));
        let _ = fs::remove_file(root.join(format!("{file}.requested")));
    }
    let _ = fs::remove_dir(&root);
}
