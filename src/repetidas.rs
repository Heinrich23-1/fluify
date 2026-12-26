//! Saber si una canción ya está en una lista antes de agregarla, para que no se repita.

use crate::idioma::tr;
use crate::tf;
use crate::api::Track;
use crate::app::{App, Edit, job, post};
use crate::fila::Undo;
use crate::ui::*;
use crate::view::*;
use crate::gemelas::same;
use std::collections::HashMap;
use std::time::{Duration, Instant};

/// Después se vuelve a mirar: la lista pudo cambiar en otro lado.
const FRESH: Duration = Duration::from_secs(180);
/// Si no se pudo mirar, cuánto se espera para probar otra vez.
const AGAIN: Duration = Duration::from_secs(40);

/// En lugar del uri de una lista, las de Me gusta.
pub const LIKES: &str = "me gusta";

/// Lo que hay adentro de una lista.
pub struct Inside {
    /// De cada código, su título, artista y álbum: la misma canción puede tener otro código.
    songs: HashMap<u64, Option<u64>>,
    /// Se leyó entera.
    known: bool,
    since: Instant,
}

impl Inside {
    fn has(&self, t: &Track) -> bool {
        self.songs.contains_key(&id(&t.uri)) || same(t).is_some_and(|s| self.songs.values().any(|o| *o == Some(s)))
    }

    fn stale(&self) -> bool {
        self.since.elapsed() > if self.known { FRESH } else { AGAIN }
    }
}

impl App {
    /// Cuántas de estas ya están en la lista. Nada si todavía no se sabe.
    pub fn already(&self, list: &str, tracks: &[Track]) -> Option<usize> {
        if list == LIKES {
            return tracks.iter().map(|t| if self.liked(&t.uri) { Some(1) } else { self.likes.get(&t.uri).map(|_| 0) }).sum();
        }
        let inside = self.inside.get(list).filter(|i| i.known)?;
        Some(tracks.iter().filter(|t| inside.has(t)).count())
    }

    /// Mira adentro de las listas que se ofrecen, de a una y empezando por las que están a la vista.
    pub fn look_inside(&mut self) {
        if self.reading {
            return;
        }
        let picking = self.menu.as_ref().is_some_and(|m| m.lists);
        let list = {
            let all = if picking { self.lists_like() } else { self.library.lists.iter().filter(|l| self.can_edit(l)).collect() };
            let from = self.look_from.get().min(all.len());
            let next = all[from..].iter().chain(&all[..from]).find(|l| self.inside.get(&l.uri).is_none_or(Inside::stale));
            next.map(|l| l.uri.clone())
        };
        if let Some(list) = list {
            self.read_list(list, None);
        }
    }

    /// Lee la lista entera. `then` es el cambio que estaba esperando saberlo.
    fn read_list(&mut self, list: String, then: Option<Edit>) {
        let Some(api) = self.api.clone() else { return };
        self.reading = true;
        job(move || {
            let result = api.inside(&list);
            post(move |app| {
                app.reading = false;
                let known = result.is_ok();
                let songs = result.unwrap_or_default().iter().map(|t| (id(&t.uri), same(t))).collect();
                app.inside.insert(list, Inside { songs, known, since: Instant::now() });
                match then {
                    // Sin poder mirar, se agregan igual: es lo que se pidió.
                    Some(Edit::Add { tracks, list, name, old: None }) if !known => {
                        app.edit(Edit::Add { tracks, list, name, old: Some(Vec::new()) });
                    }
                    Some(edit) => app.edit(edit),
                    None => {}
                }
            });
        });
    }

    /// Antes de agregar, aparta las que ya están.
    pub fn add_new(&mut self, tracks: Vec<Track>, list: String, name: String) {
        let Some(inside) = self.inside.get(&list).filter(|i| i.known && !i.stale()) else {
            return self.read_list(list.clone(), Some(Edit::Add { tracks, list, name, old: None }));
        };
        let (old, new): (Vec<Track>, Vec<Track>) = tracks.into_iter().partition(|t| inside.has(t));
        if new.is_empty() {
            let text = match &old[..] {
                [] => return,
                [one] => tf!("{} ya está en {}", one.name, name),
                all => tf!("Las {} canciones ya están en {}", all.len(), name),
            };
            return self.say_undo(&text, Undo::Again { tracks: old, list, name });
        }
        self.edit(Edit::Add { tracks: new, list, name, old: Some(old) });
    }

    /// Fluify cambió la lista: se anota sin volver a leerla.
    pub fn note_inside(&mut self, list: &str, tracks: &[Track], on: bool) {
        if let Some(inside) = self.inside.get_mut(list) {
            for t in tracks {
                if on {
                    inside.songs.insert(id(&t.uri), same(t));
                } else {
                    inside.songs.remove(&id(&t.uri));
                }
            }
        }
    }
}

/// Nombre de la lista y, abajo, si ya tiene lo que se quiere agregar.
pub fn label(app: &App, ui: &mut U, line: Rect, x: f32, name: &str, list: &str, tracks: &[Track], c: Color) {
    let found = app.already(list, tracks);
    let known = ui.ease_from(id(("repetida", list)), 0., f32::from(u8::from(found.is_some())), 10.);
    let (y, room) = (line.center().1, line.right() - x - 10.);
    ui.write(x, y - 9., name, m(15.), c, room);
    let th = ui.theme;
    let all = tracks.len();
    let text = match found {
        // De un álbum que todavía está llegando.
        _ if all == 0 => String::new(),
        None if list == LIKES || app.inside.get(list).is_some_and(|i| !i.known) => String::new(),
        None => tr("Mirando si ya está…").to_owned(),
        Some(0) => if all == 1 { tr("No está") } else { tr("No está ninguna") }.to_owned(),
        Some(_) if all == 1 => tr("Ya está en esta playlist").to_owned(),
        Some(k) if k == all => tr("Ya están todas").to_owned(),
        Some(1) => tf!("Ya está 1 de {}", all),
        Some(k) => tf!("Ya están {} de {}", k, all),
    };
    let there = found.is_some_and(|k| k > 0);
    let shift = if there { 18. } else { 0. };
    ui.group(mix(0.6, 1., known), (0., 0.), 1., (0., 0.), |ui| {
        if there {
            ui.icon(CHECK, x + 7., y + 11., 15., 2.4, th.g);
        }
        ui.write(x + shift, y + 11., &text, if there { m(13.) } else { n(13.) }, if there { th.g } else { th.mu }, room - shift);
    });
}
