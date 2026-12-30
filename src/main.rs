#![cfg_attr(not(feature = "console"), windows_subsystem = "windows")]
#![allow(clippy::too_many_arguments)]
use std::{
    env, fs,
    mem::{size_of, zeroed},
    path::PathBuf,
    process::Command,
    ptr::{null, null_mut},
    time::{Duration, Instant},
};
use windows_sys::{
    core::w,
    Win32::{
        Foundation::*,
        System::{
            LibraryLoader::*, RemoteDesktop::ProcessIdToSessionId, SystemInformation::*,
            Threading::*,
        },
        UI::{Shell::*, WindowsAndMessaging::*},
    },
};
mod settings;
use settings::*;
use std::sync::atomic::{AtomicU32, Ordering as Order};
static STATE: AtomicU32 = AtomicU32::new(0);
fn show() {
    let _ = Command::new(dir().join("dusk-ui.exe")).spawn();
}
mod controllers;
mod input;
mod targets;
use input::*;
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
fn put(buf: &mut [u16], s: &str) {
    buf.fill(0);
    let n = buf.len() - 1;
    for (c, b) in s.encode_utf16().zip(buf[..n].iter_mut()) {
        *b = c;
    }
}
fn dir() -> PathBuf {
    env::current_exe().unwrap().parent().unwrap().to_owned()
}
#[cfg(test)]
fn log(_: &str) {}
#[cfg(not(test))]
fn log(s: &str) {
    use std::io::Write;
    unsafe {
        let mut t: SYSTEMTIME = zeroed();
        GetLocalTime(&mut t);
        let file = home().join("dusk.log");
        if fs::metadata(&file).is_ok_and(|x| x.len() > 524288) {
            let _ = fs::rename(&file, home().join("dusk.log.old"));
        }
        if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(file) {
            let _ = writeln!(
                f,
                "{:04}-{:02}-{:02} {:02}:{:02}:{:02} {}",
                t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond, s
            );
        }
    }
}
const CALLBACK: u32 = WM_APP + 5;
const QUIT: u32 = WM_APP + 6;
unsafe extern "system" fn wnd(hw: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if m == STATUS {
        return STATE.load(Order::Relaxed) as isize;
    }
    if m == WM_CLOSE || m == WM_ENDSESSION && w != 0 {
        PostMessageW(hw, QUIT, 0, 0);
        return 0;
    }
    DefWindowProcW(hw, m, w, l)
}
struct App {
    icon: NOTIFYICONDATAW,
    pad: Input,
    sleeping: bool,
    warned: bool,
    cfg: Settings,
    pass: Option<targets::Pass>,
    retry: Instant,
}
impl App {
    unsafe fn create(hw: HWND) -> Self {
        let mut icon: NOTIFYICONDATAW = zeroed();
        icon.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
        icon.hWnd = hw;
        icon.uID = 1;
        icon.uCallbackMessage = CALLBACK;
        icon.hIcon = LoadImageW(
            null_mut(),
            wide(&dir().join("dusk.ico").to_string_lossy()).as_ptr(),
            IMAGE_ICON,
            0,
            0,
            LR_LOADFROMFILE | LR_DEFAULTSIZE,
        );
        if icon.hIcon.is_null() {
            icon.hIcon = LoadIconW(null_mut(), IDI_APPLICATION);
        }
        let now = Instant::now();
        Self {
            icon,
            pad: Input::new(),
            sleeping: false,
            warned: false,
            cfg: Settings::load(),
            pass: None,
            retry: now,
        }
    }
    unsafe fn update(&mut self, add: bool) {
        self.icon.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        let state = if self.sleeping {
            "dusk · idle"
        } else {
            if self.cfg.enabled {
                "dusk · awake"
            } else {
                "dusk · paused"
            }
        };
        put(&mut self.icon.szTip, state);
        if Shell_NotifyIconW(if add { NIM_ADD } else { NIM_MODIFY }, &self.icon) == 0 && !add {
            Shell_NotifyIconW(NIM_ADD, &self.icon);
        }
    }
    unsafe fn alert(&mut self, title: &str, body: &str) {
        self.icon.uFlags = NIF_INFO;
        self.icon.dwInfoFlags = NIIF_WARNING;
        put(&mut self.icon.szInfoTitle, title);
        put(&mut self.icon.szInfo, body);
        Shell_NotifyIconW(NIM_MODIFY, &self.icon);
    }
    unsafe fn wake(&mut self) {
        self.warned = false;
        if self.pass.take().is_some() {
            log("Input or timer reset cancelled remaining exit actions");
        }
        if !self.sleeping {
            return;
        }
        if !restore() {
            return;
        }
        self.sleeping = false;
        log("Activity resumed");
        self.update(false);
    }
    unsafe fn tick(&mut self) {
        if !self.cfg.enabled {
            self.wake();
            STATE.store(0, Order::Relaxed);
            return;
        }
        let elapsed = self.pad.elapsed();
        let now = Instant::now();
        STATE.store(
            (elapsed / 1000).min(0xffff)
                | ((self.sleeping as u32) << 16)
                | ((self.cfg.enabled as u32) << 17),
            Order::Relaxed,
        );

        if elapsed < limit() - 60000 {
            self.warned = false
        }
        if self.sleeping && elapsed < limit() {
            self.wake()
        }
        if !self.sleeping && elapsed >= limit() - 60000 && elapsed < limit() && !self.warned {
            self.warned = true;
            self.alert(
                "dusk in one minute",
                "Save your work. Apps may close. Use the controller, keyboard or mouse to cancel.",
            );
        }
        if !self.sleeping && elapsed >= limit() && now >= self.retry {
            self.retry = now + Duration::from_secs(60);
            if !enter(&self.cfg.idle) {
                log("Unable to switch to idle plan. Check idle settings.");
                return;
            } else {
                self.sleeping = true;
                self.update(false);
                log("Idle mode on");
                self.pass = targets::Pass::begin(&self.cfg, &mut self.pad);
            }
        }
        if self.sleeping {
            if self.pass.as_mut().is_some_and(|p| p.advance(&mut self.pad)) {
                self.pass = None;
            }
        }
    }
    unsafe fn reload(&mut self) {
        self.wake();
        self.pad.reset();
        self.cfg = Settings::load();
        LIMIT.store(self.cfg.minutes * 60000, Order::Relaxed);
        self.retry = Instant::now();
        self.update(false);
    }
    unsafe fn menu(&mut self) -> bool {
        let m = CreatePopupMenu();
        if m.is_null() {
            return false;
        }
        for (id, label) in [
            (1, "Open dusk"),
            (
                2,
                if self.cfg.enabled {
                    "Pause automation"
                } else {
                    "Open to resume"
                },
            ),
            (3, "Restart idle timer"),
            (4, "Open local log"),
            (5, "Exit and restore power plan"),
        ] {
            AppendMenuW(m, MF_STRING, id, wide(label).as_ptr());
        }
        let mut point: POINT = zeroed();
        GetCursorPos(&mut point);
        SetForegroundWindow(self.icon.hWnd);
        let action = TrackPopupMenu(
            m,
            TPM_RETURNCMD | TPM_RIGHTBUTTON,
            point.x,
            point.y,
            0,
            self.icon.hWnd,
            null(),
        );
        DestroyMenu(m);
        match action {
            1 => show(),
            2 => {
                let mut c = Settings::load();
                if !c.enabled {
                    show();
                    return false;
                }
                c.enabled = false;
                if c.save().is_ok() {
                    self.reload()
                }
            }
            3 => {
                self.pad.reset();
                self.wake();
            }
            4 => {
                let _ = Command::new("notepad.exe")
                    .arg(home().join("dusk.log"))
                    .spawn();
            }
            5 => return true,
            _ => {}
        }
        false
    }
}
fn main() {
    unsafe {
        let arg = env::args().nth(1).unwrap_or_default();
        use windows::Win32::System::WinRT::{RoInitialize, RO_INIT_MULTITHREADED};
        let _winrt = RoInitialize(RO_INIT_MULTITHREADED);
        #[cfg(feature = "console")]
        if arg == "--resources" {
            let count = || {
                let mut n = 0;
                GetProcessHandleCount(GetCurrentProcess(), &mut n);
                n
            };
            let mut pads = controllers::Controllers::default();
            let mut pad = Input::new();
            for i in 1..=100 {
                let _ = pad.elapsed();
                let _ = pads.poll(i * 6000);
                if i % 20 == 0 {
                    println!(
                        "{} checks: {} handles, input idle {} ms",
                        i,
                        count(),
                        pad.elapsed()
                    );
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            return;
        }
        if arg == "--preview" {
            targets::preview();
            return;
        }
        if !arg.is_empty() && arg != "--tray" {
            return;
        }
        let lock = CreateMutexW(null(), 0, w!(r"Local\DuskIdleAgent"));
        if lock.is_null() || GetLastError() == ERROR_ALREADY_EXISTS {
            if arg != "--tray" {
                show();
            }
            return;
        }
        let _ = fs::create_dir_all(home());
        let cls = w!("DuskIdleAgent");
        let mut wc: WNDCLASSW = zeroed();
        wc.lpfnWndProc = Some(wnd);
        wc.hInstance = GetModuleHandleW(null());
        wc.lpszClassName = cls;
        if RegisterClassW(&wc) == 0 {
            return;
        }
        let hw = CreateWindowExW(
            0,
            cls,
            cls,
            0,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            wc.hInstance,
            null(),
        );
        if hw.is_null() || SetTimer(hw, 1, 250, None) == 0 {
            return;
        }
        let shell = RegisterWindowMessageW(w!("TaskbarCreated"));
        if !restore() {
            log("Power plan restoration failed");
        }
        let mut app = App::create(hw);
        LIMIT.store(app.cfg.minutes * 60000, Order::Relaxed);
        app.update(true);
        log("dusk started");
        if arg != "--tray" {
            show()
        }
        app.tick();
        let mut msg: MSG = zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            match msg.message {
                WM_TIMER => app.tick(),
                RELOAD => app.reload(),
                RESET => {
                    app.pad.reset();
                    app.wake();
                }
                CALLBACK => {
                    if msg.lParam as u32 == WM_LBUTTONUP {
                        show();
                    }
                    if msg.lParam as u32 == WM_RBUTTONUP && app.menu() {
                        break;
                    }
                }
                QUIT => break,
                value if value == shell => app.update(true),
                _ => {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
        }
        KillTimer(hw, 1);
        app.wake();
        Shell_NotifyIconW(NIM_DELETE, &app.icon);
        DestroyWindow(hw);
        log("Stopped");
        drop(app);
        CloseHandle(lock);
    }
}
