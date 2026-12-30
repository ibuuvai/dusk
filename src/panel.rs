#![cfg_attr(not(feature = "console"), windows_subsystem = "windows")]
use std::{
    env, fs,
    mem::zeroed,
    process::Command,
    ptr::{null, null_mut},
    time::{Duration, Instant},
};
use windows_sys::{
    core::w,
    Win32::{
        Foundation::*,
        Graphics::{
            Dwm::DwmSetWindowAttribute,
            Gdi::*,
            GdiPlus::{
                GdipCreateFromHDC, GdipDeleteGraphics, GdiplusShutdown, GdiplusStartup,
                GdiplusStartupInput,
            },
        },
        System::{LibraryLoader::GetModuleHandleW, Threading::*},
        UI::{HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
};
mod art;
mod draw;
mod settings;
mod view;
use draw::*;
use settings::*;
const W: f32 = 800.;
const H: f32 = 636.;
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
fn sibling(file: &str) -> std::path::PathBuf {
    env::current_exe().unwrap().with_file_name(file)
}
fn agent() -> HWND {
    unsafe { FindWindowW(w!("DuskIdleAgent"), null()) }
}
unsafe fn query(hw: HWND, id: u32) -> Option<usize> {
    let mut n = 0;
    if !hw.is_null() && SendMessageTimeoutW(hw, id, 0, 0, SMTO_ABORTIFHUNG, 150, &mut n) != 0 {
        Some(n)
    } else {
        None
    }
}
fn events() -> Vec<(String, String)> {
    fs::read_to_string(home().join("dusk.log"))
        .unwrap_or_default()
        .lines()
        .rev()
        .filter_map(|s| {
            let msg = s.get(20..)?;

            Some((
                s.get(..16)?.to_owned(),
                msg.replace(" (1 windows)", " (1 window)")
                    .replace(": true", " · done")
                    .replace(": false", " · failed")
                    .split(" | ")
                    .take(3)
                    .collect::<Vec<_>>()
                    .join("   "),
            ))
        })
        .take(8)
        .collect()
}
struct Screen {
    sky: art::Sky,
    tab: usize,
    hits: Vec<(usize, f32, f32, f32, f32)>,
    hover: usize,
    focus: usize,
    keyboard: bool,
    scale: f32,
    cfg: Settings,
    online: bool,
    state: usize,

    plan: String,
    options: Vec<(String, String)>,
    events: Vec<(String, String)>,
    note: String,
    until: Instant,
}
impl Screen {
    fn new(k: f32) -> Self {
        let mut s = Self {
            sky: art::Sky::new(),
            tab: 0,
            hits: vec![],
            hover: 0,
            focus: 0,
            keyboard: false,
            scale: k,
            cfg: Settings::load(),
            online: false,
            state: 0,

            plan: String::new(),
            options: plans(),
            events: events(),
            note: String::new(),
            until: Instant::now(),
        };
        s.refresh();
        s
    }
    fn hit(&mut self, id: usize, x: f32, y: f32, w: f32, h: f32) -> bool {
        self.hits.push((id, x, y, w, h));
        self.hover == id
    }
    fn get(&self, x: f32, y: f32) -> usize {
        self.hits
            .iter()
            .find(|i| x >= i.1 && y >= i.2 && x < i.1 + i.3 && y < i.2 + i.4)
            .map_or(0, |i| i.0)
    }
    fn note(&mut self, s: &str) {
        self.note = s.into();
        self.until = Instant::now() + Duration::from_secs(4);
    }
    fn refresh(&mut self) -> bool {
        let hw = agent();
        let v = unsafe { query(hw, STATUS) };

        let state = v.unwrap_or(0);
        let cfg = Settings::load();
        let name = active()
            .and_then(|id| self.options.iter().find(|t| t.0 == key(&id)))
            .map(|t| t.1.clone())
            .unwrap_or("Current Windows power plan".into());
        let mut dirty = self.online != v.is_some()
            || self.state >> 16 != state >> 16
            || self.plan != name
            || self.cfg != cfg;
        if Instant::now() >= self.until && !self.note.is_empty() {
            self.note.clear();
            dirty = true
        }
        self.online = v.is_some();

        self.state = state;
        self.plan = name;
        self.cfg = cfg;
        dirty
    }
    unsafe fn paint(&mut self, hw: HWND) {
        let mut ps = zeroed();
        let dc = BeginPaint(hw, &mut ps);
        let back = CreateCompatibleDC(dc);
        let mut bounds = zeroed();
        GetClientRect(hw, &mut bounds);
        let b = CreateCompatibleBitmap(dc, bounds.right, bounds.bottom);
        let prev = SelectObject(back, b);
        let mut gr = null_mut();
        GdipCreateFromHDC(back, &mut gr);
        let p = Paint(gr);
        p.init(self.scale);
        self.draw(&p);
        GdipDeleteGraphics(gr);
        BitBlt(dc, 0, 0, bounds.right, bounds.bottom, back, 0, 0, SRCCOPY);
        SelectObject(back, prev);
        DeleteObject(b);
        DeleteDC(back);
        EndPaint(hw, &ps);
    }
    unsafe fn choose(&self, hw: HWND, items: &[String], selected: Option<usize>) -> Option<usize> {
        if items.is_empty() {
            return None;
        }
        let m = CreatePopupMenu();
        for (i, s) in items.iter().enumerate() {
            AppendMenuW(
                m,
                MF_STRING | if selected == Some(i) { MF_CHECKED } else { 0 },
                i + 1,
                wide(&s.replace('&', "&&")).as_ptr(),
            );
        }
        let mut p: POINT = zeroed();
        GetCursorPos(&mut p);
        if self.keyboard {
            if let Some(r) = self.hits.iter().find(|h| h.0 == self.focus) {
                p.x = ((r.1 + r.3 - 8.) * self.scale) as i32;
                p.y = ((r.2 + r.4) * self.scale) as i32;
                ClientToScreen(hw, &mut p);
            }
        }
        let n = TrackPopupMenu(m, TPM_RIGHTALIGN | TPM_RETURNCMD, p.x, p.y, 0, hw, null());
        DestroyMenu(m);
        if n > 0 {
            Some(n as usize - 1)
        } else {
            None
        }
    }
    unsafe fn confirm(hw: HWND, title: &str, prompt: &str) -> bool {
        MessageBoxW(
            hw,
            wide(prompt).as_ptr(),
            wide(title).as_ptr(),
            MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2,
        ) == IDYES
    }
    unsafe fn action(&mut self, hw: HWND, id: usize) {
        let mut changed = false;
        match id {
            1 => {
                ShowWindow(hw, SW_MINIMIZE);
            }
            2 => {
                DestroyWindow(hw);
                return;
            }
            10..=12 => {
                self.tab = id - 10;
                self.note.clear();
                if id == 12 {
                    self.events = events()
                }
            }
            20 if !self.online => {
                let _ = Command::new(sibling("dusk.exe")).arg("--tray").spawn();
                self.note("Starting dusk…");
            }
            20 => {
                if !self.cfg.enabled {
                    let prompt = if self.cfg.force {
                        "At idle dusk will ask all eligible windows outside Keep open to close, then force remaining apps to exit after 60 seconds. Unsaved work can be lost."
                    } else {
                        "At idle dusk will ask all eligible windows outside Keep open to close. Save your work before stepping away."
                    };
                    if !Self::confirm(hw, "Start automation?", prompt) {
                        return;
                    }
                }
                self.cfg.enabled = !self.cfg.enabled;
                changed = true
            }
            21 => {
                let options: Vec<_> = TIMES.iter().map(|m| format!("{m} min")).collect();
                if let Some(i) = self.choose(
                    hw,
                    &options,
                    TIMES.iter().position(|m| *m == self.cfg.minutes),
                ) {
                    self.cfg.minutes = TIMES[i];
                    changed = true
                }
            }
            22 => {
                let mut options = vec!["Keep current power plan".to_string()];
                options.extend(self.options.iter().map(|t| t.1.clone()));
                if let Some(i) = self.choose(
                    hw,
                    &options,
                    Some(
                        self.options
                            .iter()
                            .position(|t| t.0 == self.cfg.idle)
                            .map_or(0, |i| i + 1),
                    ),
                ) {
                    self.cfg.idle = if i == 0 {
                        String::new()
                    } else {
                        self.options[i - 1].0.clone()
                    };
                    changed = true
                }
            }
            23 => {
                self.tab = 1;
                self.note.clear();
            }
            24 => {
                if !self.cfg.force && !Self::confirm(hw,"Allow forced exit after 60 seconds?",
                    "Apps outside Keep open that received a close request can be terminated, even if a save prompt is open. Unsaved work can be lost."){return;}
                self.cfg.force = !self.cfg.force;
                changed = true
            }
            26 => {
                self.tab = 2;
                self.events = events();
                self.note.clear();
            }
            37 => {
                let a = agent();
                if !a.is_null() && PostMessageW(a, RESET, 0, 0) != 0 {
                    self.note("Idle timer restarted")
                } else {
                    self.note("Start dusk to reset the timer")
                }
            }
            38 => {
                let _ = Command::new("notepad.exe")
                    .arg(home().join("dusk.log"))
                    .spawn();
            }
            40 => {
                let mut names: Vec<_> = candidates()
                    .iter()
                    .map(|p| p.rsplit('\\').next().unwrap_or("").to_lowercase())
                    .filter(|n| !self.cfg.extra.contains(n))
                    .collect();
                names.sort();
                names.dedup();
                if names.is_empty() {
                    self.note("No other eligible windows found")
                } else if let Some(i) = self.choose(hw, &names, None) {
                    self.cfg.extra.push(names[i].clone());
                    self.cfg.extra.sort();
                    changed = true
                }
            }
            41 => {
                if let Some(i) = self.choose(hw, &self.cfg.extra, None) {
                    self.cfg.extra.remove(i);
                    changed = true
                }
            }
            42 => {
                self.events = events();
                self.note("Activity refreshed")
            }
            _ => {}
        }
        if changed {
            if self.cfg.save().is_ok() {
                let a = agent();
                if !a.is_null() {
                    PostMessageW(a, RELOAD, 0, 0);
                }
                self.note("Settings saved")
            } else {
                self.cfg = Settings::load();
                self.note("Could not save settings")
            }
        }
        self.hover = 0;
        InvalidateRect(hw, null(), 0);
    }
}
unsafe fn candidates() -> Vec<String> {
    unsafe extern "system" fn each(h: HWND, p: LPARAM) -> i32 {
        if IsWindowVisible(h) != 0
            && GetWindowTextLengthW(h) > 0
            && GetWindow(h, GW_OWNER).is_null()
        {
            let mut n = 0;
            GetWindowThreadProcessId(h, &mut n);
            (*(p as *mut Vec<u32>)).push(n)
        }
        1
    }
    let mut ids = Vec::<u32>::new();
    EnumWindows(Some(each), (&mut ids as *mut _) as isize);
    let mut out = vec![];
    for pid in ids {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            continue;
        }
        let mut buf = [0u16; 1024];
        let mut n = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(handle, 0, buf.as_mut_ptr(), &mut n);
        CloseHandle(handle);
        if ok != 0 {
            let path = String::from_utf16_lossy(&buf[..n as usize]);
            if !protected(&path.to_lowercase()) {
                out.push(path)
            }
        }
    }
    out.sort();
    out.dedup();
    out
}
unsafe extern "system" fn wnd(hw: HWND, m: u32, a: WPARAM, b: LPARAM) -> LRESULT {
    if m == WM_ERASEBKGND {
        return 1;
    }
    if m == WM_DESTROY {
        PostQuitMessage(0);
        return 0;
    }
    DefWindowProcW(hw, m, a, b)
}
fn main() {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let cls = w!("DuskIdlePanel");
        let snapshot = env::args().nth(1).as_deref() == Some("--render");
        let prior = FindWindowW(cls, null());
        if !snapshot && !prior.is_null() {
            ShowWindow(prior, SW_RESTORE);
            SetForegroundWindow(prior);
            return;
        }
        let mut token = 0;
        let mut gdi: GdiplusStartupInput = zeroed();
        gdi.GdiplusVersion = 1;
        if GdiplusStartup(&mut token, &gdi, null_mut()) != 0 {
            return;
        }
        let mut r: RECT = zeroed();
        SystemParametersInfoW(SPI_GETWORKAREA, 0, (&mut r as *mut RECT).cast(), 0);
        let (rw, rh) = (r.right - r.left, r.bottom - r.top);
        let k = (GetDpiForSystem() as f32 / 96.)
            .min((rh - 34) as f32 / H)
            .min((rw - 34) as f32 / W)
            .max(0.65);
        let mut s = Screen::new(k);
        if snapshot {
            s.cfg = Settings {
                enabled: true,

                extra: vec!["downloads.exe".into(), "chat.exe".into()],

                ..Default::default()
            };
            s.online = true;
            s.plan = "Balanced".into();
            s.state = 0;
            s.events.clear();
            for (i, n) in ["overview", "keep-open"].iter().enumerate() {
                s.tab = i;
                draw::snapshot(&mut s, &format!("{n}.png"), 1.5);
            }
            GdiplusShutdown(token);
            return;
        }
        let mut wc: WNDCLASSW = zeroed();
        wc.lpfnWndProc = Some(wnd);
        wc.hInstance = GetModuleHandleW(null());
        wc.lpszClassName = cls;
        wc.hCursor = LoadCursorW(null_mut(), IDC_ARROW);
        wc.style = CS_DROPSHADOW;
        wc.hIcon = LoadImageW(
            null_mut(),
            wide(&sibling("dusk.ico").to_string_lossy()).as_ptr(),
            IMAGE_ICON,
            0,
            0,
            LR_LOADFROMFILE | LR_DEFAULTSIZE,
        );
        RegisterClassW(&wc);
        let (width, height) = ((W * k).round() as i32, (H * k).round() as i32);
        let hw = CreateWindowExW(
            WS_EX_APPWINDOW,
            cls,
            w!("dusk"),
            WS_POPUP | WS_SYSMENU | WS_MINIMIZEBOX,
            r.left + (rw - width) / 2,
            r.top + (rh - height) / 2,
            width,
            height,
            null_mut(),
            null_mut(),
            wc.hInstance,
            null(),
        );
        if hw.is_null() {
            return;
        }
        DwmSetWindowAttribute(hw, 33, (&2i32 as *const i32).cast(), 4);
        ShowWindow(hw, SW_SHOWNORMAL);
        SetForegroundWindow(hw);
        SetTimer(hw, 1, 1500, None);
        let mut msg: MSG = zeroed();
        let mut pressed = 0;
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            let x = msg.lParam as i16 as f32 / k;
            let y = (msg.lParam >> 16) as i16 as f32 / k;
            match msg.message {
                WM_PAINT => s.paint(hw),
                WM_TIMER => {
                    if IsIconic(hw) == 0 && s.refresh() {
                        InvalidateRect(hw, null(), 0);
                    }
                }
                WM_MOUSEMOVE => {
                    let id = s.get(x, y);
                    SetCursor(LoadCursorW(
                        null_mut(),
                        if id != 0 { IDC_HAND } else { IDC_ARROW },
                    ));
                    if id != s.hover || s.keyboard {
                        s.hover = id;
                        s.keyboard = false;
                        InvalidateRect(hw, null(), 0);
                    }
                }
                WM_LBUTTONDOWN => {
                    pressed = s.get(x, y);
                    if pressed == 0 && y < 66. {
                        ReleaseCapture();
                        SendMessageW(hw, WM_NCLBUTTONDOWN, HTCAPTION as usize, 0);
                    }
                }
                WM_LBUTTONUP => {
                    if pressed == s.get(x, y) && pressed != 0 {
                        s.action(hw, pressed);
                    }
                    pressed = 0;
                }
                WM_KEYDOWN => match msg.wParam as u16 {
                    VK_ESCAPE => {
                        DestroyWindow(hw);
                    }
                    VK_RETURN | VK_SPACE if s.keyboard => {
                        s.action(hw, s.focus);
                    }
                    VK_TAB | VK_LEFT | VK_RIGHT | VK_DOWN | VK_UP if !s.hits.is_empty() => {
                        let rev = GetKeyState(VK_SHIFT as i32) < 0
                            || matches!(msg.wParam as u16, VK_LEFT | VK_UP);
                        let n = s.hits.len();
                        let i = s.hits.iter().position(|h| h.0 == s.focus).map_or(0, |i| {
                            if rev {
                                (i + n - 1) % n
                            } else {
                                (i + 1) % n
                            }
                        });
                        s.focus = s.hits[i].0;
                        s.keyboard = true;
                        s.hover = 0;
                        InvalidateRect(hw, null(), 0);
                    }
                    _ => {}
                },
                _ => {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
        }
        GdiplusShutdown(token);
    }
}
