//! Modo ambiente: si no se toca nada por un rato, quedan la portada, la hora y los colores.

use crate::app::App;
use crate::hora;
use crate::medidor;
use crate::text::Style;
use crate::ui::*;
use crate::view::*;

pub fn draw(app: &App, ui: &mut U, since: std::time::Instant) {
    let th = ui.theme;
    let come = curve(OUT, ui.since(since, 0., 1.2));
    let all = rect(0., 0., ui.w, ui.h);
    ui.block(all);
    ui.fill(all, 0., fade(th.bg, come));
    if th.glass {
        ui.group(come, (0., 0.), 1., (0., 0.), |ui| ui.wall());
    }
    ui.idle |= app.now.playing;
    // Se corre apenas todo el tiempo, para no dejar marcas en pantallas OLED.
    let t = ui.time;
    let drift = ((t * 0.045).sin() * 14., (t * 0.061).cos() * 10.);
    let side = (ui.h * 0.5).min(ui.w * 0.42);
    let clock = Style { track: -0.045, ..b((ui.h * 0.17).min(ui.w * 0.15).round()) };
    let time = hora::clock();
    let gap = ui.w * 0.06;
    let wide = side + gap + ui.measure(&time, clock);
    let x = (ui.w - wide) / 2. + drift.0;
    let art = rect(x, (ui.h - side) / 2. + drift.1, side, side);
    if let (Some((_, _, born, tint)), false) = (ui.covers.wall.clone(), th.glass) {
        let grow = ui.since(born, 0., 1.);
        let beat = match medidor::levels() {
            Some(l) => l[..6].iter().sum::<f32>() / 6.,
            None => (t * 1.05).sin() * 0.5 + 0.5,
        };
        let c = hsl(tint.hue, (tint.saturation * 1.1).min(0.8), if th.light { 0.62 } else { 0.42 });
        let r = rect(art.center().0 - side * 1.5, art.center().1 - side * 1.5, side * 3., side * 3.);
        ui.glow(r.scaled(0.95 + 0.1 * beat), fade(c, come * grow * (0.55 + 0.3 * beat)));
        let far = rect(ui.w - side * 1.1, ui.h - side * 0.9, side * 2., side * 1.8);
        ui.glow(far, fade(c, come * grow * 0.35));
    }
    ui.group(come, (0., 0.), mix(0.94, 1., come), art.center(), |ui| {
        ui.shadow(art, 14., 60., 26., fade(th.sh, 0.5));
        playing_cover(app, ui, art, 14., 2, [0.; 4]);
        ui.write(art.right() + gap, art.center().1, &time, clock, th.tx, ANY);
    });
}
