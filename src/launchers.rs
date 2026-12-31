//! Internal background helpers, overlays, anti-cheat and crash reporters.
//! Main launcher apps (Steam, Riot, Epic, etc.) are treated like normal apps
//! and stay open only when added to Exclusions.

pub fn is_launcher_or_helper(path: &str) -> bool {
    let lower = path.to_lowercase();
    let name = lower.rsplit('\\').next().unwrap_or("");

    let exact = matches!(
        name,
        // Steam internal helpers & overlays
        "steamwebhelper.exe"
            | "steamservice.exe"
            | "gameoverlayui.exe"
            | "streaming_client.exe"
            // Riot internal helpers & Vanguard
            | "riotclientuxrender.exe"
            | "riotclientcrashhandler.exe"
            | "vgtray.exe"
            | "vgc.exe"
            // Epic internal helpers & overlays
            | "epicwebhelper.exe"
            | "launchepic.exe"
            | "epiconlineservicesuserhelper.exe"
            | "eosoverlayrenderer-win64-shipping.exe"
            | "eosoverlayrenderer-win32-shipping.exe"
            // Battle.net internal helpers
            | "battle.net helper.exe"
            | "blizzarderror.exe"
            | "blizzardbrowser.exe"
            // EA internal helpers
            | "eabackgroundservice.exe"
            | "eacefsubprocess.exe"
            | "easteamproxy.exe"
            | "eaconnect_microsoft.exe"
            | "link2ea.exe"
            // Ubisoft internal helpers
            | "upcwebcore.exe"
            | "ubisoftextension.exe"
            // GOG internal helpers
            | "galaxyclient helper.exe"
            | "galaxyclientservice.exe"
            | "galaxycommunication.exe"
            // Xbox / Windows Gaming background services
            | "gamingservices.exe"
            | "gamingservicesnet.exe"
            | "gamebar.exe"
            | "gamebarftserver.exe"
            // Rockstar internal helpers
            | "rockstarservice.exe"
            | "socialclubhelper.exe"
            | "rockstarerrorhandler.exe"
            | "launcherpatcher.exe"
            // HoYoPlay / Wargaming embedded web renderers
            | "zfgamebrowser.exe"
            | "wgc_renderer.exe"
            // Anti-cheat, crash reporters, bootstrappers, installers
            | "easyanticheat.exe"
            | "easyanticheat_eos.exe"
            | "start_protected_game.exe"
            | "beservice.exe"
            | "bedaisy.exe"
            | "ace-service64.exe"
            | "ace-tray.exe"
            | "sguard64.exe"
            | "sguardsvc64.exe"
            | "crashreportclient.exe"
            | "crashreportclienteditor.exe"
            | "crashpad_handler.exe"
            | "unitycrashhandler64.exe"
            | "unitycrashhandler32.exe"
            | "bootstrapper.exe"
            | "launchhelper.exe"
            | "setup.exe"
            | "uninstall.exe"
            | "unins000.exe"
            | "updater.exe"
    );

    if exact {
        return true;
    }

    if name == "agent.exe" && lower.contains(r"\battle.net\") {
        return true;
    }

    [
        r"\redist\",
        r"\_commonredist\",
        r"\easyanticheat\",
        r"\battleye\",
        r"\riot vanguard\",
    ]
    .iter()
    .any(|segment| lower.contains(segment))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn internal_helpers_and_anticheat_are_skipped() {
        for path in [
            r"C:\Program Files (x86)\Steam\bin\cef\cef.win7x64\steamwebhelper.exe",
            r"C:\Riot Games\Riot Client\UX\RiotClientUxRender.exe",
            r"C:\Program Files (x86)\Epic Games\Launcher\Portal\Binaries\Win64\EpicWebHelper.exe",
            r"C:\ProgramData\Battle.net\Agent\Agent.8912\Agent.exe",
            r"C:\Program Files\Electronic Arts\EA Desktop\EA Desktop\EABackgroundService.exe",
            r"C:\Games\Game\EasyAntiCheat\EasyAntiCheat_EOS.exe",
        ] {
            assert!(is_launcher_or_helper(path), "expected helper: {path}");
        }
    }

    #[test]
    fn apps_games_and_main_launchers_are_user_controlled() {
        for path in [
            r"C:\Program Files (x86)\Steam\steam.exe",
            r"C:\Riot Games\Riot Client\RiotClientServices.exe",
            r"C:\Program Files (x86)\Epic Games\Launcher\Portal\Binaries\Win64\EpicGamesLauncher.exe",
            r"C:\Program Files (x86)\Steam\steamapps\common\Counter-Strike Global Offensive\game\bin\win64\cs2.exe",
            r"C:\Riot Games\VALORANT\live\ShooterGame\Binaries\Win64\VALORANT-Win64-Shipping.exe",
            r"C:\Program Files\Google\Chrome\Application\chrome.exe",
            r"C:\Users\vai\AppData\Local\Discord\app-1.0\Discord.exe",
        ] {
            assert!(!is_launcher_or_helper(path), "should not be helper: {path}");
        }
    }
}
