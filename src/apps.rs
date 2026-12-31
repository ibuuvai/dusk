//! Real app discovery (running windows, installed apps, and all major game launchers),
//! PE display name extraction, and crisp HiDPI Windows icon extraction.

use crate::launchers::is_launcher_or_helper;
use crate::settings::protected;
use crate::wide;
use serde_json::Value;
use std::{
    collections::HashMap,
    env,
    fs::{self, File},
    io::{BufRead, BufReader, Read},
    mem::{size_of, zeroed},
    path::{Path, PathBuf},
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::{
        Gdi::*,
        GdiPlus::{
            BitmapData, GdipBitmapLockBits, GdipBitmapUnlockBits, GdipCreateBitmapFromHICON,
            GdipCreateBitmapFromScan0, GdipDisposeImage, GpBitmap, ImageLockModeWrite, Rect,
        },
    },
    Storage::FileSystem::*,
    System::{
        Diagnostics::ToolHelp::*, Registry::*, RemoteDesktop::ProcessIdToSessionId, Threading::*,
    },
    UI::{Shell::*, WindowsAndMessaging::*},
};

const DATA_LIMIT: u64 = 2 * 1024 * 1024;
const PIXEL_FORMAT_32BPP_ARGB: i32 = 0x26200a;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppSource {
    Running,
    Steam,
    Epic,
    Riot,
    Gog,
    Ubisoft,
    Ea,
    BattleNet,
    Xbox,
    Rockstar,
    Installed,
}

impl AppSource {
    pub fn label(self) -> &'static str {
        match self {
            Self::Running => "Running",
            Self::Steam => "Steam",
            Self::Epic => "Epic Games",
            Self::Riot => "Riot",
            Self::Gog => "GOG",
            Self::Ubisoft => "Ubisoft",
            Self::Ea => "EA",
            Self::BattleNet => "Battle.net",
            Self::Xbox => "Xbox",
            Self::Rockstar => "Rockstar",
            Self::Installed => "Installed",
        }
    }

    fn priority(self) -> u8 {
        match self {
            Self::Running => 10,
            Self::Steam
            | Self::Epic
            | Self::Riot
            | Self::Gog
            | Self::Ubisoft
            | Self::Ea
            | Self::BattleNet
            | Self::Xbox
            | Self::Rockstar => 8,
            Self::Installed => 4,
        }
    }
}

#[derive(Clone, Debug)]
pub struct AppEntry {
    pub exe: String,
    pub name: String,
    pub path: String,
    pub icon_path: String,
    pub source: AppSource,
    pub running: bool,
}

impl AppEntry {
    pub fn icon_source(&self) -> &str {
        if !self.icon_path.is_empty() {
            &self.icon_path
        } else {
            &self.path
        }
    }
}

/// Cache of extracted real Windows app icons as GDI+ bitmaps.
pub struct IconCache {
    bitmaps: HashMap<String, *mut GpBitmap>,
}

impl IconCache {
    pub fn new() -> Self {
        Self {
            bitmaps: HashMap::new(),
        }
    }

    pub fn get(&mut self, path: &str) -> *mut GpBitmap {
        if path.is_empty() {
            return null_mut();
        }
        let key = path.to_lowercase();
        if let Some(&bmp) = self.bitmaps.get(&key) {
            return bmp;
        }
        let bmp = unsafe { extract_icon_bitmap(path) };
        self.bitmaps.insert(key, bmp);
        bmp
    }
}

impl Drop for IconCache {
    fn drop(&mut self) {
        for &bmp in self.bitmaps.values() {
            if !bmp.is_null() {
                unsafe {
                    GdipDisposeImage(bmp.cast());
                }
            }
        }
    }
}

unsafe fn extract_icon_bitmap(path: &str) -> *mut GpBitmap {
    if !Path::new(path).is_file() {
        return null_mut();
    }
    let wpath = wide(path);
    let mut hicon: HICON = null_mut();
    let count = PrivateExtractIconsW(wpath.as_ptr(), 0, 48, 48, &mut hicon, null_mut(), 1, 0);
    if count == 0 || hicon.is_null() {
        let mut shfi: SHFILEINFOW = zeroed();
        let res = SHGetFileInfoW(
            wpath.as_ptr(),
            0,
            &mut shfi,
            size_of::<SHFILEINFOW>() as u32,
            SHGFI_ICON | SHGFI_LARGEICON,
        );
        if res != 0 && !shfi.hIcon.is_null() {
            hicon = shfi.hIcon;
        }
    }
    if hicon.is_null() {
        return null_mut();
    }
    let bitmap = hicon_to_bitmap(hicon);
    DestroyIcon(hicon);
    bitmap
}

/// Convert an HICON into a GDI+-owned 32-bit ARGB bitmap with full alpha transparency.
unsafe fn hicon_to_bitmap(hicon: HICON) -> *mut GpBitmap {
    let mut info: ICONINFO = zeroed();
    if GetIconInfo(hicon, &mut info) == 0 {
        let mut bmp = null_mut();
        GdipCreateBitmapFromHICON(hicon, &mut bmp);
        return bmp;
    }

    let result = if info.hbmColor.is_null() {
        let mut bmp = null_mut();
        GdipCreateBitmapFromHICON(hicon, &mut bmp);
        bmp
    } else {
        let mut bm: BITMAP = zeroed();
        if GetObjectW(
            info.hbmColor,
            size_of::<BITMAP>() as i32,
            (&mut bm as *mut BITMAP).cast(),
        ) == 0
            || bm.bmWidth <= 0
            || bm.bmHeight <= 0
            || bm.bmWidth > 512
            || bm.bmHeight > 512
        {
            let mut bmp = null_mut();
            GdipCreateBitmapFromHICON(hicon, &mut bmp);
            bmp
        } else {
            let (w, h) = (bm.bmWidth, bm.bmHeight);
            let count = (w as usize) * (h as usize);
            let mut pixels = vec![0u32; count];
            let mut bmi: BITMAPINFO = zeroed();
            bmi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
            bmi.bmiHeader.biWidth = w;
            bmi.bmiHeader.biHeight = -h; // top-down
            bmi.bmiHeader.biPlanes = 1;
            bmi.bmiHeader.biBitCount = 32;
            bmi.bmiHeader.biCompression = BI_RGB;

            let hdc = CreateCompatibleDC(null_mut());
            let ok = GetDIBits(
                hdc,
                info.hbmColor,
                0,
                h as u32,
                pixels.as_mut_ptr().cast(),
                &mut bmi,
                DIB_RGB_COLORS,
            );
            if ok != 0 {
                let has_alpha = pixels.iter().any(|&px| (px >> 24) != 0);
                if !has_alpha && !info.hbmMask.is_null() {
                    let mut mask = vec![0u32; count];
                    if GetDIBits(
                        hdc,
                        info.hbmMask,
                        0,
                        h as u32,
                        mask.as_mut_ptr().cast(),
                        &mut bmi,
                        DIB_RGB_COLORS,
                    ) != 0
                    {
                        for (px, m) in pixels.iter_mut().zip(mask.iter()) {
                            if (m & 0x00ff_ffff) == 0 {
                                *px |= 0xff00_0000;
                            } else {
                                *px = 0;
                            }
                        }
                    } else {
                        for px in &mut pixels {
                            *px |= 0xff00_0000;
                        }
                    }
                }
            }
            DeleteDC(hdc);

            let mut bmp: *mut GpBitmap = null_mut();
            if ok != 0
                && GdipCreateBitmapFromScan0(w, h, 0, PIXEL_FORMAT_32BPP_ARGB, null(), &mut bmp)
                    == 0
                && !bmp.is_null()
            {
                let rect = Rect {
                    X: 0,
                    Y: 0,
                    Width: w,
                    Height: h,
                };
                let mut locked: BitmapData = zeroed();
                if GdipBitmapLockBits(
                    bmp,
                    &rect,
                    ImageLockModeWrite as u32,
                    PIXEL_FORMAT_32BPP_ARGB,
                    &mut locked,
                ) == 0
                {
                    let stride = locked.Stride.unsigned_abs() as usize;
                    let row_bytes = (w as usize) * 4;
                    let dst_base = locked.Scan0 as *mut u8;
                    for y in 0..(h as usize) {
                        let src = pixels[y * (w as usize)..].as_ptr() as *const u8;
                        let dst = dst_base.add(y * stride);
                        std::ptr::copy_nonoverlapping(src, dst, row_bytes);
                    }
                    GdipBitmapUnlockBits(bmp, &mut locked);
                }
                bmp
            } else {
                let mut fallback = null_mut();
                GdipCreateBitmapFromHICON(hicon, &mut fallback);
                fallback
            }
        }
    };

    if !info.hbmColor.is_null() {
        DeleteObject(info.hbmColor);
    }
    if !info.hbmMask.is_null() {
        DeleteObject(info.hbmMask);
    }
    result
}

/// Extract a friendly display name from an executable's PE Version Resource,
/// falling back to a prettified filename.
pub fn friendly_name(path: &str) -> String {
    if let Some(name) = unsafe { pe_version_name(path) } {
        return name;
    }
    prettify_exe_name(path)
}

pub fn prettify_exe_name(path: &str) -> String {
    let file = path.rsplit('\\').next().unwrap_or(path);
    let stem = file
        .strip_suffix(".exe")
        .or_else(|| file.strip_suffix(".EXE"))
        .unwrap_or(file);
    let mut out = String::new();
    for word in stem.split(['_', '-']).filter(|w| !w.is_empty()) {
        if matches!(
            word.to_ascii_lowercase().as_str(),
            "win64" | "win32" | "shipping" | "x64" | "x86"
        ) && !out.is_empty()
        {
            continue;
        }
        if !out.is_empty() {
            out.push(' ');
        }
        let mut chars = word.chars();
        if let Some(first) = chars.next() {
            if word.chars().all(|c| !c.is_uppercase()) {
                out.extend(first.to_uppercase());
                out.push_str(chars.as_str());
            } else {
                out.push_str(word);
            }
        }
    }
    if out.is_empty() {
        stem.to_owned()
    } else {
        out
    }
}

unsafe fn pe_version_name(path: &str) -> Option<String> {
    let wpath = wide(path);
    let mut handle = 0u32;
    let size = GetFileVersionInfoSizeW(wpath.as_ptr(), &mut handle);
    if size == 0 || size > 1024 * 1024 {
        return None;
    }
    let mut data = vec![0u8; size as usize];
    if GetFileVersionInfoW(wpath.as_ptr(), 0, size, data.as_mut_ptr().cast()) == 0 {
        return None;
    }

    let mut translations: Vec<(u16, u16)> = Vec::new();
    let mut ptr: *mut std::ffi::c_void = null_mut();
    let mut len = 0u32;
    if VerQueryValueW(
        data.as_ptr().cast(),
        wide(r"\VarFileInfo\Translation").as_ptr(),
        &mut ptr,
        &mut len,
    ) != 0
        && !ptr.is_null()
        && len >= 4
    {
        let pairs = std::slice::from_raw_parts(ptr as *const u16, (len / 2) as usize);
        for chunk in pairs.as_chunks::<2>().0 {
            translations.push((chunk[0], chunk[1]));
        }
    }
    translations.push((0x0409, 0x04b0));
    translations.push((0x0409, 0x04e4));
    translations.push((0x0000, 0x04b0));

    for field in ["FileDescription", "ProductName"] {
        for &(lang, cp) in &translations {
            let query = format!(r"\StringFileInfo\{lang:04x}{cp:04x}\{field}");
            let mut vptr: *mut std::ffi::c_void = null_mut();
            let mut vlen = 0u32;
            if VerQueryValueW(
                data.as_ptr().cast(),
                wide(&query).as_ptr(),
                &mut vptr,
                &mut vlen,
            ) != 0
                && !vptr.is_null()
                && vlen > 1
            {
                let slice = std::slice::from_raw_parts(vptr as *const u16, vlen as usize);
                let end = slice.iter().position(|&c| c == 0).unwrap_or(slice.len());
                let candidate = String::from_utf16_lossy(&slice[..end]).trim().to_owned();
                if is_good_display_name(&candidate) {
                    return Some(candidate);
                }
            }
        }
    }
    None
}

fn is_good_display_name(name: &str) -> bool {
    if name.len() < 2 || name.len() > 80 {
        return false;
    }
    let lower = name.to_ascii_lowercase();
    !matches!(
        lower.as_str(),
        "application"
            | "bootstrap"
            | "bootstrapper"
            | "game"
            | "launcher"
            | "electron"
            | "unrealgame"
            | "unrealengine"
            | "unityplayer"
            | "nwjs"
            | "chromium"
            | "todo: <file description>"
            | "todo: <product name>"
    ) && !lower.ends_with(".exe")
}

/// Check whether a Windows PE executable targets the Windows GUI subsystem (not a CLI worker).
fn is_gui_subsystem(path: &str) -> bool {
    let Ok(mut file) = File::open(path) else {
        return false;
    };
    let mut header = [0u8; 64];
    if file.read_exact(&mut header).is_err() || &header[0..2] != b"MZ" {
        return false;
    }
    let pe_offset = u32::from_le_bytes([header[60], header[61], header[62], header[63]]) as u64;
    if pe_offset > 65536 {
        return false;
    }
    use std::io::{Seek, SeekFrom};
    if file.seek(SeekFrom::Start(pe_offset)).is_err() {
        return false;
    }
    let mut pe = [0u8; 96];
    if file.read_exact(&mut pe).is_err() || &pe[0..4] != b"PE\0\0" {
        return false;
    }
    let opt_magic = u16::from_le_bytes([pe[24], pe[25]]);
    // PE32 (0x10b) or PE32+ (0x20b): Subsystem field is at optional header offset 68 => pe[24 + 68] = pe[92..94]
    if opt_magic != 0x10b && opt_magic != 0x20b {
        return false;
    }
    let subsystem = u16::from_le_bytes([pe[92], pe[93]]);
    subsystem == 2 // IMAGE_SUBSYSTEM_WINDOWS_GUI
}

fn is_background_system_or_worker(lower_path: &str, exe: &str) -> bool {
    let stem = exe.strip_suffix(".exe").unwrap_or(exe);
    if matches!(
        stem,
        "node"
            | "node_repl"
            | "cloudflared"
            | "winget"
            | "agy"
            | "codex"
            | "cncmd"
            | "amdrssrcext"
            | "radeonsoftware"
            | "t3-resource-monitor"
            | "codex-code-mode-host"
            | "codex-computer-use-swift"
            | "runtimebroker"
            | "widgets"
            | "widgetservice"
            | "phoneexperiencehost"
            | "crossdeviceresume"
            | "gameinputsvc"
            | "nvcontainer"
            | "nvdisplay.container"
            | "nvidia share"
            | "nvidia overlay"
            | "igfxem"
            | "igfxhk"
            | "igfxtray"
            | "rtkauduservice64"
            | "audiodg"
            | "ctfmon"
            | "dllhost"
            | "smartscreen"
            | "searchindexer"
            | "msmpeng"
            | "mpdefendercoreservice"
    ) {
        return true;
    }
    if stem.contains("headless")
        || stem.contains("resource-monitor")
        || stem.contains("crash")
        || stem.contains("telemetry")
        || stem.contains("daemon")
        || stem.contains("overlay")
        || stem.ends_with(".tmp")
    {
        return true;
    }
    [
        r"\temp\",
        r"\tmp\",
        r"\antigravity-tmp\",
        r"\.t3\tools\",
        r"\amd\cnext\",
        r"\nvidia corporation\",
        r"\intel\",
        r"\realtek\",
        r"\microsoft\edgewebview\",
        r"\windowsapps\microsoft.",
        r"\app\resources\",
    ]
    .iter()
    .any(|part| lower_path.contains(part))
}

/// Discover currently running user apps—including visible windows AND tray/background GUI apps
/// like Steam, ChatGPT, Discord, etc.
pub unsafe fn discover_running() -> Vec<AppEntry> {
    unsafe extern "system" fn collect_windows(hw: HWND, param: LPARAM) -> i32 {
        let mut pid = 0u32;
        GetWindowThreadProcessId(hw, &mut pid);
        if pid != 0 {
            let visible = IsWindowVisible(hw) != 0
                && GetWindow(hw, GW_OWNER).is_null()
                && GetWindowLongW(hw, GWL_EXSTYLE) & WS_EX_TOOLWINDOW as i32 == 0
                && GetWindowTextLengthW(hw) > 0;
            let map = &mut *(param as *mut HashMap<u32, bool>);
            map.entry(pid)
                .and_modify(|v| *v |= visible)
                .or_insert(visible);
        }
        1
    }

    let mut window_pids: HashMap<u32, bool> = HashMap::new();
    EnumWindows(Some(collect_windows), (&mut window_pids as *mut _) as isize);

    let mut all_pids: Vec<u32> = window_pids.keys().copied().collect();
    let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
    if snap != INVALID_HANDLE_VALUE && !snap.is_null() {
        let mut entry: PROCESSENTRY32W = zeroed();
        entry.dwSize = size_of::<PROCESSENTRY32W>() as u32;
        if Process32FirstW(snap, &mut entry) != 0 {
            loop {
                if !window_pids.contains_key(&entry.th32ProcessID) {
                    all_pids.push(entry.th32ProcessID);
                }
                if Process32NextW(snap, &mut entry) == 0 {
                    break;
                }
            }
        }
        CloseHandle(snap);
    }

    let self_pid = GetCurrentProcessId();
    let mut self_session = 0u32;
    let has_session = ProcessIdToSessionId(self_pid, &mut self_session) != 0;

    let mut by_exe: HashMap<String, AppEntry> = HashMap::new();
    for pid in all_pids {
        if pid == 0 || pid == self_pid {
            continue;
        }
        if has_session {
            let mut session = 0u32;
            if ProcessIdToSessionId(pid, &mut session) == 0 || session != self_session {
                continue;
            }
        }
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            continue;
        }
        let mut buf = [0u16; 1024];
        let mut n = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(handle, 0, buf.as_mut_ptr(), &mut n);
        CloseHandle(handle);
        if ok == 0 {
            continue;
        }
        let path = String::from_utf16_lossy(&buf[..n as usize]);
        let lower = path.to_lowercase();
        let exe = lower.rsplit('\\').next().unwrap_or("").to_owned();
        if exe.is_empty()
            || by_exe.contains_key(&exe)
            || protected(&lower)
            || is_launcher_or_helper(&lower)
            || is_junk_exe(&exe)
            || is_background_system_or_worker(&lower, &exe)
        {
            continue;
        }
        let has_visible = window_pids.get(&pid).copied().unwrap_or(false);
        if !has_visible && !is_gui_subsystem(&path) {
            continue;
        }
        let name = friendly_name(&path);
        by_exe.insert(
            exe.clone(),
            AppEntry {
                exe,
                name,
                path,
                icon_path: String::new(),
                source: AppSource::Running,
                running: true,
            },
        );
    }

    let mut out: Vec<AppEntry> = by_exe.into_values().collect();
    out.sort_by_key(|a| a.name.to_lowercase());
    out
}

/// Discover installed apps and games across Windows and all major launchers.
pub fn discover_installed() -> Vec<AppEntry> {
    let mut map: HashMap<String, AppEntry> = HashMap::new();

    discover_steam(&mut map);
    discover_epic(&mut map);
    discover_riot(&mut map);
    discover_gog(&mut map);
    discover_ubisoft(&mut map);
    discover_xbox(&mut map);
    discover_uninstall_registry(&mut map);
    discover_app_paths(&mut map);

    let mut out: Vec<AppEntry> = map.into_values().collect();
    out.sort_by_key(|a| a.name.to_lowercase());
    out
}

/// Combine running and installed apps, preserving running flags and richer launcher metadata.
pub unsafe fn discover_all() -> Vec<AppEntry> {
    let running = discover_running();
    let installed = discover_installed();

    let mut map: HashMap<String, AppEntry> = HashMap::new();
    for entry in installed {
        map.insert(entry.exe.clone(), entry);
    }
    for run in running {
        if let Some(existing) = map.get_mut(&run.exe) {
            existing.running = true;
            if existing.path.is_empty() {
                existing.path = run.path;
            }
        } else {
            map.insert(run.exe.clone(), run);
        }
    }

    let mut out: Vec<AppEntry> = map.into_values().collect();
    out.sort_by(|a, b| {
        b.running
            .cmp(&a.running)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    out
}

fn insert_entry(
    map: &mut HashMap<String, AppEntry>,
    name: String,
    path: String,
    icon_path: String,
    source: AppSource,
) {
    let cleaned = path.trim().trim_matches('"').replace('/', "\\");
    if cleaned.is_empty() || !Path::new(&cleaned).is_file() {
        return;
    }
    if protected(&cleaned) || is_launcher_or_helper(&cleaned) {
        return;
    }
    let exe = cleaned.rsplit('\\').next().unwrap_or("").to_lowercase();
    if !exe.ends_with(".exe") || is_junk_exe(&exe) {
        return;
    }
    let display = if name.trim().is_empty() {
        friendly_name(&cleaned)
    } else {
        name.trim().to_owned()
    };
    let entry = AppEntry {
        exe: exe.clone(),
        name: display,
        path: cleaned,
        icon_path: icon_path.trim().trim_matches('"').replace('/', "\\"),
        source,
        running: false,
    };
    match map.get(&exe) {
        Some(existing) if existing.source.priority() > entry.source.priority() => {}
        _ => {
            map.insert(exe, entry);
        }
    }
}

fn is_junk_exe(exe: &str) -> bool {
    let stem = exe.strip_suffix(".exe").unwrap_or(exe);
    matches!(stem, "7z" | "7za" | "7zr" | "cmd" | "powershell" | "pwsh")
        || stem.starts_with("unins")
        || stem.contains("uninstall")
        || stem.contains("setup")
        || stem.contains("install")
        || stem.contains("redist")
        || stem.contains("vcredist")
        || stem.contains("dxsetup")
        || stem.contains("crashhandler")
        || stem.contains("crashreport")
        || stem.contains("crashpad")
        || stem.contains("update")
        || stem.contains("helper")
        || stem.contains("reporter")
        || stem.contains("elevate")
        || stem.contains("repair")
        || stem.contains("splash")
        || stem.contains("service")
        || stem.ends_with("svc")
        || stem.ends_with("svc64")
}

fn read_text(path: &Path) -> Option<String> {
    let mut text = String::new();
    File::open(path)
        .ok()?
        .take(DATA_LIMIT)
        .read_to_string(&mut text)
        .ok()?;
    Some(text)
}

fn discover_steam(map: &mut HashMap<String, AppEntry>) {
    let steam_root = RegistryKey::open(HKEY_CURRENT_USER, r"SOFTWARE\Valve\Steam", 0)
        .and_then(|k| k.read("SteamPath"))
        .or_else(|| {
            RegistryKey::open(HKEY_LOCAL_MACHINE, r"SOFTWARE\Valve\Steam", KEY_WOW64_32KEY)
                .and_then(|k| k.read("InstallPath"))
        })
        .map(|s| PathBuf::from(s.replace('/', "\\")))
        .filter(|p| p.is_dir())
        .or_else(|| {
            let default = PathBuf::from(r"C:\Program Files (x86)\Steam");
            default.is_dir().then_some(default)
        });

    let Some(steam_root) = steam_root else {
        return;
    };

    let mut libraries = vec![steam_root.clone()];
    let vdf_path = steam_root.join("steamapps").join("libraryfolders.vdf");
    if let Some(vdf) = read_text(&vdf_path) {
        for line in vdf.lines() {
            let mut parts = line.split('"').skip(1);
            if parts.next().is_some_and(|k| k.eq_ignore_ascii_case("path")) {
                if let Some(raw) = parts.nth(1) {
                    let lib = PathBuf::from(raw.replace("\\\\", "\\"));
                    if lib.is_dir() && !libraries.iter().any(|p| p.eq_ignore_ascii_case_path(&lib))
                    {
                        libraries.push(lib);
                    }
                }
            }
        }
    }

    for lib in libraries {
        let steamapps = lib.join("steamapps");
        let Ok(entries) = fs::read_dir(&steamapps) else {
            continue;
        };
        for entry in entries.flatten() {
            let fname = entry.file_name().to_string_lossy().to_ascii_lowercase();
            if !fname.starts_with("appmanifest_") || !fname.ends_with(".acf") {
                continue;
            }
            let Some(data) = read_text(&entry.path()) else {
                continue;
            };
            let mut appid = String::new();
            let mut name = String::new();
            let mut installdir = String::new();
            for line in data.lines() {
                let mut parts = line.split('"').skip(1);
                let Some(key) = parts.next() else { continue };
                let Some(val) = parts.nth(1) else { continue };
                if key.eq_ignore_ascii_case("appid") {
                    appid = val.to_owned();
                } else if key.eq_ignore_ascii_case("name") {
                    name = val.to_owned();
                } else if key.eq_ignore_ascii_case("installdir") {
                    installdir = val.to_owned();
                }
            }
            if appid == "228980" || installdir.is_empty() || name.is_empty() {
                continue;
            }
            let lower_name = name.to_ascii_lowercase();
            if lower_name.contains("steamworks common redistributables")
                || lower_name.contains("proton")
                || lower_name.contains("steam linux runtime")
                || lower_name.ends_with("soundtrack")
            {
                continue;
            }
            let game_dir = steamapps.join("common").join(&installdir);
            if let Some(exe) = find_main_exe(&game_dir, &name) {
                let icon = steam_icon_for_app(&steam_root, &appid)
                    .unwrap_or_else(|| exe.to_string_lossy().into_owned());
                insert_entry(
                    map,
                    name,
                    exe.to_string_lossy().into_owned(),
                    icon,
                    AppSource::Steam,
                );
            }
        }
    }
}

fn steam_icon_for_app(steam_root: &Path, appid: &str) -> Option<String> {
    let dir = steam_root.join("steam").join("games");
    if let Ok(entries) = fs::read_dir(&dir) {
        for e in entries.flatten() {
            let p = e.path();
            if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("ico")) {
                if let Some(stem) = p.file_stem().and_then(|s| s.to_str()) {
                    if stem == appid {
                        return Some(p.to_string_lossy().into_owned());
                    }
                }
            }
        }
    }
    None
}

fn discover_epic(map: &mut HashMap<String, AppEntry>) {
    let Some(data) = env::var_os("ProgramData").map(PathBuf::from) else {
        return;
    };
    let manifests = data
        .join("Epic")
        .join("EpicGamesLauncher")
        .join("Data")
        .join("Manifests");
    let Ok(entries) = fs::read_dir(&manifests) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path
            .extension()
            .is_none_or(|e| !e.eq_ignore_ascii_case("item"))
        {
            continue;
        }
        let Some(doc) = read_text(&path).and_then(|s| serde_json::from_str::<Value>(&s).ok())
        else {
            continue;
        };
        if doc.get("bIsIncompleteInstall").and_then(Value::as_bool) == Some(true) {
            continue;
        }
        let Some(location) = doc.get("InstallLocation").and_then(Value::as_str) else {
            continue;
        };
        let Some(launch) = doc
            .get("LaunchExecutable")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
        else {
            continue;
        };
        let name = doc
            .get("DisplayName")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned();
        let exe = Path::new(location).join(launch.replace('/', "\\"));
        insert_entry(
            map,
            name,
            exe.to_string_lossy().into_owned(),
            String::new(),
            AppSource::Epic,
        );
    }
}

fn discover_riot(map: &mut HashMap<String, AppEntry>) {
    let Some(data) = env::var_os("ProgramData").map(PathBuf::from) else {
        return;
    };
    let meta = data.join("Riot Games").join("Metadata");
    let Ok(entries) = fs::read_dir(&meta) else {
        return;
    };
    for entry in entries.flatten() {
        let product_dir = entry.path();
        let Some(fname) = product_dir.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let lower = fname.to_ascii_lowercase();
        if !lower.ends_with(".live") && !lower.ends_with(".pbe") {
            continue;
        }
        let yaml_path = product_dir.join(format!("{fname}.product_settings.yaml"));
        let Some(yaml) = read_text(&yaml_path) else {
            continue;
        };
        let Some(install) = yaml.lines().find_map(riot_location) else {
            continue;
        };
        let install_path = PathBuf::from(install.replace('/', "\\"));
        let display = match lower.split('.').next().unwrap_or("") {
            "valorant" => "VALORANT".to_owned(),
            "league_of_legends" => "League of Legends".to_owned(),
            "bacon" => "Legends of Runeterra".to_owned(),
            "lion" => "2XKO".to_owned(),
            other => prettify_exe_name(other),
        };
        if let Some(exe) = find_main_exe(&install_path, &display) {
            insert_entry(
                map,
                display,
                exe.to_string_lossy().into_owned(),
                String::new(),
                AppSource::Riot,
            );
        }
    }
}

fn riot_location(line: &str) -> Option<&str> {
    let (key, value) = line.trim().split_once(':')?;
    (key == "product_install_full_path").then(|| value.trim().trim_matches(['"', '\'']))
}

fn discover_gog(map: &mut HashMap<String, AppEntry>) {
    for view in [KEY_WOW64_32KEY, KEY_WOW64_64KEY] {
        let Some(root) = RegistryKey::open(HKEY_LOCAL_MACHINE, r"SOFTWARE\GOG.com\Games", view)
        else {
            continue;
        };
        for game in root.subkeys(view) {
            let name = game.read("gameName").unwrap_or_default();
            let exe = game
                .read("exe")
                .filter(|p| Path::new(p).is_file())
                .or_else(|| {
                    game.read("path")
                        .and_then(|dir| find_main_exe(Path::new(&dir), &name))
                        .map(|p| p.to_string_lossy().into_owned())
                });
            if let Some(exe) = exe {
                insert_entry(map, name, exe, String::new(), AppSource::Gog);
            }
        }
    }
}

fn discover_ubisoft(map: &mut HashMap<String, AppEntry>) {
    for view in [KEY_WOW64_32KEY, KEY_WOW64_64KEY] {
        let Some(root) = RegistryKey::open(
            HKEY_LOCAL_MACHINE,
            r"SOFTWARE\Ubisoft\Launcher\Installs",
            view,
        ) else {
            continue;
        };
        for game in root.subkeys(view) {
            let Some(dir) = game.read("InstallDir") else {
                continue;
            };
            let folder = PathBuf::from(dir.replace('/', "\\"));
            let hint = folder
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("")
                .to_owned();
            if let Some(exe) = find_main_exe(&folder, &hint) {
                let name = friendly_name(&exe.to_string_lossy());
                insert_entry(
                    map,
                    name,
                    exe.to_string_lossy().into_owned(),
                    String::new(),
                    AppSource::Ubisoft,
                );
            }
        }
    }
}

fn discover_xbox(map: &mut HashMap<String, AppEntry>) {
    for drive in 'C'..='Z' {
        let xbox_dir = PathBuf::from(format!(r"{drive}:\XboxGames"));
        if !xbox_dir.is_dir() {
            continue;
        }
        let Ok(entries) = fs::read_dir(&xbox_dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let game_dir = entry.path();
            if !game_dir.is_dir() {
                continue;
            }
            let content_dir = if game_dir.join("Content").is_dir() {
                game_dir.join("Content")
            } else {
                game_dir.clone()
            };
            let cfg_path = content_dir.join("MicrosoftGame.config");
            let folder_name = game_dir
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("")
                .to_owned();
            let exe = read_text(&cfg_path)
                .and_then(|xml| parse_xml_attr(&xml, "Executable", "Name"))
                .map(|rel| content_dir.join(rel.replace('/', "\\")))
                .filter(|p| p.is_file())
                .or_else(|| find_main_exe(&content_dir, &folder_name));
            if let Some(exe) = exe {
                let name = read_text(&cfg_path)
                    .and_then(|xml| parse_xml_attr(&xml, "ShellVisuals", "DefaultDisplayName"))
                    .filter(|s| !s.starts_with("ms-resource:"))
                    .unwrap_or(folder_name);
                insert_entry(
                    map,
                    name,
                    exe.to_string_lossy().into_owned(),
                    String::new(),
                    AppSource::Xbox,
                );
            }
        }
    }
}

fn parse_xml_attr(xml: &str, tag: &str, attr: &str) -> Option<String> {
    let tag_pos = xml.find(&format!("<{tag}"))?;
    let rest = &xml[tag_pos..];
    let tag_end = rest.find('>')?;
    let snippet = &rest[..tag_end];
    let needle = format!("{attr}=\"");
    let start = snippet.find(&needle)? + needle.len();
    let end = snippet[start..].find('"')?;
    Some(snippet[start..start + end].to_owned())
}

fn discover_uninstall_registry(map: &mut HashMap<String, AppEntry>) {
    let roots = [
        (HKEY_LOCAL_MACHINE, KEY_WOW64_64KEY),
        (HKEY_LOCAL_MACHINE, KEY_WOW64_32KEY),
        (HKEY_CURRENT_USER, 0),
    ];
    for (hive, view) in roots {
        let Some(key) = RegistryKey::open(
            hive,
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
            view,
        ) else {
            continue;
        };
        for item in key.subkeys(view) {
            if item.read_dword("SystemComponent") == Some(1) {
                continue;
            }
            if item.read("ParentKeyName").is_some() {
                continue;
            }
            let Some(name) = item.read("DisplayName") else {
                continue;
            };
            let lower_name = name.to_ascii_lowercase();
            if is_skipped_installed_name(&lower_name) {
                continue;
            }
            let publisher = item
                .read("Publisher")
                .unwrap_or_default()
                .to_ascii_lowercase();
            let location = item.read("InstallLocation").unwrap_or_default();
            let display_icon = item.read("DisplayIcon").unwrap_or_default();

            let icon_exe = clean_icon_path(&display_icon);
            let exe_path = icon_exe
                .as_ref()
                .filter(|p| p.to_ascii_lowercase().ends_with(".exe") && Path::new(p).is_file())
                .cloned()
                .or_else(|| {
                    if !location.is_empty() {
                        find_main_exe(Path::new(location.trim().trim_matches('"')), &name)
                            .map(|p| p.to_string_lossy().into_owned())
                    } else {
                        None
                    }
                });

            let Some(exe_path) = exe_path else {
                continue;
            };

            let folder = Path::new(&location);
            let source = if publisher.contains("blizzard") && battle_metadata(folder) {
                AppSource::BattleNet
            } else if publisher.contains("electronic arts") && ea_metadata(folder) {
                AppSource::Ea
            } else if publisher.contains("rockstar games")
                && !lower_name.contains("launcher")
                && !lower_name.contains("social club")
            {
                AppSource::Rockstar
            } else {
                AppSource::Installed
            };

            let icon_path = icon_exe
                .filter(|p| Path::new(p).is_file())
                .unwrap_or_default();
            insert_entry(map, name, exe_path, icon_path, source);
        }
    }
}

fn discover_app_paths(map: &mut HashMap<String, AppEntry>) {
    for hive in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] {
        let Some(root) = RegistryKey::open(
            hive,
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths",
            0,
        ) else {
            continue;
        };
        for sub in root.subkeys(0) {
            let Some(raw) = sub.read("") else { continue };
            let cleaned = raw.trim().trim_matches('"').to_owned();
            if cleaned.to_ascii_lowercase().ends_with(".exe") && Path::new(&cleaned).is_file() {
                let name = friendly_name(&cleaned);
                insert_entry(map, name, cleaned, String::new(), AppSource::Installed);
            }
        }
    }
}

fn clean_icon_path(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let path = if let Some(rest) = trimmed.strip_prefix('"') {
        rest.split('"').next().unwrap_or("")
    } else {
        trimmed.split(',').next().unwrap_or("")
    }
    .trim();
    (!path.is_empty()).then(|| path.to_owned())
}

fn is_skipped_installed_name(lower: &str) -> bool {
    [
        "redistributable",
        "runtime",
        "windows sdk",
        "microsoft visual c++",
        "microsoft .net",
        "directx",
        "vulkan",
        "physx",
        "graphics driver",
        "audio driver",
        "chipset",
        "webview2",
        "microsoft edge update",
        "microsoft update health",
        "security update",
        "hotfix",
        "sdk ",
        "driver ",
        "install manager",
        "anticheat",
        "anti-cheat",
        "vanguard",
        "battleye",
        "easyanticheat",
        "amd software",
        "nvidia frameview",
    ]
    .iter()
    .any(|bad| lower.contains(bad))
}

fn battle_metadata(folder: &Path) -> bool {
    let Ok(file) = File::open(folder.join(".build.info")) else {
        return false;
    };
    BufReader::new(file.take(4096))
        .lines()
        .next()
        .and_then(Result::ok)
        .is_some_and(|line| line.contains("Build Key!") && line.contains("Active!"))
}

fn ea_metadata(folder: &Path) -> bool {
    folder
        .join("__Installer")
        .join("installerdata.xml")
        .is_file()
}

/// Find the most likely primary executable inside an app/game install folder (depth-limited).
fn find_main_exe(root: &Path, title_hint: &str) -> Option<PathBuf> {
    if !root.is_dir() {
        return None;
    }
    let mut candidates: Vec<(i64, PathBuf)> = Vec::new();
    let hint_tokens: Vec<String> = title_hint
        .to_ascii_lowercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|t| t.len() >= 3)
        .map(str::to_owned)
        .collect();

    collect_exes(root, 0, &hint_tokens, &mut candidates);
    candidates.sort_by_key(|a| std::cmp::Reverse(a.0));
    candidates.into_iter().next().map(|(_, p)| p)
}

fn collect_exes(dir: &Path, depth: usize, hint_tokens: &[String], out: &mut Vec<(i64, PathBuf)>) {
    if depth > 4 || out.len() > 64 {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        let fname = entry.file_name().to_string_lossy().to_ascii_lowercase();
        if meta.is_dir() {
            if matches!(
                fname.as_str(),
                "_commonredist"
                    | "redist"
                    | "directx"
                    | "easyanticheat"
                    | "battleye"
                    | "crashreport"
                    | "__installer"
                    | "prerequisites"
                    | "support"
                    | "dotnet"
                    | "vcredist"
                    | "locale"
                    | "locales"
                    | "resources"
                    | "assets"
                    | "content"
                    | "logs"
            ) {
                continue;
            }
            collect_exes(&path, depth + 1, hint_tokens, out);
        } else if fname.ends_with(".exe") {
            let full = path.to_string_lossy();
            if is_junk_exe(&fname) || protected(&full) || is_launcher_or_helper(&full) {
                continue;
            }
            let size_score = (meta.len() / (64 * 1024)).min(500) as i64;
            let depth_penalty = (depth as i64) * 35;
            let stem = fname.strip_suffix(".exe").unwrap_or(&fname);
            let mut match_bonus = 0i64;
            for token in hint_tokens {
                if stem.contains(token.as_str()) {
                    match_bonus += 220;
                }
            }
            if stem.contains("win64-shipping") || stem.ends_with("64") {
                match_bonus += 150;
            }
            if stem.contains("server") || stem.contains("editor") || stem.contains("tool") {
                match_bonus -= 300;
            }
            let score = size_score + match_bonus - depth_penalty;
            out.push((score, path));
        }
    }
}

trait PathExt {
    fn eq_ignore_ascii_case_path(&self, other: &Path) -> bool;
}

impl PathExt for Path {
    fn eq_ignore_ascii_case_path(&self, other: &Path) -> bool {
        self.to_string_lossy()
            .eq_ignore_ascii_case(&other.to_string_lossy())
    }
}

struct RegistryKey(HKEY);

impl RegistryKey {
    fn open(parent: HKEY, path: &str, view: u32) -> Option<Self> {
        let mut key = null_mut();
        (unsafe { RegOpenKeyExW(parent, wide(path).as_ptr(), 0, KEY_READ | view, &mut key) }
            == ERROR_SUCCESS)
            .then_some(Self(key))
    }

    fn read(&self, value: &str) -> Option<String> {
        let mut buffer = [0u16; 1024];
        let mut len = (buffer.len() * 2) as u32;
        let name_wide = if value.is_empty() {
            None
        } else {
            Some(wide(value))
        };
        let name_ptr = name_wide.as_ref().map_or(null(), |w| w.as_ptr());
        if unsafe {
            RegGetValueW(
                self.0,
                null(),
                name_ptr,
                RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ,
                null_mut(),
                buffer.as_mut_ptr().cast(),
                &mut len,
            )
        } != ERROR_SUCCESS
        {
            return None;
        }
        let length = buffer.iter().position(|&v| v == 0).unwrap_or(buffer.len());
        Some(String::from_utf16_lossy(&buffer[..length]))
    }

    fn read_dword(&self, value: &str) -> Option<u32> {
        let mut out = 0u32;
        let mut len = size_of::<u32>() as u32;
        if unsafe {
            RegGetValueW(
                self.0,
                null(),
                wide(value).as_ptr(),
                RRF_RT_REG_DWORD,
                null_mut(),
                (&mut out as *mut u32).cast(),
                &mut len,
            )
        } == ERROR_SUCCESS
        {
            Some(out)
        } else {
            None
        }
    }

    fn subkeys(&self, view: u32) -> impl Iterator<Item = Self> + '_ {
        (0..8192)
            .map_while(move |i| {
                let mut buffer = [0u16; 256];
                let mut len = buffer.len() as u32;
                (unsafe {
                    RegEnumKeyExW(
                        self.0,
                        i,
                        buffer.as_mut_ptr(),
                        &mut len,
                        null_mut(),
                        null_mut(),
                        null_mut(),
                        null_mut(),
                    )
                } == ERROR_SUCCESS)
                    .then(|| String::from_utf16_lossy(&buffer[..len as usize]))
            })
            .filter_map(move |name| Self::open(self.0, &name, view))
    }
}

impl Drop for RegistryKey {
    fn drop(&mut self) {
        unsafe {
            RegCloseKey(self.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn riot_yaml_location_parses() {
        assert_eq!(
            riot_location("  product_install_full_path: 'D:/Riot Games/VALORANT/live'"),
            Some("D:/Riot Games/VALORANT/live")
        );
        assert!(riot_location("other: D:/something").is_none());
    }

    #[test]
    fn prettifies_exe_names() {
        assert_eq!(
            prettify_exe_name(r"C:\Games\VALORANT-Win64-Shipping.exe"),
            "VALORANT"
        );
        assert_eq!(
            prettify_exe_name(r"C:\Apps\google_chrome.exe"),
            "Google Chrome"
        );
    }

    #[test]
    fn cleans_registry_icon_paths() {
        assert_eq!(
            clean_icon_path(r#""C:\Program Files\App\app.exe",0"#).as_deref(),
            Some(r"C:\Program Files\App\app.exe")
        );
        assert_eq!(
            clean_icon_path(r"C:\Apps\tool.exe,-101").as_deref(),
            Some(r"C:\Apps\tool.exe")
        );
    }
}
