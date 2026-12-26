//! Elegir varias canciones y arrastrarlas: para cambiarlas de lugar o soltarlas en otra lista.

use crate::idioma::tr;
use crate::tf;
use crate::api::{self, Source, Tile, Track};
use crate::app::{Act, App, Ask, Edit, List, job, post, serial};
use crate::fila::Undo;
use crate::menu::PLUS;
use crate::repetidas::LIKES;
use crate::ui::*;
use crate::view::*;
use std::time::{Duration, Instant};

const WIDE: f32 = 290.;
const ROW: f32 = 54.;
/// Lo que tarda en irse lo que se soltó.
const GONE: Duration = Duration::from_millis(300);

/// Lo que se está llevando.
#[derive(Clone, Debug)]
pub struct Drag {
    pub tracks: Vec<Track>,
    /// Filas de la lista que se está viendo, si salió de ahí.
    pub rows: Vec<usize>,
    /// Lugar en la fila de reproducción, si salió de ahí.
    pub line: Option<usize>,
    /// El álbum o la lista que se lleva entero. Sus canciones llegan mientras se arrastra.
    pub tile: Option<Tile>,
    /// Es una lista que se cambia de lugar en la biblioteca.
    pub sort: bool,
    pub since: Instant,
    /// Dónde se soltó.
    pub at: (f32, f32),
}

impl App {
    /// Control o Mayús al tocar una canción la eligen en vez de reproducirla.
    pub fn pick(&mut self, i: usize) -> bool {
        let (ctrl, shift) = std::mem::take(&mut self.held);
        if shift {
            let from = if self.picks.is_empty() { i } else { self.anchor };
            if !ctrl {
                self.picks.clear();
            }
            match self.sifted() {
                None => self.picks.extend(from.min(i)..=from.max(i)),
                // Buscando u ordenando, las que se ven entre una y la otra.
                Some(shown) => {
                    let place = |row| shown.iter().position(|s| *s == row);
                    if let (Some(a), Some(b)) = (place(from), place(i)) {
                        self.picks.extend(&shown[a.min(b)..=a.max(b)]);
                    }
                }
            }
            self.anchor = from;
            return true;
        }
        self.anchor = i;
        if ctrl {
            if !self.picks.remove(&i) {
                self.picks.insert(i);
            }
            return true;
        }
        self.picks.clear();
        false
    }

    pub fn pick_all(&mut self) {
        self.picks = match self.sifted() {
            Some(shown) => shown.iter().copied().collect(),
            None => (0..self.view.tracks.len()).collect(),
        };
    }

    pub fn picked(&self, track: &Track) -> bool {
        self.picks.iter().any(|i| self.view.tracks.get(*i).is_some_and(|t| t.uri == track.uri))
    }

    pub fn chosen(&self) -> Vec<Track> {
        self.picks.iter().filter_map(|i| self.view.tracks.get(*i).cloned()).collect()
    }

    /// Se puede cambiar el orden de lo que se está llevando.
    pub fn sortable(&self) -> bool {
        self.drag.as_ref().is_some_and(|d| !d.rows.is_empty()) && self.editable_view().is_some() && self.filter().is_empty() && self.sorting().is_none()
    }

    pub fn act_drag(&mut self, act: Act) {
        match act {
            Act::Drag(list, i) => self.lift(list, i),
            Act::DropBefore(i) => {
                if let Some(drag) = self.drag.take() {
                    self.reorder(&drag, i);
                }
            }
            Act::DropList(_) | Act::DropLiked | Act::DropNew if self.wait_tracks(&act) => {}
            Act::DropList(tile) => {
                let tracks = self.land();
                if !tracks.is_empty() {
                    self.edit(Edit::Add { tracks, list: tile.uri, name: tile.name, old: None });
                }
            }
            Act::DropLiked => {
                let tracks = self.land();
                self.like_all(tracks, true);
            }
            Act::DropNew => {
                let tracks = self.land();
                if !tracks.is_empty() {
                    self.act(Act::Ask(Ask::New(tracks)));
                }
            }
            Act::LikeAll(tracks, on) => self.like_all(tracks, on),
            Act::EnqueueAll(tracks) => {
                if self.enqueue(&tracks) {
                    self.say(&tf!("{} canciones van a la fila de reproducción", tracks.len()));
                }
            }
            Act::PickMenu => {
                if let Some(track) = self.chosen().into_iter().next() {
                    self.act(Act::Menu(track, true));
                }
            }
            Act::Unpick => self.picks.clear(),
            _ => {}
        }
    }

    fn lift(&mut self, list: List, i: usize) {
        let (tracks, rows) = match list {
            List::View if self.picks.contains(&i) => (self.chosen(), self.picks.iter().copied().collect()),
            List::View => {
                self.picks.clear();
                (self.view.tracks.get(i).cloned().into_iter().collect(), vec![i])
            }
            List::Liked => (self.library.liked.get(i).cloned().into_iter().collect::<Vec<_>>(), Vec::new()),
            List::Found => (self.finder.as_ref().and_then(|f| f.page.tracks.get(i).cloned()).into_iter().collect(), Vec::new()),
            List::Now => (self.now.item.iter().map(as_track).collect(), Vec::new()),
        };
        if !tracks.is_empty() {
            self.dropped = None;
            self.drag = Some(Drag { tracks, rows, line: None, tile: None, sort: false, since: Instant::now(), at: self.click });
            // Las listas llegan de a cincuenta, y acá tienen que estar todas.
            if self.library_pending() {
                self.more_library();
            }
        }
    }

    /// Empieza a llevar un álbum o una lista, y pide sus canciones.
    pub fn lift_tile(&mut self, tile: Tile) {
        let Some(api) = self.api.clone() else { return };
        let since = Instant::now();
        (self.dropped, self.awaited) = (None, None);
        self.drag = Some(Drag { tracks: Vec::new(), rows: Vec::new(), line: None, tile: Some(tile.clone()), sort: false, since, at: self.click });
        if self.library_pending() {
            self.more_library();
        }
        job(move || {
            let source = Source::Item(tile.uri.clone());
            let (mut all, mut next) = (Vec::new(), Some(0));
            let mut result = Ok(());
            while let Some(offset) = next {
                match api.page(&source, offset) {
                    Ok(page) => {
                        all.extend(page.tracks);
                        next = page.next.filter(|n| *n > offset);
                    }
                    Err(e) => (result, next) = (Err(e), None),
                }
            }
            post(move |app| {
                let ours = |d: &Drag| d.since == since;
                if let Err(e) = result {
                    if app.drag.as_ref().is_some_and(ours) || app.awaited.as_ref().is_some_and(|a| ours(&a.1)) {
                        (app.drag, app.awaited) = (None, None);
                        app.failed(&e);
                    }
                } else if let Some(drag) = app.drag.as_mut().filter(|d| ours(d)) {
                    drag.tracks = all;
                } else if app.awaited.as_ref().is_some_and(|a| ours(&a.1))
                    && let Some((act, drag)) = app.awaited.take()
                {
                    // Ya se había soltado: se termina ahora.
                    if all.is_empty() {
                        return app.say(tr("Ahí no hay canciones para agregar."));
                    }
                    let other = app.drag.replace(Drag { tracks: all, tile: None, ..drag });
                    app.act(act);
                    (app.drag, app.dropped) = (other, None);
                }
            });
        });
    }

    /// Se soltó un álbum antes de que llegaran sus canciones. Se agregan apenas lleguen.
    pub fn wait_tracks(&mut self, act: &Act) -> bool {
        if !self.drag.as_ref().is_some_and(|d| d.tile.is_some() && d.tracks.is_empty()) {
            return false;
        }
        if let Some(drag) = self.drag.take() {
            self.say(&tf!("Buscando las canciones de {}…", drag.tile.as_ref().map_or("", |t| &t.name)));
            self.dropped = Some(Drag { since: Instant::now(), at: self.click, ..drag.clone() });
            self.awaited = Some((act.clone(), drag));
        }
        true
    }

    /// Termina de llevar las canciones y devuelve las que se pueden guardar.
    fn land(&mut self) -> Vec<Track> {
        let Some(drag) = self.drag.take() else { return Vec::new() };
        let tracks = drag.tracks.iter().filter(|t| self.editable_song(&t.uri)).cloned().collect();
        self.dropped = Some(Drag { since: Instant::now(), at: self.click, ..drag });
        self.picks.clear();
        tracks
    }

    fn reorder(&mut self, drag: &Drag, before: usize) {
        let Some((list, _)) = self.editable_view() else { return };
        let all = &self.view.tracks;
        // La lista pudo cambiar mientras se arrastraba.
        let same = drag.rows.iter().zip(&drag.tracks).all(|(i, t)| all.get(*i).is_some_and(|o| o.uri == t.uri));
        let to = match all.get(before) {
            Some(t) => t.pos,
            None => all.last().map_or(0, |t| t.pos + 1),
        };
        let mut from: Vec<usize> = drag.rows.iter().filter_map(|i| Some(all.get(*i)?.pos)).collect();
        from.sort_unstable();
        let moves = api::moves(&from, to);
        if !same || moves.is_empty() {
            return;
        }
        for t in &mut self.view.tracks {
            t.pos = moves.iter().fold(t.pos, |p, m| m.apply(p));
        }
        self.view.tracks.sort_by_key(|t| t.pos);
        self.picks.clear();
        self.settled = Some(Instant::now());
        self.edit(Edit::Order { list, moves, seen: true });
    }

    fn like_all(&mut self, tracks: Vec<Track>, on: bool) {
        let mut uris: Vec<String> = tracks.into_iter().map(|t| t.uri).filter(|u| self.editable_song(u) && self.liked(u) != on).collect();
        let count = uris.len();
        if !on {
            // Las que hay que sacar son las que están guardadas, que pueden tener otro código.
            uris = uris.iter().flat_map(|u| self.loved_as(u)).collect();
            uris.sort();
            uris.dedup();
        }
        let Some(api) = self.api.clone() else { return };
        self.picks.clear();
        self.say(&match (count, on) {
            (0, true) => tr("Ya estaban en Me gusta").to_owned(),
            (0, false) => tr("No estaban en Me gusta").to_owned(),
            (1, true) => tr("Una canción quedó en Me gusta").to_owned(),
            (1, false) => tr("Una canción salió de Me gusta").to_owned(),
            (n, true) => tf!("{} canciones quedaron en Me gusta", n),
            (n, false) => tf!("{} canciones salieron de Me gusta", n),
        });
        if uris.is_empty() {
            return;
        }
        if !on {
            self.undo = Some(Undo::Likes(uris.iter().map(|uri| Track { uri: uri.clone(), ..Track::default() }).collect()));
        }
        for uri in &uris {
            self.love(uri, on);
        }
        serial(move || {
            let result = api.set_liked(&uris, on);
            crate::app::post(move |app| match result {
                Ok(()) => app.refresh_liked(),
                Err(e) => {
                    for uri in uris {
                        app.love(&uri, !on);
                    }
                    app.failed(&e);
                }
            });
        });
    }
}

/// Lo que va en una fila mientras se arrastra: dónde soltar y la línea que lo muestra.
pub fn row(app: &App, ui: &mut U, area: Rect, i: usize) {
    if !app.sortable() {
        return;
    }
    let half = area.h / 2.;
    let last = i + 1 == app.view.tracks.len();
    let up = ui.target(rect(area.x, area.y, area.w, half), Act::DropBefore(i));
    // La última sigue recibiendo un poco más abajo.
    let more = if last { 60. } else { 0. };
    let down = ui.target(rect(area.x, area.y + half, area.w, half + more), Act::DropBefore(i + 1));
    if up || down {
        let y = if up { area.y } else { area.bottom() };
        ui.fill(rect(area.x + 6., y - 1.5, area.w - 12., 3.), 1.5, ui.theme.g);
        ui.fill(rect(area.x, y - 5., 10., 10.), 5., ui.theme.g);
    }
}

/// Las canciones elegidas y qué hacer con ellas.
pub fn picks(app: &App, ui: &mut U) {
    let on = ui.ease(id("elegidas"), f32::from(u8::from(!app.picks.is_empty() && app.drag.is_none())), 16.);
    if on < 0.01 {
        return;
    }
    let th = ui.theme;
    let text = match app.picks.len() {
        1 => tr("1 canción elegida").to_owned(),
        n => tf!("{} canciones elegidas", n),
    };
    let wide = ui.measure(&text, m(15.));
    let action = ui.measure(tr("Opciones"), m(15.)) + 32.;
    let w = wide + action + 96.;
    let low = if app.account.layout == 1 { 164. } else { 74. };
    let r = rect((ui.w - w) / 2., ui.h - low, w, 54.);
    ui.group(on, (0., (1. - on) * 20.), 1., (0., 0.), |ui| {
        ui.float(r, 27., th.pop);
        ui.block(r);
        ui.write(r.x + 24., r.center().1, &text, m(15.), th.tx, ANY);
        chip(ui, r.x + 38. + wide, r.y + 8., tr("Opciones"), Some(th.g), Act::PickMenu);
        button(ui, r.right() - 29., r.center().1, 38., CLOSE, 15., 1.9, th.t2, None, Act::Unpick);
    });
}

/// Panel con las listas donde soltar, y lo que se lleva pegado al mouse.
pub fn draw(app: &mut App, ui: &mut U) {
    picks(app, ui);
    let songs = app.drag.as_ref().is_some_and(|d| !d.sort);
    if songs {
        app.look_inside();
    }
    let on = ui.ease(id("arrastre"), f32::from(u8::from(songs)), 14.);
    if on > 0.01 {
        panel(app, ui, on);
    }
    if app.dropped.as_ref().is_some_and(|d| d.since.elapsed() > GONE) {
        app.dropped = None;
    }
    if let Some(d) = &app.dropped {
        let t = curve(OUT, ui.since(d.since, 0., GONE.as_secs_f32()));
        ui.group(1. - t, (0., 0.), 1. - 0.7 * t, d.at, |ui| ghost(ui, d, d.at));
    }
    if let Some(d) = &app.drag {
        // Va apenas atrás del mouse, como algo que se lleva.
        let to = ui.mouse;
        let fresh = d.since.elapsed() < Duration::from_millis(40);
        let (x, y) = if fresh { to } else { (ui.peek(id("lleva x")), ui.peek(id("lleva y"))) };
        let at = (ui.ease_from(id("lleva x"), x, to.0, 26.), ui.ease_from(id("lleva y"), y, to.1, 26.));
        let t = curve(OUT, ui.since(d.since, 0., 0.2));
        ui.group(t, (0., 0.), mix(0.8, 1., t), at, |ui| ghost(ui, d, at));
    }
}

fn ghost(ui: &mut U, d: &Drag, at: (f32, f32)) {
    let th = ui.theme;
    let count = d.tracks.len();
    let r = rect(at.0 + 14., at.1 + 10., 236., 58.);
    // Detrás asoman las demás.
    for i in (1..count.min(3)).rev() {
        let gap = i as f32 * 6.;
        ui.fill(rect(r.x + gap, r.y + gap, r.w, r.h), 14., blend(th.pop, th.t2, 0.12 * i as f32));
    }
    ui.shadow(r, 14., 26., 10., fade(th.sh, 0.7));
    ui.fill(r, 14., if th.glass { fade(blend(th.bg, th.tx, 0.1), 0.96) } else { th.pop });
    ui.stroke(r, 14., 1.5, fade(th.g, 0.7));
    if let Some(tile) = &d.tile {
        ui.cover(rect(r.x + 8., r.y + 8., 42., 42.), 7., &tile.cover, 0);
        ui.write(r.x + 62., r.y + 20., &tile.name, m(15.), th.tx, r.w - 74.);
        let note = match count {
            _ if d.sort => tile.note.clone(),
            0 => tr("Buscando sus canciones…").to_owned(),
            1 => tr("Una canción").to_owned(),
            n => tf!("{} canciones", n),
        };
        ui.write(r.x + 62., r.y + 40., &note, n(13.), th.t2, r.w - 74.);
        return;
    }
    let Some(first) = d.tracks.first() else { return };
    ui.cover(rect(r.x + 8., r.y + 8., 42., 42.), 7., &first.cover, 0);
    let (name, note) = if count == 1 { (first.name.clone(), first.artists.clone()) } else { (tf!("{} canciones", count), tf!("{} y más", first.name)) };
    ui.write(r.x + 62., r.y + 20., &name, m(15.), th.tx, r.w - 74.);
    ui.write(r.x + 62., r.y + 40., &note, n(13.), th.t2, r.w - 74.);
}

fn panel(app: &App, ui: &mut U, on: f32) {
    let th = ui.theme;
    // La lista de donde salió lo que se lleva no se ofrece. La que está abierta sí, si vino de otro lado.
    let from = match (app.drag.as_ref().or(app.dropped.as_ref()), &app.view.place.source) {
        (Some(d), Some(Source::Item(uri))) if !d.rows.is_empty() => uri.as_str(),
        (Some(Drag { tile: Some(tile), .. }), _) => tile.uri.as_str(),
        _ => "",
    };
    let lists: Vec<&Tile> = app.library.lists.iter().filter(|l| app.can_edit(l) && l.uri != from).collect();
    let count = lists.len() + 2;
    let room = ui.h - 190.;
    let r = rect(16., 0., WIDE, 58. + (count as f32 * ROW + 8.).min(room - 58.));
    let r = rect(r.x, ((ui.h - r.h) / 2.).max(90.), r.w, r.h);
    ui.group(on, ((1. - on) * -60., 0.), 1., (0., 0.), |ui| {
        ui.float(r, 20., th.pop);
        ui.block(r);
        // El panel tapa las filas de atrás: soltar en un hueco no hace nada.
        ui.target(r, Act::Nothing);
        ui.write(r.x + 20., r.y + 31., tr("Suelta en una playlist"), b(17.), th.tx, ANY);
        let body = rect(r.x + 8., r.y + 54., r.w - 16., r.h - 58.);
        ui.scroll(id("soltar en"), body, |ui, at| {
            let tracks = app.drag.as_ref().or(app.dropped.as_ref()).map_or(&[][..], |d| &d.tracks);
            app.look_from.set((at / ROW) as usize);
            let spot = |ui: &mut U, i: usize, name: &str, list: &str, act: Act| {
                let line = rect(body.x, body.y + i as f32 * ROW - at, body.w, ROW);
                let hot = ui.target(line, act);
                let k = ui.ease(id(("soltar", name, i)), f32::from(u8::from(hot)), 18.);
                ui.fill(line, 12., fade(th.g, 0.18 * k));
                ui.stroke(line.inset(1.), 11., 1.5, fade(th.g, k));
                let c = blend(th.tx, th.g, k);
                if list.is_empty() {
                    ui.write(line.x + 64., line.center().1, name, m(15.), c, line.w - 76.);
                } else {
                    crate::repetidas::label(app, ui, line, line.x + 64., name, list, tracks, c);
                }
                rect(line.x + 10., line.y + 6., 42., 42.).scaled(1. + 0.08 * k)
            };
            let art = spot(ui, 0, tr("Me gusta"), LIKES, Act::DropLiked);
            ui.fill(art, 8., th.g);
            ui.icon(HEART, art.center().0, art.center().1, 20., 0., th.on);
            let art = spot(ui, 1, tr("Playlist nueva"), "", Act::DropNew);
            ui.fill(art, 8., th.s2);
            ui.icon(PLUS, art.center().0, art.center().1, 20., 1.9, th.tx);
            for (i, tile) in lists.iter().enumerate() {
                let art = spot(ui, i + 2, &tile.name, &tile.uri, Act::DropList((*tile).clone()));
                ui.cover(art, 8., &tile.cover, 0);
            }
            count as f32 * ROW + 4.
        });
    });
}
