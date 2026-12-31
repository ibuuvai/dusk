use crate::{
    controllers,
    settings::{active, home, key, parse_id},
};
use std::sync::atomic::{AtomicU32, Ordering};
use std::{
    fs,
    mem::{size_of, zeroed},
    ptr::null_mut,
};
use windows_sys::Win32::System::SystemInformation::{GetTickCount, GetTickCount64};
use windows_sys::Win32::UI::Input::{KeyboardAndMouse::*, XboxController::*};
pub const AFTER: u32 = 1800000;
pub static LIMIT: AtomicU32 = AtomicU32::new(AFTER);
pub fn wake_request(enabled: bool) -> bool {
    let flags = ES_CONTINUOUS | if enabled { ES_SYSTEM_REQUIRED } else { 0 };
    (unsafe { SetThreadExecutionState(flags) != 0 }) && enabled
}
pub fn limit() -> u32 {
    LIMIT.load(Ordering::Relaxed)
}
pub fn enter(idle: &str) -> bool {
    if idle.is_empty() {
        return true;
    }
    let Some(current) = active() else {
        return false;
    };
    let Some(goal) = parse_id(idle) else {
        return false;
    };
    if key(&current).eq_ignore_ascii_case(idle) {
        return true;
    }
    let path = home().join("restore.txt");
    if path.exists() || fs::write(&path, format!("{}\n{}", key(&current), idle)).is_err() {
        return false;
    }
    if unsafe { PowerSetActiveScheme(null_mut(), &goal) } != 0 {
        let _ = fs::remove_file(path);
        return false;
    }
    true
}
pub fn restore() -> bool {
    let path = home().join("restore.txt");
    let data = match fs::read_to_string(&path) {
        Ok(data) => data,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return true,
        Err(_) => return false,
    };
    let Some((original, idle)) = data.split_once('\n') else {
        return false;
    };
    let Some(now) = active() else { return false };
    if key(&now).eq_ignore_ascii_case(idle) {
        let Some(id) = parse_id(original) else {
            return false;
        };
        if unsafe { PowerSetActiveScheme(null_mut(), &id) } != 0 {
            return false;
        }
    }
    fs::remove_file(path).is_ok()
}
pub struct Input {
    last: u32,
    retry: [u64; 4],
    pads: [bool; 4],
    raw: controllers::Controllers,
    display: u64,
}
impl Input {
    pub fn new() -> Self {
        Self {
            last: unsafe { GetTickCount() },
            retry: [0; 4],
            pads: [false; 4],
            raw: Default::default(),
            display: 0,
        }
    }
    pub fn reset(&mut self) {
        self.last = unsafe { GetTickCount() }
    }
    unsafe fn controller(&mut self) -> bool {
        let mut active = false;
        let now = GetTickCount64();
        active |= self.raw.poll(now);
        for i in 0..4 {
            if self.retry[i] > now {
                continue;
            }
            {
                let mut p: XINPUT_STATE = zeroed();
                if XInputGetState(i as u32, &mut p) != 0 {
                    self.retry[i] = now + 5000;
                    self.pads[i] = false;
                    continue;
                }
                let g = p.Gamepad;
                active |= g.wButtons != 0
                    || g.bLeftTrigger > 30
                    || g.bRightTrigger > 30
                    || g.sThumbLX.unsigned_abs() > 8500
                    || g.sThumbLY.unsigned_abs() > 8500
                    || g.sThumbRX.unsigned_abs() > 9500
                    || g.sThumbRY.unsigned_abs() > 9500;
            }
            active |= !self.pads[i];
            self.pads[i] = true;
        }
        if active
            && (now > self.display + 60000 || GetTickCount().wrapping_sub(self.last) >= limit())
        {
            SetThreadExecutionState(ES_DISPLAY_REQUIRED);
            self.display = now
        }
        active
    }
    pub fn elapsed(&mut self) -> u32 {
        unsafe {
            let mut info = LASTINPUTINFO {
                cbSize: size_of::<LASTINPUTINFO>() as u32,
                dwTime: 0,
            };
            if GetLastInputInfo(&mut info) == 0 || self.controller() {
                self.reset();
                return 0;
            }
            let now = GetTickCount();
            now.wrapping_sub(info.dwTime)
                .min(now.wrapping_sub(self.last))
        }
    }
    pub fn still(&mut self) -> bool {
        #[cfg(test)]
        {
            return self.last == u32::MAX;
        }
        #[cfg(not(test))]
        {
            self.elapsed() >= limit()
        }
    }
    #[cfg(test)]
    pub fn pretend_idle(&mut self) {
        self.last = u32::MAX;
    }
}
use windows_sys::Win32::System::Power::*;
