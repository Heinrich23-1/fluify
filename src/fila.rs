//! La fila de reproducción: el panel que se abre a la derecha, ordenarla y deshacer.
//!
//! Soloist no deja cambiar el orden de lo que sigue. Para lograrlo se le vuelve a pasar
//! todo: la canción que suena, desde donde iba, y atrás la fila nueva.

use crate::idioma::tr;
use crate::tf;
use crate::api::{Error, Play, Track};
use crate::app::{Act, App, Edit, item_of, job, post};
use crate::arrastre::Drag;
use crate::musica::is_own;
use crate::player::Item;
use crate::ui::*;
use crate::view::*;
use std::time::{Duration, Instant};

pub const LINES: &str = "M4 6h16M4 12h10M4 18h10M18 11v7M18 18l-2.5 -2.5M18 18l2.5 -2.5";
/// Espera por si se mueven varias seguidas: así la música se corta una sola vez.
const CALM: Duration = Duration::from_millis(1300);
/// Lo que se espera a que el reproductor confirme la fila nueva.
const PATIENCE: Duration = Duration::from_secs(6);
/// Lo más que se le pasa de una vez.
pub const MOST: usize = 100;
/// Soloist solo cuenta estas cuando avisa que la fila cambió.
const TOLD: usize = 10;
/// Cuánto queda a la vista un aviso que se puede deshacer.
pub const UNDO: Duration = Duration::from_millis(7000);
const ROW: f32 = 58.;

/// La fila como se la ordenó, hasta que el reproductor la tenga igual.
pub struct Line {
    items: Vec<Item>,
    /// Canción que sonaba al ordenarla.
    over: String,
    due: Instant,
    sent: Option<Instant>,
}

#[derive(Clone, Debug)]
pub enum Undo {
    /// Una canción de la fila, y su lugar.
    Line(usize, Item),
    List { list: String, name: String, tracks: Vec<Track> },
    Likes(Vec<Track>),
    /// Se dejó de seguir o de guardar.
    Keep(crate::api::Tile),
    /// Ya estaban en la lista: acá se elige agregarlas igual.
    Again { tracks: Vec<Track>, list: String, name: String },
}

pub fn same(a: &[Item], b: &[Item]) -> bool {
    let most = a.len().min(b.len()).min(TOLD);
    a.is_empty() == b.is_empty() && a[..most].iter().zip(&b[..most]).all(|(a, b)| a.uri == b.uri)
}

/// Si le falta algo que se muestra. Solo las canciones de Spotify se pueden averiguar.
fn lacks(item: &Item) -> bool {
    item.uri.starts_with("spotify:track:") && (item.name.is_empty() || item.artists.is_empty() || item.cover.is_empty())
}

/// Completa lo que falta, sin tocar lo que ya se sabía.
fn fill(item: &mut Item, whole: &Item) {
    let have = std::mem::replace(item, whole.clone());
    let or = |a: String, b: &mut String| if !a.is_empty() { *b = a };
    or(have.uri, &mut item.uri);
    or(have.name, &mut item.name);
    or(have.artists, &mut item.artists);
    or(have.cover, &mut item.cover);
    if !have.crew.is_empty() {
        item.crew = have.crew;
    }
}

impl Undo {
    pub fn label(&self) -> &'static str {
        if matches!(self, Self::Again { .. }) { tr("Agregar igual") } else { tr("Deshacer") }
    }
}

impl App {
    pub fn act_line(&mut self, act: Act) {
        match act {
            Act::Shelf => self.shelf = !self.shelf,
            Act::LineLift(i) => {
                if let Some(item) = self.now.queue.get(i) {
                    let tracks = vec![as_track(item)];
                    self.dropped = None;
                    self.drag = Some(Drag { tracks, rows: Vec::new(), line: Some(i), tile: None, sort: false, since: Instant::now(), at: self.click });
                    if self.library_pending() {
                        self.more_library();
                    }
                }
            }
            Act::LineDrop(_) if self.wait_tracks(&act) => {}
            Act::LineDrop(before) => self.line_drop(before),
            Act::LineRemove(i) => {
                if i < self.now.queue.len() && self.can_line() {
                    let mut items = self.now.queue.clone();
                    let item = items.remove(i);
                    self.set_line(items);
                    self.say_undo(&tf!("{} salió de la fila", item.name), Undo::Line(i, item));
                }
            }
            Act::Undo => self.undo(),
            _ => {}
        }
    }

    fn line_drop(&mut self, before: usize) {
        let Some(drag) = self.drag.take() else { return };
        if !self.can_line() {
            return;
        }
        let mut items = self.now.queue.clone();
        let mut to = before.min(items.len());
        match drag.line {
            Some(from) => {
                // La fila pudo avanzar mientras se arrastraba.
                let first = drag.tracks.first().map(|t| t.uri.as_str());
                let Some(from) = (0..=from.min(items.len())).rev().find(|i| items.get(*i).map(|q| q.uri.as_str()) == first) else { return };
                if to == from || to == from + 1 {
                    return;
                }
                let item = items.remove(from);
                if from < to {
                    to -= 1;
                }
                items.insert(to, item);
            }
            None => {
                let new: Vec<Item> = drag.tracks.iter().filter(|t| if self.is_own_playing() { is_own(&t.uri) } else { t.uri.starts_with("spotify:track:") }).cloned().map(item_of).collect();
                if new.is_empty() {
                    // De otra clase que lo que suena: se explica por qué no van.
                    self.enqueue(&drag.tracks);
                    return;
                }
                self.say(&match &new[..] {
                    [one] => tf!("{} va a la fila de reproducción", one.name),
                    all => tf!("{} canciones van a la fila de reproducción", all.len()),
                });
                items.splice(to..to, new);
                self.picks.clear();
            }
        }
        self.set_line(items);
    }

    /// Hay algo sonando, así que hay una fila que ordenar.
    fn can_line(&mut self) -> bool {
        if self.now.item.is_none() || self.resting() {
            self.say(tr("Primero pon algo a sonar."));
            return false;
        }
        self.is_own_playing() || self.ready()
    }

    /// Se pasa a otra clase de música: lo ordenado ya no vale.
    pub fn forget_line(&mut self) {
        self.line = None;
        self.tail.clear();
        self.asked_line.clear();
    }

    fn set_line(&mut self, items: Vec<Item>) {
        if self.is_own_playing() {
            return self.line_own(&items);
        }
        let over = self.now.item.as_ref().map(|i| i.uri.clone()).unwrap_or_default();
        self.now.queue.clone_from(&items);
        self.line = Some(Line { items, over, due: Instant::now() + CALM, sent: None });
    }

    /// Ordenada, pero el reproductor todavía no lo sabe.
    pub fn line_waits(&self) -> bool {
        self.line.as_ref().is_some_and(|l| l.sent.is_none())
    }

    /// Le pasa la fila al reproductor. `next`: arrancando ya por la primera, desde el principio.
    pub fn send_line(&mut self, next: bool, from: u64) {
        let Some(line) = &mut self.line else { return };
        let first = if next {
            if line.items.is_empty() {
                self.line = None;
                return;
            }
            line.items.remove(0)
        } else {
            match self.now.item.clone() {
                Some(item) => item,
                None => return,
            }
        };
        line.over.clone_from(&first.uri);
        line.sent = Some(Instant::now());
        let mut uris: Vec<String> = [&first].into_iter().chain(&line.items).map(|i| i.uri.clone()).collect();
        self.tail = uris.split_off(uris.len().min(MOST));
        self.now.queue.clone_from(&line.items);
        if self.now.shuffle {
            // El orden lo puso quien escucha.
            self.set_shuffle(false);
        }
        self.play_from(Play::Tracks(uris), Some(as_track(&first)), from);
    }

    /// Salta a la canción `i` de la fila. El reproductor solo sabe pasar de a una: mientras va
    /// llegando se muestra la elegida y no las del medio.
    pub fn leap(&mut self, i: usize) {
        self.ahead = true;
        self.leapt = Some(Instant::now());
        if self.is_own_playing() {
            return self.jump_own(i);
        }
        if self.line.is_some() {
            return self.jump_line(i);
        }
        if i > 0
            && self.away.is_none()
            && let Some(goal) = self.now.queue.get(i).cloned()
        {
            let rest = self.now.queue.split_off(i + 1);
            self.now.queue.clone_from(&rest);
            let patience = Instant::now() + Duration::from_millis(120 * i as u64);
            self.expect(goal.uri.clone(), patience);
            self.show_item(Some(goal));
            self.now.jump(0);
            self.landing = Some(rest);
        }
        for _ in 0..=i {
            self.order("skip_next");
        }
    }

    /// Salta a la canción `i` de una fila que el reproductor todavía no tiene.
    pub fn jump_line(&mut self, i: usize) {
        if let Some(line) = &mut self.line {
            line.items.drain(..i.min(line.items.len()));
            self.send_line(true, 0);
        }
    }

    /// Cambió lo que suena o llegó una fila: mantiene a la vista la ordenada hasta que coincidan.
    pub fn hold_line(&mut self) {
        let uri = self.now.item.as_ref().map(|i| i.uri.clone()).unwrap_or_default();
        let Some(line) = &mut self.line else { return };
        if uri != line.over {
            if line.items.first().is_some_and(|i| i.uri == uri) {
                line.items.remove(0);
                line.over = uri;
            } else if line.sent.is_none() {
                // La canción terminó antes de avisarle: sigue la que corresponde.
                return self.send_line(true, 0);
            }
        }
        if line.sent.is_some() && same(&self.now.queue, &line.items) {
            self.now.queue = std::mem::take(&mut line.items);
            self.line = None;
        } else {
            self.now.queue.clone_from(&line.items);
        }
    }

    /// Lo que toca hacer ahora con la fila. Devuelve cuánto falta para lo próximo.
    pub fn tick_line(&mut self) -> Duration {
        let late = Duration::from_secs(60);
        if self.tail.is_empty() && self.line.is_none() {
            return late;
        }
        if self.line.is_none() && self.now.queue.len() < TOLD {
            // Lo que no entró de una vez se agrega de a poco.
            let some: Vec<String> = self.tail.drain(..self.tail.len().min(20)).collect();
            some.iter().for_each(|uri| self.line_up(uri));
        }
        let Some(line) = &self.line else { return late };
        match line.sent {
            // En pausa espera: pasársela haría sonar la música.
            None if !self.now.playing => late,
            None if line.due <= Instant::now() => {
                let at = self.now.position_ms();
                self.send_line(false, at);
                PATIENCE
            }
            None => line.due - Instant::now(),
            Some(sent) if sent.elapsed() > PATIENCE => {
                // No quedó: se vuelve a ver la fila de verdad.
                self.line = None;
                self.player.say("get_queue");
                late
            }
            Some(sent) => PATIENCE.saturating_sub(sent.elapsed()) + Duration::from_millis(1),
        }
    }

    /// Llegó un aviso con las primeras de la fila. Si se sabían más, se conservan o se piden.
    pub fn whole_line(&mut self, before: Vec<Item>) {
        let now = &self.now.queue;
        if now.len() != TOLD {
            return;
        }
        if before.len() > TOLD && same(now, &before) {
            self.now.queue = before;
            return;
        }
        let mark = format!("{} {}", now[0].uri, now[TOLD - 1].uri);
        if self.asked_line != mark {
            self.asked_line = mark;
            self.player.say("get_queue");
        }
    }

    /// El reproductor puede contar lo que sigue sin portada ni artista: eso se le pide a la cuenta.
    pub fn complete_line(&mut self) {
        let mut missing = Vec::new();
        for item in self.now.queue.iter_mut().filter(|i| lacks(i)) {
            match self.known.get(&item.uri) {
                Some(Some(whole)) => fill(item, whole),
                Some(None) => {}
                None if missing.len() < TOLD => missing.push(item.uri.clone()),
                None => {}
            }
        }
        let Some(api) = self.api.clone().filter(|_| !missing.is_empty()) else { return };
        // Anotadas desde ya, para no pedirlas dos veces.
        self.known.extend(missing.iter().map(|uri| (uri.clone(), None)));
        job(move || {
            for uri in missing {
                let found = api.track(&uri);
                post(move |app| match found {
                    Ok(Some(track)) => {
                        app.known.insert(uri, Some(item_of(track)));
                        app.complete_line();
                    }
                    // Sin conexión se vuelve a intentar con el próximo aviso de la fila.
                    Err(Error::Net) => {
                        app.known.remove(&uri);
                    }
                    Ok(None) | Err(_) => {}
                });
            }
        });
    }

    // ---------- Deshacer ----------

    pub fn say_undo(&mut self, text: &str, undo: Undo) {
        self.say(text);
        self.undo = Some(undo);
    }

    /// Cuánto queda a la vista el aviso.
    pub fn notice_time(&self) -> Duration {
        if self.undo.is_some() { UNDO } else { crate::app::NOTICE }
    }

    fn undo(&mut self) {
        let Some(undo) = self.undo.take() else { return };
        self.notice = None;
        match undo {
            Undo::Line(i, item) => {
                if self.can_line() {
                    let mut items = self.now.queue.clone();
                    items.insert(i.min(items.len()), item);
                    self.set_line(items);
                }
            }
            Undo::List { list, name, tracks } => self.edit(Edit::Restore { tracks, list, name }),
            Undo::Again { tracks, list, name } => self.edit(Edit::Add { tracks, list, name, old: Some(Vec::new()) }),
            Undo::Keep(tile) => self.follow(tile, true),
            Undo::Likes(tracks) => self.act(Act::LikeAll(tracks, true)),
        }
    }
}

/// Botón que abre y cierra el panel.
pub fn opener(app: &App, ui: &mut U, x: f32, y: f32, size: f32) {
    let c = if app.shelf { ui.theme.g } else { ui.theme.t2 };
    button(ui, x, y, size, LINES, size * 0.5, 1.8, c, None, Act::Shelf);
}

fn total(items: &[Item]) -> String {
    let minutes = (items.iter().map(|i| i.ms).sum::<u64>() + 30_000) / 60_000;
    let time = if minutes >= 60 { format!("{} h {} min", minutes / 60, minutes % 60) } else { format!("{minutes} min") };
    match items.len() {
        0 => tr("No sigue nada").to_owned(),
        1 => tf!("Una canción, {}", time),
        n => tf!("{} canciones, {}", n, time),
    }
}

/// El panel de la derecha.
pub fn draw(app: &App, ui: &mut U) {
    let on = ui.ease(id("panel fila"), f32::from(u8::from(app.shelf && app.big.is_none())), 13.);
    if on < 0.01 {
        return;
    }
    let th = ui.theme;
    let low = if app.account.layout == 1 && app.now.item.is_some() { 112. } else { 16. };
    let w = 392f32.min(ui.w - 32.);
    let r = rect(ui.w - w - 16., 82., w, ui.h - 82. - low);
    ui.group(on, ((1. - on) * 90., 0.), 1., (0., 0.), |ui| {
        ui.float(r, 22., th.pop);
        ui.block(r);
        // Tapa los lugares donde soltar que quedan atrás.
        ui.target(r, Act::Nothing);
        ui.write(r.x + 24., r.y + 34., tr("Fila de reproducción"), b(20.), th.tx, ANY);
        button(ui, r.right() - 34., r.y + 34., 38., CLOSE, 15., 1.9, th.t2, None, Act::Shelf);
        let mut y = r.y + 62.;
        if let Some(item) = &app.now.item {
            let now = rect(r.x + 12., y, r.w - 24., 74.);
            ui.fill(now, 16., fade(th.g, 0.12));
            ui.cover(rect(now.x + 12., now.y + 11., 52., 52.), 8., &item.cover, 0);
            ui.write(now.x + 78., now.y + 27., &item.name, m(16.), th.tx, now.w - 132.);
            credits(ui, id("artista fila"), now.x + 78., now.y + 49., &as_track(item), n(14.), th.t2, now.w - 132., None);
            bars(ui, now.right() - 30., now.center().1, 18., th.g, app.now.playing);
            y += 90.;
        }
        ui.write(r.x + 24., y + 12., tr("Después"), m(15.), th.tx, ANY);
        ui.label(r.right() - 24., y + 12., &total(&app.now.queue), n(14.), th.mu, ANY, Align::Right);
        y += 32.;
        queue(app, ui, rect(r.x + 12., y, r.w - 24., r.bottom() - y - 10.), 200, id("fila entera"));
    });
}

/// Lista de lo que sigue: se ordena arrastrando y también recibe canciones de otras listas.
pub fn queue(app: &App, ui: &mut U, area: Rect, most: usize, key: u64) {
    let th = ui.theme;
    let all = &app.now.queue;
    if all.is_empty() {
        let text = if app.now.item.is_some() && !app.resting() { tr("No sigue nada. Arrastra canciones hasta aquí.") } else { tr("Pon algo a sonar para llenarla.") };
        for (i, l) in ui.wrap(text, n(14.), area.w - 12., 4).iter().enumerate() {
            ui.write(area.x + 6., area.y + 20. + i as f32 * 20., l, n(14.), th.mu, area.w - 12.);
        }
        if ui.target(area, Act::LineDrop(0)) {
            ui.stroke(area.inset(2.), 12., 1.5, th.g);
        }
        return;
    }
    if app.leapt.is_some_and(|l| l.elapsed() < Duration::from_millis(200)) {
        ui.at_top(key);
    }
    let lifted = app.drag.as_ref().and_then(|d| d.line);
    ui.scroll(key, area, |ui, at| {
        let count = all.len().min(most);
        let first = (at / ROW) as usize;
        for (i, q) in all.iter().enumerate().take(count).skip(first) {
            // Cada canción se reconoce aunque cambie de lugar, y aunque esté dos veces.
            let nth = all[..i].iter().filter(|o| o.uri == q.uri).count();
            let name = id(("cola", key, &q.uri, nth));
            // Al saltar lejos cambian todas de lugar: se acomodan de cerca, sin pasar volando.
            let place = ui.ease_near(name ^ 3, i as f32, 15., 1.);
            let r = rect(area.x, area.y + place * ROW - at, area.w, ROW);
            if area.y + i as f32 * ROW - at > area.bottom() {
                break;
            }
            let hot = ui.hit(name, r, Act::Queue(i));
            ui.grip(name, Act::LineLift(i));
            ui.context(r, Act::Menu(as_track(q), false));
            let out = rect(r.right() - 42., r.y + 11., 36., 36.);
            let near = ui.hit(name ^ 5, out, Act::LineRemove(i));
            let on = ui.ease(name, f32::from(u8::from(hot || near || ui.over(r))), 16.);
            let seen = ui.ease_from(name ^ 7, 0., 1., 7.) * if lifted == Some(i) { 0.35 } else { 1. };
            ui.group(seen, (0., 0.), 1., (0., 0.), |ui| {
                ui.fill(r, 10., fade(th.ov, on));
                ui.cover(rect(r.x + 6., r.y + 8., 42., 42.).scaled(1. + 0.08 * on), 5., &q.cover, 0);
                let room = r.w - 70. - 36. * on;
                ui.write(r.x + 60., r.y + 20., &q.name, m(15.), th.tx, room);
                credits(ui, name, r.x + 60., r.y + 40., &as_track(q), n(14.), th.mu, room, Some(Act::LineLift(i)));
                if on > 0.01 {
                    ui.icon(CLOSE, out.center().0, out.center().1, 14., 1.8, fade(if near { th.tx } else { th.mu }, on));
                }
            });
            // Dónde soltar: arriba o abajo de la mitad.
            let still = rect(area.x, area.y + i as f32 * ROW - at, area.w, ROW);
            let more = if i + 1 == count { 400. } else { 0. };
            let up = ui.target(rect(still.x, still.y, still.w, ROW / 2.), Act::LineDrop(i));
            let down = ui.target(rect(still.x, still.y + ROW / 2., still.w, ROW / 2. + more), Act::LineDrop(i + 1));
            if up || down {
                let y = if up { still.y } else { still.bottom() }.max(area.y + 2.);
                ui.fill(rect(still.x + 6., y - 1.5, still.w - 12., 3.), 1.5, th.g);
                ui.fill(rect(still.x, y - 5., 10., 10.), 5., th.g);
            }
        }
        count as f32 * ROW
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn completes_only_what_is_missing() {
        let item = |name: &str, artists: &str, cover: &str| Item {
            uri: "spotify:track:1".into(),
            name: name.into(),
            artists: artists.into(),
            cover: cover.into(),
            ..Item::default()
        };
        let mut bare = item("Faro", "", "");
        assert!(lacks(&bare));
        fill(&mut bare, &item("Otro nombre", "Lila", "portada"));
        assert_eq!(bare, item("Faro", "Lila", "portada"));
        assert!(!lacks(&bare));
    }
}
