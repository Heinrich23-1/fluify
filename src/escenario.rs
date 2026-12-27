//! Distribución Escenario: lo que suena arriba y tres columnas abajo. Al bajar por las
//! listas, la parte de arriba se achica.

use crate::fila::queue;
use crate::idioma::tr;
use crate::api::{Source, Tile};
use crate::app::{Act, App, Ask, List, clock};
use crate::player::{Item, Phase};
use crate::ui::*;
use crate::view::*;

const UP: &str = "M6 15l6-6 6 6";
pub const BODY: u64 = 0xe5ce;
const SHELVES: u64 = 0xe5cf;

pub fn draw(app: &mut App, ui: &mut U) {
    let low = curve([0.4, 0., 0.2, 1.], ui.glide(id("escenario"), if app.low { 1. } else { 0. }, 0.7));
    let top = mix(440f32.min(ui.h * 0.5), 156., low);
    stage(app, ui, top, low);

    let side = (ui.w * 0.222).clamp(230., 320.);
    let tall = ui.h - top + 20.;
    let left = rect(24., top, side, tall);
    let middle = rect(24. + side + 12., top, ui.w - 48. - 2. * side - 24., tall);
    let right = rect(middle.right() + 12., top, side, tall);
    for r in [left, middle, right] {
        let c = ui.theme.sf;
        ui.card(r, 16., c);
    }
    library(app, ui, left);
    center(app, ui, middle);
    ui.write(right.x + 20., top + 31., tr("Fila de reproducción"), b(18.), ui.theme.tx, side - 70.);
    crate::fila::opener(app, ui, right.right() - 30., top + 31., 38.);
    queue(app, ui, rect(right.x + 10., top + 56., side - 20., ui.h - top - 56.), 60, BODY ^ 5);

    // Botón para achicar o agrandar la parte de arriba.
    let th = ui.theme;
    let r = rect(ui.w / 2. - 32., top - 15., 64., 30.);
    let hot = ui.hit(id("plegar"), r, Act::Fold);
    ui.named(id("plegar"));
    let on = ui.ease(id("plegar"), f32::from(u8::from(hot)), 14.);
    if th.glass { ui.float(r, 15., th.pop) } else { ui.fill(r, 15., th.s2) }
    ui.fill(r, 15., fade(th.ov, on));
    ui.icon(if app.low { DOWN } else { UP }, r.center().0, r.center().1, 18., 1.8, th.tx);
}

/// Franja superior. `low` va de 0, entera, a 1, achicada.
fn stage(app: &App, ui: &mut U, top: f32, low: f32) {
    let th = ui.theme;
    let lit = (1. - low * 1.6).max(0.);
    if let (Some((_, _, born, tint)), false) = (ui.covers.wall.clone(), th.glass) {
        let t = ui.since(born, 0., 1.);
        let c = hsl(tint.hue, (tint.saturation * 1.1).min(0.8), if th.light { 0.66 } else { 0.36 });
        ui.glow(rect(230. - 760., 250. - 420., 1520., 840.), fade(c, 0.62 * t * lit));
    }
    if lit > 0. {
        ui.group(lit, (0., 0.), 1., (0., 0.), |ui| {
            ui.logo(57., 48., 34.);
            ui.write(82., 48., "Fluify", b(21.), th.tx, ANY);
            // En las demás páginas van junto al título.
            if app.view.place.source.is_none() {
                back(app, ui, 200., 54.);
            }
            search_bar(ui, rect(ui.w - 40. - 44. - 64. - 260., 32., 260., 44.));
            avatar(app, ui, ui.w - 114., 54.);
            button(ui, ui.w - 62., 54., 44., GEAR, 20., 1.8, th.tx, Some(th.s2), Act::Looks);
        });
    }
    let full = top - 124.;
    // En una ventana angosta la portada cede lugar a los controles.
    let whole = full.max(200.).min(ui.w * 0.3);
    let size = mix(whole, 104., low);
    let art = rect(40., mix(88. + (full - whole).max(0.) / 2., 26., low), size, size);
    let Some(item) = app.now.item.clone() else {
        ui.card(art, 12., th.sf);
        ui.icon(NOTE, art.center().0, art.center().1, size * 0.35, 1.2, fade(th.mu, 0.5));
        let x = art.right() + 40.;
        let y = art.center().1;
        let st = b(mix(48., 28., low).round());
        ui.write(x, y - 24., tr("Elige algo para escuchar"), st, th.tx, ui.w - x - 40.);
        if matches!(app.now.phase, Phase::Ready | Phase::Starting) {
            ui.write(x, y + 22., tr("Está todo listo para sonar."), n(17.), th.t2, ANY);
        } else {
            pill(ui, x, y + 14., 48., tr("Configurar el reproductor"), None, true, Act::SetUp);
        }
        return;
    };
    let hot = ui.hit(id("portada"), art, Act::Grow);
    ui.grip(id("portada"), Act::Drag(List::Now, 0));
    let k = ui.ease(id("portada escenario"), if hot { 1.02 } else { 1. }, 12.);
    playing_cover(app, ui, art.scaled(k), 12., 2, [0.; 4]);

    let near = ui.w > 1230.;
    if near && lit > 0. {
        coming(app, ui, lit);
    }
    let x = mix(art.right() + 40., art.right() + 24., low);
    let wide = (if near { ui.w - 470. } else { ui.w - 40. }) - x;
    title(app, ui, &item, x, art, wide.min(620.), low);

    // Avance y controles: debajo del nombre, o a su derecha si está achicada.
    // Al achicarse van primero al costado y después suben, así no pasan por encima del nombre.
    let (aside, rise) = ((low * 1.7).min(1.), ((low - 0.35) / 0.65).max(0.));
    let left = mix(x, stage_left(ui.w, x), aside);
    let w = mix(wide.min(620.), ui.w - 40. - left, low);
    let y = mix(art.bottom() - 96., 28., rise);
    // El tiempo va en las puntas de la barra: abajo se pisaba con los controles.
    let side = ui.measure(&format!("-{}", clock(item.ms)), n(14.)).max(ui.measure("00:00", n(14.))) + 12.;
    ui.write(left, y + 10., &clock(app.now.position_ms()), n(14.), th.mu, ANY);
    total(app, ui, left + w, y + 10., item.ms, n(14.), th.mu, Align::Right);
    progress(app, ui, rect(left + side, y, w - 2. * side, 20.));
    let line = y + 54.;
    let end = left + w;
    volume(app, ui, end, line, 70.);
    heart(app, ui, end - 122., line, 44., 22., &item.uri, th.t2);
    // Lo que mide el transporte, y lo que queda a su derecha.
    let controls = 256.;
    let mut rest = 144.;
    if w - rest - 44. >= controls {
        crate::dispositivos::places(app, ui, end - 166., line, 44.);
        rest += 44.;
    }
    if w - rest - 44. >= controls {
        crate::ajustes::tuner(app, ui, end - rest - 22., line, 44.);
        rest += 44.;
    }
    transport(app, ui, left + ((w - rest) / 2.).max(controls / 2.), line, 60., 4.);
}

/// Dónde empiezan los controles con lo de arriba achicado: que entren siempre.
fn stage_left(w: f32, x: f32) -> f32 {
    (w * 0.4).max(x + 250.).min(w - 40. - 400.)
}

fn title(app: &App, ui: &mut U, item: &Item, x: f32, art: Rect, room: f32, low: f32) {
    let th = ui.theme;
    if low > 0.98 {
        let room = stage_left(ui.w, x) - x - 30.;
        ui.write(x, art.y + 36., &item.name, b(28.), th.tx, room);
        who(app, ui, item, x, art.y + 68., n(16.), th.t2, room);
        return;
    }
    let mut st = b(76.);
    let mut lines = ui.wrap(&item.name, st, room, 9);
    let space = art.h - 96. - 50.;
    for smaller in [60., 46., 36., 28.] {
        let tall = st.size * 1.08 * lines.len() as f32;
        if lines.len() <= 2 && tall <= space && lines.iter().all(|l| ui.measure(l, st) <= room) {
            break;
        }
        st.size = smaller;
        lines = ui.wrap(&item.name, st, room, 9);
    }
    lines.truncate(2);
    // Mientras se achica, el mismo dibujo se encoge: no hace falta rehacer las letras.
    let k = mix(1., 28. / st.size, low);
    let since = app.swap.as_ref().map(|s| s.since);
    ui.group(1. - low * 0.3, (0., 0.), k, (x, art.y + 12.), |ui| {
        let mut y = art.y + 8.;
        let tall = st.size * 1.08;
        for (i, l) in lines.iter().enumerate() {
            let t = since.map_or(1., |s| curve(OUT, ui.since(s, 0.1 + i as f32 * 0.07, 0.6)));
            ui.clipped(rect(x - 8., y - tall * 0.1, room + 20., tall * 1.2), 0., |ui| {
                ui.write(x - st.size * 0.04, y + tall / 2. + (1. - t) * tall * 1.3, l, st, th.tx, room);
            });
            y += tall;
        }
        who(app, ui, item, x, y + 24., n(17.), th.t2, room);
    });
}

/// Las tres portadas que siguen, a la derecha.
fn coming(app: &App, ui: &mut U, lit: f32) {
    let since = app.swap.as_ref().map(|s| s.since);
    let t = since.map_or(1., |s| curve([0.22, 1., 0.3, 1.], ui.since(s, 0., 0.6)));
    for i in (0..3).rev() {
        let Some(q) = app.now.queue.get(i) else { continue };
        let size = 232. - i as f32 * 48.;
        let x = ui.w - 430. + i as f32 * 118. + if i > 0 { 60. } else { 0. };
        let r = rect(x + (1. - t) * 120., 118. + i as f32 * 24., size, size);
        let key = id(("siguiente", i));
        let hot = ui.hit(key, r, Act::Queue(i));
        let on = ui.ease(key, f32::from(u8::from(hot)), 12.);
        let light = if ui.theme.light { 1. } else { mix(0.62 - i as f32 * 0.17, 1., on) };
        ui.group(lit * t, (0., -10. * on), 1., (0., 0.), |ui| {
            ui.picture(r, 10., &q.cover, 1, light, [0.; 4]);
        });
    }
}

fn library(app: &mut App, ui: &mut U, r: Rect) {
    let th = ui.theme;
    ui.write(r.x + 20., r.y + 31., tr("Tu biblioteca"), b(18.), th.tx, ANY);
    button(ui, r.right() - 32., r.y + 31., 40., crate::menu::PLUS, 20., 1.9, th.tx, None, Act::Ask(Ask::New(Vec::new())));
    crate::orden::button_at(app, ui, r.right() - 72., r.y + 31.);
    let area = rect(r.x + 10., r.y + 52., r.w - 20., ui.h - r.y - 52.);
    let now = app.now.item.as_ref().map(|i| i.album_uri.clone()).unwrap_or_default();
    let source = &app.view.place.source;
    let here = |uri: &str| matches!(source, Some(Source::Item(u)) if u == uri);
    ui.scroll(SHELVES, area, |ui, at| {
        let nav = |ui: &mut U, i: usize, name: &str, icon: &'static str, act: Act, on_: bool| {
            let row = rect(area.x, area.y + i as f32 * 60. - at, area.w, 60.);
            let key = id(("biblioteca", i));
            let hot = ui.hit(key, row, act);
            let on = ui.ease(key, if on_ { 1. } else if hot { 0.7 } else { 0. }, 16.);
            ui.fill(row, 12., fade(th.ov, on));
            let liked = icon == HEART;
            ui.fill(rect(row.x + 8., row.y + 7., 46., 46.), 8., if liked { th.g } else { th.s2 });
            ui.icon(icon, row.x + 31., row.y + 30., 22., if liked { 0. } else { 1.8 }, if liked { th.on } else { th.tx });
            ui.write(row.x + 68., row.y + 30., name, m(15.), th.tx, ANY);
        };
        nav(ui, 0, tr("Inicio"), HOME, Act::Home, source.is_none());
        nav(ui, 1, tr("Explorar"), crate::explorar::COMPASS, Act::Explore, matches!(source, Some(Source::Explore | Source::Genre(_))));
        nav(ui, 2, tr("Me gusta"), HEART, Act::Likes, *source == Some(Source::Liked));
        nav(ui, 3, tr("Estadísticas"), CHART, Act::Stats(0), matches!(source, Some(Source::Stats(_))));
        nav(ui, 4, tr("Bitácora"), crate::diario::BOOK, Act::Diary, *source == Some(Source::Diary));
        nav(ui, 5, tr("Novedades"), SPARK, Act::News, *source == Some(Source::News));
        nav(ui, 6, tr("Tu música"), NOTE, Act::Own, *source == Some(Source::Own));
        let all = app.library.lists.iter().chain(&app.library.albums);
        let first = ((at / 60.) as usize).saturating_sub(7);
        for (i, tile) in all.enumerate().skip(first) {
            let row = rect(area.x, area.y + (i + 7) as f32 * 60. - at, area.w, 60.);
            if row.y > area.bottom() {
                break;
            }
            stay(ui, id(("lugar estante", &tile.uri)), row, tile, |ui, row| {
                shelf(app, ui, row, tile, here(&tile.uri), !now.is_empty() && now == tile.uri);
            });
            if i < app.library.lists.len() {
                crate::orden::spot(app, ui, row, i, false);
            }
        }
        (app.library.lists.len() + app.library.albums.len() + 7) as f32 * 60. + 20.
    });
    if app.library.ready && ui.near_end(SHELVES) {
        app.more_library();
    }
}

fn shelf(app: &App, ui: &mut U, row: Rect, tile: &Tile, here: bool, now: bool) {
    let th = ui.theme;
    let key = id(("estante", &tile.uri));
    let hot = ui.hit(key, row, Act::Open(tile.clone()));
    list_context(ui, row, tile);
    let on = ui.ease(key, if here { 1. } else if hot { 0.7 } else { 0. }, 16.);
    ui.fill(row, 12., fade(th.ov, on));
    ui.cover(rect(row.x + 8., row.y + 7., 46., 46.), 8., &tile.cover, 0);
    let pin = app.pinned(&tile.uri);
    if tile.uri.starts_with("spotify:playlist:") {
        ui.grip(key, Act::ListLift(tile.clone()));
    }
    if pin {
        ui.icon(crate::orden::PIN, row.right() - 20., row.y + 30., 17., 1.7, th.g);
    }
    let room = row.w - 80. - if now || pin { 26. } else { 0. };
    ui.write(row.x + 68., row.y + 20., &tile.name, m(15.), if now { th.g } else { th.tx }, room);
    ui.write(row.x + 68., row.y + 41., &tile.note, n(14.), th.mu, room);
    if now {
        bars(ui, row.right() - 22., row.y + 30., 16., th.g, app.now.playing);
    }
}

fn center(app: &mut App, ui: &mut U, r: Rect) {
    let th = ui.theme;
    let key = BODY ^ id((app.view.place.title.as_str(), app.history.len()));
    let t = curve(OUT, ui.since(app.view.since, 0., 0.45));
    let home_ = app.view.place.source.is_none();
    let head = if home_ { 10. } else { 96. };
    let body = rect(r.x, r.y + head, r.w, ui.h - r.y - head);
    ui.group(t, (0., (1. - t) * 30.), 1., (0., 0.), |ui| {
        if !home_ {
            let mut x = r.x + 20.;
            back(app, ui, x + 20., r.y + 49.);
            x += 62. + STEP;
            let playable = playable(app);
            let mut end = r.right() - 20.;
            if playable {
                end -= 54.;
                mix_button(ui, end, r.y + 22.);
                end -= 10.;
                end -= 54.;
                go(ui, id("tocar lista"), end + 27., r.y + 49., 54., PLAY, Act::PlayAll);
            }
            let kept = crate::menu::keep_width(app, ui);
            if kept > 0. {
                end -= kept + 10.;
                crate::menu::keep(app, ui, end, r.y + 22.);
            }
            if app.view.place.source == Some(Source::Profile) {
                end -= ui.measure(tr("Editar en Spotify"), m(16.)) + 74.;
                edit_profile(app, ui, end, r.y + 22.);
            }
            if app.shown_list().is_some() {
                end -= 50.;
                crate::menu::dots(app, ui, end + 22., r.y + 49.);
            }
            let alone = matches!(app.view.place.source, Some(Source::Diary));
            let wide = ui.write(x, r.y + if alone { 49. } else { 37. }, &app.view.place.title, b(28.), th.tx, end - x - 16.);
            title_edit(app, ui, rect(x - 4., r.y + 18., (wide + 44.).min(end - x - 8.), 38.), x + wide + 22., r.y + 37., 20.);
            if !alone {
                count_line(app, ui, x, r.y + 66., n(15.), th.mu, end - x - 16.);
            }
        }
        ui.scroll(key, body, |ui, at| {
            let top = body.y - at + if home_ { 14. } else { 0. };
            let end = if home_ {
                home(app, ui, r.x + 22., top, r.w - 44.)
            } else {
                page(app, ui, r.x + 14., top, r.w - 28., body, Head::None)
            };
            end - body.y + at + 30.
        });
    });
    if app.view.next.is_some() && !app.view.loading && crate::view::more_wanted(app, ui, key) {
        app.fetch();
    }
}
