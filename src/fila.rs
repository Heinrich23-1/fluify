//! La fila de reproducción: el panel que se abre a la derecha, ordenarla y deshacer.
//!
//! Soloist no deja cambiar el orden de lo que sigue. Para lograrlo se le vuelve a pasar
//! todo: la canción que suena, desde donde iba, y atrás la fila nueva.

use crate::api::{Play, Track};
use crate::app::{Act, App, Edit, item_of};
use crate::arrastre::Drag;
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
const MOST: usize = 100;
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
    /// Ya estaban en la lista: acá se elige agregarlas igual.
    Again { tracks: Vec<Track>, list: String, name: String },
}

fn same(a: &[Item], b: &[Item]) -> bool {
    let most = a.len().min(b.len()).min(TOLD);
    a.is_empty() == b.is_empty() && a[..most].iter().zip(&b[..most]).all(|(a, b)| a.uri == b.uri)
}

impl Undo {
    pub fn label(&self) -> &'static str {
        if matches!(self, Self::Again { .. }) { "Agregar igual" } else { "Deshacer" }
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
                    self.drag = Some(Drag { tracks, rows: Vec::new(), line: Some(i), since: Instant::now(), at: self.click });
                    if self.library_pending() {
                        self.more_library();
                    }
                }
            }
            Act::LineDrop(before) => self.line_drop(before),
            Act::LineRemove(i) => {
                if i < self.now.queue.len() && self.can_line() {
                    let mut items = self.now.queue.clone();
                    let item = items.remove(i);
                    self.set_line(items);
                    self.say_undo(&format!("{} salió de la fila", item.name), Undo::Line(i, item));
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
                let new: Vec<Item> = drag.tracks.iter().filter(|t| t.uri.starts_with("spotify:track:")).cloned().map(item_of).collect();
                if new.is_empty() {
                    return;
                }
                self.say(&match &new[..] {
                    [one] => format!("{} va a la fila de reproducción", one.name),
                    all => format!("{} canciones van a la fila de reproducción", all.len()),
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
            self.say("Primero poné algo a sonar.");
            return false;
        }
        self.ready()
    }

    fn set_line(&mut self, items: Vec<Item>) {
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
        0 => "No sigue nada".to_owned(),
        1 => format!("Una canción, {time}"),
        n => format!("{n} canciones, {time}"),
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
        ui.write(r.x + 24., r.y + 34., "Fila de reproducción", b(20.), th.tx, ANY);
        button(ui, r.right() - 34., r.y + 34., 38., CLOSE, 15., 1.9, th.t2, None, Act::Shelf);
        let mut y = r.y + 62.;
        if let Some(item) = &app.now.item {
            let now = rect(r.x + 12., y, r.w - 24., 74.);
            ui.fill(now, 16., fade(th.g, 0.12));
            ui.cover(rect(now.x + 12., now.y + 11., 52., 52.), 8., &item.cover, 0);
            ui.write(now.x + 78., now.y + 27., &item.name, m(16.), th.tx, now.w - 132.);
            ui.write(now.x + 78., now.y + 49., &item.artists, n(14.), th.t2, now.w - 132.);
            bars(ui, now.right() - 30., now.center().1, 18., th.g, app.now.playing);
            y += 90.;
        }
        ui.write(r.x + 24., y + 12., "Después", m(15.), th.tx, ANY);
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
        let text = if app.now.item.is_some() && !app.resting() { "No sigue nada. Arrastrá canciones hasta acá." } else { "Poné algo a sonar para llenarla." };
        for (i, l) in ui.wrap(text, n(14.), area.w - 12., 4).iter().enumerate() {
            ui.write(area.x + 6., area.y + 20. + i as f32 * 20., l, n(14.), th.mu, area.w - 12.);
        }
        if ui.target(area, Act::LineDrop(0)) {
            ui.stroke(area.inset(2.), 12., 1.5, th.g);
        }
        return;
    }
    let lifted = app.drag.as_ref().and_then(|d| d.line);
    ui.scroll(key, area, |ui, at| {
        let count = all.len().min(most);
        let first = (at / ROW) as usize;
        for (i, q) in all.iter().enumerate().take(count).skip(first) {
            // Cada canción se reconoce aunque cambie de lugar, y aunque esté dos veces.
            let nth = all[..i].iter().filter(|o| o.uri == q.uri).count();
            let name = id(("cola", key, &q.uri, nth));
            let place = ui.ease(name ^ 3, i as f32, 15.);
            let r = rect(area.x, area.y + place * ROW - at, area.w, ROW);
            if area.y + i as f32 * ROW - at > area.bottom() {
                break;
            }
            let hot = ui.hit(name, r, Act::Queue(i));
            ui.grip(name, Act::LineLift(i));
            ui.context(r, Act::Menu(as_track(q), false));
            let out = rect(r.right() - 42., r.y + 11., 36., 36.);
            let near = ui.hit(name ^ 5, out, Act::LineRemove(i));
            let on = ui.ease(name, f32::from(u8::from(hot || near)), 16.);
            let seen = ui.ease_from(name ^ 7, 0., 1., 7.) * if lifted == Some(i) { 0.35 } else { 1. };
            ui.group(seen, (0., 0.), 1., (0., 0.), |ui| {
                ui.fill(r, 10., fade(th.ov, on));
                ui.cover(rect(r.x + 6., r.y + 8., 42., 42.).scaled(1. + 0.08 * on), 5., &q.cover, 0);
                let room = r.w - 70. - 36. * on;
                ui.write(r.x + 60., r.y + 20., &q.name, m(15.), th.tx, room);
                ui.write(r.x + 60., r.y + 40., &q.artists, n(14.), th.mu, room);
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
