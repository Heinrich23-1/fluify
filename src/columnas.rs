//! Las columnas de una lista de canciones: qué muestra cada una, y ordenar al tocar su nombre.

use crate::api::Track;
use crate::app::{Act, App};
use crate::busca::plain;
use crate::hora;
use crate::idioma::tr;
use crate::ui::*;
use crate::view::{ANY, U, n};
use std::cmp::Ordering;

const UP: &str = "M12 19V5M6 11l6-6 6 6";
const DOWN: &str = "M12 5v14M6 13l6 6 6-6";
const CLOCK: &str = "M12 4a8 8 0 1 0 0 16 8 8 0 0 0 0-16zM12 7.500V12l3 2";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Column {
    Title,
    Album,
    Added,
    Length,
}

/// Qué columnas entran.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Room {
    Title,
    Album,
    /// También cuándo se agregó.
    Added,
}

impl Room {
    pub fn of(w: f32, dated: bool) -> Self {
        match w {
            ..=640. => Self::Title,
            _ if dated && w > 690. => Self::Added,
            _ => Self::Album,
        }
    }
}

/// Lo que ocupa la portada, que va con el título.
const ART: f32 = 60.;

/// Lo menos que puede medir cada columna.
const LEAST: [f32; 3] = [110., 90., 100.];

/// Dónde empieza y dónde termina cada columna: título (con su portada), álbum y cuándo se agregó.
pub type Spots = [(f32, f32); 3];

/// Dónde empieza el título y cuánto lugar hay para las tres, sin contar la portada.
fn span(area: Rect) -> (f32, f32) {
    // En una fila angosta alcanza con el clic derecho.
    let (left, right) = (area.x + 58. + ART, area.right() - 12. - if area.w > 560. { 200. } else { 158. });
    (left, right - left)
}

/// Cuánto miden el título, el álbum y la fecha. `chosen`: lo elegido, como se guarda en la cuenta.
fn shares(free: f32, room: Room, chosen: [u16; 2]) -> [f32; 3] {
    if room == Room::Title {
        return [free, 0., 0.];
    }
    let [title, date] = chosen.map(|c| (c > 0).then_some(f32::from(c) / 1e4));
    let date = match (room, date) {
        (Room::Added, Some(share)) => (free * share).clamp(LEAST[2], (free - LEAST[0] - LEAST[1]).max(LEAST[2])),
        (Room::Added, None) => 112f32.min(free * 0.28),
        _ => 0.,
    };
    let rest = free - date;
    let title = (rest * title.unwrap_or(0.58)).clamp(LEAST[0].min(rest / 2.), (rest - LEAST[1]).max(rest / 2.));
    [title, rest - title, date]
}

/// Lo que queda guardado al llevar el borde `nth` hasta `x`, contando desde donde empieza el título.
fn widened(free: f32, room: Room, chosen: [u16; 2], nth: u8, x: f32) -> [u16; 2] {
    let part = |a: f32, all: f32| (a / all.max(1.) * 1e4).round().clamp(1., 1e4) as u16;
    let [title, _, date] = shares(free, room, chosen);
    if nth == 0 {
        // El álbum da o toma el lugar, y la fecha queda como estaba.
        let rest = free - date;
        let title = x.clamp(LEAST[0].min(rest / 2.), (rest - LEAST[1]).max(rest / 2.));
        [part(title, rest), chosen[1]]
    } else {
        let date = (free - x).clamp(LEAST[2], (free - title - LEAST[1]).max(LEAST[2]));
        [part(title, free - date), part(date, free)]
    }
}

pub fn columns(app: &App, area: Rect, room: Room) -> Spots {
    let (left, free) = span(area);
    let [title, album, date] = shares(free, room, app.account.widths);
    let (one, two) = (left + title, left + title + album);
    [(left - ART, one), (one, two), (two, two + date)]
}

/// Los lugares de `rows` en el orden de esa columna. Lo que empata queda como estaba.
pub fn arrange(tracks: &[Track], rows: &mut [usize], (column, down): (Column, bool)) {
    let name = |text: &str| {
        let text = plain(text);
        // Lo que va adelante, como un paréntesis o unos puntos, no cuenta.
        let bare = text.trim_start_matches(|c: char| !c.is_alphanumeric());
        if bare.is_empty() { text } else { bare.to_owned() }
    };
    let turn = |o: Ordering| if down { o.reverse() } else { o };
    match column {
        Column::Title | Column::Album => {
            let mut keyed: Vec<(String, usize)> = rows.iter().map(|i| (name(if column == Column::Title { &tracks[*i].name } else { &tracks[*i].album }), *i)).collect();
            keyed.sort_by(|a, b| turn(a.0.cmp(&b.0)));
            rows.iter_mut().zip(keyed).for_each(|(row, (_, i))| *row = i);
        }
        Column::Added => rows.sort_by(|a, b| turn(tracks[*a].added.cmp(&tracks[*b].added))),
        Column::Length => rows.sort_by(|a, b| turn(tracks[*a].ms.cmp(&tracks[*b].ms))),
    }
}

impl App {
    /// Lleva el borde `nth` de las columnas hasta `x`. Vale para todas las listas.
    pub fn widen(&mut self, nth: u8, x: f32, free: f32, dated: bool, last: bool) {
        let room = if dated { Room::Added } else { Room::Album };
        self.account.widths = widened(free, room, self.account.widths, nth, x);
        if last {
            self.save();
        }
    }

    /// Cómo se llama lo que se está viendo, para recordar su orden.
    fn sorted_key(&self) -> String {
        format!("{:?}", self.view.place.source)
    }

    /// La columna elegida en lo que se está viendo, y si va de mayor a menor.
    pub fn sorting(&self) -> Option<(Column, bool)> {
        self.sorts.get(&self.sorted_key()).copied().filter(|_| self.searchable())
    }

    /// Un clic, de menor a mayor. Dos, al revés. Tres, como estaba.
    pub fn sort_by(&mut self, column: Column) {
        let next = match self.sorting() {
            Some((now, false)) if now == column => Some((column, true)),
            Some((now, true)) if now == column => None,
            _ => Some((column, false)),
        };
        let key = self.sorted_key();
        match next {
            Some(next) => self.sorts.insert(key, next),
            None => self.sorts.remove(&key),
        };
        self.settled = Some(std::time::Instant::now());
    }

    /// Las canciones que se ven, en el orden elegido. Nada si no se eligió ninguno.
    pub fn sorted_tracks(&self) -> Option<Vec<Track>> {
        let sort = self.sorting()?;
        let all = &self.view.tracks;
        let mut rows: Vec<usize> = (0..all.len()).collect();
        arrange(all, &mut rows, sort);
        Some(rows.into_iter().map(|i| all[i].clone()).collect())
    }
}

/// Los nombres, arriba de las canciones. `heard`: en vez del álbum va cuándo sonó. Devuelve dónde empieza la primera.
pub fn names(app: &App, ui: &mut U, x: f32, y: f32, w: f32, room: Room, heard: bool) -> f32 {
    let th = ui.theme;
    let area = rect(x, y, w, 34.);
    let [title, album, date] = columns(app, area, room);
    let (line, st) = (y + 14., n(14.));
    ui.label(x + 28., line, "#", st, th.mu, ANY, Align::Center);
    let can = app.searchable();
    let name = |ui: &mut U, at: f32, end: f32, text: &str, column: Column, can: bool| {
        let chosen = app.sorting().filter(|s| s.0 == column);
        let c = if chosen.is_some() { th.g } else { th.mu };
        let clock = column == Column::Length;
        let wide = if clock { 17. } else { ui.measure(text, st).min(end - at - 24.) };
        let more = if chosen.is_some() { 19. } else { 0. };
        // El reloj va contra el borde derecho, y los demás, contra el izquierdo de su columna.
        let from = if clock { end - wide - more } else { at };
        if can {
            let key = id(("columna", column));
            let r = rect(from - 9., line - 13., wide + more + 18., 26.);
            let hot = ui.hit(key, r, Act::Sort(column));
            if clock {
                ui.named(key);
            }
            let on = ui.ease(key, f32::from(u8::from(hot)), 16.);
            let mark = ui.ease(key ^ 1, f32::from(u8::from(chosen.is_some())), 16.);
            ui.fill(r, 8., fade(th.g, 0.16 * mark));
            ui.fill(r, 8., fade(th.ov, on * (1. - 0.5 * mark)));
        }
        if clock {
            ui.icon(CLOCK, end - wide / 2., line, 18., 1.7, c);
        } else {
            ui.write(at, line, text, st, c, wide + 2.);
        }
        if let Some((_, down)) = chosen {
            let spot = if clock { from + 6. } else { at + wide + 12. };
            ui.icon(if down { DOWN } else { UP }, spot, line, 14., 2.3, th.g);
        }
    };

    name(ui, title.0 + ART, title.1, tr("Título"), Column::Title, can);
    if heard && room != Room::Title {
        ui.write(album.0, line, tr("Cuándo"), st, th.mu, ANY);
    } else if room != Room::Title {
        name(ui, album.0, album.1, tr("Álbum"), Column::Album, can);
    }
    if room == Room::Added {
        name(ui, date.0, date.1 + 30., tr("Agregada"), Column::Added, can);
    }
    name(ui, 0., area.right() - 12., "", Column::Length, can);
    ui.line(rect(x + 8., y + 31., w - 16., 1.), th.ln);
    if room != Room::Title {
        edge(ui, area, room, 0, album.0);
    }
    if room == Room::Added {
        edge(ui, area, room, 1, date.0);
    }
    y + 40.
}

/// La línea entre dos columnas, que se arrastra para cambiarles el ancho. `x`: donde empieza la segunda.
fn edge(ui: &mut U, area: Rect, room: Room, nth: u8, x: f32) {
    let th = ui.theme;
    let (from, free) = span(area);
    let key = id(("borde de columna", nth));
    // La línea va un poco antes del texto. El mouse la lleva a ella y no al texto.
    let line = x - 15.;
    let hot = ui.slider(key, rect(line - 6., area.y, 12., 30.), Slide::Column { nth, from: from - 15., free, dated: room == Room::Added });
    let on = ui.ease(key, f32::from(u8::from(hot || ui.sliding(key))), 16.);
    let tall = mix(16., 24., on);
    ui.fill(rect(line - 0.5 - on * 0.5, area.y + 14. - tall / 2., 1. + on, tall), 0.5 + on * 0.5, blend(th.mu, th.g, on));
}

/// Cuándo se agregó una canción.
pub fn added(ui: &mut U, at: f32, y: f32, t: &Track, room: f32) {
    if t.added > 0 {
        ui.write(at, y, &hora::day(t.added), n(14.), ui.theme.mu, room);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn las_columnas_llenan_el_mismo_lugar() {
        for free in [150., 340., 640., 1100.] {
            for room in [Room::Title, Room::Album, Room::Added] {
                for chosen in [[0, 0], [1, 1], [10_000, 10_000], [4200, 1500]] {
                    let all = shares(free, room, chosen);
                    assert!((all.iter().sum::<f32>() - free).abs() < 0.01 && all.iter().all(|w| *w >= 0.), "{free} {room:?} {chosen:?}: {all:?}");
                }
            }
        }
    }

    #[test]
    fn el_borde_queda_donde_se_lo_lleva() {
        let near = |a: f32, b: f32| assert!((a - b).abs() < 0.2, "{a} {b}");
        let one = widened(640., Room::Added, [0, 0], 0, 200.);
        let [title, album, date] = shares(640., Room::Added, one);
        near(title, 200.);
        near(date, 112.);
        // El otro borde no mueve al título.
        let two = widened(640., Room::Added, one, 1, title + album - 50.);
        let after = shares(640., Room::Added, two);
        near(after[0], 200.);
        near(after[2], 162.);
        // Ninguna desaparece aunque se lo lleve hasta el final.
        for (nth, x) in [(0, -500.), (0, 5000.), (1, -500.), (1, 5000.)] {
            let all = shares(640., Room::Added, widened(640., Room::Added, two, nth, x));
            assert!(all.iter().zip(LEAST).all(|(w, least)| *w >= least - 0.2), "{all:?}");
        }
    }

    #[test]
    fn ordena_por_columna_y_los_empates_quedan_como_estaban() {
        let t = |name: &str, album: &str, ms| Track { name: name.into(), album: album.into(), ms, ..Track::default() };
        let all = [t("Zorro", "B", 3), t("(Él) solo", "A", 1), t("arena", "B", 2), t("Élan", "A", 3)];
        let by = |column, down| {
            let mut rows = vec![0, 1, 2, 3];
            arrange(&all, &mut rows, (column, down));
            rows
        };
        assert_eq!(by(Column::Title, false), [2, 1, 3, 0]);
        assert_eq!(by(Column::Title, true), [0, 3, 1, 2]);
        assert_eq!(by(Column::Album, false), [1, 3, 0, 2]);
        assert_eq!(by(Column::Album, true), [0, 2, 1, 3]);
        assert_eq!(by(Column::Length, false), [1, 2, 0, 3]);
        assert_eq!(by(Column::Length, true), [0, 3, 2, 1]);
    }
}
