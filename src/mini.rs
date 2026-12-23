//! Mini reproductor: una ventana chica, siempre visible.

use crate::idioma::tr;
use crate::app::{Act, App, clock};
use crate::ui::*;
use crate::view::*;

pub const WIDE: f32 = 280.;
pub const TALL: f32 = 416.;

pub fn draw(app: &App, ui: &mut U) {
    let th = ui.theme;
    let all = rect(0., 0., ui.w, ui.h);
    ui.fill(all, 0., th.bg);
    if th.glass {
        ui.wall();
    }
    let side = ui.w;
    let art = rect(0., 0., side, side);
    let Some(item) = app.now.item.clone() else {
        ui.icon(NOTE, side / 2., side / 2., 80., 1.2, fade(th.mu, 0.5));
        ui.label(side / 2., side + 40., tr("Elige algo para escuchar"), m(16.), th.t2, side - 30., Align::Center);
        corner(ui, 1.);
        return;
    };
    playing_cover(app, ui, art, 0., 2, [1., side, side * 0.72, 0.]);
    let x = 18.;
    let room = side - 2. * x - 48.;
    ui.write(x, side + 6., &item.name, b(19.), th.tx, room);
    ui.write(x, side + 29., &item.artists, n(14.), th.t2, room);
    heart(app, ui, side - 32., side + 16., 44., 21., &item.uri, th.t2);
    progress(app, ui, rect(x, side + 45., side - 2. * x, 18.));
    ui.write(x, side + 70., &clock(app.now.position_ms()), n(12.), th.mu, ANY);
    ui.label(side - x, side + 70., &clock(item.ms), n(12.), th.mu, ANY, Align::Right);
    transport(app, ui, side / 2., side + 102., 46., 2.);
    // Los botones de la ventana aparecen al acercar el mouse.
    let over = ui.inside;
    let on = ui.ease(id("mini"), f32::from(u8::from(over)), 14.);
    if on > 0.01 {
        ui.shade(rect(0., 0., side, 84.), fade(rgba(0x00000090), on), rgba(0x00000000), false);
        corner(ui, on);
    }
}

fn corner(ui: &mut U, on: f32) {
    let c = if on < 1. || ui.theme.light { rgb(0xffffff) } else { ui.theme.tx };
    let right = ui.w - 28.;
    ui.fill(rect(right - 18., 10., 36., 36.), 18., fade(rgba(0x00000070), on));
    button(ui, right, 28., 36., GROW, 16., 1.8, fade(c, on), None, Act::Mini);
}
