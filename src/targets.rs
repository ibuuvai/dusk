use super::*;
use launchers::is_launcher_or_helper;
use std::collections::HashMap;
use std::path::Path;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled;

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
    pid: u32,
    windows: Vec<HWND>,
}

impl Target {
    fn alive(&self) -> bool {
        unsafe { WaitForSingleObject(self.handle.0, 0) == WAIT_TIMEOUT }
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
                    count += 1;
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

unsafe fn find(cfg: &Settings, scope_dir: Option<&Path>) -> Vec<Target> {
    let mut windows: HashMap<u32, Vec<(HWND, bool)>> = HashMap::new();
    EnumWindows(Some(collect), (&mut windows as *mut _) as isize);
    let mut out = Vec::new();
    let mut this = 0;
    if ProcessIdToSessionId(GetCurrentProcessId(), &mut this) == 0 {
        return out;
    }
    let scope = scope_dir.map(|p| p.to_string_lossy().to_lowercase());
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
        if let Some(prefix) = &scope {
            if !Path::new(&file).starts_with(prefix) {
                continue;
            }
        }
        if !eligible(cfg, &file) {
            continue;
        }
        let list: Vec<HWND> = list.into_iter().filter(|x| x.1).map(|x| x.0).collect();
        if list.is_empty() {
            continue;
        }
        out.push(Target {
            handle,
            pid,
            windows: list,
        });
    }
    out
}

fn eligible(cfg: &Settings, file: &str) -> bool {
    !cfg.keeps(file) && !is_launcher_or_helper(file)
}

pub fn request_idle_exit(cfg: &Settings, input: &mut Input) {
    if !cfg.enabled || !cfg.onboarded || !input.still() {
        return;
    }
    request_apps(cfg, input, None);
}

fn request_apps(cfg: &Settings, input: &mut Input, scope_dir: Option<&Path>) {
    for target in unsafe { find(cfg, scope_dir) } {
        if !input.still() {
            break;
        }
        target.request();
    }
}

#[cfg(test)]
#[path = "cases.rs"]
mod cases;
