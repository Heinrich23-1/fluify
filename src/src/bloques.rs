//! Distribución Bloques: el inicio es un mosaico y el reproductor flota abajo.

use crate::fiestas;
use crate::tf;
use crate::fila::queue;
use crate::idioma::tr;
use crate::api::{Source, Tile};
use crate::app::{Act, App, List, clock};
use crate::player::{Item, Phase};
use crate::ui::*;
use crate::view::*;

const ROW: f32 = 188.;
const GAP: f32 = 12.;
pub const BODY: u64 = 0xb10c;

/// Reparte lugares en una grilla de seis columnas, o de cinco si la ventana es angosta.
struct Grid {
    cols: usize,
    x: f32,
    y: f32,
    col: f32,
}

impl Grid {
    fn at(&self, col: usize, row: usize, wide: usize, tall: usize) -> Rect {
        rect(
            self.x + col as f32 * (self.col + GAP),
            self.y + row as f32 * (ROW + GAP),
            wide as f32 * (self.col + GAP) - GAP,
            tall as f32 * (ROW + GAP) - GAP,
        )
    }
}

pub fn draw(app: &mut App, ui: &mut U) {
    let th = ui.theme;
    let body = rect(0., 94., ui.w, ui.h - 94.);
    let key = BODY ^ id((app.view.place.title.as_str(), app.history.len()));
    let (x, w) = (24., ui.w - 48.);
    let mut more = false;
    if app.view.place.source.is_none() {
        ui.scroll(key, body, |ui, at| {
            let cols = if ui.w < 1240. { 5 } else { 6 };
            let grid = Grid { cols, x, y: body.y - at, col: (w + GAP) / cols as f32 - GAP };
            mosaic(app, ui, &grid) - grid.y + 124.
        });
        if app.library.ready && ui.near_end(key) {
            app.more_library();
        }
    } else if matches!(app.view.place.source, Some(Source::Explore | Source::Diary)) {
        // Las tarjetas ocupan todo el ancho.
        ui.scroll(key, body, |ui, at| page(app, ui, x, body.y - at + 6., w, body, Head::Full) - body.y + at + 124.);
    } else {
        let side = (w * 0.36).min(500.);
        let left = rect(x, body.y, side, (ui.h - 94. - 120.).min(692.));
        cover_block(app, ui, left);
        let list = rect(x + side + GAP, body.y, w - side - GAP, body.h);
        ui.scroll(key, list, |ui, at| {
            let top = list.y - at;
            // El panel se estira con la lista.
            let rows = ui.tall(key) - 140.;
            ui.card(rect(list.x, top, list.w, rows.max(left.h)), 16., th.sf);
            page(app, ui, list.x + 14., top + 18., list.w - 28., list, Head::None) - top + 140.
        });
        more = app.view.next.is_some() && !app.view.loading && crate::view::more_wanted(app, ui, key);
    }
    if more {
        app.fetch();
    }
    if !th.glass {
        ui.shade(rect(0., ui.h - 120., ui.w, 120.), fade(th.bg, 0.), th.bg, false);
    }
    header(app, ui);
    if let Some(item) = app.now.item.clone() {
        bar(app, ui, &item);
    }
}

fn header(app: &App, ui: &mut U) {
    let th = ui.theme;
    if !th.glass {
        ui.fill(rect(0., 0., ui.w, 88.), 0., th.bg);
    }
    let y = 54.;
    ui.logo(41., y, 34.);
    let logo = 42. + ui.write(66., y, "Fluify", b(21.), th.tx, ANY);
    back(app, ui, 24. + logo + 40., y);
    let source = &app.view.place.source;
    let tabs = [(tr("Inicio"), Act::Home, source.is_none()), (tr("Explorar"), Act::Explore, matches!(source, Some(Source::Explore | Source::Genre(_)))),
        (tr("Me gusta"), Act::Likes, *source == Some(Source::Liked)),
        (tr("Estadísticas"), Act::Stats(0), matches!(source, Some(Source::Stats(_)))),
        (tr("Bitácora"), Act::Diary, *source == Some(Source::Diary)),
        (tr("Novedades"), Act::News, *source == Some(Source::News)),
        (tr("Tu música"), Act::Own, *source == Some(Source::Own)),
    ];
    let count = tabs.len() as f32;
    let left = 24. + logo + 74. + STEP;
    // Si ni juntas entran, la letra se achica un poco.
    let mut size = 15.;
    let mut words: f32 = tabs.iter().map(|t| ui.measure(t.0, m(size))).sum();
    while size > 11. && ui.w - 184. - left - 8. - 16. * count < words {
        size -= 0.5;
        words = tabs.iter().map(|t| ui.measure(t.0, m(size))).sum();
    }
    // En una ventana angosta las pestañas ocupan el lugar del buscador, que queda como un botón,
    // y si hace falta se juntan un poco.
    let gap = ((ui.w - 184. - left - 8. - 4. * count - words) / count).clamp(12., 40.);
    let widths: Vec<f32> = tabs.iter().map(|t| ui.measure(t.0, m(size)) + gap).collect();
    let total: f32 = widths.iter().sum::<f32>() + 4. * count + 4.;
    let search = if ui.w < 1500. { 150. } else { 230. };
    let tight = (ui.w - total) / 2. < (left + 10.).max(search + 150.);
    let mut x = if tight { left + ((ui.w - 24. - 160. - left) - total) / 2. } else { (ui.w - total) / 2. };
    ui.card(rect(x, y - 26., total, 52.), 26., th.sf);
    x += 4.;
    for ((name, act, here), w) in tabs.into_iter().zip(widths) {
        let r = rect(x, y - 22., w, 44.);
        let key = id(("pestaña", name));
        let hot = ui.hit(key, r, act);
        let on = ui.ease(key, if here { 1. } else if hot { 0.6 } else { 0. }, 14.);
        ui.fill(r, 22., fade(th.ov, on));
        ui.label(r.center().0, y, name, m(size), blend(th.mu, th.tx, on), ANY, Align::Center);
        x += w + 4.;
    }
    if tight {
        button(ui, ui.w - 150., y, 44., LENS, 19., 1.8, th.tx, Some(th.s2), Act::Search);
    } else {
        search_bar(ui, rect(ui.w - 24. - 106. - search, y - 22., search, 44.));
    }
    avatar(app, ui, ui.w - 98., y);
    button(ui, ui.w - 46., y, 44., GEAR, 20., 1.8, th.tx, Some(th.s2), Act::Looks);
}

/// Cada bloque entra un poco después que el anterior.
fn enter(app: &App, ui: &mut U, nth: usize, r: Rect, f: impl FnOnce(&mut U)) {
    let since = app.view.since.max(app.layout_since);
    let t = curve(OUT, ui.since(since, nth as f32 * 0.035, 0.6));
    if ui.visible(rect(r.x, r.y, r.w, r.h + 40.)) {
        ui.group(t, (0., (1. - t) * 40.), mix(0.94, 1., t), r.center(), f);
    }
}

/// Dibuja el inicio y devuelve hasta dónde llega.
fn mosaic(app: &App, ui: &mut U, g: &Grid) -> f32 {
    let lib = &app.library;
    let now = app.now.item.as_ref().map(|i| i.album_uri.clone()).unwrap_or_default();
    // Primero los discos de lo último que sonó, después los guardados, sin repetir.
    let mut albums: Vec<&Tile> = Vec::new();
    for a in lib.recent.iter().chain(&lib.albums) {
        if a.uri != now && albums.iter().all(|b| b.uri != a.uri) {
            albums.push(a);
        }
    }
    enter(app, ui, 0, g.at(0, 0, 3, 2), |ui| hero(app, ui, g.at(0, 0, 3, 2)));
    enter(app, ui, 1, g.at(3, 0, 2, 1), |ui| likes(app, ui, g.at(3, 0, 2, 1)));
    let wide = g.cols == 6;
    if wide {
        let line = g.at(5, 0, 1, 3);
        enter(app, ui, 2, line, |ui| {
            ui.card(line, 16., ui.theme.sf);
            ui.write(line.x + 14., line.y + 31., tr("Fila de reproducción"), b(16.), ui.theme.tx, line.w - 20.);
            queue(app, ui, rect(line.x + 10., line.y + 54., line.w - 20., line.h - 62.), 30, BODY ^ 3);
        });
    }
    let mut nth = 3;
    let (mut a, mut l) = (0, 0);
    let mut end = g.y + 3. * (ROW + GAP);
    // Lugares fijos de las primeras filas: columna, fila, ancho y si es una lista.
    for (col, row, wide, list) in [
        (3, 1, 1, false),
        (4, 1, 1, false),
        (0, 2, 2, true),
        (2, 2, 1, false),
        (3, 2, 2, false),
        (0, 3, 1, false),
        (1, 3, 1, false),
        (2, 3, 2, true),
        (4, 3, if wide { 2 } else { 1 }, wide),
    ] {
        let r = g.at(col, row, wide, 1);
        let next = if list { lib.lists.get(l) } else { albums.get(a).copied() };
        if let Some(tile) = next {
            end = end.max(r.bottom() + GAP);
            enter(app, ui, nth, r, |ui| if list { list_block(app, ui, r, tile) } else { album_block(app, ui, r, tile) });
        }
        *(if list { &mut l } else { &mut a }) += 1;
        nth += 1;
    }
    // Lo que queda de la biblioteca sigue más abajo.
    let mut row = 4;
    for (left, wide) in [(lib.lists.get(l..).unwrap_or_default().iter().collect::<Vec<_>>(), 2), (albums.get(a..).unwrap_or_default().to_vec(), 1)] {
        let each = g.cols / wide;
        for (i, tile) in left.iter().enumerate() {
            let r = g.at(i % each * wide, row + i / each, wide, 1);
            end = r.bottom() + GAP;
            enter(app, ui, 12, r, |ui| if wide == 2 { list_block(app, ui, r, tile) } else { album_block(app, ui, r, tile) });
        }
        row += left.len().div_ceil(each);
    }
    end
}

fn hero(app: &App, ui: &mut U, r: Rect) {
    let th = ui.theme;
    ui.card(r, 16., th.sf);
    let Some(item) = app.now.item.clone() else {
        ui.icon(NOTE, r.right() - r.h * 0.45, r.center().1, 150., 1., fade(th.mu, 0.35));
        let mut y = r.y + 60.;
        for l in ui.wrap(tr("Elige algo para escuchar"), b(40.), r.w * 0.55, 3) {
            ui.write(r.x + 28., y, &l, b(40.), th.tx, r.w - 56.);
            y += 46.;
        }
        if !matches!(app.now.phase, Phase::Ready | Phase::Starting) {
            pill(ui, r.x + 28., r.bottom() - 82., 54., tr("Configurar el reproductor"), None, true, Act::SetUp);
        }
        return;
    };
    let art = rect(r.right() - r.h, r.y, r.h, r.h);
    ui.hit(id("portada"), art, Act::Grow);
    ui.grip(id("portada"), Act::Drag(List::Now, 0));
    ui.clipped(r, 16., |ui| {
        playing_cover(app, ui, art, 0., 2, [2., art.x, art.x + art.w * 0.6, 0.]);
    });
    let room = (r.w - r.h * 0.7).max(200.);
    ui.write(r.x + 28., r.y + 36., if app.now.playing { tr("Sigue sonando") } else { tr("En pausa") }, n(15.), th.t2, ANY);
    let mut title = b(48.);
    let mut lines = ui.wrap(&item.name, title, room, 9);
    for smaller in [38., 30., 24.] {
        if lines.len() <= 3 && lines.iter().all(|l| ui.measure(l, title) <= room) {
            break;
        }
        title.size = smaller;
        lines = ui.wrap(&item.name, title, room, 9);
    }
    lines.truncate(3);
    let mut y = r.y + 58.;
    for l in &lines {
        ui.write(r.x + 27., y + title.size * 0.55, l, title, th.tx, room);
        y += title.size * 1.08;
    }
    credits(ui, id("artista bloque"), r.x + 28., y + 20., &as_track(&item), n(16.), th.t2, room, None);
    let low = r.bottom() - 24. - 29.;
    let icon = if app.now.playing { PAUSE } else { PLAY };
    go(ui, id("tocar bloque"), r.x + 57., low, 58., icon, Act::Toggle);
    if !item.album_uri.is_empty() {
        let album = Tile { uri: item.album_uri, name: item.album, note: item.artists, cover: item.cover, ..Tile::default() };
        pill(ui, r.x + 96., low - 29., 58., tr("Ver el álbum"), None, false, Act::Open(album));
    }
}

fn likes(app: &App, ui: &mut U, r: Rect) {
    let th = ui.theme;
    let key = id("bloque me gusta");
    let hot = ui.hit(key, r, Act::Likes);
    let on = ui.ease(key, f32::from(u8::from(hot)), 12.);
    ui.card(r, 16., th.sf);
    ui.fill(r, 16., fade(th.ov, on * 0.5));
    ui.icon(HEART, r.x + 33., r.y + 35., 26., 0., th.g);
    let end = r.x + 58. + ui.write(r.x + 58., r.y + 36., tr("Me gusta"), b(23.), th.tx, ANY);
    // Con la ventana angosta no entran al lado del botón.
    if end + 100. < r.right() - 100. - ui.measure(tr("Nueva playlist"), m(14.)) {
        fiestas::by_title(ui, end + 12., r.y + 45., 22.);
    }
    crate::menu::new_list(app, ui, r.right() - 16., r.y + 35.);
    let side = 84.;
    let fits = ((r.w - 32.) / (side + 8.)) as usize;
    let mut shown: Vec<&str> = Vec::new();
    for t in &app.library.liked {
        if shown.len() < fits && !shown.contains(&t.cover.as_str()) {
            shown.push(&t.cover);
        }
    }
    for (i, cover) in shown.iter().enumerate() {
        let lift = 4. * on * (1. - i as f32 * 0.12).max(0.);
        ui.cover(rect(r.x + 20. + i as f32 * (side + 8.), r.bottom() - 20. - side - lift, side, side), 8., cover, 0);
    }
}

fn album_block(app: &App, ui: &mut U, r: Rect, tile: &Tile) {
    let key = id(("bloque", &tile.uri));
    let hot = ui.hit(key, r, Act::Open(tile.clone())) || ui.over(r);
    list_context(ui, r, tile);
    let on = ui.ease(key, f32::from(u8::from(hot)), 10.);
    ui.clipped(r, 16., |ui| {
        ui.crop = 1. + 0.07 * on;
        ui.picture(r, 0., &tile.cover, 1, 1., [0.; 4]);
        ui.crop = 1.;
        ui.shade(rect(r.x, r.bottom() - 110., r.w, 110.), rgba(0x00000000), rgba(0x000000e8), false);
        ui.write(r.x + 16., r.bottom() - 44., &tile.name, b(17.), rgb(0xffffff), r.w - 32.);
        ui.write(r.x + 16., r.bottom() - 21., &tile.note, n(14.), rgb(0xdde1df), r.w - 32.);
    });
    ui.stroke(r, 16., 1., rgba(0xffffff14));
    play_corner(ui, key, r.right() - 35., r.y + 35., on, tile);
    let _ = app;
}

fn list_block(app: &App, ui: &mut U, r: Rect, tile: &Tile) {
    stay(ui, id(("lugar bloque", &tile.uri)), r, tile, |ui, r| list_card(app, ui, r, tile));
    if let Some(i) = app.library.lists.iter().position(|l| l.uri == tile.uri) {
        crate::orden::spot(app, ui, r, i, true);
    }
}

fn list_card(app: &App, ui: &mut U, r: Rect, tile: &Tile) {
    let th = ui.theme;
    let key = id(("bloque", &tile.uri));
    let hot = ui.hit(key, r, Act::Open(tile.clone())) || ui.over(r);
    list_context(ui, r, tile);
    ui.grip(key, Act::ListLift(tile.clone()));
    let on = ui.ease(key, f32::from(u8::from(hot)), 10.);
    ui.card(r, 16., th.sf);
    let art = rect(r.right() - r.h, r.y, r.h, r.h);
    ui.clipped(r, 16., |ui| {
        ui.crop = 1. + 0.07 * on;
        ui.picture(art, 0., &tile.cover, 1, mix(1., 0.75, on), [0.; 4]);
        ui.crop = 1.;
    });
    let room = r.w - r.h - 34.;
    let lines = ui.wrap(&tile.name, b(23.), room, 3);
    let mut y = r.center().1 - 13. * lines.len() as f32 - 1.;
    for l in &lines {
        ui.write(r.x + 20., y, l, b(23.), th.tx, room);
        y += 27.;
    }
    ui.write(r.x + 20., y + 4., &tile.note, n(14.), th.mu, room);
    if app.pinned(&tile.uri) {
        ui.icon(crate::orden::PIN, r.x + 28., r.y + 28., 18., 1.7, th.g);
    }
    play_corner(ui, key, art.center().0, art.center().1, on, tile);
}

fn play_corner(ui: &mut U, key: u64, x: f32, y: f32, on: f32, tile: &Tile) {
    if on > 0.02 {
        ui.group(on, (0., (1. - on) * 12.), 1., (0., 0.), |ui| {
            go(ui, key ^ 4, x, y, 46., PLAY, Act::PlayTile(tile.uri.clone()));
        });
    }
}

/// A la izquierda de una lista: su portada, su nombre y los botones.
fn cover_block(app: &App, ui: &mut U, r: Rect) {
    let th = ui.theme;
    let place = &app.view.place;
    let first = app.view.tracks.first().map_or("", |t| t.cover.as_str());
    let cover = if place.cover.is_empty() { first } else { &place.cover };
    enter(app, ui, 0, r, |ui| {
        ui.card(r, 16., th.sf);
        let art = rect(r.x, r.y, r.w, r.w.min(r.h));
        if let Some((icon, line)) = emblem(app) {
            ui.clipped(r, 16., |ui| ui.shade(art, fade(th.g, 0.9), fade(th.g, 0.), false));
            ui.icon(icon, art.center().0, art.y + art.h * 0.36, art.h * 0.3, line, th.on);
        } else {
            ui.clipped(r, 16., |ui| {
                ui.picture(rect(r.x, r.y, r.w, r.w), 0., cover, 2, 1., [1., art.bottom(), art.y + art.h * 0.42, 0.]);
            });
        }
        let room = r.w - 56.;
        let mut title = b(50.);
        let mut lines = ui.wrap(&place.title, title, room, 9);
        for smaller in [38., 30., 24.] {
            if lines.len() <= 2 && lines.iter().all(|l| ui.measure(l, title) <= room) {
                break;
            }
            title.size = smaller;
            lines = ui.wrap(&place.title, title, room, 9);
        }
        lines.truncate(3);
        let playable = playable(app);
        let own = place.source == Some(Source::Profile);
        let foot = if playable || own { 28. + 54. + 22. } else { 34. };
        let tall = title.size * 1.07;
        let mut y = r.bottom() - foot - 30. - tall * lines.len() as f32;
        if emblem(app).is_none() {
            ui.clipped(r, 16., |ui| cover_edit(app, ui, art, 0., y - 8.));
        }
        let widest = lines.iter().map(|l| ui.measure(l, title)).fold(0., f32::max);
        let last = lines.last().map_or(0., |l| ui.measure(l, title));
        let named = rect(r.x + 21., y, (widest + 60.).min(room + 20.), tall * lines.len() as f32);
        for l in &lines {
            ui.write(r.x + 27., y + tall / 2., l, title, th.tx, room);
            y += tall;
        }
        title_edit(app, ui, named, r.x + 28. + last + 28., y - tall / 2., 24.);
        count_line(app, ui, r.x + 28., y + 18., n(16.), th.t2, room);
        if playable {
            let wide = pill(ui, r.x + 28., r.bottom() - 82., 54., tr("Reproducir"), Some(PLAY), true, Act::PlayAll);
            let mut more = mix_button(ui, r.x + 38. + wide, r.bottom() - 82.);
            let kept = crate::menu::keep(app, ui, r.x + 48. + wide + more, r.bottom() - 82.);
            if kept > 0. {
                more += kept + 10.;
            }
            crate::menu::dots(app, ui, r.x + 74. + wide + more, r.bottom() - 55.);
        } else if own {
            edit_profile(app, ui, r.x + 28., r.bottom() - 82.);
        } else {
            crate::menu::dots(app, ui, r.right() - 44., r.bottom() - 46.);
        }
    });
}

/// Reproductor flotante.
fn bar(app: &App, ui: &mut U, item: &Item) {
    let th = ui.theme;
    let w = 880f32.min(ui.w - 48.);
    let r = rect((ui.w - w) / 2., ui.h - 100., w, 80.);
    ui.float(r, 40., th.rail);
    ui.block(r);
    let y = r.y + 40.;
    let mid = 340.;
    let side = (w - mid) / 2.;
    ui.hit(id("portada barra"), rect(r.x + 12., r.y + 8., side - 24., 64.), Act::Grow);
    ui.grip(id("portada barra"), Act::Drag(List::Now, 0));
    playing_cover(app, ui, rect(r.x + 12., y - 28., 56., 56.), 28., 0, [0.; 4]);
    ui.write(r.x + 82., y - 10., &item.name, m(16.), th.tx, side - 90.);
    match &app.away {
        Some(a) => ui.write(r.x + 82., y + 12., &tf!("En {}", a.device.name), m(14.), th.g, side - 90.),
        None => credits(ui, id("artista barra"), r.x + 82., y + 12., &as_track(item), n(14.), th.mu, side - 90., None),
    };
    let x = r.center().0;
    transport(app, ui, x, y - 8., 46., 4.);
    let low = y + 25.;
    ui.label(x - 128., low, &clock(app.now.position_ms()), n(14.), th.mu, ANY, Align::Right);
    progress(app, ui, rect(x - 118., low - 9., 236., 18.));
    total(app, ui, x + 128., low, item.ms, n(14.), th.mu, Align::Left);
    let end = r.right() - 28.;
    volume(app, ui, end, y, 62.);
    crate::dispositivos::places(app, ui, end - 156., y, 40.);
    crate::ajustes::tuner(app, ui, end - 236., y, 40.);
    crate::fila::opener(app, ui, end - 116., y, 40.);
    heart(app, ui, end - 196., y, 40., 21., &item.uri, th.t2);
}
