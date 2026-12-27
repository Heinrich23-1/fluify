//! El orden de las listas en la biblioteca. Spotify no lo da ni deja cambiarlo desde otras
//! apps, así que se guarda en esta PC.

use crate::api::Tile;
use crate::app::{Act, App};
use crate::arrastre::Drag;
use crate::idioma::tr;
use crate::tf;
use crate::busca::plain;
use crate::hora;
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

/// Cómo se ordenan: a mano, por nombre o por lo último que se escuchó.
const CUSTOM: u8 = 0;
const NAME: u8 = 1;
const RECENT: u8 = 2;
/// Cuántas listas y álbumes se recuerdan.
const REMEMBER: usize = 200;
const LINES: &str = "M4.500 7h15M4.500 12h10M4.500 17h5";

/// Primero las fijadas, en su orden, y después según `kind`.
fn sort(lists: &mut [Tile], pins: &[String], kind: u8, played: &[(String, i64)]) {
    let pin = |l: &Tile| pins.iter().position(|u| *u == l.uri).unwrap_or(usize::MAX);
    let last = |l: &Tile| played.iter().find(|p| p.0 == l.uri).map_or(0, |p| p.1);
    if kind == NAME {
        lists.sort_by_cached_key(|l| (pin(l), plain(&l.name)));
    } else {
        lists.sort_by_cached_key(|l| (pin(l), std::cmp::Reverse(last(l))));
    }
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
        let l = &mut self.library;
        // Spotify las da en un orden que no se puede volver a pedir sin traerlas todas de nuevo.
        for (i, tile) in l.lists.iter().enumerate() {
            if !l.first.contains(&tile.uri) {
                l.first.insert(if i == 0 { 0 } else { l.first.len() }, tile.uri.clone());
            }
        }
        l.lists.sort_by_cached_key(|t| l.first.iter().position(|u| *u == t.uri));
        match self.account.sorting {
            CUSTOM => arrange(&mut l.lists, &self.account.pins, &self.account.order),
            kind => sort(&mut l.lists, &self.account.pins, kind, &self.account.played),
        }
    }

    /// Anota que empezó a sonar una lista o un álbum.
    pub fn note_played(&mut self, uri: &str) {
        self.merge_played(vec![(uri.to_owned(), hora::now())]);
    }

    /// Suma lo que sonó en otros dispositivos. Queda lo más nuevo de cada una.
    pub fn merge_played(&mut self, more: Vec<(String, i64)>) {
        let all = &mut self.account.played;
        let before = all.clone();
        for (uri, at) in more {
            match all.iter_mut().find(|p| p.0 == uri) {
                Some(p) => p.1 = p.1.max(at),
                None => all.push((uri, at)),
            }
        }
        all.sort_by_key(|p| std::cmp::Reverse(p.1));
        all.truncate(REMEMBER);
        if *all != before {
            self.save();
            if self.account.sorting == RECENT {
                self.arrange_lists();
                self.settled = Some(Instant::now());
            }
        }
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
            Act::OrderMenu => self.order_menu = if self.order_menu.is_some() { None } else { Some((Instant::now(), self.click)) },
            Act::OrderBy(kind) => {
                self.order_menu = None;
                if self.account.sorting != kind {
                    self.account.sorting = kind;
                    self.arrange_lists();
                    self.settled = Some(Instant::now());
                    self.save();
                }
            }
            Act::ListLift(_) if self.account.sorting != CUSTOM => {
                self.say(tr("Para mover las playlists, elige el orden personalizado."));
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

/// Botón que abre las formas de ordenar.
pub fn button_at(app: &App, ui: &mut U, x: f32, y: f32) {
    let c = if app.account.sorting == CUSTOM { ui.theme.mu } else { ui.theme.g };
    button(ui, x, y, 38., LINES, 20., 1.9, c, None, Act::OrderMenu);
}

pub fn menu(app: &App, ui: &mut U) {
    let Some((since, from)) = app.order_menu else { return };
    let th = ui.theme;
    ui.hit(id("fuera orden"), rect(0., 0., ui.w, ui.h), Act::OrderMenu);
    let t = curve(OUT, ui.since(since, 0., 0.2));
    let r = rect(from.0.min(ui.w - 302.), (from.1 + 14.).min(ui.h - 194.), 290., 3. * 44. + 50.);
    ui.group(t, (0., (1. - t) * -10.), mix(0.96, 1., t), (r.x, r.y), |ui| {
        ui.float(r, 16., th.pop);
        ui.block(r);
        ui.write(r.x + 20., r.y + 23., tr("Ordenar playlists por"), n(13.), th.mu, r.w - 30.);
        for (i, (kind, name)) in [(NAME, tr("Nombre")), (RECENT, tr("Escuchadas recientemente")), (CUSTOM, tr("Orden personalizado"))].into_iter().enumerate() {
            let row = rect(r.x + 8., r.y + 40. + i as f32 * 44., r.w - 16., 44.);
            let here = app.account.sorting == kind;
            let key = id(("orden de listas", kind));
            let hot = ui.hit(key, row, Act::OrderBy(kind));
            let on = ui.ease(key, f32::from(u8::from(hot)), 18.);
            ui.fill(row, 10., fade(th.ov, on));
            ui.write(row.x + 12., row.center().1, name, m(15.), if here { th.g } else { th.tx }, row.w - 46.);
            if here {
                ui.icon(CHECK, row.right() - 18., row.center().1, 16., 2.4, th.g);
            }
        }
    });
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
    fn ordena_por_nombre_y_por_lo_ultimo() {
        let named = |names: &[&str]| names.iter().map(|n| Tile { uri: n.to_lowercase(), name: (*n).into(), ..Tile::default() }).collect::<Vec<_>>();
        let mut l = named(&["Mar", "Élan", "ana", "Zoo"]);
        sort(&mut l, &["zoo".into()], NAME, &[]);
        assert_eq!(l.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(), ["Zoo", "ana", "Élan", "Mar"]);
        sort(&mut l, &[], RECENT, &[("mar".into(), 9), ("ana".into(), 5)]);
        assert_eq!(l.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(), ["Mar", "ana", "Zoo", "Élan"]);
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
