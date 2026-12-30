use super::*;
use std::{
    os::windows::process::CommandExt,
    process::{Child, Stdio},
    thread,
};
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
fn isolated_exit_pass() {
    let path = dir().join("fixtures");
    fs::create_dir_all(&path).unwrap();
    let mut jobs = Children(Vec::new());
    for (name, mode) in [
        ("Player", "normal"),
        ("Renderer", "refuse"),
        ("Messenger", "normal"),
        ("Editor", "refuse"),
        ("downloader", "normal"),
    ] {
        let file = path.join(format!("{name}.exe"));
        let _ = fs::remove_file(file.with_extension("requested"));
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
    let mut cfg = Settings {
        enabled: true,
        force: true,
        extra: vec!["messenger.exe".into(), "downloader.exe".into()],
        ..Default::default()
    };
    let mut ready = false;
    for _ in 0..40 {
        let t = unsafe { find(&cfg) };
        if t.len() == 3 && t.iter().all(|x| !x.windows.is_empty()) {
            ready = true;
            break;
        }
        thread::sleep(Duration::from_millis(50));
    }
    assert!(ready);
    let mut pad = Input::new();
    pad.pretend_idle();
    cfg.enabled = false;
    assert!(Pass::begin(&cfg, &mut pad).is_none());
    assert!(!path.join("Player.requested").exists());
    cfg.enabled = true;
    cfg.force = false;
    assert!(unsafe { find(&cfg) }.iter().all(|t| !t.force_allowed));
    cfg.force = true;
    let mut pass = Pass::begin(&cfg, &mut pad).unwrap();
    assert_eq!(pass.items.len(), 3);
    assert!(pass
        .items
        .iter()
        .all(|x| jobs.0.iter().any(|j| j.id() == x.pid)));

    thread::sleep(Duration::from_millis(400));
    assert!(path.join("Player.requested").exists() && path.join("Editor.requested").exists());
    assert!(jobs.0[0].try_wait().unwrap().unwrap().success());
    assert!(!pass.advance(&mut pad));
    assert!(pass.due > Instant::now() + Duration::from_secs(57));
    pass.due = Instant::now();
    pad.reset();
    assert!(pass.advance(&mut pad));
    assert!(jobs.0[1].try_wait().unwrap().is_none());
    pad.pretend_idle();
    let mut pass = Pass::begin(&cfg, &mut pad).unwrap();
    pass.due = Instant::now();
    assert!(pass.advance(&mut pad));
    thread::sleep(Duration::from_millis(200));
    assert_eq!(jobs.0[1].try_wait().unwrap().unwrap().code(), Some(1));
    assert!(!path.join("Messenger.requested").exists());
    assert!(!path.join("downloader.requested").exists());
    assert_eq!(jobs.0[3].try_wait().unwrap().unwrap().code(), Some(1));
    for i in [2, 4] {
        assert!(jobs.0[i].try_wait().unwrap().is_none())
    }
}
