//! Known game launchers, overlays, anti-cheat and background helpers.
//! Launchers stay running while idle so overnight downloads and updates finish.

pub fn is_launcher_or_helper(path: &str) -> bool {
    let lower = path.to_lowercase();
    let name = lower.rsplit('\\').next().unwrap_or("");

    let exact = matches!(
        name,
        // Steam
        "steam.exe"
            | "steamwebhelper.exe"
            | "steamservice.exe"
            | "gameoverlayui.exe"
            | "streaming_client.exe"
            // Riot Games & Vanguard
            | "riotclientservices.exe"
            | "riotclientux.exe"
            | "riotclientuxrender.exe"
            | "riotclientcrashhandler.exe"
            | "vgtray.exe"
            | "vgc.exe"
            // Epic Games
            | "epicgameslauncher.exe"
            | "epicwebhelper.exe"
            | "launchepic.exe"
            | "epiconlineservicesuserhelper.exe"
            | "eosoverlayrenderer-win64-shipping.exe"
            | "eosoverlayrenderer-win32-shipping.exe"
            // Battle.net
            | "battle.net.exe"
            | "battle.net helper.exe"
            | "blizzarderror.exe"
            | "blizzardbrowser.exe"
            // EA App / Origin
            | "eadesktop.exe"
            | "eabackgroundservice.exe"
            | "ealauncher.exe"
            | "eacefsubprocess.exe"
            | "easteamproxy.exe"
            | "eaconnect_microsoft.exe"
            | "link2ea.exe"
            | "origin.exe"
            // Ubisoft Connect
            | "ubisoftconnect.exe"
            | "upc.exe"
            | "upcwebcore.exe"
            | "ubisoftgamelauncher.exe"
            | "ubisoftgamelauncher64.exe"
            | "ubisoftextension.exe"
            // GOG Galaxy
            | "galaxyclient.exe"
            | "galaxyclient helper.exe"
            | "galaxyclientservice.exe"
            | "galaxycommunication.exe"
            | "goggalaxy.exe"
            // Xbox / Microsoft Gaming
            | "xboxpcapp.exe"
            | "xboxpcappft.exe"
            | "gamingservices.exe"
            | "gamingservicesnet.exe"
            | "gamebar.exe"
            | "gamebarftserver.exe"
            | "gamingapp.exe"
            // Rockstar Games
            | "rockstarservice.exe"
            | "socialclubhelper.exe"
            | "rockstarerrorhandler.exe"
            | "launcherpatcher.exe"
            // Amazon Games
            | "amazon games.exe"
            | "amazon games ui.exe"
            | "amazongames.exe"
            // itch.io, Playnite, Heroic, HoYoPlay, Wargaming
            | "itch.exe"
            | "playnite.desktopapp.exe"
            | "playnite.fullscreenapp.exe"
            | "heroic.exe"
            | "hyp.exe"
            | "zfgamebrowser.exe"
            | "wgc.exe"
            | "wgc_renderer.exe"
            // Minecraft / Modded launchers
            | "minecraft.exe"
            | "prismlauncher.exe"
            | "modrinth app.exe"
            | "curseforge.exe"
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

    // Path-scoped launcher binaries that have generic names
    if (name == "launcher.exe"
        && (lower.contains(r"\rockstar games\launcher\")
            || lower.contains(r"\hoyoplay\")
            || lower.contains(r"\riot games\riot client\")
            || lower.contains(r"\epic games\launcher\")))
        || (name == "agent.exe" && lower.contains(r"\battle.net\"))
    {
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
    fn launchers_and_helpers_stay_open() {
        for path in [
            r"C:\Program Files (x86)\Steam\steam.exe",
            r"C:\Program Files (x86)\Steam\bin\cef\cef.win7x64\steamwebhelper.exe",
            r"C:\Riot Games\Riot Client\RiotClientServices.exe",
            r"C:\Riot Games\Riot Client\UX\RiotClientUxRender.exe",
            r"C:\Program Files (x86)\Epic Games\Launcher\Portal\Binaries\Win64\EpicGamesLauncher.exe",
            r"C:\Program Files (x86)\Battle.net\Battle.net.exe",
            r"C:\ProgramData\Battle.net\Agent\Agent.8912\Agent.exe",
            r"C:\Program Files\Electronic Arts\EA Desktop\EA Desktop\EADesktop.exe",
            r"C:\Program Files (x86)\Ubisoft\Ubisoft Game Launcher\upc.exe",
            r"C:\Program Files (x86)\GOG Galaxy\GalaxyClient.exe",
            r"C:\Program Files\Rockstar Games\Launcher\Launcher.exe",
            r"C:\Program Files\HoYoPlay\launcher.exe",
            r"C:\Program Files\Heroic\Heroic.exe",
            r"C:\Games\Game\EasyAntiCheat\EasyAntiCheat_EOS.exe",
        ] {
            assert!(is_launcher_or_helper(path), "expected helper: {path}");
        }
    }

    #[test]
    fn actual_games_and_apps_are_not_helpers() {
        for path in [
            r"C:\Program Files (x86)\Steam\steamapps\common\Counter-Strike Global Offensive\game\bin\win64\cs2.exe",
            r"C:\Riot Games\VALORANT\live\ShooterGame\Binaries\Win64\VALORANT-Win64-Shipping.exe",
            r"C:\Program Files\Epic Games\Fortnite\FortniteGame\Binaries\Win64\FortniteClient-Win64-Shipping.exe",
            r"C:\Program Files\Google\Chrome\Application\chrome.exe",
            r"C:\Users\vai\AppData\Local\Discord\app-1.0\Discord.exe",
            r"C:\Games\IndieGame\launcher.exe",
        ] {
            assert!(!is_launcher_or_helper(path), "should not be helper: {path}");
        }
    }
}
