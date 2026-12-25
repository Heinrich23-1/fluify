//! Si hay un juego abierto en Linux. No hay una forma común de saber qué ocupa la pantalla (en
//! Wayland, ninguna), así que se reconoce por cómo lo abre cada tienda.

use std::cell::RefCell;
use std::collections::HashMap;
use std::fs;

/// Cuántas veces se mira cada proceso: al empezar puede ser un guion que después se convierte en el juego.
const LOOKS: u8 = 4;

thread_local! {
    /// Los procesos que ya se sabe que no son juegos, para no leerlos cada vez.
    static SEEN: RefCell<HashMap<u32, u8>> = RefCell::default();
}

/// El juego que está abierto ahora: su proceso y cómo reconocerlo después.
pub fn full_screen_game() -> Option<(u32, String)> {
    let mut all: Vec<u32> = fs::read_dir("/proc").ok()?.flatten().filter_map(|f| f.file_name().to_str()?.parse().ok()).collect();
    // Los que abren al juego van antes que él, y duran hasta que se cierra.
    all.sort_unstable();
    SEEN.with_borrow_mut(|seen| {
        seen.retain(|pid, _| all.binary_search(pid).is_ok());
        let found = all.into_iter().find_map(|pid| {
            let looks = seen.entry(pid).or_default();
            if *looks >= LOOKS || pid == std::process::id() {
                return None;
            }
            *looks += 1;
            let line = line_of(pid)?;
            is_game(&line, || from_store(pid)).then_some((pid, line))
        });
        if found.is_some() {
            // Al terminar se empieza de cero: el juego puede seguir en otro proceso.
            seen.clear();
        }
        found
    })
}

/// Si ese proceso sigue abierto y es el mismo programa.
pub fn still_open(pid: u32, line: &str) -> bool {
    line_of(pid).is_some_and(|now| now == line)
}

/// El programa y sus argumentos, separados por `\0`. Los procesos del sistema no tienen.
fn line_of(pid: u32) -> Option<String> {
    let line = fs::read(format!("/proc/{pid}/cmdline")).ok()?;
    (!line.is_empty()).then(|| String::from_utf8_lossy(&line).into_owned())
}

/// Si lo abrió Lutris, Heroic u otro programa que usa umu.
fn from_store(pid: u32) -> bool {
    let Ok(all) = fs::read(format!("/proc/{pid}/environ")) else { return false };
    all.split(|b| *b == 0).any(|v| ["LUTRIS_GAME_UUID=", "HEROIC_APP_NAME=", "UMU_ID="].iter().any(|name| v.starts_with(name.as_bytes())))
}

fn is_game(line: &str, from_store: impl Fn() -> bool) -> bool {
    let mut args = line.split('\0');
    let program = args.next().unwrap_or_default();
    let path = program.to_lowercase().replace('\\', "/");
    let name = path.rsplit('/').next().unwrap_or_default();
    // Steam abre cada juego, de Linux o de Windows, con este programa, que espera a que termine.
    if name == "reaper" && line.contains("\0SteamLaunch\0") {
        // 431960 es Wallpaper Engine: fondos de pantalla.
        return args.any(|a| a.strip_prefix("AppId=").is_some_and(|id| id != "431960"));
    }
    // Lutris, que cambia su nombre por el del juego, y Roblox.
    if path.starts_with("lutris-wrapper: ") || name == "sober" {
        return true;
    }
    if name == "java" || name == "javaw" {
        return ["net.minecraft.", "org.prismlauncher.EntryPoint", "org.multimc.EntryPoint"].iter().any(|part| line.contains(part));
    }
    // Un programa de Windows que no es del sistema ni la tienda misma.
    let store = ["launcher", "battle.net", "steam", "galaxy", "eadesktop", "ubisoftconnect", "upc.exe", "crash", "helper", "webview", "setup", "install"];
    name.ends_with(".exe") && !path.contains("/windows/") && !store.iter().any(|part| name.contains(part)) && from_store()
}

#[cfg(test)]
mod tests {
    use super::is_game;

    #[test]
    fn reconoce_los_juegos_de_cada_tienda() {
        let yes = [
            "/home/ana/.local/share/Steam/ubuntu12_32/reaper\0SteamLaunch\0AppId=1145360\0--\0/home/ana/Hades",
            "lutris-wrapper: Overwatch",
            "/usr/lib/jvm/java-21/bin/java\0-Xmx4G\0-cp\0a.jar\0net.minecraft.client.main.Main",
            "Z:\\home\\ana\\Games\\Celeste\\Celeste.exe\0-novid",
        ];
        for line in yes {
            assert!(is_game(line, || true), "{line}");
        }
        let no = [
            "/home/ana/.local/share/Steam/ubuntu12_32/reaper\0SteamLaunch\0AppId=431960\0--\0wallpaper64.exe",
            "/home/ana/.local/share/Steam/ubuntu12_32/steam",
            "/usr/bin/java\0-jar\0/opt/idea.jar",
            "C:\\windows\\system32\\services.exe",
            "C:\\Program Files (x86)\\Epic Games\\Launcher\\EpicGamesLauncher.exe",
            "/usr/bin/firefox",
        ];
        for line in no {
            assert!(!is_game(line, || true), "{line}");
        }
        // Un programa cualquiera abierto con Wine.
        assert!(!is_game("Z:\\home\\ana\\notepad++.exe", || false));
    }
}
