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

/// Dónde va cada dato: comienzo del título, del álbum y de la fecha, y final.
pub fn columns(area: Rect, room: Room) -> [f32; 4] {
    let end = area.right() - 12.;
    // En una fila angosta alcanza con el clic derecho.
    let (left, right) = (area.x + 118., end - if area.w > 560. { 200. } else { 158. });
    let at = |k: f32| left + (right - left) * k;
    match room {
        Room::Title => [left, right, right, right],
        Room::Album => [left, at(0.58), right, right],
        Room::Added => {
            let date = right - (112f32).min((right - left) * 0.28);
            [left, left + (date - left) * 0.58, date, right]
        }
    }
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
    let [left, second, third, _] = columns(area, room);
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
    name(ui, left, second, tr("Título"), Column::Title, can);
    if heard && room != Room::Title {
        ui.write(second, line, tr("Cuándo"), st, th.mu, ANY);
    } else if room != Room::Title {
        name(ui, second, third, tr("Álbum"), Column::Album, can);
    }
    if room == Room::Added {
        name(ui, third, area.right() - 80., tr("Agregada"), Column::Added, can);
    }
    name(ui, 0., area.right() - 12., "", Column::Length, can);
    ui.line(rect(x + 8., y + 31., w - 16., 1.), th.ln);
    y + 40.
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
