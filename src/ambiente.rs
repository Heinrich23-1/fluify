//! Modo ambiente: si no se toca nada por un rato, quedan la portada, la hora, lo que suena y lo que sigue.

use crate::idioma::tr;
use crate::app::{App, clock};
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
    let big = Style { track: -0.045, ..b((ui.h * 0.15).min(ui.w * 0.13).round()) };
    let time = hora::clock();
    let gap = ui.w * 0.06;
    let item = app.now.item.clone();
    // La columna de la derecha: la hora y, si hay algo puesto, qué es y qué sigue.
    let hour = ui.measure(&time, big);
    let column = if item.is_some() { hour.max(ui.w * 0.3).min(ui.w * 0.44 - gap) } else { hour };
    let x = (ui.w - side - gap - column) / 2. + drift.0;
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
    if app.now.playing && !app.account.waves_off {
        skyline(app, ui, come);
    }
    ui.group(come, (0., 0.), mix(0.94, 1., come), art.center(), |ui| {
        ui.shadow(art, 14., 60., 26., fade(th.sh, 0.5));
        playing_cover(app, ui, art, 14., 2, [0.; 4]);
        let left = art.right() + gap;
        let Some(item) = &item else {
            ui.write(left, art.center().1, &time, big, th.tx, ANY);
            return;
        };
        let next = app.now.queue.first();
        // Todo junto y centrado contra la portada.
        let mut y = art.center().1 - (big.size + if next.is_some() { 288. } else { 144. }) / 2.;
        ui.write(left, y + big.size / 2., &time, big, th.tx, ANY);
        y += big.size + 30.;
        ui.write(left, y + 16., &item.name, b(32.), th.tx, column);
        ui.write(left, y + 50., &item.artists, n(19.), th.t2, column);
        y += 80.;
        progress(app, ui, rect(left, y, column, 20.));
        ui.write(left, y + 34., &clock(app.now.position_ms()), n(15.), th.t2, ANY);
        ui.label(left + column, y + 34., &clock(item.ms), n(15.), th.t2, ANY, Align::Right);
        if let Some(next) = next {
            y += 74.;
            let cover = rect(left, y, 104., 104.);
            ui.shadow(cover, 10., 24., 10., fade(th.sh, 0.4));
            ui.cover(cover, 10., &next.cover, 1);
            let (left, column) = (cover.right() + 20., column - cover.w - 20.);
            ui.write(left, y + 20., tr("Después sigue"), n(15.), th.mu, column);
            ui.write(left, y + 49., &next.name, b(21.), th.tx, column);
            ui.write(left, y + 78., &next.artists, n(17.), th.t2, column);
        }
    });
}
