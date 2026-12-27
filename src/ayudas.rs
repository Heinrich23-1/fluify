//! Explicaciones cortas: qué hace un ícono, cuánto volumen hay y desde dónde se desplaza la rueda.

use crate::app::{Act, App, Ask};
use crate::idioma::tr;
use crate::player::Repeat;
use crate::ui::*;
use crate::view::*;

const ROAM: &str = "M12 3.500v17M8 7.500l4-4 4 4M8 16.500l4 4 4-4";

pub fn draw(app: &App, ui: &mut U) {
    if let Some(roam) = ui.roam {
        let r = rect(roam.from.0 - 19., roam.from.1 - 19., 38., 38.);
        let t = curve(OUT, ui.since(roam.since, 0., 0.2));
        ui.group(t, (0., 0.), mix(0.7, 1., t), r.center(), |ui| {
            let th = ui.theme;
            ui.float(r, 19., th.pop);
            ui.icon(ROAM, r.center().0, r.center().1, 22., 1.8, th.tx);
        });
    }
    if let Some((at, text)) = ui.tip.take() {
        return bubble(ui, at.0, at.1, false, &text, 1.);
    }
    let found = ui.puzzled().and_then(|(area, act)| Some((area, explain(app, &act)?)));
    // Al irse se borra enseguida: nadie la está leyendo.
    let on = ui.ease_from(id("explicación"), 0., f32::from(u8::from(found.is_some())), 20.);
    if let Some((area, text)) = found {
        // Los de la barra de la izquierda, al costado: arriba taparían al anterior.
        if app.account.layout == 0 && area.right() < RAIL {
            let half = ui.measure(&text, m(14.)).min(320.) / 2. + 12.;
            return bubble(ui, area.right() + 14. + half, area.center().1 + 16., false, &text, on);
        }
        let below = area.y < 60.;
        bubble(ui, area.center().0, if below { area.bottom() + 6. } else { area.y - 6. }, below, &text, on);
    }
}

/// Texto en un globo, arriba o abajo de un punto y sin salirse de la ventana.
fn bubble(ui: &mut U, x: f32, y: f32, below: bool, text: &str, t: f32) {
    let th = ui.theme;
    let st = m(14.);
    let w = ui.measure(text, st).min(320.) + 24.;
    let left = (x - w / 2.).clamp(8., (ui.w - w - 8.).max(8.));
    let r = rect(left, if below { y } else { y - 32. }, w, 32.);
    let slip = if below { -4. } else { 4. };
    ui.group(t, (0., (1. - t) * slip), 1., (0., 0.), |ui| {
        ui.shadow(r, 9., 14., 4., fade(th.sh, 0.4));
        ui.fill(r, 9., th.tx);
        let c = if th.light { rgb(0xffffff) } else { rgb(0x0b0d0c) };
        ui.label(r.center().0, r.center().1, text, st, c, w - 20., Align::Center);
    });
}

/// Qué hace un botón que solo tiene un ícono.
fn explain(app: &App, act: &Act) -> Option<String> {
    let liked = |uri: &str| if app.liked(uri) { tr("Quitar de Me gusta") } else { tr("Guardar en Me gusta") };
    let text = match act {
        Act::Home => tr("Inicio"),
        Act::Likes => tr("Me gusta"),
        Act::Stats(_) => tr("Estadísticas"),
        Act::Explore => tr("Explorar"),
        Act::Diary => tr("Bitácora"),
        Act::News => tr("Novedades"),
        Act::Back => tr("Volver"),
        Act::Ahead => tr("Adelante"),
        Act::OrderMenu => tr("Ordenar playlists"),
        Act::Sort(_) => tr("Duración"),
        Act::Remain if app.account.remain => tr("Ver cuánto dura"),
        Act::Remain => tr("Ver cuánto falta"),
        Act::Ask(Ask::Rename(_)) => tr("Cambiar nombre"),
        Act::Mute if app.now.volume == 0 => tr("Volver a oír (Ctrl + M)"),
        Act::Mute => tr("Silenciar (Ctrl + M)"),
        Act::Unsearch(_) => tr("Quitar del historial"),
        Act::Search => tr("Buscar (Ctrl + K)"),
        Act::Looks => tr("Ajustes"),
        Act::Fold if app.low => tr("Ampliar lo que suena"),
        Act::Fold => tr("Reducir lo que suena"),
        Act::RailMenu => tr("Barra lateral"),
        Act::Open(tile) => return Some(tile.name.clone()),
        Act::PlayTile(_) | Act::PlayAll => tr("Reproducir"),
        Act::Mix => tr("Mezclar y reproducir"),
        Act::Enqueue(_) => tr("Agregar a la fila"),
        Act::Like(uri) => liked(uri),
        Act::Menu(..) | Act::ListMenu(_) => tr("Más opciones"),
        Act::Grow => tr("Ver en grande"),
        Act::Shrink => tr("Cerrar"),
        Act::Toggle if app.now.playing => tr("Pausar (espacio)"),
        Act::Toggle => tr("Reproducir (espacio)"),
        Act::Next => tr("Siguiente (Ctrl + →)"),
        Act::Previous => tr("Anterior (Ctrl + ←)"),
        Act::Shuffle if app.now.shuffle => tr("Aleatorio activado"),
        Act::Shuffle => tr("Aleatorio"),
        Act::Repeat => match app.now.repeat {
            Repeat::Off => tr("Repetir"),
            Repeat::Context => tr("Repitiendo todo"),
            Repeat::Track => tr("Repitiendo esta canción"),
        },
        Act::Waves if !app.account.waves_off && app.now.playing && crate::medidor::levels().is_none() => if cfg!(windows) { tr("Windows no me está pasando el volumen") } else { tr("El sistema no me está pasando el volumen") },
        Act::WordsOff => tr("El nombre de la canción se manda a LRCLIB"),
        Act::Fade => tr("Al cambiarlo, la música se corta un momento"),
        Act::Web(_) => tr("Abrir en Spotify"),
        Act::Profile => tr("Tu perfil"),
        Act::Devices => tr("Elegir dónde suena"),
        Act::Tuner => tr("Ecualizador"),
        Act::Shelf if app.shelf => tr("Cerrar la fila"),
        Act::Shelf => tr("Ver la fila (Ctrl + J)"),
        Act::Ask(Ask::New(_)) => tr("Nueva playlist"),
        Act::Own => tr("Tu música"),
        Act::ClearFilter | Act::ClearSearch => tr("Borrar lo escrito"),
        Act::MenuBack => tr("Volver"),
        Act::Unpick => tr("Dejar de elegir"),
        Act::LineRemove(_) => tr("Quitar de la fila"),
        Act::ChangesClose | Act::Hush => tr("Cerrar"),
        Act::Window(0) => tr("Minimizar"),
        Act::Window(1) if app.full => tr("Salir de pantalla completa (F11)"),
        Act::Window(1) if app.maximized => tr("Restaurar"),
        Act::Window(1) => tr("Maximizar"),
        Act::Window(_) => tr("Cerrar"),
        _ => return None,
    };
    Some(text.into())
}
