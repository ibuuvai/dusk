use super::*;
use std::collections::HashMap;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled;
fn name(path: &str) -> &str {
    path.rsplit('\\').next().unwrap_or("")
}
struct Handle(HANDLE);
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}
unsafe fn inspect(pid: u32) -> Option<(Handle, String)> {
    let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | 0x00100000, 0, pid);
    if h.is_null() {
        return None;
    }
    let proc = Handle(h);
    let mut buf = [0u16; 1024];
    let mut len = 1024;
    if QueryFullProcessImageNameW(h, 0, buf.as_mut_ptr(), &mut len) == 0 {
        return None;
    }
    Some((
        proc,
        String::from_utf16_lossy(&buf[..len as usize]).to_lowercase(),
    ))
}
struct Target {
    handle: Handle,
    file: String,
    force_allowed: bool,
    pid: u32,
    windows: Vec<HWND>,
}
impl Target {
    fn alive(&self) -> bool {
        unsafe { WaitForSingleObject(self.handle.0, 0) == WAIT_TIMEOUT }
    }
    fn force(&self) -> bool {
        if !self.force_allowed || !self.alive() {
            return false;
        }
        // Keep the original process handle until the pass ends, preventing PID reuse.
        unsafe {
            let h = OpenProcess(PROCESS_TERMINATE, 0, self.pid);
            if h.is_null() {
                return false;
            }
            let guard = Handle(h);
            self.alive() && TerminateProcess(guard.0, 1) != 0
        }
    }
    fn request(&self) -> usize {
        let mut count = 0;
        for &hw in &self.windows {
            unsafe {
                let mut id = 0;
                GetWindowThreadProcessId(hw, &mut id);
                if id == self.pid
                    && self.alive()
                    && IsWindowEnabled(hw) != 0
                    && PostMessageW(hw, WM_CLOSE, 0, 0) != 0
                {
                    count += 1
                }
            }
        }
        count
    }
}
unsafe extern "system" fn collect(hw: HWND, param: LPARAM) -> i32 {
    if IsWindowVisible(hw) == 0 {
        return 1;
    }
    let mut id = 0;
    GetWindowThreadProcessId(hw, &mut id);
    let mut class = [0u16; 128];
    let n = GetClassNameW(hw, class.as_mut_ptr(), 128);
    if n <= 0
        || matches!(
            &*String::from_utf16_lossy(&class[..n as usize]),
            "#32770" | "ConsoleWindowClass" | "Shell_TrayWnd"
        )
    {
        return 1;
    }
    let ordinary = GetWindow(hw, GW_OWNER).is_null()
        && GetWindowLongW(hw, GWL_EXSTYLE) & WS_EX_TOOLWINDOW as i32 == 0
        && GetWindowTextLengthW(hw) > 0;
    let data = &mut *(param as *mut HashMap<u32, Vec<(HWND, bool)>>);
    data.entry(id).or_default().push((hw, ordinary));
    1
}
unsafe fn find(cfg: &Settings) -> Vec<Target> {
    let mut windows: HashMap<u32, Vec<(HWND, bool)>> = HashMap::new();
    EnumWindows(Some(collect), (&mut windows as *mut _) as isize);
    let mut out = Vec::new();
    let mut this = 0;
    if ProcessIdToSessionId(GetCurrentProcessId(), &mut this) == 0 {
        return out;
    }
    for (pid, list) in windows {
        let mut session = 0;
        if pid == GetCurrentProcessId()
            || ProcessIdToSessionId(pid, &mut session) == 0
            || session != this
        {
            continue;
        }
        let Some((handle, file)) = inspect(pid) else {
            continue;
        };
        #[cfg(test)]
        if std::path::Path::new(&file).parent()
            != Some(std::path::Path::new(
                &dir().join("fixtures").to_string_lossy().to_lowercase(),
            ))
        {
            continue;
        }
        if cfg.keeps(&file) {
            continue;
        }
        let list: Vec<HWND> = list.into_iter().filter(|x| x.1).map(|x| x.0).collect();
        if list.is_empty() {
            continue;
        }
        out.push(Target {
            handle,
            file,
            force_allowed: cfg.force,
            pid,
            windows: list,
        });
    }
    out
}

pub fn preview() {
    for t in unsafe { find(&Settings::load()) } {
        println!(
            "{} (pid {}) force eligible: {}",
            name(&t.file),
            t.pid,
            t.force_allowed
        );
    }
}
pub struct Pass {
    items: Vec<Target>,
    due: Instant,
}
impl Pass {
    pub fn begin(cfg: &Settings, pad: &mut Input) -> Option<Self> {
        if !cfg.enabled {
            return None;
        }
        let mut items = unsafe { find(cfg) };
        items.retain(|t| {
            if !pad.still() || !t.alive() {
                return false;
            }
            let sent = t.request();
            if sent > 0 {
                log(&format!(
                    "Close requested for {} ({sent} windows)",
                    name(&t.file)
                ));
            }
            sent > 0 && t.force_allowed
        });
        if items.is_empty() {
            return None;
        }
        Some(Self {
            items,
            due: Instant::now() + Duration::from_secs(60),
        })
    }
    pub fn advance(&mut self, pad: &mut Input) -> bool {
        if Instant::now() < self.due {
            return false;
        }
        for t in &self.items {
            if !pad.still() {
                break;
            }
            if t.alive() {
                log(&format!("Force close {}: {}", name(&t.file), t.force()));
            }
        }
        true
    }
}
#[cfg(test)]
#[path = "cases.rs"]
mod cases;
