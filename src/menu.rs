//! Menú de opciones de una canción, y los cambios en las listas.

use crate::tf;
use crate::api::{self, Source, Tile};
use crate::app::{Act, App, Ask, Edit, Field, Menu};
use crate::foto::Photo;
use crate::idioma::tr;
use crate::musica::is_own;
use crate::ui::*;
use crate::view::*;
use std::time::Instant;

const TRASH: &str = "M5 7h14M10 7V4.500h4V7M7 7l1 12.500h8L17 7";
pub const PERSON: &str = "M12 4a4 4 0 1 0 0 8 4 4 0 0 0 0-8zM4.500 20a7.500 7.500 0 0 1 15 0";
const DISC: &str = "M12 4a8 8 0 1 0 0 16 8 8 0 0 0 0-16zM12 10.300a1.700 1.700 0 1 0 0 3.400 1.700 1.700 0 0 0 0-3.400z";
const LINK: &str = "M10 14l4-4M8.500 11l-2.500 2.500a3.500 3.500 0 0 0 5 5L13.500 16M10.500 8L13 5.500a3.500 3.500 0 0 1 5 5L15.500 13";
pub const PICTURE: &str = "M5 5h14v14H5zM5 16l4.500-4.500 4 4 2-2L19 17M15 8.300a.800.800 0 1 0 0 1.600.800.800 0 0 0 0-1.600z";
pub const PENCIL: &str = "M5 19l1-4L16.500 4.500l3 3L9 18zM14 7l3 3";
pub const PLUS: &str = "M12 5v14M5 12h14";

const ROW: f32 = 42.;
const WIDE: f32 = 300.;

/// Lugar del menú: al lado del clic, sin salirse de la ventana.
fn place(ui: &U, from: (f32, f32), h: f32) -> Rect {
    let x = if from.0 + WIDE + 12. > ui.w { from.0 - WIDE } else { from.0 };
    rect(x.max(12.), (from.1 + 4.).min(ui.h - h - 12.).max(30.), WIDE, h)
}

fn row(ui: &mut U, r: Rect, icon: Option<(&'static str, f32)>, text: &str, act: Act) -> bool {
    let th = ui.theme;
    let key = id(("opción", text));
    let hot = ui.hit(key, r, act);
    let on = ui.ease(key, f32::from(u8::from(hot)), 18.);
    ui.fill(r, 10., fade(th.ov, on));
    let mut x = r.x + 14.;
    if let Some((icon, line)) = icon {
        ui.icon(icon, r.x + 23., r.center().1, 19., line, th.t2);
        x = r.x + 46.;
    }
    ui.write(x, r.center().1, text, m(15.), th.tx, r.right() - x - 10.);
    hot
}

pub fn draw(app: &mut App, ui: &mut U) {
    if app.list_menu.is_some() {
        list_menu(app, ui);
    }
    let Some(menu) = &app.menu else { return };
    ui.hit(id("fuera menu"), rect(0., 0., ui.w, ui.h), Act::MenuClose);
    let t = curve(OUT, ui.since(menu.since, 0., 0.2));
    if menu.lists {
        lists(app, ui, menu, t);
        // Las listas llegan de a cincuenta: se piden todas para poder buscarlas.
        if app.library_pending() {
            app.more_library();
        }
        app.look_inside();
        return;
    }
    let Some(track) = menu.tracks.first() else { return };
    if menu.tracks.len() > 1 {
        return many(app, ui, menu, t);
    }
    let done = |act: Act| Act::Pick(Box::new(act));
    let song = app.editable_song(&track.uri);
    let mut rows: Vec<(&'static str, f32, String, Act)> = vec![(ADD, 1.8, tr("Agregar a la fila").into(), done(Act::Enqueue(track.clone())))];
    if song {
        rows.push((PLUS, 1.9, tr("Agregar a una playlist").into(), Act::MenuLists));
        if let Some((uri, name)) = &menu.remove {
            let edit = Edit::Remove { tracks: vec![track.clone()], list: uri.clone(), name: name.clone() };
            rows.push((TRASH, 1.7, tr("Quitar de esta playlist").into(), done(Act::Edit(edit))));
        }
        let liked = app.liked(&track.uri);
        let text = if liked { tr("Quitar de Me gusta") } else { tr("Guardar en Me gusta") };
        rows.push((HEART, if liked { 0. } else { 1.8 }, text.into(), done(Act::Like(track.uri.clone()))));
    }
    if let Some((uri, name)) = &track.artist {
        let tile = Tile { uri: uri.clone(), name: name.clone(), note: tr("Artista").into(), cover: track.cover.clone(), ..Tile::default() };
        rows.push((PERSON, 1.8, tr("Ir al artista").into(), done(Act::Open(tile))));
    }
    if !track.album_uri.is_empty() {
        let tile = Tile { uri: track.album_uri.clone(), name: track.album.clone(), note: track.artists.clone(), cover: track.cover.clone(), ..Tile::default() };
        rows.push((DISC, 1.7, tr("Ir al álbum").into(), done(Act::Open(tile))));
    }
    if is_own(&track.uri) {
        let tile = Tile { uri: track.uri.clone(), name: track.name.clone(), note: track.artists.clone(), cover: track.cover.clone(), ..Tile::default() };
        rows.push((PICTURE, 1.7, tr("Cambiar carátula").into(), done(Act::Picture(tile))));
        rows.push((TRASH, 1.7, tr("Quitar de Tu música").into(), done(Act::OwnRemove(vec![track.clone()]))));
    }
    if song {
        rows.push((LINK, 1.8, tr("Copiar enlace").into(), done(Act::CopyLink(track.uri.clone()))));
    }
    let r = place(ui, menu.from, 80. + rows.len() as f32 * ROW);
    let th = ui.theme;
    ui.group(t, (0., (1. - t) * -10.), mix(0.96, 1., t), menu.from, |ui| {
        ui.float(r, 16., th.pop);
        ui.block(r);
        ui.cover(rect(r.x + 14., r.y + 13., 42., 42.), 6., &track.cover, 0);
        ui.write(r.x + 68., r.y + 24., &track.name, m(15.), th.tx, r.w - 82.);
        ui.write(r.x + 68., r.y + 44., &track.artists, n(13.), th.mu, r.w - 82.);
        ui.line(rect(r.x + 14., r.y + 67., r.w - 28., 1.), th.ln);
        for (i, (icon, line, text, act)) in rows.into_iter().enumerate() {
            row(ui, rect(r.x + 8., r.y + 73. + i as f32 * ROW, r.w - 16., ROW), Some((icon, line)), &text, act);
        }
    });
}

/// Menú de varias canciones elegidas.
fn many(app: &App, ui: &mut U, menu: &Menu, t: f32) {
    let th = ui.theme;
    let all = &menu.tracks;
    let done = |act: Act| Act::Pick(Box::new(act));
    let mut rows: Vec<(&'static str, f32, &str, Act)> = vec![(ADD, 1.8, tr("Agregar a la fila"), done(Act::EnqueueAll(all.clone())))];
    let own = all.iter().any(|t| is_own(&t.uri));
    if !own {
        rows.push((PLUS, 1.9, tr("Agregar a una playlist"), Act::MenuLists));
    } else if all.iter().all(|t| is_own(&t.uri)) {
        rows.push((TRASH, 1.7, tr("Quitar de Tu música"), done(Act::OwnRemove(all.clone()))));
    }
    if let Some((uri, name)) = &menu.remove {
        let edit = Edit::Remove { tracks: all.clone(), list: uri.clone(), name: name.clone() };
        rows.push((TRASH, 1.7, tr("Quitar de esta playlist"), done(Act::Edit(edit))));
    }
    // Si ya están todas, lo que falta es poder sacarlas.
    let liked = all.iter().all(|t| app.liked(&t.uri));
    let text = if liked { tr("Quitar de Me gusta") } else { tr("Guardar en Me gusta") };
    if !own {
        rows.push((HEART, if liked { 0. } else { 1.8 }, text, done(Act::LikeAll(all.clone(), !liked))));
    }
    let r = place(ui, menu.from, 60. + rows.len() as f32 * ROW);
    ui.group(t, (0., (1. - t) * -10.), mix(0.96, 1., t), menu.from, |ui| {
        ui.float(r, 16., th.pop);
        ui.block(r);
        ui.write(r.x + 20., r.y + 26., &tf!("{} canciones", all.len()), b(16.), th.tx, ANY);
        ui.line(rect(r.x + 14., r.y + 47., r.w - 28., 1.), th.ln);
        for (i, (icon, line, text, act)) in rows.into_iter().enumerate() {
            row(ui, rect(r.x + 8., r.y + 53. + i as f32 * ROW, r.w - 16., ROW), Some((icon, line)), text, act);
        }
    });
}

/// Menú de una lista: reproducir, renombrar, borrar y copiar el enlace.
fn list_menu(app: &App, ui: &mut U) {
    let Some(menu) = &app.list_menu else { return };
    ui.hit(id("fuera menu"), rect(0., 0., ui.w, ui.h), Act::MenuClose);
    let t = curve(OUT, ui.since(menu.since, 0., 0.2));
    let tile = &menu.tile;
    let done = |act: Act| Act::Pick(Box::new(act));
    let own = app.own(tile);
    let mut rows: Vec<(&'static str, f32, &str, Act)> = vec![(PLAY, 0., tr("Reproducir"), done(Act::PlayTile(tile.uri.clone())))];
    if own {
        rows.push((PENCIL, 1.7, tr("Cambiar nombre"), done(Act::Ask(Ask::Rename(tile.clone())))));
        rows.push((PICTURE, 1.7, tr("Cambiar imagen"), done(Act::Picture(tile.clone()))));
    }
    if crate::app::keepable(&tile.uri) {
        let on = app.liked(&tile.uri);
        rows.push((HEART, 1.7, keep_text(&tile.uri, on), done(Act::Keep(tile.clone(), !on))));
    }
    if app.library.lists.iter().any(|l| l.uri == tile.uri) {
        rows.insert(1, (crate::orden::PIN, 1.7, crate::orden::label(app, tile), done(Act::Pin(tile.clone()))));
        rows.push((TRASH, 1.7, if own { tr("Borrar playlist") } else { tr("Quitar de tu biblioteca") }, done(Act::Ask(Ask::Drop(tile.clone())))));
    }
    rows.push((LINK, 1.8, tr("Copiar enlace"), done(Act::CopyLink(tile.uri.clone()))));
    let r = place(ui, menu.from, 80. + rows.len() as f32 * ROW);
    let th = ui.theme;
    ui.group(t, (0., (1. - t) * -10.), mix(0.96, 1., t), menu.from, |ui| {
        ui.float(r, 16., th.pop);
        ui.block(r);
        ui.cover(rect(r.x + 14., r.y + 13., 42., 42.), 6., &tile.cover, 0);
        ui.write(r.x + 68., r.y + 24., &tile.name, m(15.), th.tx, r.w - 82.);
        ui.write(r.x + 68., r.y + 44., &tile.note, n(13.), th.mu, r.w - 82.);
        ui.line(rect(r.x + 14., r.y + 67., r.w - 28., 1.), th.ln);
        for (i, (icon, line, text, act)) in rows.into_iter().enumerate() {
            row(ui, rect(r.x + 8., r.y + 73. + i as f32 * ROW, r.w - 16., ROW), Some((icon, line)), text, act);
        }
    });
}

/// Botón con texto para crear una lista, con el borde derecho en `right`, y el de ordenarlas.
pub fn new_list(app: &App, ui: &mut U, right: f32, y: f32) {
    let w = ui.measure(tr("Nueva playlist"), m(15.)) + 32.;
    chip(ui, right - w, y - 19., tr("Nueva playlist"), None, Act::Ask(Ask::New(Vec::new())));
    crate::orden::button_at(app, ui, right - w - 26., y);
}

fn keep_text(uri: &str, on: bool) -> &'static str {
    match (uri.starts_with("spotify:artist:"), on) {
        (true, false) => tr("Seguir"),
        (true, true) => tr("Dejar de seguir"),
        (false, false) => tr("Guardar en tu biblioteca"),
        (false, true) => tr("Quitar de tu biblioteca"),
    }
}

/// El artista o el álbum que se está viendo.
fn shown_kept(app: &App) -> Option<Tile> {
    let place = &app.view.place;
    let Some(Source::Item(uri)) = place.source.as_ref().filter(|s| matches!(s, Source::Item(uri) if crate::app::keepable(uri))) else { return None };
    Some(Tile { uri: uri.clone(), name: place.title.clone(), note: place.note.clone(), cover: place.cover.clone(), ..Tile::default() })
}

fn keep_label(app: &App, uri: &str) -> &'static str {
    match (uri.starts_with("spotify:artist:"), app.liked(uri)) {
        (true, false) => tr("Seguir"),
        (true, true) => tr("Siguiendo"),
        (false, false) => tr("Guardar"),
        (false, true) => tr("Guardado"),
    }
}

/// Lo que ocupa el botón de seguir o guardar, si en esta página va.
pub fn keep_width(app: &App, ui: &mut U) -> f32 {
    shown_kept(app).map_or(0., |tile| ui.measure(keep_label(app, &tile.uri), m(16.)) + 48.)
}

/// Botón de seguir al artista o guardar el álbum que se está viendo. Devuelve lo que ocupa.
pub fn keep(app: &App, ui: &mut U, x: f32, y: f32) -> f32 {
    let Some(tile) = shown_kept(app) else { return 0. };
    let (th, on) = (ui.theme, app.liked(&tile.uri));
    let text = keep_label(app, &tile.uri);
    let wide = pill(ui, x, y, 54., text, None, false, Act::Keep(tile, !on));
    if on {
        ui.stroke(rect(x, y, wide, 54.), 27., 1.5, th.g);
    }
    wide
}

/// Los tres puntitos de la lista que se está viendo.
pub fn dots(app: &App, ui: &mut U, x: f32, y: f32) {
    if let Some(tile) = app.shown_list() {
        button(ui, x, y, 48., DOTS, 22., 2.8, ui.theme.t2, None, Act::ListMenu(tile.clone()));
    }
}

/// Cuadro para crear, renombrar o borrar.
pub fn ask(app: &App, ui: &mut U) {
    let Some((ask, since)) = &app.ask else { return };
    if let Ask::Picture(tile, photo) = ask {
        return picture(ui, tile, photo, *since);
    }
    let th = ui.theme;
    let t = curve(OUT, ui.since(*since, 0., 0.3));
    let all = rect(0., 0., ui.w, ui.h);
    ui.hit(id("fuera cuadro"), all, Act::AskClose);
    ui.fill(all, 0., fade(rgba(if th.light { 0x00000050 } else { 0x000000a8 }), t));
    let (title, text, yes) = match ask {
        Ask::New(_) => (tr("Nueva playlist").to_owned(), "", tr("Crear playlist")),
        Ask::Rename(_) => (tr("Cambiar nombre").to_owned(), "", tr("Guardar")),
        Ask::Drop(tile) if app.own(tile) => (
            tf!("¿Borrar “{}”?", tile.name),
            tr("Se va de tu biblioteca en todos tus dispositivos. Si alguien más la sigue, la conserva. Spotify deja recuperar playlists borradas desde la página de tu cuenta."),
            tr("Borrar playlist"),
        ),
        Ask::Drop(tile) => (
            tf!("¿Quitar “{}”?", tile.name),
            tr("Esta playlist es de otra persona: no se borra, solo deja de aparecer en tu biblioteca. Puedes volver a guardarla desde Spotify."),
            tr("Quitar"),
        ),
        Ask::Picture(..) => return,
    };
    let lines = ui.wrap(text, n(16.), 416., 5);
    let body = if text.is_empty() { 50. } else { lines.len() as f32 * 24. };
    let h = 80. + body + 110.;
    let r = rect((ui.w - 480.) / 2., (ui.h - h) / 2., 480., h);
    ui.group(t, (0., (1. - t) * 16.), mix(0.97, 1., t), r.center(), |ui| {
        ui.float(r, 22., th.pop);
        ui.block(r);
        ui.write(r.x + 32., r.y + 48., &title, b(23.), th.tx, r.w - 64.);
        if text.is_empty() {
            box_field(app, ui, Field::List, rect(r.x + 32., r.y + 80., r.w - 64., 50.), tr("Nombre de la playlist"));
        }
        for (i, l) in lines.iter().enumerate() {
            ui.write(r.x + 32., r.y + 88. + i as f32 * 24., l, n(16.), th.t2, r.w - 60.);
        }
        let y = r.bottom() - 78.;
        let first = if let Ask::Drop(_) = ask {
            danger(ui, r.x + 32., y, yes)
        } else {
            pill(ui, r.x + 32., y, 48., yes, None, true, Act::AskDone)
        };
        pill(ui, r.x + 42. + first, y, 48., tr("Cancelar"), None, false, Act::AskClose);
    });
}

/// Cómo queda la imagen nueva de una lista, antes de guardarla.
fn picture(ui: &mut U, tile: &Tile, photo: &Photo, since: Instant) {
    let th = ui.theme;
    let t = curve(OUT, ui.since(since, 0., 0.3));
    let all = rect(0., 0., ui.w, ui.h);
    ui.hit(id("fuera cuadro"), all, Act::AskClose);
    ui.fill(all, 0., fade(rgba(if th.light { 0x00000050 } else { 0x000000a8 }), t));
    let parts = photo.parts();
    let more = if parts.is_some() { 54. } else { 0. };
    let side = 300f32.min(ui.h - 330.).max(140.);
    let h = 84. + side + 30. + more + 104.;
    // Los tres botones van en un renglón: en algunos idiomas piden más ancho.
    let wide = [tr("Guardar"), tr("Elegir otra"), tr("Cancelar")].iter().map(|t| ui.measure(t, m(16.)) + 48.).sum::<f32>();
    let w = (wide + 84.).max(480.);
    let r = rect((ui.w - w) / 2., (ui.h - h) / 2., w, h);
    ui.group(t, (0., (1. - t) * 16.), mix(0.97, 1., t), r.center(), |ui| {
        ui.float(r, 22., th.pop);
        ui.block(r);
        ui.write(r.x + 32., r.y + 44., if is_own(&tile.uri) { tr("Carátula de la canción") } else { tr("Imagen de la playlist") }, b(23.), th.tx, ANY);
        let art = rect(r.center().0 - side / 2., r.y + 84., side, side);
        ui.cover(art, 12., &photo.url, 1);
        let mut y = art.bottom() + 24.;
        if let Some(parts) = parts {
            let widths = parts.map(|p| ui.measure(p, m(15.)) + 32.);
            let mut x = r.center().0 - (widths.iter().sum::<f32>() + 16.) / 2.;
            for (i, name) in parts.into_iter().enumerate() {
                let mark = (usize::from(photo.part) == i).then_some(th.g);
                x += chip(ui, x, y, name, mark, Act::Crop(i as u8)) + 8.;
            }
            y += more;
        }
        y += 20.;
        let mut x = r.x + 32.;
        x += pill(ui, x, y, 48., tr("Guardar"), None, true, Act::AskDone) + 10.;
        x += pill(ui, x, y, 48., tr("Elegir otra"), None, false, Act::Picture(tile.clone())) + 10.;
        pill(ui, x, y, 48., tr("Cancelar"), None, false, Act::AskClose);
    });
}

/// Botón rojo, para lo que saca algo. Devuelve su ancho.
fn danger(ui: &mut U, x: f32, y: f32, text: &str) -> f32 {
    let r = rect(x, y, ui.measure(text, m(16.)) + 48., 48.);
    let key = id("borrar de verdad");
    let hot = ui.hit(key, r, Act::AskDone);
    let on = ui.ease(key, f32::from(u8::from(hot)), 16.);
    let c = warning(ui);
    ui.fill(r, 24., blend(c, ui.theme.tx, on * 0.2));
    ui.label(r.center().0, r.center().1, text, m(16.), if ui.theme.light { rgb(0xffffff) } else { rgb(0x2a0d07) }, ANY, Align::Center);
    r.w
}

/// Segunda parte: elegir la lista.
fn lists(app: &App, ui: &mut U, menu: &Menu, t: f32) {
    let th = ui.theme;
    let found = app.lists_like();
    let typed = app.inputs[&Field::List].text.trim();
    let new = !typed.is_empty() && app.list_named(typed).is_none();
    let count = found.len() + usize::from(new);
    let shown = (count as f32).clamp(1., 7.);
    let r = place(ui, menu.from, 128. + shown * 52.);
    ui.group(t, (0., 0.), 1., menu.from, |ui| {
        ui.float(r, 16., th.pop);
        ui.block(r);
        button(ui, r.x + 28., r.y + 30., 36., BACK, 17., 1.8, th.tx, None, Act::MenuBack);
        ui.write(r.x + 52., r.y + 30., tr("Agregar a una playlist"), b(16.), th.tx, ANY);
        box_field(app, ui, Field::List, rect(r.x + 14., r.y + 58., r.w - 28., 44.), tr("Buscar, o nombre nuevo"));
        let body = rect(r.x + 8., r.y + 112., r.w - 16., shown * 52.);
        if count == 0 {
            let text = if app.library_pending() { tr("Buscando tus playlists…") } else { tr("Escribe un nombre para crear una.") };
            ui.write(body.x + 12., body.y + 24., text, n(14.), th.mu, body.w - 20.);
            return;
        }
        ui.scroll(id("elegir lista"), body, |ui, at| {
            app.look_from.set((at / 52.) as usize);
            for (i, tile) in found.iter().enumerate() {
                let line = rect(body.x, body.y + i as f32 * 52. - at, body.w, 52.);
                if !ui.visible(line) {
                    continue;
                }
                let key = id(("lista destino", &tile.uri));
                let hot = ui.hit(key, line, Act::Pick(Box::new(Act::Edit(app.adding(menu, tile)))));
                let on = ui.ease(key, f32::from(u8::from(hot)), 18.);
                ui.fill(line, 10., fade(th.ov, on));
                ui.cover(rect(line.x + 8., line.y + 7., 38., 38.), 5., &tile.cover, 0);
                crate::repetidas::label(app, ui, line, line.x + 58., &tile.name, &tile.uri, &menu.tracks, th.tx);
            }
            if new {
                let line = rect(body.x, body.y + found.len() as f32 * 52. - at, body.w, 52.);
                let edit = Edit::Create { tracks: menu.tracks.clone(), name: typed.to_owned() };
                row(ui, line, Some((PLUS, 2.)), &tf!("Crear “{}”", typed), Act::Pick(Box::new(Act::Edit(edit))));
            }
            count as f32 * 52.
        });
    });
}

/// Spotify pide un permiso más para tocar las listas.
pub fn permission(app: &App, ui: &mut U) {
    let Some((edit, since)) = &app.denied else { return };
    let th = ui.theme;
    let t = curve(OUT, ui.since(*since, 0., 0.3));
    let all = rect(0., 0., ui.w, ui.h);
    ui.hit(id("fuera permiso"), all, Act::Nothing);
    ui.fill(all, 0., fade(rgba(if th.light { 0x00000050 } else { 0x000000a8 }), t));
    let r = rect((ui.w - 480.) / 2., (ui.h - 262.) / 2., 480., 262.);
    ui.group(t, (0., (1. - t) * 16.), mix(0.97, 1., t), r.center(), |ui| {
        ui.float(r, 22., th.pop);
        ui.block(r);
        ui.write(r.x + 32., r.y + 48., tr("Falta un permiso de Spotify"), b(23.), th.tx, ANY);
        let text = if matches!(edit, Edit::Keep { .. }) {
            tr("Para seguir artistas desde Fluify, Spotify te pide aceptarlo una vez en el navegador. Después Fluify termina solo lo que elegiste.")
        } else {
            tr("Para crear, cambiar o borrar playlists, Spotify te pide aceptarlo una vez en el navegador. Después Fluify termina solo lo que elegiste.")
        };
        for (i, l) in ui.wrap(text, n(16.), r.w - 64., 4).iter().enumerate() {
            ui.write(r.x + 32., r.y + 88. + i as f32 * 24., l, n(16.), th.t2, r.w - 60.);
        }
        let (text, act) = if app.logging_in { (tr("Sigue en el navegador…"), Act::Nothing) } else { (tr("Dar permiso"), Act::LogIn) };
        let first = pill(ui, r.x + 32., r.bottom() - 78., 48., text, None, true, act);
        pill(ui, r.x + 42. + first, r.bottom() - 78., 48., tr("Ahora no"), None, false, Act::Deny);
    });
}

impl App {
    /// Se puede guardar en listas: no es un archivo propio ni una publicidad.
    pub fn editable_song(&self, uri: &str) -> bool {
        matches!(api::split(uri), Some(("track" | "episode", _)))
    }

    /// La lista que se está viendo, si se le pueden quitar canciones.
    pub fn editable_view(&self) -> Option<(String, String)> {
        let tile = self.shown_list()?;
        self.can_edit(tile).then(|| (tile.uri.clone(), tile.name.clone()))
    }

    /// La lista abierta, si está en la biblioteca.
    pub fn shown_list(&self) -> Option<&Tile> {
        let Some(Source::Item(uri)) = &self.view.place.source else { return None };
        self.library.lists.iter().find(|l| l.uri == *uri)
    }

    pub fn own(&self, list: &Tile) -> bool {
        !self.profile.id.is_empty() && list.owner == self.profile.id
    }

    pub fn can_edit(&self, list: &Tile) -> bool {
        list.shared || self.own(list) || self.account.joint.contains(&list.uri)
    }

    /// Busca, de a una, las playlists de otras personas donde esta cuenta ya agregó canciones.
    pub fn find_joint(&mut self) {
        /// Cada una es un pedido: se miran las primeras, y las demás la próxima vez.
        const EACH: usize = 20;
        let Some(api) = self.api.clone().filter(|_| !self.profile.id.is_empty() && !self.sought_joint && !self.library_pending()) else { return };
        self.sought_joint = true;
        let me = self.profile.id.clone();
        let of_others = self.library.lists.iter().filter(|l| !self.can_edit(l) && !l.owner.is_empty() && l.owner != "spotify");
        let all: Vec<String> = of_others.map(|l| l.uri.clone()).take(EACH).collect();
        std::thread::spawn(move || {
            for uri in all {
                if api.joint(&uri, &me).unwrap_or(false) {
                    crate::app::post(move |app| app.note_joint(uri));
                }
                std::thread::sleep(std::time::Duration::from_millis(400));
            }
        });
    }

    fn note_joint(&mut self, uri: String) {
        if !self.account.joint.contains(&uri) {
            self.account.joint.push(uri);
            self.save();
        }
    }

    /// Las listas propias que coinciden con lo escrito.
    pub fn lists_like(&self) -> Vec<&Tile> {
        let typed = self.inputs[&Field::List].text.trim().to_lowercase();
        self.library.lists.iter().filter(|l| self.can_edit(l) && l.name.to_lowercase().contains(&typed)).collect()
    }

    pub fn list_named(&self, name: &str) -> Option<&Tile> {
        self.library.lists.iter().find(|l| self.can_edit(l) && l.name.to_lowercase() == name.to_lowercase())
    }

    pub fn adding(&self, menu: &Menu, list: &Tile) -> Edit {
        Edit::Add { tracks: menu.tracks.iter().filter(|t| self.editable_song(&t.uri)).cloned().collect(), list: list.uri.clone(), name: list.name.clone(), old: None }
    }
}
