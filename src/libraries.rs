//! Read installed-game metadata locally. Launcher clients are left running.
use serde_json::Value;
use std::env;
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use windows_sys::Win32::Foundation::ERROR_SUCCESS;
use windows_sys::Win32::Storage::FileSystem::GetDriveTypeW;
use windows_sys::Win32::System::Registry::*;
use windows_sys::Win32::System::WindowsProgramming::{DRIVE_FIXED, DRIVE_REMOVABLE};

const DATA_LIMIT: u64 = 2 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Steam,
    Epic,
    Gog,
    Ubisoft,
    Ea,
    BattleNet,
    Xbox,
    Riot,
    Rockstar,
}

pub struct Libraries {
    locations: Vec<(PathBuf, Source)>,
}

fn read(path: &Path) -> Option<String> {
    let mut text = String::new();
    File::open(path)
        .ok()?
        .take(DATA_LIMIT)
        .read_to_string(&mut text)
        .ok()?;
    Some(text)
}

fn normalized(value: &str) -> PathBuf {
    PathBuf::from(value.replace('/', "\\").to_lowercase())
}

fn text_paths(dir: &Path, matches: impl Fn(&str) -> bool) -> impl Iterator<Item = PathBuf> {
    fs::read_dir(dir)
        .into_iter()
        .flatten()
        .filter_map(move |entry| {
            let entry = entry.ok()?;
            matches(&entry.file_name().to_string_lossy().to_ascii_lowercase()).then(|| entry.path())
        })
}

impl Libraries {
    pub fn empty() -> Self {
        Self {
            locations: Vec::new(),
        }
    }

    #[cfg(test)]
    pub fn fixture(path: &Path) -> Self {
        Self {
            locations: vec![(normalized(&path.to_string_lossy()), Source::Epic)],
        }
    }
    pub fn load() -> Self {
        let mut libraries = Self::empty();
        if let Some(data) = env::var_os("ProgramData").map(PathBuf::from) {
            let epic = data
                .join("Epic")
                .join("EpicGamesLauncher")
                .join("Data")
                .join("Manifests");
            for path in text_paths(&epic, |name| name.ends_with(".item")) {
                let Some(doc) = read(&path).and_then(|s| serde_json::from_str::<Value>(&s).ok())
                else {
                    continue;
                };
                if doc.get("bIsIncompleteInstall").and_then(Value::as_bool) == Some(true)
                    || doc
                        .get("LaunchExecutable")
                        .and_then(Value::as_str)
                        .is_none_or(str::is_empty)
                {
                    continue;
                }
                if let Some(location) = doc.get("InstallLocation").and_then(Value::as_str) {
                    libraries.add(location, Source::Epic);
                }
            }
            let riot = data.join("Riot Games").join("Metadata");
            for product in text_paths(&riot, |name| {
                name.ends_with(".live") || name.ends_with(".pbe")
            }) {
                let Some(name) = product.file_name().and_then(|n| n.to_str()) else {
                    continue;
                };
                if let Some(data) = read(&product.join(format!("{name}.product_settings.yaml"))) {
                    if let Some(location) = data.lines().find_map(riot_location) {
                        libraries.add(location, Source::Riot);
                    }
                }
            }
        }
        for view in [KEY_WOW64_32KEY, KEY_WOW64_64KEY] {
            for (registry_path, value, source) in [
                (r"SOFTWARE\GOG.com\Games", "path", Source::Gog),
                (
                    r"SOFTWARE\Ubisoft\Launcher\Installs",
                    "InstallDir",
                    Source::Ubisoft,
                ),
            ] {
                if let Some(key) = RegistryKey::open(HKEY_LOCAL_MACHINE, registry_path, view) {
                    for game in key.subkeys(view) {
                        if let Some(path) = game.read(value) {
                            libraries.add(&path, source);
                        }
                    }
                }
            }
            if let Some(key) = RegistryKey::open(
                HKEY_LOCAL_MACHINE,
                r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
                view,
            ) {
                for game in key.subkeys(view) {
                    let Some(publisher) = game.read("Publisher") else {
                        continue;
                    };
                    let Some(location) = game.read("InstallLocation") else {
                        continue;
                    };
                    let title = game
                        .read("DisplayName")
                        .unwrap_or_default()
                        .to_ascii_lowercase();
                    let publisher = publisher.to_ascii_lowercase();
                    let folder = normalized(&location);
                    if !is_local_volume(&folder) {
                        continue;
                    }
                    if publisher.contains("blizzard") && battle_metadata(&folder) {
                        libraries.add(&location, Source::BattleNet);
                    } else if publisher.contains("electronic arts") && ea_metadata(&folder) {
                        libraries.add(&location, Source::Ea);
                    } else if publisher.contains("rockstar games")
                        && !title.contains("launcher")
                        && !title.contains("social club")
                        && (title.contains("grand theft auto")
                            || title.contains("red dead redemption"))
                    {
                        libraries.add(&location, Source::Rockstar);
                    }
                }
            }
        }
        libraries
            .locations
            .sort_by_key(|(path, _)| std::cmp::Reverse(path.components().count()));
        libraries
    }
    fn add(&mut self, value: &str, source: Source) {
        let path = normalized(value.trim().trim_matches('"'));
        if path.is_absolute()
            && path.components().count() >= 4
            && !path
                .components()
                .any(|part| matches!(part, std::path::Component::ParentDir))
            && is_local_volume(&path)
            && !self.locations.iter().any(|entry| entry.0 == path)
        {
            self.locations.push((path, source));
        }
    }
    pub fn source(&self, executable: &str) -> Option<Source> {
        if is_helper(executable) {
            return None;
        }
        let file = Path::new(executable);
        if !is_local_volume(file) {
            return None;
        }
        // Do not walk drive roots or the general Program Files directories.
        for folder in file
            .ancestors()
            .skip(1)
            .take(10)
            .filter(|p| p.components().count() >= 4)
        {
            if is_steam_game(folder) {
                return Some(Source::Steam);
            }
            if folder.join("MicrosoftGame.config").is_file() {
                return Some(Source::Xbox);
            }
            if battle_metadata(folder) {
                return Some(Source::BattleNet);
            }
            if ea_metadata(folder) {
                return Some(Source::Ea);
            }
            if text_paths(folder, |name| {
                name.starts_with("goggame-")
                    && name.strip_suffix(".info").is_some_and(|s| {
                        s.get(8..).is_some_and(|id| {
                            !id.is_empty() && id.bytes().all(|c| c.is_ascii_digit())
                        })
                    })
            })
            .next()
            .is_some()
            {
                return Some(Source::Gog);
            }
        }
        self.locations
            .iter()
            .find(|(path, _)| file.starts_with(path))
            .map(|(_, source)| *source)
    }
}

fn riot_location(line: &str) -> Option<&str> {
    let (key, value) = line.trim().split_once(':')?;
    (key == "product_install_full_path").then(|| value.trim().trim_matches(['"', '\'']))
}

fn is_local_volume(path: &Path) -> bool {
    let path = path.to_string_lossy();
    let drive = path.get(..3);
    let Some(drive) = drive.filter(|p| p.as_bytes()[1..] == *b":\\") else {
        return false;
    };
    matches!(
        unsafe { GetDriveTypeW(super::wide(drive).as_ptr()) },
        DRIVE_FIXED | DRIVE_REMOVABLE
    )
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

fn is_steam_game(folder: &Path) -> bool {
    let Some(name) = folder.file_name().and_then(|p| p.to_str()) else {
        return false;
    };
    if name == "steamworks shared" || name == "steamvr" {
        return false;
    }
    let Some(common) = folder.parent().filter(|p| p.ends_with("common")) else {
        return false;
    };
    let Some(steamapps) = common.parent().filter(|p| p.ends_with("steamapps")) else {
        return false;
    };
    text_paths(steamapps, |n| {
        n.strip_prefix("appmanifest_")
            .and_then(|s| s.strip_suffix(".acf"))
            .is_some_and(|id| !id.is_empty() && id.bytes().all(|c| c.is_ascii_digit()))
    })
    .any(|path| {
        read(&path).is_some_and(|data| {
            data.lines().any(|line| {
                let mut quoted = line.split('"').skip(1);
                quoted
                    .next()
                    .is_some_and(|key| key.eq_ignore_ascii_case("installdir"))
                    && quoted
                        .nth(1)
                        .is_some_and(|dir| dir.eq_ignore_ascii_case(name))
            })
        })
    })
}

pub fn is_helper(file: &str) -> bool {
    let name = file.rsplit('\\').next().unwrap_or("");
    matches!(
        name,
        "steam.exe"
            | "steamwebhelper.exe"
            | "gameoverlayui.exe"
            | "epicgameslauncher.exe"
            | "epicwebhelper.exe"
            | "galaxyclient.exe"
            | "galaxyclient helper.exe"
            | "ubisoftconnect.exe"
            | "upc.exe"
            | "upcwebcore.exe"
            | "eadesktop.exe"
            | "eabackgroundservice.exe"
            | "ealauncher.exe"
            | "battle.net.exe"
            | "battle.net helper.exe"
            | "agent.exe"
            | "gamingservices.exe"
            | "gamebar.exe"
            | "gamingapp.exe"
            | "riotclientservices.exe"
            | "riotclientux.exe"
            | "riotclientuxrender.exe"
            | "vgtray.exe"
            | "vgc.exe"
            | "rockstarservice.exe"
            | "socialclubhelper.exe"
            | "launcher.exe"
            | "launchepic.exe"
            | "bootstrapper.exe"
            | "launchhelper.exe"
            | "easyanticheat.exe"
            | "easyanticheat_eos.exe"
            | "start_protected_game.exe"
            | "crashreportclient.exe"
            | "crashreportclienteditor.exe"
            | "crashpad_handler.exe"
            | "unitycrashhandler64.exe"
            | "setup.exe"
            | "uninstall.exe"
            | "updater.exe"
            | "qbittorrent.exe"
            | "discord.exe"
    ) || [
        "\\redist\\",
        "\\_commonredist\\",
        "\\easyanticheat\\",
        "\\battleye\\",
    ]
    .iter()
    .any(|part| file.contains(part))
}

struct RegistryKey(HKEY);

impl RegistryKey {
    fn open(parent: HKEY, path: &str, view: u32) -> Option<Self> {
        let mut key = std::ptr::null_mut();
        (unsafe {
            RegOpenKeyExW(
                parent,
                super::wide(path).as_ptr(),
                0,
                KEY_READ | view,
                &mut key,
            )
        } == ERROR_SUCCESS)
            .then_some(Self(key))
    }
    fn read(&self, value: &str) -> Option<String> {
        let mut buffer = [0u16; 1024];
        let mut len = (buffer.len() * 2) as u32;
        if unsafe {
            RegGetValueW(
                self.0,
                std::ptr::null(),
                super::wide(value).as_ptr(),
                RRF_RT_REG_SZ,
                std::ptr::null_mut(),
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
                        std::ptr::null_mut(),
                        std::ptr::null_mut(),
                        std::ptr::null_mut(),
                        std::ptr::null_mut(),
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
    fn riot_path_preserves_drive_separator() {
        assert_eq!(
            riot_location("  product_install_full_path: 'D:/Riot Games/VALORANT/live'"),
            Some("D:/Riot Games/VALORANT/live")
        );
        assert!(riot_location("other: D:/something").is_none());
    }

    #[test]
    fn recognized_locations_match_components_not_prefixes() {
        let library = Libraries {
            locations: vec![(normalized("C:/Games/Example"), Source::Epic)],
        };
        assert_eq!(
            library.source(r"c:\games\example\game.exe"),
            Some(Source::Epic)
        );
        assert_eq!(library.source(r"c:\games\example backup\game.exe"), None);
        assert_eq!(
            library.source(r"c:\games\example\epicgameslauncher.exe"),
            None
        );
        assert_eq!(library.source(r"c:\games\example\qbittorrent.exe"), None);
    }
}
