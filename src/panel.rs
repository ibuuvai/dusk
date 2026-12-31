#![cfg_attr(not(feature = "console"), windows_subsystem = "windows")]
use std::{
    env,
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
        UI::{Controls::Dialogs::*, HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
};
mod choice;
mod draw;
mod idle_plan;
mod settings;
mod view;
use choice::{Choices, Item, Value};
use draw::*;
use settings::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tab {
    Exclusions,
    Preferences,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Action {
    NoAction,
    Minimize,
    ClosePanel,
    Navigate(Tab),
    ToggleDusk,
    SetDelay,
    SetPlan,
    StayAwake,
    SetScope,
    InstallPlan,
    Pick(usize),
    DismissChoices,
    AddApp,
    RemoveApp(usize),
    PreviousPage,
    NextPage,
    FinishPaused,
    EnableDusk,
}
use Action::*;

const APPS_PER_PAGE: usize = 6;
const W: f32 = 648.;
const H: f32 = 486.;
const HEADER: f32 = 52.;
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
fn sibling(file: &str) -> std::path::PathBuf {
    env::current_exe().unwrap().with_file_name(file)
}
fn agent() -> HWND {
    unsafe { FindWindowW(w!("DuskIdleAgent"), null()) }
}
struct Screen {
    tab: Tab,
    choice: Option<Choices>,
    logo: Logo,
    page: usize,
    hits: Vec<(Action, f32, f32, f32, f32)>,
    hover: Action,
    focus: Action,
    keyboard: bool,
    scale: f32,
    cfg: Settings,
    online: bool,
    options: Vec<(String, String)>,
    note: String,
    until: Instant,
}
impl Screen {
    fn new(k: f32, cfg: Settings) -> Self {
        Self {
            tab: Tab::Exclusions,
            choice: None,
            logo: Logo::load(),
            page: 0,
            hits: vec![],
            hover: NoAction,
            focus: NoAction,
            keyboard: false,
            scale: k,
            cfg,
            online: !agent().is_null(),
            options: plans(),
            note: String::new(),
            until: Instant::now(),
        }
    }
    fn hit(&mut self, id: Action, x: f32, y: f32, w: f32, h: f32) -> bool {
        self.hits.push((id, x, y, w, h));
        self.hover == id
    }
    fn get(&self, x: f32, y: f32) -> Action {
        if let Some(menu) = &self.choice {
            return menu.at(x, y).map_or(DismissChoices, Pick);
        }
        self.hits
            .iter()
            .find(|i| x >= i.1 && y >= i.2 && x < i.1 + i.3 && y < i.2 + i.4)
            .map_or(NoAction, |i| i.0)
    }
    fn note(&mut self, s: &str) {
        self.note = s.into();
        self.until = Instant::now() + Duration::from_secs(4);
    }
    fn refresh(&mut self) -> bool {
        let online = !agent().is_null();
        let mut dirty = self.online != online;
        self.online = online;
        // Keep the draft local until the user finishes first-run setup.
        if self.cfg.onboarded {
            let saved = Settings::load();
            dirty |= self.cfg != saved;
            self.cfg = saved;
        }
        if !self.note.is_empty() && Instant::now() >= self.until {
            self.note.clear();
            dirty = true;
        }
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
    fn choose(&mut self, id: Action, items: Vec<Item>, selected: Option<usize>, width: f32) {
        if let Some(&(_, x, y, w, h)) = self.hits.iter().find(|hit| hit.0 == id) {
            self.choice = Some(Choices::new(items, selected, (x, y, w, h), width));
        }
    }

    unsafe fn add_app(&mut self, hw: HWND) {
        let mut names: Vec<_> = candidates()
            .into_iter()
            .map(|path| path.rsplit('\\').next().unwrap_or("").to_lowercase())
            .filter(|name| !self.cfg.extra.contains(name))
            .collect();
        names.sort();
        names.dedup();
        if names.is_empty() {
            let previous = self.cfg.clone();
            if let Some(name) = self.browse(hw) {
                if self.exclude(name) && self.cfg.onboarded {
                    self.save(previous, AddApp);
                }
            }
            return;
        }
        let items = std::iter::once(Item::new("Browse for an app (.exe)…", Value::Browse))
            .chain(
                names
                    .into_iter()
                    .map(|name| Item::new(name.clone(), Value::Exclude(name))),
            )
            .collect();
        self.choose(AddApp, items, None, 246.);
    }

    unsafe fn browse(&mut self, hw: HWND) -> Option<String> {
        match browse_app(hw) {
            Ok(name) => name,
            Err(message) => {
                self.note(message);
                None
            }
        }
    }

    fn exclude(&mut self, name: String) -> bool {
        if self.cfg.extra.contains(&name) {
            self.note("This app is already excluded.");
            return false;
        }
        self.cfg.extra.sort();
        let index = self.cfg.extra.partition_point(|app| app < &name);
        self.cfg.extra.insert(index, name);
        self.page = index / APPS_PER_PAGE;
        true
    }

    fn install_plan(&mut self) -> bool {
        if let Err(error) = idle_plan::install() {
            self.note(&error);
            return false;
        }
        self.cfg.idle = idle_plan::ID.into();
        self.options = plans();
        true
    }

    unsafe fn apply_choice(&mut self, hw: HWND, value: Value) -> bool {
        match value {
            Value::Delay(minutes) => self.cfg.minutes = minutes,
            Value::Plan(id) => self.cfg.idle = id,
            Value::InstallPlan => return self.install_plan(),
            Value::Scope(apps) => {
                if apps && !self.cfg.close_apps
                    && MessageBoxW(hw, w!("Apps outside your keep-open list can close when the timer ends. Save your work before stepping away."),
                        w!("Close apps and games while idle?"), MB_OKCANCEL | MB_ICONINFORMATION) != IDOK {
                    return false;
                }
                self.cfg.close_apps = apps;
            }
            Value::Browse => return self.browse(hw).is_some_and(|name| self.exclude(name)),
            Value::Exclude(name) => return self.exclude(name),
        }
        true
    }

    fn start_agent(&mut self) {
        if Command::new(sibling("dusk.exe"))
            .arg("--tray")
            .spawn()
            .is_ok()
        {
            self.note("Starting dusk…");
        } else {
            self.note("Could not start dusk. Check that dusk.exe is beside the panel.");
        }
    }

    unsafe fn save(&mut self, previous: Settings, action: Action) {
        if self.cfg.save().is_err() {
            self.cfg = previous;
            self.note("Could not save. Check folder permissions.");
            return;
        }
        let helper = agent();
        if helper.is_null() {
            // An edit after “Exit dusk” must leave the tray helper stopped.
            self.online = false;
            if self.cfg.enabled && matches!(action, EnableDusk | ToggleDusk) {
                self.start_agent();
            } else {
                self.note("Settings saved");
            }
        } else if PostMessageW(helper, RELOAD, 0, 0) == 0 {
            self.note("Settings saved. Restart dusk to apply them.");
        } else if !previous.onboarded {
            self.note("Reopen the panel from the crescent icon in your system tray.");
        } else {
            self.note("Settings saved");
        }
    }

    unsafe fn action(&mut self, hw: HWND, id: Action) {
        let mut changed = false;
        let previous = self.cfg.clone();
        let previous_tab = self.tab;
        let finishing = !self.cfg.onboarded && matches!(id, FinishPaused | EnableDusk);
        match id {
            Minimize => {
                ShowWindow(hw, SW_MINIMIZE);
            }
            ClosePanel => {
                DestroyWindow(hw);
                return;
            }
            Navigate(tab) => {
                self.tab = tab;
                self.note.clear();
            }
            ToggleDusk if !self.online => self.start_agent(),
            ToggleDusk => {
                self.cfg.enabled = !self.cfg.enabled;
                changed = true
            }
            SetDelay => {
                let items = TIMES
                    .iter()
                    .map(|&m| Item::new(format!("{m} minutes"), Value::Delay(m)))
                    .collect();
                self.choose(
                    SetDelay,
                    items,
                    TIMES.iter().position(|&m| m == self.cfg.minutes),
                    140.,
                );
            }
            SetPlan => {
                self.options = plans();
                let installed = self.options.iter().any(|(id, _)| id == idle_plan::ID);
                let mut items = vec![Item::new(
                    "Keep current power plan",
                    Value::Plan(String::new()),
                )];
                for (id, name) in &self.options {
                    items.push(Item::new(name.clone(), Value::Plan(id.clone())));
                }
                if !installed {
                    items.push(Item::new(
                        "Install efficient idle plan…",
                        Value::InstallPlan,
                    ));
                }
                let selected = items.iter().position(
                    |item| matches!(&item.value, Value::Plan(id) if id == &self.cfg.idle),
                );
                self.choose(SetPlan, items, selected, 218.);
            }
            SetScope => self.choose(
                SetScope,
                vec![
                    Item::new("Games only", Value::Scope(false)),
                    Item::new("Apps and games", Value::Scope(true)),
                ],
                Some(usize::from(self.cfg.close_apps)),
                164.,
            ),
            InstallPlan => changed = self.install_plan(),
            StayAwake => {
                self.cfg.stay_awake = !self.cfg.stay_awake;
                changed = true;
            }
            Pick(index) => {
                if let Some(choices) = self.choice.take() {
                    if let Some(item) = choices.items.get(index) {
                        changed = self.apply_choice(hw, item.value.clone());
                    }
                }
            }
            DismissChoices => self.choice = None,
            AddApp => self.add_app(hw),
            RemoveApp(index) if index < self.cfg.extra.len() => {
                self.cfg.extra.remove(index);
                changed = true;
            }
            PreviousPage => self.page = self.page.saturating_sub(1),
            NextPage => self.page += 1,
            FinishPaused | EnableDusk if finishing => {
                self.cfg.enabled = id == EnableDusk;
                self.cfg.onboarded = true;
                self.tab = Tab::Exclusions;
                changed = true;
            }
            _ => {}
        }
        if changed && self.cfg.onboarded {
            self.save(previous, id);
        } else if changed {
            self.note.clear();
        }
        if !self.note.is_empty() {
            SetTimer(hw, 1, 4010, None);
        }
        if self.tab != previous_tab
            || finishing
            || matches!(id, PreviousPage | NextPage | RemoveApp(_))
        {
            self.focus = NoAction;
            self.keyboard = false;
        }
        self.hover = NoAction;
        InvalidateRect(hw, null(), 0);
    }
}
unsafe fn browse_app(hw: HWND) -> Result<Option<String>, &'static str> {
    let mut path = vec![0_u16; 32768];
    let mut dialog: OPENFILENAMEW = zeroed();
    dialog.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
    dialog.hwndOwner = hw;
    dialog.lpstrTitle = w!("Choose an app’s .exe file");
    dialog.lpstrFilter = w!("App executables (*.exe)\0*.exe\0");
    dialog.lpstrFile = path.as_mut_ptr();
    dialog.nMaxFile = path.len() as u32;
    dialog.Flags = OFN_FILEMUSTEXIST | OFN_EXPLORER | OFN_NOCHANGEDIR | OFN_HIDEREADONLY;
    if GetOpenFileNameW(&mut dialog) == 0 {
        return if CommDlgExtendedError() == 0 {
            Ok(None)
        } else {
            Err("Could not open the file picker.")
        };
    }
    let len = path.iter().position(|&c| c == 0).unwrap_or(path.len());
    let chosen = String::from_utf16_lossy(&path[..len]).to_lowercase();
    let name = chosen.rsplit('\\').next().unwrap_or("");
    if name.len() >= 260 || !name.ends_with(".exe") {
        return Err("Choose an executable ending in .exe.");
    }
    if protected(&chosen) {
        return Err("This program is already protected.");
    }
    Ok(Some(name.to_owned()))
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
    if m == WM_ACTIVATE && a as u16 != WA_INACTIVE as u16 {
        PostMessageW(hw, WM_APP, 0, 0);
    }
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
    if env::args().nth(1).as_deref() == Some("--install-idle-plan") {
        let result = idle_plan::install().and_then(|()| {
            let mut settings = Settings::load();
            settings.idle = idle_plan::ID.into();
            settings.save().map_err(|error| error.to_string())
        });
        std::process::exit(i32::from(result.is_err()));
    }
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
        let mut s = Screen::new(
            k,
            if snapshot {
                Settings::default()
            } else {
                Settings::load()
            },
        );
        if snapshot {
            s.online = true;
            draw::snapshot(&mut s, "onboarding.png", 1.5);
            s.cfg.onboarded = true;
            s.cfg.enabled = true;
            s.cfg.extra = [
                "aerolith.exe",
                "emberquest.exe",
                "moonharbor.exe",
                "starlight.exe",
            ]
            .map(str::to_owned)
            .into();
            for (tab, name) in [
                (Tab::Preferences, "settings.png"),
                (Tab::Exclusions, "keep-open.png"),
            ] {
                s.tab = tab;
                draw::snapshot(&mut s, name, 1.5);
            }
            s.tab = Tab::Preferences;
            // Render the settings page once to populate its anchor geometry.
            draw::snapshot(&mut s, "settings.png", 1.5);
            s.choose(
                SetDelay,
                TIMES
                    .iter()
                    .map(|&m| Item::new(format!("{m} minutes"), Value::Delay(m)))
                    .collect(),
                Some(4),
                140.,
            );
            draw::snapshot(&mut s, "dropdown.png", 1.5);
            drop(s);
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
        let mut msg: MSG = zeroed();
        let mut pressed = NoAction;
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            let x = msg.lParam as i16 as f32 / k;
            let y = (msg.lParam >> 16) as i16 as f32 / k;
            match msg.message {
                WM_PAINT => s.paint(hw),
                WM_APP | WM_TIMER => {
                    if msg.message == WM_TIMER {
                        KillTimer(hw, 1);
                    }
                    if s.refresh() {
                        InvalidateRect(hw, null(), 0);
                    }
                }
                WM_MOUSEMOVE => {
                    let id = s.get(x, y);
                    SetCursor(LoadCursorW(
                        null_mut(),
                        if matches!(id, NoAction | DismissChoices) {
                            IDC_ARROW
                        } else {
                            IDC_HAND
                        },
                    ));
                    if id != s.hover || s.keyboard {
                        s.hover = id;
                        s.keyboard = false;
                        InvalidateRect(hw, null(), 0);
                    }
                }
                WM_LBUTTONDOWN => {
                    pressed = s.get(x, y);
                    if pressed == NoAction && y < HEADER {
                        ReleaseCapture();
                        SendMessageW(hw, WM_NCLBUTTONDOWN, HTCAPTION as usize, 0);
                    }
                }
                WM_LBUTTONUP => {
                    if pressed == s.get(x, y) && pressed != NoAction {
                        s.action(hw, pressed);
                    }
                    pressed = NoAction;
                }
                WM_MOUSEWHEEL if s.choice.is_some() => {
                    if let Some(choices) = &mut s.choice {
                        let wheel = (msg.wParam >> 16) as i16;
                        if wheel != 0 {
                            choices.follow(if wheel > 0 { -2 } else { 2 });
                            s.hover = NoAction;
                            s.keyboard = true;
                            InvalidateRect(hw, null(), 0);
                        }
                    }
                }
                WM_CHAR if s.choice.is_some() => {
                    if let (Some(choices), Some(letter)) =
                        (&mut s.choice, char::from_u32(msg.wParam as u32))
                    {
                        if letter.is_alphanumeric() {
                            choices.search(letter);
                            s.hover = NoAction;
                            s.keyboard = true;
                            InvalidateRect(hw, null(), 0);
                        }
                    }
                }
                WM_KEYDOWN if s.choice.is_some() => {
                    let key = msg.wParam as u16;
                    s.keyboard = true;
                    s.hover = NoAction;
                    let choice = s.choice.as_mut().unwrap();
                    match key {
                        VK_ESCAPE | VK_TAB => s.choice = None,
                        VK_UP => choice.follow(-1),
                        VK_DOWN => choice.follow(1),
                        VK_PRIOR => choice.follow(-7),
                        VK_NEXT => choice.follow(7),
                        VK_HOME => choice.jump(false),
                        VK_END => choice.jump(true),
                        VK_RETURN | VK_SPACE => {
                            let index = choice.cursor;
                            s.action(hw, Pick(index));
                        }
                        _ => {
                            TranslateMessage(&msg);
                        }
                    }
                    InvalidateRect(hw, null(), 0);
                }
                WM_KEYDOWN => match msg.wParam as u16 {
                    VK_ESCAPE => {
                        DestroyWindow(hw);
                    }
                    VK_RETURN | VK_SPACE
                        if s.keyboard
                            && s.hits.iter().any(|h| h.0 == s.focus)
                            && (msg.lParam & (1 << 30)) == 0 =>
                    {
                        s.action(hw, s.focus);
                    }
                    VK_TAB | VK_LEFT | VK_RIGHT | VK_DOWN | VK_UP if !s.hits.is_empty() => {
                        let rev = GetKeyState(VK_SHIFT as i32) < 0
                            || matches!(msg.wParam as u16, VK_LEFT | VK_UP);
                        let n = s.hits.len();
                        let i = s.hits.iter().position(|h| h.0 == s.focus).map_or(
                            if rev { n - 1 } else { 0 },
                            |i| {
                                if rev {
                                    (i + n - 1) % n
                                } else {
                                    (i + 1) % n
                                }
                            },
                        );
                        s.focus = s.hits[i].0;
                        s.keyboard = true;
                        s.hover = NoAction;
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
        drop(s);
        GdiplusShutdown(token);
    }
}
