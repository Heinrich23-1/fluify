//! La animación de Navidad: a la medianoche del 25, un árbol de luces que crece girando.

use crate::fiestas::{GOLD, PINE, RED, SNOW, burst, gift_on, luck, soft, spring};
use crate::idioma::tr;
use crate::ui::*;
use crate::view::{U, b, n};

const POINTS: usize = 340;
/// Vueltas que da la luz hasta la punta.
const TURNS: f32 = 7.;
/// Cuándo empieza a subir, y cuándo llega.
const START: f32 = 0.5;
const TOP: f32 = 3.2;
const STAY: f32 = 11.;
const STAR: &str = "M12 1.500l3.100 6.900 7.500.800-5.600 5 1.600 7.400L12 17.800l-6.600 3.800 1.600-7.400-5.600-5 7.500-.800z";

/// Devuelve si ya se vio bastante.
pub fn draw(ui: &mut U, t: f32, gone: f32) -> bool {
    let th = ui.theme;
    let (w, h) = (ui.w, ui.h);
    let all = rect(0., 0., w, h);
    let veil = soft(t / 0.6) * (1. - soft((gone - 0.35) / 0.65));
    ui.fill(all, 0., fade(th.bg, 0.95 * veil));
    let tall = (h * 0.56).min(560.);
    let (cx, base) = (w / 2., h * 0.1 + tall + 14.);
    let lit = soft((t - TOP) / 0.8);
    ui.glow(rect(cx - w * 0.45, base - tall * 0.6 - w * 0.34, w * 0.9, w * 0.68), fade(blend(th.g, GOLD, lit * 0.7), veil * mix(0.14, 0.26, lit)));
    snow(ui, t, veil * (1. - gone));

    let out = gone * gone;
    let (pale, deep) = if th.light { (rgb(0x2bbd80), rgb(0x086b3c)) } else { (rgb(0x9df7c6), rgb(0x12a067)) };
    let rise = soft((t - START) / (TOP - START));
    let wide = tall * 0.36;
    // Primero lo de atrás, para que lo de adelante lo tape.
    for front in [false, true] {
        for i in 0..POINTS {
            let k = i as f32 / (POINTS - 1) as f32;
            if k > rise {
                break;
            }
            let turn = k * TURNS * std::f32::consts::TAU + t * 0.55;
            let near = turn.sin();
            if (near >= 0.) != front {
                continue;
            }
            let r = wide * (1. - k).powf(0.92) + 3.;
            let mut x = cx + turn.cos() * r;
            let mut y = base - 26. - k * (tall - 52.) + near * r * 0.2;
            // Cada luz crece apenas pasa la punta que sube.
            let age = (t - START) - (TOP - START) * k * 0.8;
            let born = spring((age / 0.45).clamp(0., 1.));
            let ball = i % 17 == 8 && k < 0.93;
            let mut size = if ball { mix(8.5, 5.5, k) } else { mix(4.6, 2.6, k) } * tall / 520. * mix(0.72, 1.12, near * 0.5 + 0.5) * born;
            let mut a = mix(0.35, 1., near * 0.5 + 0.5);
            if ball {
                a = mix(0.55, 1., near * 0.5 + 0.5);
            }
            if gone > 0. {
                // Al irse se vuelve nieve.
                x += (luck(i, 61) - 0.5) * 340. * out;
                y += (luck(i, 62) - 0.1) * 260. * out;
                size *= 1. - soft(gone);
            }
            if size < 0.2 {
                continue;
            }
            let c = if ball { [RED, GOLD, if th.light { rgb(0x7fa6cc) } else { SNOW }][i / 17 % 3] } else { blend(deep, pale, mix(k, luck(i, 63), 0.45)) };
            if ball && front {
                let g = size * 4.;
                ui.glow(rect(x - g, y - g, g * 2., g * 2.), fade(c, 0.28 * a * (1. - gone)));
            }
            ui.fill(rect(x - size, y - size, size * 2., size * 2.), size, fade(c, a));
        }
    }

    // La estrella cae en su lugar cuando la luz llega arriba.
    let peak = base - tall + 8.;
    let star = spring((t - TOP + 0.35) / 0.55) * (1. - soft(gone));
    if t > TOP - 0.35 && star > 0.01 {
        let beat = 1. + 0.05 * (t * 2.6).sin();
        let side = tall * 0.125 * star * beat;
        ui.glow(rect(cx - side * 2.4, peak - side * 2.4, side * 4.8, side * 4.8), fade(GOLD, 0.5 * star.min(1.)));
        ui.icon(STAR, cx, peak, side.round().max(1.), 0., GOLD);
    }
    burst(ui, (cx, peak), t - TOP, 0, tall * 0.42, 0.9 * (1. - gone));
    for i in 1..7 {
        let at = (mix(0.08, 0.92, luck(i, 64)) * w, mix(0.08, 0.5, luck(i, 65)) * h);
        burst(ui, at, t - TOP - 0.5 - i as f32 * 0.7, i, mix(70., 120., luck(i, 66)), 0.4 * (1. - gone));
    }

    // Los regalos llegan de a uno.
    let scale = tall / 520.;
    for (i, (off, size, paper, bow)) in [(-0.27, 62., RED, SNOW), (0.25, 54., PINE, GOLD), (-0.4, 40., GOLD, RED), (0.385, 44., rgb(0x5b6ee1), SNOW)].into_iter().enumerate() {
        let come = ((t - TOP + 0.6 - i as f32 * 0.16) / 0.5).clamp(0., 1.);
        if come > 0. {
            let drop = (1. - spring(come)) * -90.;
            gift_on(ui, cx + off * tall, base + 6. + drop, size * scale, paper, bow, soft(come * 2.) * (1. - soft(gone * 1.4)));
        }
    }

    for (delay, gap, text, style, c) in [
        (TOP + 0.3, 66., tr("¡Feliz Navidad!"), b(50.), th.tx),
        (TOP + 0.7, 114., tr("Que no falte la música."), n(21.), th.t2),
    ] {
        let come = soft((t - delay) / 0.7);
        if come > 0. {
            ui.group(come * (1. - soft(gone * 1.6)), (0., (1. - come) * 22.), 1., (0., 0.), |ui| {
                ui.label(w / 2., base + gap, text, style, c, w - 40., Align::Center);
            });
        }
    }
    t > STAY
}

/// Más tupida que la de siempre, y en toda la ventana.
fn snow(ui: &mut U, t: f32, a: f32) {
    let (w, h) = (ui.w, ui.h);
    let c = if ui.theme.light { rgb(0x7fa6cc) } else { rgb(0xffffff) };
    for i in 0..110 {
        let near = luck(i, 71).powi(2);
        let size = mix(2., 6., near);
        let y = (luck(i, 72) + t * mix(26., 62., near) / (h + 20.)).fract() * (h + 20.) - 10.;
        let x = luck(i, 73) * w + (t * mix(0.4, 0.9, luck(i, 74)) + luck(i, 75) * 6.3).sin() * mix(8., 26., near);
        ui.fill(rect(x - size / 2., y - size / 2., size, size), size / 2., fade(c, a * mix(0.2, 0.6, near)));
    }
}
