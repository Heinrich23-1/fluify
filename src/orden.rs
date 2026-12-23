//! El orden de las listas en la biblioteca. Spotify no lo da ni deja cambiarlo desde otras
//! apps, así que se guarda en esta PC.

use crate::api::Tile;
use crate::app::{Act, App};
use crate::arrastre::Drag;
use crate::idioma::tr;
use crate::tf;
use crate::ui::*;
use crate::view::*;
use std::time::Instant;

pub const PIN: &str = "M8.500 4h7l-1 6 3 3.500h-11l3-3.500zM12 13.500V20.500";

/// Primero las fijadas, en su orden; después las nuevas, y al final como se las dejó.
pub fn arrange(lists: &mut [Tile], pins: &[String], order: &[String]) {
    let place = |all: &[String], uri: &str| all.iter().position(|u| u == uri);
    lists.sort_by_key(|l| match place(pins, &l.uri) {
        Some(p) => (0, p),
        None => (1, place(order, &l.uri).map_or(0, |p| p + 1)),
    });
}

/// Lleva la lista `from` adelante de `to`. Las fijadas no se mezclan con las demás.
fn shift(lists: &mut Vec<Tile>, pins: &[String], from: usize, to: usize) -> bool {
    if from >= lists.len() {
        return false;
    }
    let pinned = |l: &Tile| pins.contains(&l.uri);
    let tile = lists.remove(from);
    let edge = lists.iter().filter(|l| pinned(l)).count();
    let to = (if to > from { to - 1 } else { to }).min(lists.len());
    let to = if pinned(&tile) { to.min(edge) } else { to.max(edge) };
    lists.insert(to, tile);
    to != from
}

impl App {
    pub fn arrange_lists(&mut self) {
        arrange(&mut self.library.lists, &self.account.pins, &self.account.order);
    }

    pub fn pinned(&self, uri: &str) -> bool {
        self.account.pins.iter().any(|p| p == uri)
    }

    pub fn act_order(&mut self, act: Act) {
        match act {
            Act::Pin(tile) => {
                if self.pinned(&tile.uri) {
                    self.account.pins.retain(|p| *p != tile.uri);
                    self.say(&tf!("{} ya no está fijada", tile.name));
                } else {
                    self.account.pins.push(tile.uri);
                    self.say(&tf!("{} quedó fijada arriba", tile.name));
                }
                self.arrange_lists();
                self.settled = Some(Instant::now());
                self.save();
            }
            Act::ListLift(tile) => {
                self.dropped = None;
                self.drag = Some(Drag { tracks: Vec::new(), rows: Vec::new(), line: None, tile: Some(tile), sort: true, since: Instant::now(), at: self.click });
            }
            Act::ListBefore(to) => {
                let Some(tile) = self.drag.take().and_then(|d| d.tile) else { return };
                let Some(from) = self.library.lists.iter().position(|l| l.uri == tile.uri) else { return };
                if shift(&mut self.library.lists, &self.account.pins, from, to) {
                    self.note_order();
                    self.settled = Some(Instant::now());
                    self.save();
                }
            }
            _ => {}
        }
    }

    fn note_order(&mut self) {
        let mut order: Vec<String> = self.library.lists.iter().map(|l| l.uri.clone()).collect();
        // Las que no llegaron todavía conservan su orden, atrás.
        order.extend(self.account.order.iter().filter(|u| !self.library.lists.iter().any(|l| l.uri == **u)).cloned());
        self.account.pins.sort_by_key(|p| order.iter().position(|u| u == p));
        self.account.order = order;
    }
}

/// Dónde soltar una lista que se está cambiando de lugar. `across`: están una al lado de la otra.
pub fn spot(app: &App, ui: &mut U, r: Rect, i: usize, across: bool) {
    if !app.drag.as_ref().is_some_and(|d| d.sort) {
        return;
    }
    let half = if across { (r.w / 2., r.h) } else { (r.w, r.h / 2.) };
    let first = ui.target(rect(r.x, r.y, half.0, half.1), Act::ListBefore(i));
    let second = ui.target(rect(r.right() - half.0, r.bottom() - half.1, half.0, half.1), Act::ListBefore(i + 1));
    if first || second {
        let g = ui.theme.g;
        if across {
            let x = if first { r.x - 6. } else { r.right() + 6. };
            ui.fill(rect(x - 1.5, r.y + 4., 3., r.h - 8.), 1.5, g);
        } else {
            let y = if first { r.y } else { r.bottom() };
            ui.fill(rect(r.x + 6., y - 1.5, r.w - 12., 3.), 1.5, g);
            ui.fill(rect(r.x, y - 5., 10., 10.), 5., g);
        }
    }
}

/// Lo que dice el menú de una lista sobre fijarla.
pub fn label(app: &App, tile: &Tile) -> &'static str {
    if app.pinned(&tile.uri) { tr("Dejar de fijar") } else { tr("Fijar arriba") }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lists(names: &str) -> Vec<Tile> {
        names.chars().map(|c| Tile { uri: c.to_string(), ..Tile::default() }).collect()
    }
    fn uris(names: &str) -> Vec<String> {
        names.chars().map(|c| c.to_string()).collect()
    }
    fn read(l: &[Tile]) -> String {
        l.iter().map(|t| t.uri.as_str()).collect()
    }

    #[test]
    fn las_fijadas_van_primero_y_las_nuevas_antes_que_las_ordenadas() {
        let mut l = lists("abcde");
        arrange(&mut l, &uris("d"), &uris("cba"));
        assert_eq!(read(&l), "decba");
        arrange(&mut l, &[], &[]);
        assert_eq!(read(&l), "decba");
    }

    #[test]
    fn mover_una_lista_no_mezcla_las_fijadas() {
        let pins = uris("ab");
        for (from, to, wanted) in [(2, 5, "abdec"), (4, 0, "abecd"), (0, 5, "bacde"), (1, 0, "bacde"), (3, 3, "abcde"), (3, 4, "abcde")] {
            let mut l = lists("abcde");
            let moved = shift(&mut l, &pins, from, to);
            assert_eq!((read(&l).as_str(), moved), (wanted, wanted != "abcde"), "{from} a {to}");
        }
    }
}
