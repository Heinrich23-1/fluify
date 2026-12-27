//! La animación con la que abre Fluify: el logo se llena, aparece el nombre y se da paso a la
//! interfaz. Mientras tanto el reproductor termina de vincularse, sin que se vea su ventana.

use crate::app::App;
use crate::player::Phase;
use crate::text::LOGO;
use crate::tocador;
use crate::ui::{Ui, OPEN, OUT, curve, fade, mix, rect};
use crate::view::{ANY, U, b};
use std::time::{Duration, Instant};

/// Lo que dura entera, si el reproductor ya está listo.
const WHOLE: f32 = 2.7;
const LEAVE: f32 = 0.6;
/// Lo máximo que espera al reproductor.
const LIMIT: Duration = Duration::from_secs(9);
/// Soloist tarda un momento en recordar la cuenta: hasta entonces dice que no está vinculado.
pub const PATIENCE: Duration = Duration::from_secs(6);
/// Cuándo se llena el logo: ahí suena el acorde.
const FULL: f32 = 1.5;

pub struct Intro {
    /// Desde el primer cuadro que se vio.
    since: Option<Instant>,
    leaving: Option<Instant>,
}

impl Intro {
    pub fn new() -> Self {
        Self { since: None, leaving: None }
    }
}

impl App {
    /// Sin saber todavía si falta vincular el reproductor.
    pub fn may_be_linked(&self) -> bool {
        self.unlinked.is_some_and(|u| u.elapsed() < PATIENCE)
    }

    /// Adelanta el final de la animación. Devuelve si estaba.
    pub fn skip_intro(&mut self) -> bool {
        let Some(intro) = &mut self.intro else { return false };
        if intro.leaving.is_none() {
            let now = Instant::now();
            intro.leaving = Some(now);
            // La interfaz entra mientras el logo se va.
            self.layout_since = now;
            if let Some(changes) = &mut self.changes {
                changes.since = now;
            }
        }
        true
    }

    /// Pasa a la interfaz cuando corresponde.
    pub fn follow_intro(&mut self) {
        if self.unlinked.is_some() && !self.may_be_linked() {
            self.unlinked = None;
            self.refresh_setup();
        }
        let Some(Intro { since: Some(since), leaving }) = &self.intro else { return };
        if leaving.is_some_and(|l| l.elapsed().as_secs_f32() > LEAVE) {
            self.intro = None;
            return;
        }
        let waiting = self.api.is_some() && self.step == 0 && (self.now.phase == Phase::Starting || self.may_be_linked());
        if since.elapsed().as_secs_f32() > WHOLE && (!waiting || since.elapsed() > LIMIT) {
            self.skip_intro();
        }
    }
}

/// Si la animación tapa todo, no hace falta dibujar lo de abajo.
pub fn covers(app: &App) -> bool {
    app.intro.as_ref().is_some_and(|i| i.leaving.is_none())
}

pub fn draw(app: &mut App, ui: &mut U) {
    let quiet = app.account.chime_off;
    let Some(intro) = &mut app.intro else { return };
    let since = *intro.since.get_or_insert_with(|| {
        if !quiet {
            tocador::once(RATE, chime);
        }
        Instant::now()
    });
    let th = ui.theme;
    let all = rect(0., 0., ui.w, ui.h);
    ui.block(all);
    ui.moving = true;
    let out = intro.leaving.map_or(0., |l| ui.since(l, 0., LEAVE));
    let gone = curve(OUT, out);
    let time = since.elapsed().as_secs_f32();
    let (x, y) = (ui.w / 2., ui.h / 2. - 10.);

    // El fondo es opaco: los vidrios no se ven hasta que se va.
    let mut ground = th.bg;
    ground[3] = 1. - gone;
    ui.fill(all, 0., ground);

    let step = |from: f32, long: f32| ((time - from) / long).clamp(0., 1.);
    let line = curve(OPEN, step(0.1, 0.45));
    let open = curve(OPEN, step(0.5, 0.6));
    let level = curve(OUT, step(0.75, FULL - 0.75 + 0.15));
    let word = curve(OUT, step(FULL + 0.1, 0.7));
    // Si el reproductor tarda, la luz respira.
    let breath = ((time - FULL) * 2.2).sin() * 0.5 + 0.5;

    ui.group(1. - gone, (0., 0.), mix(1., 1.22, gone), (x, y), |ui| {
        ui.glow(rect(x - 560., y - 520., 1120., 1040.), fade(th.g, 0.2 * level + 0.06 * breath * step(FULL, 0.5)));
        skyline(ui, level * mix(0.55, 1., step(FULL, 0.4)));
        for late in [0., 0.16] {
            let t = step(FULL + late, 1.);
            let r = mix(70., 330., curve(OUT, t));
            if t > 0. && t < 1. {
                ui.stroke(rect(x - r, y - r, r * 2., r * 2.), r, mix(7., 1., t), fade(th.g, 0.55 * (1. - t)));
            }
        }
        let size = 128. * (1. + 0.07 * (step(FULL, 0.45) * std::f32::consts::PI).sin());
        let name = b(76.);
        let wide = ui.measure("Fluify", name);
        // El logo se corre para hacerle lugar al nombre.
        let whole = size + 26. + wide;
        let at = mix(x, x - whole / 2. + size / 2., word);
        let slit = rect(x - 190. * line, y - 80. * open - 1.5, 380. * line, 160. * open + 3.);
        if open < 1. {
            ui.fill(rect(slit.x, y - 1.5, slit.w, 3.), 1.5, fade(th.g, 1. - open));
        }
        let draw = |ui: &mut U| {
            ui.icon(LOGO, at, y, size, 0., fade(th.tx, 0.13));
            if level > 0.995 { ui.logo(at, y, size) } else { ui.filled(LOGO, at, y, size, level, th.g) }
        };
        if open < 1. {
            ui.clipped(slit, 0., |ui| ui.group(1., (0., 0.), mix(1.35, 1., open), (x, y), draw));
        } else {
            draw(ui);
        }
        let mut place = x + whole / 2. - wide;
        for (i, letter) in ["F", "l", "u", "i", "f", "y"].into_iter().enumerate() {
            let come = curve(OUT, step(FULL + 0.18 + i as f32 * 0.05, 0.5));
            let step = ui.measure(letter, name);
            ui.group(come, (0., (1. - come) * 26.), 1., (0., 0.), |ui| {
                ui.write(place, y, letter, name, th.tx, ANY);
            });
            place += step;
        }
    });
}

const RATE: u32 = 48_000;

/// El sonido, hecho acá mismo: un soplo que sube con el líquido, dos notas y un acorde.
fn chime() -> Vec<f32> {
    let rate = RATE as f32;
    // Cuándo, altura, fuerza, cuánto tarda en apagarse y de qué lado.
    const NOTES: [(f32, f32, f32, f32, f32); 7] = [
        (0.55, 392.0, 0.16, 0.5, -0.4),
        (1.0, 587.33, 0.17, 0.55, 0.4),
        (FULL, 196.0, 0.2, 1.1, 0.),
        (FULL, 392.0, 0.13, 1., -0.3),
        (FULL, 783.99, 0.15, 0.85, 0.3),
        (FULL + 0.05, 987.77, 0.13, 0.8, -0.2),
        (FULL + 0.1, 1174.66, 0.08, 0.7, 0.5),
    ];
    let frames = (rate * 4.4) as usize;
    let mut sound = vec![0f32; frames * 2];
    let turn = std::f32::consts::TAU;
    for (from, tone, force, fall, side) in NOTES {
        let start = (from * rate) as usize;
        for i in start..frames {
            let t = (i - start) as f32 / rate;
            let body = (turn * tone * t).sin() + 0.28 * (turn * tone * 2. * t).sin() * (-t * 5.).exp() + 0.1 * (turn * tone * 3.01 * t).sin() * (-t * 11.).exp();
            let v = body * force * (t / 0.012).min(1.) * (-t / fall).exp();
            sound[i * 2] += v * (1. - side) * 0.7;
            sound[i * 2 + 1] += v * (1. + side) * 0.7;
        }
    }
    let (mut seed, mut soft) = (0x2545_f491u32, [0f32; 4]);
    for i in 0..(FULL * 1.25 * rate) as usize {
        let t = i as f32 / rate;
        let up = (t / FULL).min(1.);
        let shape = up * up * (1. - ((t - FULL) / (FULL * 0.25)).clamp(0., 1.));
        let open = 0.012 + 0.09 * up * up;
        for side in 0..2 {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            let noise = seed as f32 / u32::MAX as f32 * 2. - 1.;
            soft[side] += (noise - soft[side]) * open;
            soft[side + 2] += (soft[side] - soft[side + 2]) * open;
            sound[i * 2 + side] += soft[side + 2] * 0.5 * shape;
        }
    }
    // Un eco corto que cruza de lado le da aire.
    for (late, k) in [(0.113, 0.26), (0.197, 0.2), (0.311, 0.14)] {
        let back = (late * rate) as usize * 2;
        for i in (back..sound.len()).rev() {
            sound[i] += sound[(i - back) ^ 1] * k;
        }
    }
    let end = rate * 0.8;
    for (i, v) in sound.iter_mut().enumerate() {
        let left = (frames - i / 2) as f32;
        *v = (*v * 0.75).tanh() * (left / end).min(1.);
    }
    sound
}

/// Barras de sonido al pie, como un horizonte.
pub fn skyline<A: Clone>(ui: &mut Ui<A>, force: f32) {
    let time = ui.time;
    let c = ui.theme.g;
    let count = 60;
    let each = ui.w / count as f32;
    for i in 0..count {
        let k = i as f32;
        // Más bajas al medio, donde está el texto.
        let side = ((k + 0.5) / count as f32 * 2. - 1.).abs();
        let h = 6. + 70. * force * crate::view::swell(time, k) * mix(0.25, 1., side * side);
        ui.fill(rect(k * each + 2., ui.h - h, each - 4., h + 4.), 3., fade(c, mix(0.1, 0.34, side)));
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn el_sonido_no_satura_y_termina_callado() {
        let sound = super::chime();
        let top = sound.iter().fold(0f32, |a, v| a.max(v.abs()));
        assert!((0.2..0.75).contains(&top), "{top}");
        assert!(sound[0].abs() < 0.001 && sound.last().unwrap().abs() < 0.001);
    }
}
