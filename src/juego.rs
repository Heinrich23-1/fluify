//! Modo juego: mientras se juega, Fluify es una barra chica, sin animaciones, que se
//! maneja con atajos de teclado. Cómo se detecta el juego y quién escucha los atajos cambia en
//! Linux: está en `linux/partida.rs` y `linux/atajos.rs`.

use crate::idioma::tr;
use crate::app::{Act, App, post};
#[cfg(not(windows))]
use crate::partida as sys;
#[cfg(windows)]
use crate::sys;
use crate::ui::*;
use crate::view::{ANY, GROW, NEXT, PAUSE, PLAY, PREV, U, as_track, button, go, m, n};
use std::sync::Once;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
#[cfg(windows)]
use windows::Win32::Foundation::HWND;
#[cfg(windows)]
use windows::Win32::UI::Input::KeyboardAndMouse::*;

pub const WIDE: f32 = 400.;
pub const TALL: f32 = 68.;

#[cfg(windows)]
/// Con Ctrl y Alt. El orden es el que espera `shortcut`.
const KEYS: [VIRTUAL_KEY; 6] = [VK_SPACE, VK_RIGHT, VK_LEFT, VK_UP, VK_DOWN, VK_F];
#[cfg(windows)]
pub const FIRST: i32 = 40;

static WATCH: AtomicBool = AtomicBool::new(false);

/// Prende o apaga la detección de juegos.
pub fn watch(on: bool) {
    static THREAD: Once = Once::new();
    WATCH.store(on, Ordering::Relaxed);
    if on {
        THREAD.call_once(|| {
            std::thread::spawn(look);
        });
    }
}

fn look() {
    let mut game: Option<(u32, String)> = None;
    loop {
        std::thread::sleep(Duration::from_secs(2));
        // Se sigue hasta que el juego se cierra: salir un momento con Alt+Tab no cuenta.
        if let Some((pid, path)) = &game {
            if !sys::still_open(*pid, path) {
                game = None;
                post(|app| app.game_over());
            }
        } else if WATCH.load(Ordering::Relaxed)
            && let Some(found) = sys::full_screen_game()
        {
            let name = found.1.rsplit(['\\', '/']).next().unwrap_or_default().to_owned();
            game = Some(found);
            post(move |app| app.game_on(name));
        }
    }
}

impl App {
    fn game_on(&mut self, name: String) {
        self.game.found = Some(name);
        // Sin sesión o a mitad de la configuración no hay nada que achicar.
        if self.step == 0 && self.api.is_some() && !self.account.game_off && (!self.tray || self.now.playing) {
            self.act(Act::Game);
        }
    }

    fn game_over(&mut self) {
        if self.game.found.take().is_some() {
            self.game.on = false;
        }
    }
}

#[cfg(windows)]
/// Los atajos existen solo en modo juego, para no quitárselos a otros programas.
pub fn shortcuts(window: HWND, on: bool) {
    for (i, key) in KEYS.iter().enumerate() {
        let id = FIRST + i as i32;
        // El volumen se puede dejar apretado.
        let repeat = if matches!(*key, VK_UP | VK_DOWN) { HOT_KEY_MODIFIERS(0) } else { MOD_NOREPEAT };
        // SAFETY: ventana propia. Si otro programa ya usa el atajo, queda para él.
        unsafe {
            if on {
                let _ = RegisterHotKey(Some(window), id, MOD_CONTROL | MOD_ALT | repeat, u32::from(key.0));
            } else {
                let _ = UnregisterHotKey(Some(window), id);
            }
        }
    }
}

pub fn shortcut(app: &mut App, index: usize) {
    let volume = |app: &mut App, by: f32| app.volume(f32::from(app.now.volume) / 100. + by, true);
    match index {
        0 => app.toggle(),
        1 => app.skip(true),
        2 => app.skip(false),
        3 => volume(app, 0.05),
        4 => volume(app, -0.05),
        5 => app.game.hidden = !app.game.hidden,
        _ => {}
    }
}

pub fn draw(app: &App, ui: &mut U) {
    let th = ui.theme;
    // Un color liso: el vidrio le costaría trabajo a la placa de video.
    let back = [th.pop[0], th.pop[1], th.pop[2], 1.];
    ui.fill(rect(0., 0., ui.w, ui.h), 0., back);
    let y = 32.;
    let right = ui.w - 30.;
    button(ui, right, y, 40., GROW, 17., 1.8, th.t2, None, Act::Ungame);
    button(ui, right - 42., y, 40., NEXT, 20., 0., th.tx, None, Act::Next);
    let icon = if app.now.playing { PAUSE } else { PLAY };
    go(ui, id("tocar barra"), right - 84., y, 38., icon, Act::Toggle);
    button(ui, right - 126., y, 40., PREV, 20., 0., th.tx, None, Act::Previous);
    let Some(item) = &app.now.item else {
        ui.write(18., y, tr("No suena nada"), m(15.), th.t2, ANY);
        return;
    };
    ui.cover(rect(10., 9., 46., 46.), 8., &as_track(item).cover, 0);
    let room = right - 126. - 24. - 68.;
    let volume = app.now.volume;
    ui.write(68., y - 10., &item.name, m(15.), th.tx, room);
    ui.write(68., y + 11., &format!("Vol. {volume} · {}", item.artists), n(13.), th.mu, room);
    let at = if item.ms == 0 { 0. } else { app.now.position_ms() as f32 / item.ms as f32 };
    ui.fill(rect(0., ui.h - 4., ui.w, 4.), 0., th.tr);
    ui.fill(rect(0., ui.h - 4., ui.w * at, 4.), 0., th.g);
}
