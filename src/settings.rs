use std::{
    env, fs,
    mem::zeroed,
    path::PathBuf,
    ptr::{null, null_mut},
};
use windows_sys::{
    core::GUID,
    Win32::{Foundation::LocalFree, Storage::FileSystem::*, System::Power::*},
};
pub const RELOAD: u32 = 0x8050;
pub const TIMES: [u32; 7] = [5, 10, 15, 20, 30, 45, 60];
pub fn protected(path: &str) -> bool {
    let name = path.rsplit('\\').next().unwrap_or("");
    !name.ends_with(".exe")
        || matches!(
            name,
            "dusk.exe"
                | "dusk-ui.exe"
                | "explorer.exe"
                | "sihost.exe"
                | "msiexec.exe"
                | "setup.exe"
                | "updater.exe"
                | "installer.exe"
                | "uninstall.exe"
                | "msedgewebview2.exe"
                | "windowsterminal.exe"
                | "conhost.exe"
                | "openconsole.exe"
                | "securityhealthsystray.exe"
                | "applicationframehost.exe"
                | "textinputhost.exe"
                | "svchost.exe"
        )
        || path.contains(r"\windows\")
        || path.contains(r"\windowsapps\microsoftwindows.")
        || path.contains(r"\windowsapps\microsoft.windows.")
        || env::var("SystemRoot")
            .is_ok_and(|root| path.starts_with(&format!("{}\\", root.to_lowercase())))
}
pub fn portable() -> Option<PathBuf> {
    let path = env::current_exe().ok()?;
    let folder = path.parent()?;
    folder
        .join("portable.flag")
        .is_file()
        .then(|| folder.join("data"))
}
pub fn home() -> PathBuf {
    if let Some(folder) = portable() {
        return folder;
    }
    PathBuf::from(env::var_os("LOCALAPPDATA").expect("user profile")).join("dusk-idle")
}
#[allow(dead_code)]
pub fn active() -> Option<GUID> {
    unsafe {
        let mut ptr = null_mut();
        if PowerGetActiveScheme(null_mut(), &mut ptr) != 0 || ptr.is_null() {
            return None;
        }
        let id = *ptr;
        LocalFree(ptr.cast());
        Some(id)
    }
}
pub fn key(id: &GUID) -> String {
    format!(
        "{:08x}-{:04x}-{:04x}-{:04x}-{:012x}",
        id.data1,
        id.data2,
        id.data3,
        u16::from_be_bytes([id.data4[0], id.data4[1]]),
        u64::from_be_bytes(id.data4) & 0xffffffffffff
    )
}
pub fn parse_id(id: &str) -> Option<GUID> {
    let n = id.replace('-', "");
    if n.len() != 32 {
        return None;
    }
    Some(GUID::from_u128(u128::from_str_radix(&n, 16).ok()?))
}
#[allow(dead_code)]
pub fn plans() -> Vec<(String, String)> {
    unsafe {
        let mut out = Vec::new();
        for i in 0..128 {
            let mut id: GUID = zeroed();
            let mut len = 16;
            if PowerEnumerate(
                null_mut(),
                null(),
                null(),
                ACCESS_SCHEME,
                i,
                (&mut id as *mut GUID).cast(),
                &mut len,
            ) != 0
            {
                break;
            }
            let mut buf = [0u16; 256];
            let mut n = 512;
            if PowerReadFriendlyName(
                null_mut(),
                &id,
                null(),
                null(),
                buf.as_mut_ptr().cast(),
                &mut n,
            ) == 0
            {
                let name = String::from_utf16_lossy(
                    &buf[..buf.iter().position(|&c| c == 0).unwrap_or(256)],
                );
                out.push((key(&id), name));
            }
        }
        out
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub enabled: bool,
    pub minutes: u32,
    pub onboarded: bool,
    pub stay_awake: bool,
    pub close_apps: bool,
    pub idle: String,
    pub extra: Vec<String>,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: false,
            minutes: 30,
            onboarded: false,
            stay_awake: false,
            close_apps: false,
            idle: String::new(),
            extra: vec![],
        }
    }
}
impl Settings {
    #[allow(dead_code)]
    pub fn keeps(&self, path: &str) -> bool {
        protected(path)
            || self
                .extra
                .iter()
                .any(|e| Some(e.as_str()) == path.rsplit('\\').next())
    }
    pub fn parse(data: &str) -> Self {
        let mut c = Self::default();
        for line in data.lines() {
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            let b = v == "1";
            match k {
                "enabled" => c.enabled = b,
                "minutes" => c.minutes = v.parse().ok().filter(|m| TIMES.contains(m)).unwrap_or(30),
                "onboarded" => c.onboarded = b,
                "stay_awake" => c.stay_awake = b,
                "close_apps" => c.close_apps = b,
                "idle" if parse_id(v).is_some() => c.idle = v.into(),
                "keep" if !v.is_empty() && v.len() < 260 && !v.contains(['\\', '/']) => {
                    let n = v.to_lowercase();
                    if !c.extra.contains(&n) {
                        c.extra.push(n);
                    }
                }
                _ => {}
            }
        }
        c
    }
    pub fn load() -> Self {
        Self::parse(&fs::read_to_string(home().join("dusk.ini")).unwrap_or_default())
    }
    pub fn save(&self) -> std::io::Result<()> {
        let h = home();
        fs::create_dir_all(&h)?;
        let tmp = h.join(format!("dusk-{}.tmp", std::process::id()));
        let mut data = format!(
            "enabled={}\nminutes={}\nonboarded={}\nstay_awake={}\nclose_apps={}\nidle={}\n",
            self.enabled as u8,
            self.minutes,
            self.onboarded as u8,
            self.stay_awake as u8,
            self.close_apps as u8,
            self.idle
        );
        for n in &self.extra {
            data.push_str(&format!("keep={n}\n"))
        }
        fs::write(&tmp, data)?;
        let wide = |p: &std::path::Path| {
            p.to_string_lossy()
                .encode_utf16()
                .chain([0])
                .collect::<Vec<_>>()
        };
        if unsafe {
            MoveFileExW(
                wide(&tmp).as_ptr(),
                wide(&h.join("dusk.ini")).as_ptr(),
                MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
            )
        } == 0
        {
            return Err(std::io::Error::last_os_error());
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn clean_install_cannot_close_apps() {
        let c = Settings::parse("");
        assert!(!c.enabled && !c.onboarded && !c.stay_awake);
    }
    #[test]
    fn bounds() {
        assert_eq!(Settings::parse("minutes=0").minutes, 30);
        assert_eq!(
            Settings::parse("minutes=15\nkeep=Player.exe\nkeep=player.exe").extra,
            vec!["player.exe"]
        )
    }
    #[test]
    fn guids() {
        let s = "381b4222-f694-41f0-9685-ff5bb260df2e";
        assert_eq!(key(&parse_id(s).unwrap()), s)
    }
}
