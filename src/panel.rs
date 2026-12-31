#![cfg_attr(not(feature = "console"), windows_subsystem = "windows")]

use std::{
    collections::HashMap,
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
        System::LibraryLoader::GetModuleHandleW,
        UI::{Controls::Dialogs::*, HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
};

mod apps;
mod choice;
mod draw;
mod idle_plan;
mod launchers;
mod picker;
mod settings;
mod view;

use apps::{AppEntry, IconCache};
use choice::{Choices, Item, Value};
use draw::*;
use launchers::is_launcher_or_helper;
use picker::{AppPicker, PickerHit};
use settings::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tab {
    Exclusions,
    Preferences,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Action {
    Idle,
    Minimize,
    ClosePanel,
    Navigate(Tab),
    ToggleDusk,
    SetDelay,
    SetNormalPlan,
    SetPlan,
    DisableSleep,
    StayAwake,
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

const APPS_PER_PAGE: usize = 5;
const W: f32 = 648.;
const H: f32 = 486.;
const HEADER: f32 = 52.;

pub fn wide(s: &str) -> Vec<u16> {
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
    picker: Option<AppPicker>,
    picker_hover: Option<PickerHit>,
    logo: Logo,
    icons: IconCache,
    catalog: HashMap<String, AppEntry>,
    page: usize,
    hits: Vec<(Action, f32, f32, f32, f32)>,
    hover: Action,
    focus: Action,
    keyboard: bool,
    scale: f32,
    cfg: Settings,
    online: bool,
    options: Vec<(String, String)>,
    active_plan: String,
    sleep_minutes: Option<u32>,
    note: String,
    until: Instant,
}

impl Screen {
    fn new(k: f32, cfg: Settings) -> Self {
        idle_plan::migrate_legacy_name();
        let discovered = unsafe { apps::discover_all() };
        let catalog: HashMap<String, AppEntry> =
            discovered.into_iter().map(|a| (a.exe.clone(), a)).collect();
        let active_plan = active().map(|g| key(&g)).unwrap_or_default();
        let sleep_minutes = idle_plan::active_sleep_timeout_minutes();
        Self {
            tab: Tab::Exclusions,
            choice: None,
            picker: None,
            picker_hover: None,
            logo: Logo::load(),
            icons: IconCache::new(),
            catalog,
            page: 0,
            hits: vec![],
            hover: Idle,
            focus: Idle,
            keyboard: false,
            scale: k,
            cfg,
            online: !agent().is_null(),
            options: plans(),
            active_plan,
            sleep_minutes,
            note: String::new(),
            until: Instant::now(),
        }
    }

    pub fn resolve_icon_path(&self, item: &Exclusion) -> String {
        if let Some(app) = self.catalog.get(&item.exe) {
            let src = app.icon_source();
            if !src.is_empty() && std::path::Path::new(src).is_file() {
                return src.to_owned();
            }
        }
        if !item.path.is_empty() && std::path::Path::new(&item.path).is_file() {
            return item.path.clone();
        }
        String::new()
    }

    pub fn resolve_display_name(&self, item: &Exclusion) -> String {
        if !item.name.is_empty() {
            return item.name.clone();
        }
        if let Some(app) = self.catalog.get(&item.exe) {
            return app.name.clone();
        }
        item.exe.clone()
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
            .map_or(Idle, |i| i.0)
    }

    fn note(&mut self, s: &str) {
        self.note = s.into();
        self.until = Instant::now() + Duration::from_secs(4);
    }

    fn refresh_power_state(&mut self) -> bool {
        let next_plan = active().map(|g| key(&g)).unwrap_or_default();
        let next_sleep = idle_plan::active_sleep_timeout_minutes();
        let next_options = plans();
        let changed = self.active_plan != next_plan
            || self.sleep_minutes != next_sleep
            || self.options != next_options;
        self.active_plan = next_plan;
        self.sleep_minutes = next_sleep;
        self.options = next_options;
        changed
    }

    fn refresh(&mut self) -> bool {
        let online = !agent().is_null();
        let mut dirty = self.online != online;
        self.online = online;
        dirty |= self.refresh_power_state();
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

    unsafe fn open_picker(&mut self) {
        let discovered = apps::discover_all();
        self.catalog = discovered
            .iter()
            .cloned()
            .map(|a| (a.exe.clone(), a))
            .collect();
        self.picker = Some(AppPicker::new(discovered));
        self.picker_hover = None;
        self.choice = None;
        self.hover = Idle;
    }

    unsafe fn handle_picker_click(&mut self, hw: HWND, hit: PickerHit) {
        let previous = self.cfg.clone();
        let mut changed = false;
        match hit {
            PickerHit::Backdrop | PickerHit::Close | PickerHit::Done => {
                self.picker = None;
                self.picker_hover = None;
            }
            PickerHit::ClearSearch => {
                if let Some(p) = &mut self.picker {
                    p.clear_query();
                }
            }
            PickerHit::Filter(filter) => {
                if let Some(p) = &mut self.picker {
                    p.set_filter(filter);
                }
            }
            PickerHit::Row(idx) => {
                let entry = self
                    .picker
                    .as_ref()
                    .and_then(|p| p.selected_entry(idx).cloned());
                if let Some(app) = entry {
                    let icon = app.icon_source().to_owned();
                    changed = self.toggle_exclusion(Exclusion::new(app.exe, app.name, icon));
                }
            }
            PickerHit::Browse => {
                if let Some(entry) = self.browse(hw) {
                    if self.add_exclusion(entry) {
                        changed = true;
                    }
                    self.picker = None;
                    self.picker_hover = None;
                }
            }
            PickerHit::ModalBody => {}
        }
        if changed && self.cfg.onboarded {
            self.save(previous, AddApp);
        }
        if !self.note.is_empty() {
            SetTimer(hw, 1, 4010, None);
        }
        InvalidateRect(hw, null(), 0);
    }

    unsafe fn browse(&mut self, hw: HWND) -> Option<Exclusion> {
        match browse_app(hw) {
            Ok(entry) => entry,
            Err(message) => {
                self.note(message);
                None
            }
        }
    }

    fn toggle_exclusion(&mut self, entry: Exclusion) -> bool {
        if let Some(pos) = self.cfg.extra.iter().position(|e| e.exe == entry.exe) {
            self.cfg.extra.remove(pos);
            true
        } else {
            self.add_exclusion(entry)
        }
    }

    fn add_exclusion(&mut self, entry: Exclusion) -> bool {
        if self.cfg.has_exe(&entry.exe) {
            self.note("This app is already excluded.");
            return false;
        }
        self.cfg.extra.sort_by(|a, b| {
            a.display_name()
                .to_lowercase()
                .cmp(&b.display_name().to_lowercase())
        });
        let key = entry.display_name().to_lowercase();
        let index = self
            .cfg
            .extra
            .partition_point(|app| app.display_name().to_lowercase() < key);
        self.cfg.extra.insert(index, entry);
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

    fn apply_choice(&mut self, value: Value) -> bool {
        match value {
            Value::Delay(minutes) => self.cfg.minutes = minutes,
            Value::NormalPlan(id) => {
                if let Err(error) = idle_plan::set_active_plan(&id) {
                    self.note(&error);
                } else {
                    self.refresh_power_state();
                    self.note("Switched normal power plan");
                }
                return false;
            }
            Value::Plan(id) => self.cfg.idle = id,
            Value::InstallPlan => return self.install_plan(),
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
            // An edit after "Exit dusk" must leave the tray helper stopped.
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
                changed = true;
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
            SetNormalPlan => {
                self.refresh_power_state();
                let mut items: Vec<Item> = self
                    .options
                    .iter()
                    .filter(|(id, _)| id != idle_plan::ID || self.options.len() == 1)
                    .map(|(id, name)| Item::new(name.clone(), Value::NormalPlan(id.clone())))
                    .collect();
                if items.is_empty() {
                    items = self
                        .options
                        .iter()
                        .map(|(id, name)| Item::new(name.clone(), Value::NormalPlan(id.clone())))
                        .collect();
                }
                let selected = items.iter().position(
                    |item| matches!(&item.value, Value::NormalPlan(id) if id == &self.active_plan),
                );
                self.choose(SetNormalPlan, items, selected, 218.);
            }
            SetPlan => {
                self.refresh_power_state();
                let installed = self.options.iter().any(|(id, _)| id == idle_plan::ID);
                let mut items = vec![Item::new(
                    "Keep current power plan",
                    Value::Plan(String::new()),
                )];
                for (id, name) in &self.options {
                    items.push(Item::new(name.clone(), Value::Plan(id.clone())));
                }
                if !installed {
                    items.push(Item::new("Install dusk power plan…", Value::InstallPlan));
                }
                let selected = items.iter().position(
                    |item| matches!(&item.value, Value::Plan(id) if id == &self.cfg.idle),
                );
                self.choose(SetPlan, items, selected, 218.);
            }
            DisableSleep => match idle_plan::disable_active_sleep() {
                Ok(()) => {
                    self.refresh_power_state();
                    self.note("Automatic sleep turned off on your active power plan");
                }
                Err(error) => self.note(&error),
            },
            InstallPlan => changed = self.install_plan(),
            StayAwake => {
                self.cfg.stay_awake = !self.cfg.stay_awake;
                changed = true;
            }
            Pick(index) => {
                if let Some(choices) = self.choice.take() {
                    if let Some(item) = choices.items.get(index) {
                        changed = self.apply_choice(item.value.clone());
                    }
                }
            }
            DismissChoices => self.choice = None,
            AddApp => self.open_picker(),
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
            self.focus = Idle;
            self.keyboard = false;
        }
        self.hover = Idle;
        InvalidateRect(hw, null(), 0);
    }
}

unsafe fn browse_app(hw: HWND) -> Result<Option<Exclusion>, &'static str> {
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
    let chosen = String::from_utf16_lossy(&path[..len]);
    let lower = chosen.to_lowercase();
    let name = lower.rsplit('\\').next().unwrap_or("");
    if name.len() >= 260 || !name.ends_with(".exe") {
        return Err("Choose an executable ending in .exe.");
    }
    if protected(&lower) || is_launcher_or_helper(&lower) {
        return Err("This app is already kept open automatically.");
    }
    let display = apps::friendly_name(&chosen);
    Ok(Some(Exclusion::new(name, display, chosen)))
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

unsafe fn pick_real_sample_exclusions(catalog: &HashMap<String, AppEntry>) -> Vec<Exclusion> {
    let preferred = [
        "chrome.exe",
        "discord.exe",
        "spotify.exe",
        "code.exe",
        "cs2.exe",
        "cyberpunk2077.exe",
        "valorant-win64-shipping.exe",
        "overwatch.exe",
        "dota2.exe",
        "firefox.exe",
        "obs64.exe",
        "vlc.exe",
    ];
    let mut chosen = Vec::new();
    for exe in preferred {
        if let Some(app) = catalog.get(exe) {
            chosen.push(Exclusion::new(
                app.exe.clone(),
                app.name.clone(),
                app.icon_source().to_owned(),
            ));
            if chosen.len() == 4 {
                return chosen;
            }
        }
    }
    let mut fallback: Vec<&AppEntry> = catalog.values().collect();
    fallback.sort_by_key(|a| a.name.to_lowercase());
    for app in fallback {
        if !chosen.iter().any(|e| e.exe == app.exe) {
            chosen.push(Exclusion::new(
                app.exe.clone(),
                app.name.clone(),
                app.icon_source().to_owned(),
            ));
            if chosen.len() == 4 {
                break;
            }
        }
    }
    chosen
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
            if s.options.iter().any(|(id, _)| id == idle_plan::ID) {
                s.cfg.idle = idle_plan::ID.into();
            }
            draw::snapshot(&mut s, "onboarding.png", 1.5);
            s.cfg.onboarded = true;
            s.cfg.enabled = true;
            s.cfg.extra = pick_real_sample_exclusions(&s.catalog);
            for (tab, name) in [
                (Tab::Preferences, "settings.png"),
                (Tab::Exclusions, "keep-open.png"),
            ] {
                s.tab = tab;
                draw::snapshot(&mut s, name, 1.5);
            }
            s.open_picker();
            draw::snapshot(&mut s, "add-app.png", 1.5);
            s.picker = None;

            s.tab = Tab::Preferences;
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
        let mut pressed = Idle;
        let mut picker_pressed: Option<PickerHit> = None;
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
                WM_MOUSEMOVE if s.picker.is_some() => {
                    let hit = s.picker.as_ref().unwrap().hit(x, y);
                    let interactive = !matches!(hit, PickerHit::Backdrop | PickerHit::ModalBody);
                    SetCursor(LoadCursorW(
                        null_mut(),
                        if interactive { IDC_HAND } else { IDC_ARROW },
                    ));
                    if s.picker_hover != Some(hit) || s.keyboard {
                        s.picker_hover = Some(hit);
                        s.keyboard = false;
                        InvalidateRect(hw, null(), 0);
                    }
                }
                WM_LBUTTONDOWN if s.picker.is_some() => {
                    picker_pressed = Some(s.picker.as_ref().unwrap().hit(x, y));
                }
                WM_LBUTTONUP if s.picker.is_some() => {
                    let hit = s.picker.as_ref().unwrap().hit(x, y);
                    if picker_pressed == Some(hit) {
                        s.handle_picker_click(hw, hit);
                    }
                    picker_pressed = None;
                }
                WM_MOUSEWHEEL if s.picker.is_some() => {
                    let wheel = (msg.wParam >> 16) as i16;
                    if wheel != 0 {
                        if let Some(p) = &mut s.picker {
                            p.scroll_by(if wheel > 0 { -2 } else { 2 });
                            InvalidateRect(hw, null(), 0);
                        }
                    }
                }
                WM_CHAR if s.picker.is_some() => {
                    if let Some(ch) = char::from_u32(msg.wParam as u32) {
                        if ch == '\x08' {
                            if let Some(p) = &mut s.picker {
                                p.backspace();
                            }
                            InvalidateRect(hw, null(), 0);
                        } else if !ch.is_control() {
                            if let Some(p) = &mut s.picker {
                                p.push_char(ch);
                            }
                            InvalidateRect(hw, null(), 0);
                        }
                    }
                }
                WM_KEYDOWN if s.picker.is_some() => {
                    let key = msg.wParam as u16;
                    match key {
                        VK_ESCAPE => {
                            s.picker = None;
                            s.picker_hover = None;
                            InvalidateRect(hw, null(), 0);
                        }
                        VK_UP => {
                            s.keyboard = true;
                            s.picker_hover = None;
                            if let Some(p) = &mut s.picker {
                                p.move_cursor(-1);
                            }
                            InvalidateRect(hw, null(), 0);
                        }
                        VK_DOWN => {
                            s.keyboard = true;
                            s.picker_hover = None;
                            if let Some(p) = &mut s.picker {
                                p.move_cursor(1);
                            }
                            InvalidateRect(hw, null(), 0);
                        }
                        VK_PRIOR => {
                            s.keyboard = true;
                            if let Some(p) = &mut s.picker {
                                p.move_cursor(-5);
                            }
                            InvalidateRect(hw, null(), 0);
                        }
                        VK_NEXT => {
                            s.keyboard = true;
                            if let Some(p) = &mut s.picker {
                                p.move_cursor(5);
                            }
                            InvalidateRect(hw, null(), 0);
                        }
                        VK_RETURN => {
                            let entry = s.picker.as_ref().and_then(|p| p.cursor_entry().cloned());
                            if let Some(app) = entry {
                                let previous = s.cfg.clone();
                                let icon = app.icon_source().to_owned();
                                if s.toggle_exclusion(Exclusion::new(app.exe, app.name, icon))
                                    && s.cfg.onboarded
                                {
                                    s.save(previous, AddApp);
                                }
                                InvalidateRect(hw, null(), 0);
                            }
                        }
                        _ => {
                            TranslateMessage(&msg);
                        }
                    }
                }
                WM_MOUSEMOVE => {
                    let id = s.get(x, y);
                    SetCursor(LoadCursorW(
                        null_mut(),
                        if matches!(id, Idle | DismissChoices) {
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
                    if pressed == Idle && y < HEADER {
                        ReleaseCapture();
                        SendMessageW(hw, WM_NCLBUTTONDOWN, HTCAPTION as usize, 0);
                    }
                }
                WM_LBUTTONUP => {
                    if pressed == s.get(x, y) && pressed != Idle {
                        s.action(hw, pressed);
                    }
                    pressed = Idle;
                }
                WM_MOUSEWHEEL if s.choice.is_some() => {
                    if let Some(choices) = &mut s.choice {
                        let wheel = (msg.wParam >> 16) as i16;
                        if wheel != 0 {
                            choices.follow(if wheel > 0 { -2 } else { 2 });
                            s.hover = Idle;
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
                            s.hover = Idle;
                            s.keyboard = true;
                            InvalidateRect(hw, null(), 0);
                        }
                    }
                }
                WM_KEYDOWN if s.choice.is_some() => {
                    let key = msg.wParam as u16;
                    s.keyboard = true;
                    s.hover = Idle;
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
                        s.hover = Idle;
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
