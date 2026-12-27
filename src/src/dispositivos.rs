//! Llevar la música a otro dispositivo de la cuenta, y manejarla desde acá mientras suena allá.

use crate::tf;
use crate::api::{self, Api, Device};
use crate::app::{Act, App, item_of, job, post, serial};
use crate::player::{self, Now, Phase, Repeat};
use crate::idioma::tr;
use crate::ui::*;
use crate::view::*;
use std::time::{Duration, Instant};

const DESK: &str = "M4 5h16v11H4zM9 20h6M12 16v4";
const PHONE: &str = "M7.500 3.500h9v17h-9zM11 17.500h2";
const SPEAKER: &str = "M7 3.500h10v17H7zM12 11.500a2.800 2.800 0 1 0 0 5.600 2.800 2.800 0 0 0 0-5.600zM12 7.300h.01";
const SCREEN: &str = "M3.500 6h17v11h-17zM8 20h8";
/// El botón que abre la lista: una pantalla con un parlante adelante.
const PLACES: &str = "M10 17H4V5h15v4M13.500 11.500h6v8.500h-6zM16.500 16.800h.01";

/// Cada cuánto se le pregunta a Spotify qué suena allá.
const ASK: Duration = Duration::from_secs(5);
/// Lo que Spotify tarda en contar un cambio recién hecho.
const SETTLE: Duration = Duration::from_millis(900);

/// El dispositivo donde suena la música, cuando no es esta PC.
pub struct Away {
    pub device: Device,
    since: Instant,
    /// Cuándo toca volver a preguntar.
    due: Instant,
    busy: bool,
    /// Sube con cada orden: una respuesta anterior a ella ya no vale.
    turn: u64,
    /// Canción de la que ya se pidió lo que sigue.
    queued: String,
    /// La música ya sonaba allá: no la mandó Fluify.
    found: bool,
}

fn icon(kind: &str) -> &'static str {
    match kind {
        "Smartphone" | "Tablet" => PHONE,
        "Speaker" | "AVR" | "STB" | "AudioDongle" | "CastAudio" => SPEAKER,
        "TV" | "CastVideo" | "GameConsole" => SCREEN,
        _ => DESK,
    }
}

impl App {
    pub fn act_device(&mut self, act: Act) {
        match act {
            Act::Devices => {
                self.picker = if self.picker.is_some() { None } else { Some((Instant::now(), self.click)) };
                self.look_around();
            }
            Act::SendTo(device) => self.send_to(device),
            Act::BringBack => self.bring_back(),
            _ => {}
        }
    }

    /// Pide la lista de dispositivos.
    pub fn look_around(&mut self) {
        let Some(api) = self.api.clone() else { return };
        job(move || {
            let result = api.devices();
            post(move |app| {
                app.around_known = true;
                match result {
                    Ok(all) => {
                        app.around = all.into_iter().filter(|d| d.name != player::DEVICE).collect();
                        if app.around.iter().any(|d| d.active) {
                            app.seek_away();
                        }
                    }
                    Err(e) if app.around.is_empty() => app.failed(&e),
                    Err(_) => {}
                }
            });
        });
    }

    fn send_to(&mut self, device: Device) {
        self.picker = None;
        if self.is_own_playing() {
            return self.say(tr("Tu música suena solo en esta PC."));
        }
        if self.away.as_ref().is_some_and(|a| a.device.id == device.id) {
            return;
        }
        let now = Instant::now();
        let id = device.id.clone();
        self.say(&tf!("Pasando la música a {}", device.name));
        self.now.volume = device.volume.unwrap_or(self.now.volume);
        let before = self.away.take().map(|a| a.device);
        self.away = Some(Away { device, since: now, due: now + SETTLE, busy: false, turn: 0, queued: String::new(), found: false });
        if self.resting() {
            // Todavía no sonó nada acá: arranca allá con lo de la vez pasada.
            return self.resume();
        }
        let play = self.now.playing;
        let Some(api) = self.api.clone() else { return };
        serial(move || {
            let result = api.transfer(&id, play);
            post(move |app| {
                if let Err(e) = result {
                    // La música no se movió.
                    match (before, &mut app.away) {
                        (Some(before), Some(away)) => away.device = before,
                        _ => app.away = None,
                    }
                    app.say(&match e {
                        api::Error::Status(404, _) => tr("Ese dispositivo ya no está. Abre Spotify ahí e inténtalo de nuevo.").into(),
                        e => e.to_string(),
                    });
                }
            });
        });
    }

    fn bring_back(&mut self) {
        self.picker = None;
        if self.away.is_none() {
            return;
        }
        if self.now.phase != Phase::Ready {
            return self.say(tr("Primero hay que configurar el reproductor de esta PC."));
        }
        let Some(api) = self.api.clone() else { return };
        self.say(tr("Trayendo la música a esta PC"));
        self.player.say("activate");
        let play = self.now.playing;
        serial(move || {
            let result = home(&api).and_then(|id| api.transfer(&id, play));
            post(move |app| match result {
                Ok(()) => {
                    app.away = None;
                    app.player.say("get_queue");
                }
                Err(e) => app.failed(&e),
            });
        });
    }

    /// Una orden simple, para donde esté sonando la música.
    pub fn order(&mut self, what: &'static str) {
        if self.away.is_none() {
            if what == "play" && self.now.active == Some(false) {
                // Si no, seguiría en el último dispositivo que sonó.
                self.player.say("activate");
            }
            return self.player.say(what);
        }
        let (method, order) = match what {
            "skip_next" => ("POST", "next"),
            "skip_prev" => ("POST", "previous"),
            other => ("PUT", other),
        };
        if method == "PUT" {
            let at = self.now.position_ms();
            self.now.place(at, what == "play");
        }
        self.tell_away(method, order.into());
    }

    pub fn seek_to(&mut self, ms: u64) {
        match self.away {
            Some(_) => self.tell_away("PUT", format!("seek?position_ms={ms}")),
            None => self.player.set("seek", "position_ms", ms),
        }
    }

    pub fn repeat_mode(&mut self) {
        let mode = match self.now.repeat {
            Repeat::Off => "off",
            Repeat::Context => "context",
            Repeat::Track => "track",
        };
        match self.away {
            Some(_) => self.tell_away("PUT", format!("repeat?state={mode}")),
            None => self.player.repeat(self.now.repeat),
        }
    }

    /// Agrega una canción a la fila de reproducción.
    pub fn line_up(&mut self, uri: &str) {
        match self.away {
            Some(_) => self.tell_away("POST", format!("queue?uri={}", api::encode(uri))),
            None => self.player.set("add_to_queue", "uri", uri),
        }
    }

    pub fn tell_away(&mut self, method: &'static str, order: String) {
        self.do_away(move |api| api.command(method, &order));
    }

    /// Hace algo en el otro dispositivo, y en un momento mira cómo quedó.
    pub fn do_away(&mut self, f: impl FnOnce(&Api) -> Result<(), api::Error> + Send + 'static) {
        let (Some(away), Some(api)) = (&mut self.away, self.api.clone()) else { return };
        away.turn += 1;
        away.queued.clear();
        away.due = Instant::now() + ASK;
        serial(move || {
            let result = f(&api);
            post(move |app| {
                if let Some(away) = &mut app.away {
                    away.due = Instant::now() + SETTLE;
                }
                if let Err(e) = result {
                    app.say(&match e {
                        api::Error::Status(404, _) => tr("Ese dispositivo se desconectó. Elige otro, o esta PC.").into(),
                        api::Error::Status(403, _) => tr("Ese dispositivo no acepta esa orden.").into(),
                        e => e.to_string(),
                    });
                }
            });
        });
    }

    /// Pregunta qué suena allá cuando corresponde. Devuelve cuánto falta para la próxima vez.
    pub fn follow_away(&mut self) -> Duration {
        let now = Instant::now();
        let ends = self.now.playing.then(|| {
            let left = self.now.item.as_ref().map_or(0, |i| i.ms).saturating_sub(self.now.position_ms());
            now + Duration::from_millis(left) + SETTLE
        });
        if self.away.is_none() {
            // Soloist también cuenta lo que suena en los otros dispositivos, pero no en cuál.
            if self.now.active == Some(false) && self.now.playing {
                self.seek_away();
            }
            return Duration::from_secs(60);
        }
        let Some(away) = &mut self.away else { return Duration::from_secs(60) };
        // Al terminar la canción no hace falta esperar todo el turno.
        let due = ends.map_or(away.due, |e| away.due.min(e));
        if away.busy {
            return ASK;
        }
        if due > now {
            return due - now;
        }
        let Some(api) = self.api.clone() else { return ASK };
        (away.busy, away.due) = (true, now + ASK);
        let turn = away.turn;
        job(move || {
            let result = api.playback();
            post(move |app| app.heard_away(turn, result));
        });
        ASK
    }

    /// Averigua si la música suena en otro dispositivo, y en cuál.
    fn seek_away(&mut self) {
        let recent = |at: Option<Instant>| at.is_some_and(|at| at.elapsed() < ASK);
        // Lo que se acaba de poner acá tarda un momento en empezar.
        if self.away.is_some() || self.now.active == Some(true) || self.is_own_playing() || self.expected.is_some() || recent(self.sought) || recent(self.leapt) {
            return;
        }
        let Some(api) = self.api.clone() else { return };
        let now = Instant::now();
        self.sought = Some(now);
        job(move || {
            let result = api.playback();
            post(move |app| {
                let Ok(Some(playback)) = result else { return };
                if app.away.is_some() || app.now.active == Some(true) || app.is_own_playing() || app.expected.is_some() || recent(app.leapt) {
                    return;
                }
                if !playback.playing || playback.device.name == player::DEVICE {
                    return;
                }
                let device = playback.device.clone();
                app.rest = None;
                app.away = Some(Away { device, since: now, due: Instant::now() + ASK, busy: false, turn: 0, queued: String::new(), found: true });
                app.heard_away(0, Ok(Some(playback)));
            });
        });
    }

    fn heard_away(&mut self, turn: u64, result: Result<Option<api::Playback>, api::Error>) {
        let Some(away) = &mut self.away else { return };
        away.busy = false;
        let away_found = away.found;
        if away.turn != turn {
            return;
        }
        let playback = match result {
            Ok(Some(p)) => p,
            // Se apagó, o hace rato que está en pausa.
            Ok(None) => {
                let at = self.now.position_ms();
                self.now.place(at, false);
                if away_found {
                    self.away = None;
                }
                return;
            }
            Err(api::Error::LoggedOut) => return self.failed(&api::Error::LoggedOut),
            Err(_) => return,
        };
        if playback.device.name == player::DEVICE {
            // Alguien trajo la música a esta PC. Recién movida, Spotify todavía puede contar lo de antes.
            if away.since.elapsed() > Duration::from_secs(8) {
                self.away = None;
            }
            return;
        }
        away.device = playback.device;
        let uri = playback.track.as_ref().map(|t| t.uri.clone()).unwrap_or_default();
        let ask = !uri.is_empty() && away.queued != uri;
        if ask {
            away.queued = uri;
        }
        self.now.volume = away.device.volume.unwrap_or(self.now.volume);
        self.now.shuffle = playback.shuffle;
        self.now.repeat = match playback.repeat.as_str() {
            "context" => Repeat::Context,
            "track" => Repeat::Track,
            _ => Repeat::Off,
        };
        if let Some(track) = playback.track {
            self.show_item(Some(item_of(track)));
        }
        self.now.place(playback.ms, playback.playing);
        if self.line_waits() {
            self.hold_line();
        }
        if let Some(api) = self.api.clone().filter(|_| ask) {
            job(move || {
                let Ok(next) = api.upcoming() else { return };
                post(move |app| {
                    if app.away.is_some() {
                        app.now.queue = next.into_iter().map(item_of).collect();
                        app.hold_line();
                    }
                });
            });
        }
    }

    /// Mientras suena en otro lado, lo que cuenta el reproductor de esta PC no se muestra.
    pub fn away_holds(&mut self, now: &Now) -> bool {
        let Some(away) = &self.away else { return false };
        if now.active.unwrap_or(now.playing) && away.since.elapsed() > Duration::from_secs(5) {
            // Empezó a sonar acá: la música volvió.
            self.away = None;
            self.player.say("get_queue");
            return false;
        }
        let before = std::mem::replace(&mut self.now.phase, now.phase.clone());
        (self.now.pid, self.now.active) = (now.pid, now.active);
        if before != self.now.phase {
            self.refresh_setup();
        }
        true
    }
}

/// Id de esta PC para Spotify. Recién activada puede tardar un momento en figurar.
fn home(api: &Api) -> Result<String, api::Error> {
    for wait in [0, 400, 900, 1500] {
        std::thread::sleep(Duration::from_millis(wait));
        if let Some(id) = api.device(player::DEVICE)? {
            return Ok(id);
        }
    }
    Err(api::Error::Other(tr("Spotify no ve el reproductor de esta PC.").into()))
}

/// Botón que abre la lista. En verde si la música suena en otro lado.
pub fn places(app: &App, ui: &mut U, x: f32, y: f32, size: f32) {
    let c = if app.away.is_some() { ui.theme.g } else { ui.theme.t2 };
    button(ui, x, y, size, PLACES, size * 0.48, 1.7, c, None, Act::Devices);
}

/// Dónde suena, en un renglón centrado que también abre la lista.
pub fn label(app: &App, ui: &mut U, x: f32, y: f32, room: f32) {
    let th = ui.theme;
    let text = match &app.away {
        Some(a) => tf!("En {}", a.device.name),
        None => tr("En esta PC").into(),
    };
    let st = m(13.);
    let w = (ui.measure(&text, st) + 44.).min(room);
    let r = rect(x - w / 2., y - 13., w, 26.);
    let key = id("dónde suena");
    let hot = ui.hit(key, r, Act::Devices);
    let on = ui.ease(key, f32::from(u8::from(hot)), 16.);
    ui.fill(r, 13., fade(th.ov, on));
    let c = if app.away.is_some() { th.g } else { blend(th.mu, th.tx, on) };
    ui.icon(PLACES, r.x + 17., y, 17., 1.7, c);
    ui.write(r.x + 32., y, &text, st, c, w - 42.);
}

/// La lista de dispositivos.
pub fn picker(app: &App, ui: &mut U) {
    let Some((since, from)) = app.picker else { return };
    let th = ui.theme;
    ui.hit(id("fuera dispositivos"), rect(0., 0., ui.w, ui.h), Act::Devices);
    let t = curve(OUT, ui.since(since, 0., 0.25));
    let here = app.away.is_none();
    let rows = app.around.len() + 1;
    let hint = tr("Para que aparezca otro, abre Spotify ahí con tu cuenta.");
    let (w, h) = (330., 62. + rows.min(6) as f32 * 58. + 66.);
    let up = from.1 > ui.h / 2.;
    let x = (from.0 - w / 2.).clamp(12., (ui.w - w - 12.).max(12.));
    let y = if up { from.1 - h - 22. } else { from.1 + 22. };
    let r = rect(x, y.clamp(12., (ui.h - h - 12.).max(12.)), w, h);
    let slip = if up { 12. } else { -12. };
    ui.group(t, (0., (1. - t) * slip), mix(0.96, 1., t), from, |ui| {
        ui.float(r, 20., th.pop);
        ui.block(r);
        ui.write(r.x + 20., r.y + 32., tr("¿Dónde quieres escuchar?"), b(18.), th.tx, ANY);
        let body = rect(r.x + 8., r.y + 58., w - 16., rows.min(6) as f32 * 58.);
        ui.scroll(id("dispositivos"), body, |ui, at| {
            let line = |ui: &mut U, i: usize, name: &str, note: &str, icon: &'static str, on: bool, open: bool, act: Act| {
                let row = rect(body.x, body.y + i as f32 * 58. - at, body.w, 58.);
                let key = id(("dispositivo", i, name));
                let hot = ui.hit(key, row, if open { act } else { Act::Nothing }) && open;
                let k = ui.ease(key, f32::from(u8::from(hot)), 18.);
                ui.group(if open { 1. } else { 0.5 }, (0., 0.), 1., (0., 0.), |ui| {
                    ui.fill(row, 12., fade(th.ov, k));
                    let c = if on { th.g } else { th.tx };
                    ui.icon(icon, row.x + 31., row.center().1, 25., 1.7, c);
                    ui.write(row.x + 62., row.y + 20., name, m(15.), c, row.w - 110.);
                    ui.write(row.x + 62., row.y + 40., note, n(13.), th.mu, row.w - 110.);
                });
                if on {
                    bars(ui, row.right() - 26., row.center().1, 16., th.g, app.now.playing);
                }
            };
            let ready = app.now.phase == Phase::Ready;
            let note = if here && ready { tr("Suena aquí") } else if ready { tr("Traer la música") } else { tr("Falta configurar el reproductor") };
            line(ui, 0, tr("Esta PC"), note, DESK, here, ready, if here { Act::Devices } else { Act::BringBack });
            for (i, d) in app.around.iter().enumerate() {
                let on = app.away.as_ref().is_some_and(|a| a.device.id == d.id);
                let note = if d.closed {
                    tr("No se deja manejar desde otras apps")
                } else if on {
                    tr("Suena ahí")
                } else if d.active {
                    tr("En uso")
                } else {
                    tr("Disponible")
                };
                line(ui, i + 1, &d.name, note, icon(&d.kind), on, !d.closed, Act::SendTo(d.clone()));
            }
            rows as f32 * 58.
        });
        let text = if app.around_known { hint } else { tr("Buscando dispositivos…") };
        for (i, l) in ui.wrap(text, n(13.), w - 40., 2).iter().enumerate() {
            ui.write(r.x + 20., body.bottom() + 24. + i as f32 * 18., l, n(13.), th.mu, w - 36.);
        }
    });
}
