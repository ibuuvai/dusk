#![cfg_attr(not(feature = "console"), windows_subsystem = "windows")]

use std::{
    env,
    mem::{size_of, zeroed},
    path::PathBuf,
    process::Command,
    ptr::{null, null_mut},
    sync::atomic::{AtomicU32, Ordering},
};
use windows::Win32::System::WinRT::{RoInitialize, RoUninitialize, RO_INIT_MULTITHREADED};
use windows_sys::{
    core::w,
    Win32::{
        Foundation::*,
        System::{LibraryLoader::*, RemoteDesktop::ProcessIdToSessionId, Threading::*},
        UI::{Shell::*, WindowsAndMessaging::*},
    },
};

mod controllers;
mod input;
mod launchers;
mod settings;
mod targets;

use input::{enter, limit, restore, wake_request, Input, LIMIT};
use settings::{Settings, RELOAD};

const TRAY_EVENT: u32 = WM_APP + 5;
const OPEN_PANEL: u32 = WM_APP + 6;
const TRAY_MENU: u32 = WM_APP + 7;
const QUIT: u32 = WM_APP + 8;
const ADD_TRAY: u32 = WM_APP + 9;
const TICK_MS: u32 = 250;
const WARNING_MS: u32 = 60_000;

static TASKBAR_CREATED: AtomicU32 = AtomicU32::new(0);

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

fn dir() -> PathBuf {
    env::current_exe().unwrap().parent().unwrap().to_owned()
}

fn write_wide(buffer: &mut [u16], text: &str) {
    buffer.fill(0);
    let capacity = buffer.len().saturating_sub(1);
    for (dest, unit) in buffer.iter_mut().take(capacity).zip(text.encode_utf16()) {
        *dest = unit;
    }
}

fn open_panel() {
    if Command::new(dir().join("dusk-ui.exe")).spawn().is_err() {
        unsafe {
            MessageBoxW(
                null_mut(),
                w!("dusk-ui.exe could not open. Keep the dusk files in the same folder."),
                w!("dusk"),
                MB_OK | MB_ICONERROR,
            );
        }
    }
}

unsafe extern "system" fn wnd(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // The shell can deliver notifications directly to the window procedure.
    // Queue commands so the tray and settings share one dispatch path.
    let command = match message {
        TRAY_EVENT => match lparam as u32 {
            WM_LBUTTONUP => OPEN_PANEL,
            WM_RBUTTONUP => TRAY_MENU,
            _ => return 0,
        },
        WM_CLOSE => QUIT,
        WM_ENDSESSION if wparam != 0 => {
            let _ = restore();
            QUIT
        }
        RELOAD => message,
        received if received == TASKBAR_CREATED.load(Ordering::Relaxed) && received != 0 => {
            ADD_TRAY
        }
        _ => return DefWindowProcW(window, message, wparam, lparam),
    };
    PostMessageW(window, command, 0, 0);
    0
}

struct App {
    icon: NOTIFYICONDATAW,
    owns_icon: bool,
    input: Input,
    idle: bool,
    warned: bool,
    config: Settings,
    awake_request: bool,
}

impl App {
    unsafe fn new(window: HWND) -> Self {
        let path = dir().join("dusk.ico");
        let loaded = LoadImageW(
            null_mut(),
            wide(&path.to_string_lossy()).as_ptr(),
            IMAGE_ICON,
            0,
            0,
            LR_LOADFROMFILE | LR_DEFAULTSIZE,
        );
        let owns_icon = !loaded.is_null();
        let icon = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: window,
            uID: 1,
            uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
            uCallbackMessage: TRAY_EVENT,
            hIcon: if owns_icon {
                loaded
            } else {
                LoadIconW(null_mut(), IDI_APPLICATION)
            },
            ..zeroed()
        };
        let mut app = Self {
            icon,
            owns_icon,
            input: Input::new(),
            idle: false,
            warned: false,
            config: Settings::load(),
            awake_request: false,
        };
        app.configure();
        app
    }

    fn enabled(&self) -> bool {
        self.config.onboarded && self.config.enabled
    }

    fn configure(&mut self) {
        LIMIT.store(self.config.minutes * 60_000, Ordering::Relaxed);
        let keep_awake = self.enabled() && self.config.stay_awake;
        if keep_awake != self.awake_request {
            self.awake_request = wake_request(keep_awake);
        }
    }

    unsafe fn tray(&self, message: u32) {
        let mut icon = self.icon;
        write_wide(
            &mut icon.szTip,
            if self.enabled() {
                "dusk"
            } else {
                "dusk (paused)"
            },
        );
        if Shell_NotifyIconW(message, &icon) == 0 && message == NIM_MODIFY {
            Shell_NotifyIconW(NIM_ADD, &icon);
        }
    }

    unsafe fn warn(&self) {
        let mut icon = self.icon;
        icon.uFlags = NIF_INFO;
        icon.dwInfoFlags = NIIF_WARNING;
        write_wide(&mut icon.szInfoTitle, "dusk in one minute");
        write_wide(
            &mut icon.szInfo,
            "Save your work. Use your mouse, keyboard or controller to reset the timer.",
        );
        Shell_NotifyIconW(NIM_MODIFY, &icon);
    }

    fn reset(&mut self) {
        self.input.reset();
        self.warned = false;
        self.idle = !restore();
    }

    unsafe fn tick(&mut self) {
        if !self.enabled() {
            return;
        }
        let elapsed = self.input.elapsed();
        let threshold = limit();
        let warn_at = threshold.saturating_sub(WARNING_MS);
        if elapsed < warn_at {
            self.warned = false;
        }
        if self.idle {
            if elapsed < threshold && restore() {
                self.idle = false;
            }
            return;
        }
        if elapsed >= threshold {
            if self.input.still() {
                let _ = enter(&self.config.idle);
                self.idle = true;
                targets::request_idle_exit(&self.config, &mut self.input);
            }
        } else if elapsed >= warn_at && !self.warned {
            self.warned = true;
            self.warn();
        }
    }

    unsafe fn reload(&mut self) {
        self.reset();
        self.config = Settings::load();
        self.configure();
        self.tray(NIM_MODIFY);
    }

    unsafe fn menu(&mut self) -> bool {
        const OPEN: usize = 1;
        const TOGGLE: usize = 2;
        const EXIT: usize = 4;
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return false;
        }
        AppendMenuW(menu, MF_STRING, OPEN, w!("Open dusk"));
        if self.config.onboarded {
            let label = if self.config.enabled {
                w!("Pause dusk")
            } else {
                w!("Resume dusk")
            };
            AppendMenuW(menu, MF_STRING, TOGGLE, label);
        }
        AppendMenuW(menu, MF_SEPARATOR, 0, null());
        AppendMenuW(menu, MF_STRING, EXIT, w!("Exit dusk"));
        let mut cursor: POINT = zeroed();
        GetCursorPos(&mut cursor);
        SetForegroundWindow(self.icon.hWnd);
        let command = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_RIGHTBUTTON,
            cursor.x,
            cursor.y,
            0,
            self.icon.hWnd,
            null(),
        ) as usize;
        DestroyMenu(menu);
        PostMessageW(self.icon.hWnd, WM_NULL, 0, 0);
        match command {
            OPEN => open_panel(),
            TOGGLE => {
                let mut config = Settings::load();
                config.enabled = !config.enabled;
                if config.save().is_ok() {
                    self.reload();
                }
            }
            EXIT => return true,
            _ => {}
        }
        false
    }
}

impl Drop for App {
    fn drop(&mut self) {
        let _ = restore();
        if self.awake_request {
            wake_request(false);
        }
        unsafe {
            Shell_NotifyIconW(NIM_DELETE, &self.icon);
            if self.owns_icon {
                DestroyIcon(self.icon.hIcon);
            }
        }
    }
}

fn main() {
    let arg = env::args().nth(1).unwrap_or_default();
    if !arg.is_empty() && arg != "--tray" {
        return;
    }
    unsafe {
        let mutex = CreateMutexW(null(), 0, w!(r"Local\DuskIdleAgent"));
        if mutex.is_null() {
            return;
        }
        if GetLastError() == ERROR_ALREADY_EXISTS {
            CloseHandle(mutex);
            if arg != "--tray" {
                open_panel();
            }
            return;
        }
        let winrt = RoInitialize(RO_INIT_MULTITHREADED);
        run(arg != "--tray");
        if winrt.is_ok() {
            RoUninitialize();
        }
        CloseHandle(mutex);
    }
}

unsafe fn run(show_panel: bool) {
    let class = w!("DuskIdleAgent");
    let instance = GetModuleHandleW(null());
    let window_class = WNDCLASSW {
        lpfnWndProc: Some(wnd),
        hInstance: instance,
        lpszClassName: class,
        ..zeroed()
    };
    if RegisterClassW(&window_class) == 0 {
        return;
    }
    let window = CreateWindowExW(
        0,
        class,
        class,
        0,
        0,
        0,
        0,
        0,
        null_mut(),
        null_mut(),
        instance,
        null(),
    );
    if window.is_null() {
        return;
    }
    TASKBAR_CREATED.store(
        RegisterWindowMessageW(w!("TaskbarCreated")),
        Ordering::Relaxed,
    );
    let _ = restore();
    let mut app = App::new(window);
    app.tray(NIM_ADD);
    if show_panel {
        open_panel();
    }
    if SetTimer(window, 1, TICK_MS, None) != 0 {
        let mut message: MSG = zeroed();
        while GetMessageW(&mut message, null_mut(), 0, 0) > 0 {
            match message.message {
                WM_TIMER => app.tick(),
                RELOAD => app.reload(),
                OPEN_PANEL => open_panel(),
                ADD_TRAY => app.tray(NIM_ADD),
                // Legacy notifications may also arrive as posted messages.
                TRAY_EVENT => {
                    DispatchMessageW(&message);
                }
                TRAY_MENU if app.menu() => break,
                QUIT => break,
                _ => {
                    TranslateMessage(&message);
                    DispatchMessageW(&message);
                }
            }
        }
        KillTimer(window, 1);
    }
    drop(app);
    DestroyWindow(window);
}
