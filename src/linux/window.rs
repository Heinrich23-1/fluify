//! La ventana en Linux: X11 o Wayland, y dibujar solo cuando hace falta. Hace lo mismo que
//! `window.rs` hace en Windows.

use crate::app::{self, Act, App, Field};
use crate::covers::Loader;
use crate::gpu::{self, Gpu};
use crate::panel::{Icon as TrayIcon, Panel};
use crate::tf;
use crate::ui::{Frame, Slide, THEMES, Ui, curve};
use crate::{atajos, juego, medidor, mini, sys, view};
use std::error::Error;
use std::sync::OnceLock;
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalPosition, PhysicalSize};
use winit::event::{ElementState, Ime, KeyEvent, MouseButton, MouseScrollDelta, StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::keyboard::{Key, ModifiersState, NamedKey};
use winit::platform::x11::{EventLoopBuilderExtX11 as _, WindowAttributesExtX11 as _};
use winit::raw_window_handle::{HasDisplayHandle as _, HasWindowHandle as _, RawWindowHandle};
use winit::window::{CursorIcon, Fullscreen, Icon, ResizeDirection, Window, WindowId, WindowLevel};

/// Cuánto tarda en abrirse el círculo del tema nuevo.
const REVEAL: f32 = 0.9;
/// Dos clics más separados que esto no son uno doble.
const DOUBLE: Duration = Duration::from_millis(450);

/// Lo que otros hilos le piden a la ventana.
#[derive(Debug)]
pub enum Call {
    /// Hay algo en el buzón.
    Wake,
    Show,
    /// Se tocó el ícono junto al reloj, con la ventana a la vista o no.
    Tray(bool),
}

static CALLS: OnceLock<EventLoopProxy<Call>> = OnceLock::new();

fn call(what: Call) {
    if let Some(calls) = CALLS.get() {
        let _ = calls.send_event(what);
    }
}

pub fn show() {
    call(Call::Show);
}

pub fn tray(seen: bool) {
    call(Call::Tray(seen));
}

/// Avisa de un error antes de que haya ventana, con lo que tenga el escritorio.
pub fn complain(text: &str) {
    eprintln!("{text}");
    let tries: [(&str, &[&str]); 2] = [("zenity", &["--error", "--title=Fluify", "--no-markup", "--text"]), ("kdialog", &["--title", "Fluify", "--error"])];
    for (program, args) in tries {
        let mut command = std::process::Command::new(program);
        sys::clean(&mut command);
        if command.args(args).arg(text).status().is_ok() {
            return;
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Shape {
    Full,
    Mini,
    /// La barra del modo juego.
    Bar,
}

/// Cómo estaba la ventana antes de achicarse.
struct Before {
    minimized: bool,
    maximized: bool,
    size: PhysicalSize<u32>,
    at: Option<PhysicalPosition<i32>>,
}

struct Win {
    // Antes que la ventana: se tiene que soltar primero.
    gpu: Gpu,
    window: Window,
    ui: Ui<Act>,
    app: App,
    last: Instant,
    beat: Instant,
    /// Hay algo nuevo que mostrar.
    dirty: bool,
    reveal: Option<(Instant, (f32, f32))>,
    /// Se está eligiendo texto con el mouse en ese campo.
    marking: Option<Field>,
    /// Clics seguidos sobre un texto, cuándo fue el último y dónde.
    taps: (u8, Instant, (f32, f32)),
    /// El último clic en un lugar libre de arriba, para el doble clic.
    bar_tap: Option<Instant>,
    /// Se apretó un borde o un lugar libre de arriba, y dónde. El movimiento empieza recién al
    /// mover el mouse: si no, un clic corto puede dejar la ventana pegada al mouse.
    grab: Option<(Option<ResizeDirection>, (f32, f32))>,
    /// Escala de esta pantalla.
    zoom: f32,
    shape: Shape,
    before: Option<Before>,
    /// Dónde quedaron el mini reproductor y la barra la última vez.
    spots: [Option<PhysicalPosition<i32>>; 2],
    /// La barra está escondida con el atajo.
    hidden: bool,
    /// Se está moviendo la barra: de dónde está agarrada.
    carry: Option<(i32, i32)>,
    whole: bool,
    keys: ModifiersState,
    /// Está minimizada o tapada del todo.
    covered: bool,
    cursor: Option<CursorIcon>,
    typing: bool,
    /// El último cuadro, por si hay que repetirlo para el cambio de tema.
    frame: Frame,
    /// Dónde estaba el mouse al empezar el modo ambiente.
    anchor: Option<(f32, f32)>,
}

impl Win {
    fn resize(&mut self, w: u32, h: u32) {
        // Si no entra lo mínimo, se achica todo en vez de cortarse.
        let wanted = self.zoom * (1. + self.app.account.size as f32 / 100.);
        let fit = (w as f32 / wanted / 1040.).min(h as f32 / wanted / 640.).clamp(0.4, 1.);
        let scale = if self.shape == Shape::Full { wanted * fit } else { self.zoom };
        if scale != self.ui.scale {
            self.ui.scale = scale;
            self.ui.text.clear();
        }
        self.gpu.resize(w, h);
        self.reveal = None;
        self.gpu.use_glass(self.ui.theme.glass);
        self.dirty = true;
    }

    fn dress(&mut self) {
        let theme = &THEMES[self.app.theme()];
        self.ui.theme = theme;
        self.window.set_theme(Some(if theme.light { winit::window::Theme::Light } else { winit::window::Theme::Dark }));
        self.gpu.use_glass(theme.glass);
    }

    fn frame(&mut self) {
        let now = Instant::now();
        // Tras un rato quieta, el primer cuadro no puede saltearse la animación.
        let dt = now.duration_since(self.last).as_secs_f32().min(0.034);
        (self.last, self.beat) = (now, now);
        if let Some((_, from)) = self.app.theme_change.take() {
            // Se repite lo último que se vio: OpenGL no lo conserva después de mostrarlo.
            self.gpu.draw(&self.frame, self.ui.theme.bg, &self.ui.quads, &self.ui.cuts);
            self.gpu.keep();
            self.reveal = Some((now, from));
            self.dress();
        }
        for (tier, slots) in self.ui.covers.growth() {
            let done = self.gpu.grow(tier, slots);
            self.ui.covers.grown(tier, done);
        }
        for loaded in self.app.covers.drain(..) {
            self.ui.covers.arrived(loaded, &mut self.ui.uploads);
        }
        for url in std::mem::take(&mut self.ui.covers.lost) {
            self.app.lost_cover(url);
        }
        let cover = self.app.now.item.as_ref().map_or("", |i| i.cover.as_str());
        let cover = if cover.is_empty() { self.app.library.recent.first().map_or("", |t| t.cover.as_str()) } else { cover };
        self.ui.covers.backdrop(cover);
        self.app.maximized = self.window.is_maximized();
        let (w, h) = self.gpu.size;
        let s = self.ui.scale;
        self.ui.begin(w as f32 / s, h as f32 / s, dt);
        self.ui.still = self.app.game.on || self.app.account.calm;
        self.ui.calm = self.app.account.calm;
        self.ui.leaving.clone_from(&self.app.leaving);
        self.ui.settle(self.app.settled);
        self.ui.clear = 0.5 + self.app.account.glass as f32 / 100.;
        // La música propia suena desde Fluify, y la de Spotify desde Soloist.
        let from = if self.app.is_own_playing() || crate::ecualizador::working() { std::process::id() } else { self.app.now.pid };
        medidor::follow(from, self.app.now.playing && self.app.away.is_none() && !self.app.account.waves_off && !self.app.account.calm && !self.app.game.on);
        if self.app.game.on {
            juego::draw(&self.app, &mut self.ui);
        } else if self.app.mini {
            mini::draw(&self.app, &mut self.ui);
            view::notice(&self.app, &mut self.ui);
        } else {
            view::draw(&mut self.app, &mut self.ui);
        }
        if let Some((since, from)) = self.reveal {
            let t = since.elapsed().as_secs_f32() / REVEAL;
            if t < 1. && !self.app.account.calm {
                let far = |a: f32, size: f32| a.max(size - a);
                let most = far(from.0, self.ui.w).hypot(far(from.1, self.ui.h));
                self.ui.old_theme(from, most * curve([0.6, 0., 0.2, 1.], t));
                self.ui.moving = true;
            } else {
                self.reveal = None;
                self.gpu.forget();
            }
        }
        self.ui.end();
        self.dirty = false;
        self.gpu.upload(&mut self.ui.uploads);
        let theme = self.ui.theme;
        self.frame = Frame {
            size: [w as f32, h as f32],
            mouse: [self.ui.mouse.0 * s, self.ui.mouse.1 * s],
            wall: [0., theme.wall[0], theme.wall[1], theme.wall[2]],
        };
        self.gpu.draw(&self.frame, theme.bg, &self.ui.quads, &self.ui.cuts);
        self.window.pre_present_notify();
        self.gpu.present();
        self.point();
    }

    fn point(&mut self) {
        let shape = if self.app.ambient.is_some() {
            None
        } else {
            Some(match (self.edge(), self.ui.cursor()) {
                (Some(side), _) => side.into(),
                (_, 1) => CursorIcon::Pointer,
                (_, 2) => CursorIcon::Text,
                (_, 3) => CursorIcon::NsResize,
                (_, 4) => CursorIcon::EwResize,
                _ => CursorIcon::Default,
            })
        };
        if shape != self.cursor {
            self.window.set_cursor_visible(shape.is_some());
            if let Some(shape) = shape {
                self.window.set_cursor(shape);
            }
            self.cursor = shape;
        }
    }

    /// Qué borde o esquina toca el mouse, para cambiar el tamaño.
    fn edge(&self) -> Option<ResizeDirection> {
        if self.shape != Shape::Full || self.whole || self.app.maximized || !self.ui.inside || self.ui.slide.is_some() || self.ui.dragging {
            return None;
        }
        let (x, y) = self.ui.mouse;
        let s = self.ui.scale;
        border((x * s, y * s), self.gpu.size, self.zoom * 6.)
    }

    /// Donde no hay botones, arriba, la ventana se puede arrastrar.
    fn on_bar(&self) -> bool {
        let to = self.ui.mouse;
        let free = self.ui.cursor() == 0 && self.ui.slide.is_none();
        match self.shape {
            Shape::Mini | Shape::Bar => free,
            Shape::Full => free && !self.whole && self.app.ambient.is_none() && to.1 <= 90. && !view::on_rail(&self.app, &self.ui, to.0),
        }
    }

    fn slide(&mut self, last: bool) {
        let Some((what, area)) = self.ui.slide else { return };
        let (x, y) = self.ui.mouse;
        // La zona sensible tiene cuatro unidades de más a cada lado.
        let across = (x - area.x - 4.) / (area.w - 8.);
        match what {
            Slide::Seek if last => self.app.seek(across),
            Slide::Seek => {}
            Slide::Volume => self.app.volume(across, last),
            Slide::Fade => self.app.fade_to(across, last),
            Slide::Band(i) => self.app.band_to(i, 1. - (y - area.y - crate::ajustes::EDGE) / (area.h - 2. * crate::ajustes::EDGE), last),
            Slide::Glass => self.app.adjust(false, across, last),
            Slide::Size => {
                self.app.adjust(true, across, last);
                if last {
                    let (w, h) = self.gpu.size;
                    self.resize(w, h);
                }
            }
            Slide::Column { nth, from, free, dated } => self.app.widen(nth, x - from, free, dated, last),
            Slide::Scroll(id) => self.ui.drag_scroll(id, (y - area.y) / area.h),
        }
        self.dirty = true;
    }

    fn click(&mut self) {
        self.slide(true);
        if let Some(act) = self.ui.release() {
            let from_search = matches!(act, Act::Focus(_));
            self.app.click = self.ui.mouse;
            if !from_search && self.app.finder.is_none() && self.app.step == 0 {
                self.app.focus = None;
            }
            if let Act::Song(..) = act {
                self.app.held = (self.keys.control_key(), self.keys.shift_key());
            }
            self.app.act(act);
        }
        self.dirty = true;
    }

    /// Se apretó sobre un campo: el cursor va a esa letra. Dos veces elige la palabra, y tres, todo.
    fn touch_text(&mut self) {
        let Some(&Act::Focus(field)) = self.ui.field_here() else { return };
        let at = self.letter(field);
        let (count, last, from) = self.taps;
        let to = self.ui.mouse;
        let again = last.elapsed() < DOUBLE && (from.0 - to.0).hypot(from.1 - to.1) < 5.;
        let count = if again { count % 3 + 1 } else { 1 };
        self.taps = (count, Instant::now(), to);
        let keep = self.keys.shift_key() && self.app.focus == Some(field);
        self.app.focus = Some(field);
        let Some(input) = self.app.inputs.get_mut(&field) else { return };
        match count {
            3 => input.choose_all(),
            2 => input.choose_word(at),
            _ => {
                input.put(at, keep);
                self.marking = Some(field);
            }
        }
    }

    /// Qué letra de ese campo está bajo el mouse.
    fn letter(&mut self, field: Field) -> usize {
        let Some((from, style)) = self.app.written.borrow().get(&field).copied() else { return 0 };
        let text = &self.app.inputs[&field].text;
        let x = self.ui.mouse.0 - from;
        let ends = text.char_indices().map(|(i, _)| i).chain([text.len()]);
        let mut near = (f32::MAX, 0);
        for (n, end) in ends.enumerate() {
            let gap = (self.ui.measure(&text[..end], style) - x).abs();
            if gap < near.0 {
                near = (gap, n);
            }
        }
        near.1
    }

    /// Termina de desplazarse con la rueda apretada. Devuelve si se estaba haciendo.
    fn settle(&mut self) -> bool {
        let was = self.ui.roam.take().is_some();
        self.dirty |= was;
        was
    }

    /// Cierra el menú abierto si el mouse está afuera, para que el clic llegue a lo de atrás.
    fn leave_menu(&mut self, second: bool) {
        let a = &self.app;
        let typing = a.menu.as_ref().is_some_and(|m| m.lists);
        let menu = (a.menu.is_some() || a.list_menu.is_some()) && self.ui.under() == crate::ui::id("fuera menu");
        if menu && (second || !typing) {
            self.app.act(Act::MenuClose);
            // Lo que se puede tocar sale de lo último que se dibujó.
            self.frame();
        }
    }

    /// Suelta lo que se arrastra, donde esté el mouse.
    fn land(&mut self) {
        let act = self.ui.drop();
        self.app.click = self.ui.mouse;
        if let Some(act) = act {
            self.app.act(act);
        }
        self.app.drag = None;
        self.dirty = true;
    }

    // ---------- Teclado ----------

    fn key(&mut self, event: &KeyEvent) {
        let (ctrl, shift, alt) = (self.keys.control_key(), self.keys.shift_key(), self.keys.alt_key());
        let key = &event.logical_key;
        if matches!(key, Key::Named(NamedKey::Control | NamedKey::Shift | NamedKey::Alt | NamedKey::AltGraph | NamedKey::Super)) {
            return;
        }
        self.dirty = true;
        // Una letra con Ctrl, esté o no en mayúsculas.
        let with = |letter: &str| ctrl && !alt && matches!(key, Key::Character(c) if c.eq_ignore_ascii_case(letter));
        let named = |name: NamedKey| *key == Key::Named(name);
        if self.app.skip_intro() || self.settle() {
            return;
        }
        // Estas dos y la barra espaciadora no cortan el modo ambiente.
        if named(NamedKey::F11) && !self.app.mini && !self.app.game.on {
            return self.app.act(Act::Full);
        }
        if with("m") {
            return self.app.toggle_mute();
        }
        if !named(NamedKey::Space) && self.app.wake() {
            return;
        }
        if alt && (named(NamedKey::ArrowLeft) || named(NamedKey::ArrowRight)) {
            return if named(NamedKey::ArrowRight) { self.app.advance() } else { self.app.retreat() };
        }
        if with("k") {
            return self.app.toggle_search();
        }
        if with("f") {
            if self.app.look_here() {
                self.ui.to_top(view::main_scroll(&self.app));
            }
            return;
        }
        match key {
            Key::Named(NamedKey::Escape) => {
                self.app.escape();
                if self.ui.dragging {
                    self.ui.drop();
                }
                return;
            }
            Key::Named(NamedKey::Enter) => return self.app.enter(),
            Key::Named(way @ (NamedKey::ArrowUp | NamedKey::ArrowDown)) if self.app.finder.is_some() => {
                return self.app.search_key(if *way == NamedKey::ArrowUp { -1 } else { 1 });
            }
            _ => {}
        }
        let typing = self.app.focus;
        let Some(input) = self.app.input() else {
            match key {
                Key::Named(NamedKey::Space) => self.app.toggle(),
                Key::Named(NamedKey::ArrowRight) if ctrl => self.app.skip(true),
                Key::Named(NamedKey::ArrowLeft) if ctrl => self.app.skip(false),
                Key::Named(NamedKey::Backspace) => self.app.retreat(),
                _ if with("a") => self.app.pick_all(),
                _ if with("z") && !matches!(self.app.undo, Some(crate::fila::Undo::Again { .. })) => self.app.act(Act::Undo),
                _ if with("j") => self.app.act(Act::Shelf),
                _ => {}
            }
            return;
        };
        match key {
            Key::Named(NamedKey::ArrowLeft) => input.go(-1, ctrl, shift),
            Key::Named(NamedKey::ArrowRight) => input.go(1, ctrl, shift),
            Key::Named(NamedKey::Home) => input.go(isize::MIN, false, shift),
            Key::Named(NamedKey::End) => input.go(isize::MAX, false, shift),
            Key::Named(NamedKey::Backspace) => input.erase(false, ctrl),
            Key::Named(NamedKey::Delete) => input.erase(true, ctrl),
            _ if with("a") => input.choose_all(),
            _ if with("c") || with("x") => {
                if let Some(range) = input.chosen() {
                    sys::copy(&input.text[range]);
                    if with("x") {
                        input.cut();
                    }
                }
            }
            _ if with("v") => input.insert(sys::paste().unwrap_or_default().trim()),
            _ if ctrl || alt => return,
            _ => {
                let Some(text) = &event.text else { return };
                return self.write(text);
            }
        }
        if typing == Some(Field::Search) {
            self.app.typed();
        }
    }

    fn write(&mut self, text: &str) {
        let text: String = text.chars().filter(|c| !c.is_control()).collect();
        let search = self.app.focus == Some(Field::Search);
        if let Some(input) = self.app.input().filter(|_| !text.is_empty()) {
            input.insert(&text);
            if search {
                self.app.typed();
            }
            self.dirty = true;
        }
    }

    // ---------- Mouse ----------

    fn moved(&mut self, x: f64, y: f64) {
        let before = (self.ui.hovered(), self.ui.inside, self.edge());
        let s = self.ui.scale;
        let to = (x as f32 / s, y as f32 / s);
        if self.app.ambient.is_some_and(|a| a.elapsed() > Duration::from_millis(800)) {
            let from = *self.anchor.get_or_insert(to);
            if (from.0 - to.0).hypot(from.1 - to.1) > 6. {
                self.app.wake();
            }
        } else {
            self.anchor = None;
            if to != self.ui.mouse {
                self.app.touched = Instant::now();
            }
        }
        if let Some(from) = self.carry {
            if let Some(to) = atajos::mouse() {
                self.window.set_outer_position(PhysicalPosition::new(to.0 - from.0, to.1 - from.1));
            }
            return;
        }
        if let Some((side, from)) = self.grab {
            if (from.0 - to.0).hypot(from.1 - to.1) > 2. {
                self.grab = None;
                if self.shape == Shape::Bar {
                    let at = self.window.outer_position().ok();
                    self.carry = atajos::mouse().zip(at).map(|(m, at)| (m.0 - at.x, m.1 - at.y));
                    return;
                }
                let _ = side.map_or_else(|| self.window.drag_window(), |side| self.window.drag_resize_window(side));
            }
            return;
        }
        self.ui.mouse = to;
        self.ui.inside = true;
        // En Escenario, bajar por una lista achica lo de arriba.
        if self.app.account.layout == 2 && self.ui.roam.is_some_and(|r| to.1 - r.from.1 > 12.) {
            self.app.low = true;
        }
        if let Some(field) = self.marking {
            let at = self.letter(field);
            if let Some(input) = self.app.inputs.get_mut(&field) {
                input.put(at, true);
            }
            self.dirty = true;
        }
        self.slide(false);
        if let Some(act) = self.ui.pull() {
            self.app.click = to;
            self.app.act(act);
            // No había nada para llevar.
            self.ui.dragging = self.app.drag.is_some();
        }
        // El brillo del vidrio sigue al mouse; en los otros temas solo importa qué toca.
        self.dirty |= self.ui.theme.glass || before != (self.ui.hovered(), true, self.edge()) || self.app.step == 0 && self.app.view.place.source.is_none();
        self.point();
    }

    fn pressed(&mut self) {
        self.dirty = true;
        if self.app.wake() {
            return;
        }
        // Arriba están los botones de la ventana, que siguen andando.
        if self.ui.mouse.1 > 30. && self.app.skip_intro() {
            return;
        }
        if self.settle() {
            return;
        }
        if let Some(side) = self.edge() {
            self.grab = Some((Some(side), self.ui.mouse));
            return;
        }
        if self.on_bar() {
            let twice = self.bar_tap.replace(Instant::now()).is_some_and(|t| t.elapsed() < DOUBLE);
            if twice && self.shape == Shape::Full {
                self.bar_tap = None;
                self.window.set_maximized(!self.window.is_maximized());
            } else {
                self.grab = Some((None, self.ui.mouse));
            }
            return;
        }
        self.leave_menu(false);
        self.ui.press();
        self.slide(false);
        self.touch_text();
    }

    fn released(&mut self) {
        self.marking = None;
        if self.carry.take().is_some() || self.grab.take().is_some() {
            return;
        }
        if self.ui.dragging { self.land() } else { self.click() }
    }

    fn second(&mut self) {
        if self.ui.dragging || self.settle() || self.app.wake() {
            return;
        }
        self.leave_menu(true);
        if let Some(act) = self.ui.secondary() {
            self.app.click = self.ui.mouse;
            self.app.act(act);
        }
        self.dirty = true;
    }

    /// Con la rueda: un toque la deja puesta hasta el próximo clic, y apretada dura hasta soltarla.
    fn middle(&mut self, down: bool) {
        if down {
            if !self.settle() && !self.app.wake() && !self.ui.dragging && self.ui.slide.is_none() {
                self.ui.start_roam();
            }
            self.dirty = true;
        } else if self.ui.roam.is_some_and(|r| r.moved || r.since.elapsed() > Duration::from_millis(400)) {
            self.settle();
        }
    }

    /// Los botones laterales del mouse. Se usan al apretar, como en los navegadores.
    fn sideways(&mut self, ahead: bool) {
        self.dirty = true;
        if self.app.wake() || self.app.skip_intro() || self.settle() || self.ui.dragging || self.ui.slide.is_some() {
            return;
        }
        if ahead { self.app.advance() } else { self.app.retreat() }
    }

    /// `by`: hacia abajo es positivo, en unidades de la interfaz.
    fn wheel(&mut self, by: f32) {
        self.settle();
        self.dirty |= self.app.wake();
        let a = &mut self.app;
        let stage = a.account.layout == 2 && a.step == 0 && !a.covered() && !a.mini;
        // En Escenario, bajar primero achica lo de arriba, y subir del todo lo agranda.
        if stage && (by > 0. && !a.low || by < 0. && a.low && !self.ui.can_rise()) {
            a.low = by > 0.;
            self.dirty = true;
        } else {
            self.dirty |= self.ui.wheel(by);
        }
    }

    // ---------- Forma de la ventana ----------

    /// Hace lo que pide un botón de la ventana. Devuelve si hay que cerrar.
    fn command(&mut self) -> bool {
        match self.app.window.take() {
            None => return false,
            Some(0) => self.window.set_minimized(true),
            Some(1) if self.whole => self.app.full = false,
            Some(1) => self.window.set_maximized(!self.window.is_maximized()),
            Some(_) => return true,
        }
        false
    }

    /// Esconde la ventana junto al reloj, o la vuelve a mostrar.
    fn hide(&mut self, on: bool) {
        self.app.tray = on;
        self.app.touched = Instant::now();
        self.app.wake();
        // La barra se ve igual: no depende de la ventana.
        if self.shape == Shape::Bar {
            return;
        }
        self.window.set_visible(!on);
        if !on {
            self.window.set_minimized(false);
            self.window.focus_window();
        }
        self.dirty = true;
    }

    /// Entra o sale de la pantalla completa. El mini reproductor sale de ella, y al terminar se vuelve.
    fn fill_screen(&mut self) {
        let on = self.app.full && !self.app.mini && !self.app.game.on;
        if on != self.whole {
            self.whole = on;
            self.window.set_fullscreen(on.then_some(Fullscreen::Borderless(None)));
            self.dirty = true;
        }
    }

    /// Cambia si va sobre el juego, sin que el escritorio la maneje, o es una ventana común.
    fn float(&self, on: bool) {
        let id = match self.window.window_handle().map(|h| h.as_raw()) {
            Ok(RawWindowHandle::Xlib(h)) => h.window as u32,
            Ok(RawWindowHandle::Xcb(h)) => h.window.get(),
            _ => return,
        };
        atajos::float(id, on);
    }

    /// Pasa entre la ventana, el mini reproductor y la barra del modo juego.
    fn switch(&mut self) {
        let goal = if self.app.game.on {
            Shape::Bar
        } else if self.app.mini {
            Shape::Mini
        } else {
            Shape::Full
        };
        let hidden = self.app.game.hidden && goal == Shape::Bar;
        if goal == self.shape {
            if hidden != self.hidden {
                self.hidden = hidden;
                self.window.set_visible(!hidden);
                if !hidden {
                    self.place(self.spots[1]);
                }
                self.dirty = true;
            }
            return;
        }
        let from = std::mem::replace(&mut self.shape, goal);
        self.hidden = hidden;
        self.dirty = true;
        (self.carry, self.grab) = (None, None);
        let at = self.window.outer_position().ok();
        match from {
            Shape::Full => {
                let maximized = self.window.is_maximized();
                let minimized = self.window.is_minimized() == Some(true);
                self.before = Some(Before { minimized, maximized, size: self.window.inner_size(), at });
                if maximized {
                    self.window.set_maximized(false);
                }
            }
            Shape::Mini => self.spots[0] = at,
            Shape::Bar => self.spots[1] = at,
        }
        // El escritorio decide cómo tratarla al mostrarla: para cambiarlo hay que esconderla.
        let retype = goal == Shape::Bar || from == Shape::Bar;
        if retype {
            self.window.set_visible(false);
            self.float(goal == Shape::Bar);
            atajos::shortcuts(goal == Shape::Bar);
        }
        let show = goal == Shape::Bar || !self.app.tray;
        let zoom = self.zoom;
        let px = |v: f32| (v * zoom) as i32;
        if goal == Shape::Full {
            self.window.set_max_inner_size(None::<PhysicalSize<u32>>);
            self.window.set_min_inner_size(Some(LEAST));
            let before = self.before.take();
            // Una ventana del tamaño de la pantalla no tendría a qué volver al dejar de estar maximizada.
            let size = before.as_ref().map(|b| if b.maximized { PhysicalSize::new(b.size.width * 4 / 5, b.size.height * 4 / 5) } else { b.size });
            if let Some(size) = size
                && let Some(now) = self.window.request_inner_size(size)
            {
                self.resize(now.width, now.height);
            }
            if retype {
                self.window.set_visible(show);
            }
            self.window.set_window_level(WindowLevel::Normal);
            if let Some(before) = before {
                if before.maximized {
                    self.window.set_maximized(true);
                } else {
                    self.place(before.at);
                }
                if before.minimized && show {
                    self.window.set_minimized(true);
                }
            }
            return;
        }
        let (wide, tall) = if goal == Shape::Bar { (juego::WIDE, juego::TALL) } else { (mini::WIDE, mini::TALL) };
        let size = PhysicalSize::new(px(wide) as u32, px(tall) as u32);
        self.window.set_min_inner_size(Some(size));
        self.window.set_max_inner_size(Some(size));
        if let Some(now) = self.window.request_inner_size(size) {
            self.resize(now.width, now.height);
        }
        // La barra, arriba a la derecha, y el mini reproductor, abajo. En Wayland lo decide el escritorio.
        let corner = self.window.current_monitor().map(|m| {
            let (at, all) = (m.position(), m.size());
            let x = at.x + all.width as i32 - size.width as i32 - px(20.);
            PhysicalPosition::new(x, if goal == Shape::Bar { at.y + px(20.) } else { at.y + all.height as i32 - size.height as i32 - px(68.) })
        });
        let spot = self.spots[usize::from(goal == Shape::Bar)].or(corner);
        self.place(spot);
        if retype {
            self.window.set_visible(show && !hidden);
            self.place(spot);
        }
        self.window.set_window_level(WindowLevel::AlwaysOnTop);
    }

    fn place(&self, at: Option<PhysicalPosition<i32>>) {
        if let Some(at) = at {
            self.window.set_outer_position(at);
        }
    }
}

const LEAST: LogicalSize<f32> = LogicalSize::new(760., 500.);

/// Qué borde o esquina toca el punto.
fn border(at: (f32, f32), size: (u32, u32), edge: f32) -> Option<ResizeDirection> {
    use ResizeDirection::*;
    let near = |edge: f32| (at.0 < edge, at.0 >= size.0 as f32 - edge, at.1 < edge, at.1 >= size.1 as f32 - edge);
    let (left, right, top, bottom) = near(edge);
    if !(left || right || top || bottom) {
        return None;
    }
    // Las esquinas son más generosas: cuesta acertarles.
    Some(match near(edge * 2.) {
        (true, _, true, _) => NorthWest,
        (_, true, true, _) => NorthEast,
        (true, _, _, true) => SouthWest,
        (_, true, _, true) => SouthEast,
        _ if left => West,
        _ if right => East,
        _ if top => North,
        _ => South,
    })
}

/// La ventana y lo que la acompaña.
struct Shell {
    win: Option<Win>,
    inbox: Receiver<app::Letter>,
    panel: Panel,
    icon: TrayIcon,
    quiet: bool,
    failure: Option<Box<dyn Error>>,
}

impl Shell {
    fn open(&self, events: &ActiveEventLoop) -> Result<Win, Box<dyn Error>> {
        let config = gpu::prepare(events.display_handle()?.as_raw())?;
        let screen = events.primary_monitor().or_else(|| events.available_monitors().next());
        let room = screen.map(|m| m.size().to_logical::<f32>(m.scale_factor()));
        let (w, h) = room.map_or((1440., 900.), |r| (r.width.min(1440.), (r.height - 60.).min(900.)));
        let picture = image::load_from_memory(include_bytes!("../../empaque/fluify.png"))?.into_rgba8();
        let (side, _) = picture.dimensions();
        let mut look = Window::default_attributes()
            .with_title("Fluify")
            .with_decorations(false)
            .with_visible(false)
            .with_inner_size(LogicalSize::new(w, h))
            .with_min_inner_size(LEAST)
            .with_window_icon(Icon::from_rgba(picture.into_raw(), side, side).ok());
        // Para que el escritorio la una con su acceso y su ícono.
        look = winit::platform::x11::WindowAttributesExtX11::with_name(look, "fluify", "fluify");
        look = winit::platform::wayland::WindowAttributesExtWayland::with_name(look, "fluify", "fluify");
        {
            use glutin::platform::x11::X11GlConfigExt as _;
            if let Some(visual) = config.x11_visual() {
                look = look.with_x11_visual(visual.visual_id() as _);
            }
        }
        let window = events.create_window(look)?;
        let gpu = Gpu::new(&window, &config)?;
        let loader = Loader::new(crate::covers::folder(), |loaded| {
            app::post(move |app| app.covers.push(loaded));
        });
        let now = Instant::now();
        let mut win = Win {
            gpu,
            zoom: window.scale_factor() as f32,
            window,
            ui: Ui::new(loader),
            app: App::new(),
            last: now,
            beat: now,
            dirty: true,
            reveal: None,
            marking: None,
            taps: (0, now, (0., 0.)),
            bar_tap: None,
            grab: None,
            shape: Shape::Full,
            before: None,
            spots: [None; 2],
            hidden: false,
            carry: None,
            whole: false,
            keys: ModifiersState::empty(),
            covered: false,
            cursor: None,
            typing: false,
            frame: Frame::default(),
            anchor: None,
        };
        win.app.tray = self.quiet;
        if self.quiet {
            win.app.intro = None;
        }
        if std::env::args().any(|a| a == crate::instalador::UPDATED) && win.app.changes.is_none() {
            win.app.say(&tf!("Fluify se actualizó a la {}", crate::actualizar::CURRENT));
        }
        win.dress();
        let size = win.window.inner_size();
        win.resize(size.width, size.height);
        win.frame();
        if !self.quiet {
            win.window.set_visible(true);
        }
        Ok(win)
    }
}

impl ApplicationHandler<Call> for Shell {
    fn resumed(&mut self, events: &ActiveEventLoop) {
        if self.win.is_none() {
            match self.open(events) {
                Ok(win) => self.win = Some(win),
                Err(e) => {
                    self.failure = Some(e);
                    events.exit();
                }
            }
        }
    }

    fn new_events(&mut self, _: &ActiveEventLoop, _: StartCause) {}

    fn user_event(&mut self, _: &ActiveEventLoop, what: Call) {
        let Some(win) = &mut self.win else { return };
        match what {
            Call::Wake => win.dirty = true,
            Call::Show => win.hide(false),
            Call::Tray(seen) => win.hide(seen),
        }
    }

    fn window_event(&mut self, events: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let Some(win) = &mut self.win else { return };
        match event {
            WindowEvent::CloseRequested | WindowEvent::Destroyed => events.exit(),
            WindowEvent::Resized(size) => {
                win.app.touched = Instant::now();
                win.resize(size.width, size.height);
            }
            WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
                win.zoom = scale_factor as f32;
                let (w, h) = win.gpu.size;
                win.resize(w, h);
            }
            WindowEvent::Occluded(on) => {
                win.covered = on;
                win.dirty = true;
            }
            WindowEvent::RedrawRequested => win.frame(),
            WindowEvent::ModifiersChanged(keys) => win.keys = keys.state(),
            WindowEvent::KeyboardInput { event, is_synthetic: false, .. } if event.state == ElementState::Pressed => win.key(&event),
            WindowEvent::Ime(Ime::Commit(text)) => win.write(&text),
            WindowEvent::CursorMoved { position, .. } => win.moved(position.x, position.y),
            WindowEvent::CursorLeft { .. } => {
                win.ui.inside = win.ui.slide.is_some() || win.ui.dragging;
                win.dirty = true;
            }
            // Al pasar a otra ventana, lo que se arrastraba queda donde estaba.
            WindowEvent::Focused(on) => {
                if !on {
                    win.marking = None;
                    win.ui.roam = None;
                    if win.app.drag.take().is_some() {
                        win.ui.drop();
                    }
                }
                win.dirty = true;
            }
            WindowEvent::MouseWheel { delta, .. } => win.wheel(match delta {
                MouseScrollDelta::LineDelta(_, y) => -y * 110.,
                MouseScrollDelta::PixelDelta(by) => -by.y as f32 / win.ui.scale,
            }),
            WindowEvent::MouseInput { state, button, .. } => match (button, state.is_pressed()) {
                (MouseButton::Left, true) => win.pressed(),
                (MouseButton::Left, false) => win.released(),
                (MouseButton::Right, false) => win.second(),
                (MouseButton::Middle, down) => win.middle(down),
                (MouseButton::Back, true) => win.sideways(false),
                (MouseButton::Forward, true) => win.sideways(true),
                _ => {}
            },
            _ => {}
        }
    }

    fn about_to_wait(&mut self, events: &ActiveEventLoop) {
        let Some(win) = &mut self.win else { return };
        for letter in self.inbox.try_iter() {
            letter(&mut win.app);
            win.dirty = true;
        }
        if win.command() || win.app.quit {
            events.exit();
            return;
        }
        win.fill_screen();
        win.switch();
        let wait = win.app.tick();
        // El año nuevo se festeja apenas se vea la ventana.
        win.dirty |= win.app.toast_due();
        self.panel.show(&win.app.now);
        self.icon.follow(win.app.startup || win.app.tray, !win.app.tray, &win.app.now);
        // Los teclados que arman letras, como los de japonés, solo hacen falta al escribir.
        let typing = win.app.focus.is_some();
        if typing != win.typing {
            win.typing = typing;
            win.window.set_ime_allowed(typing);
        }
        let hidden = if win.app.game.on { win.hidden } else { win.app.tray || win.covered || win.window.is_minimized() == Some(true) };
        let wait = if hidden {
            medidor::follow(0, false);
            Duration::from_millis(500)
        } else {
            // Lo que se mueve por adorno alcanza con veinte cuadros por segundo.
            let slow = Duration::from_millis(if win.ui.calm && win.ui.idle && !win.app.game.on { 250 } else if win.ui.quick { 33 } else if win.ui.idle { 50 } else if win.app.game.on { 1000 } else { 500 });
            let playing = win.app.now.playing || win.app.ambient.is_some();
            let ago = win.beat.elapsed();
            // Hay controladores que no esperan a la pantalla: sin este tope dibujarían sin parar.
            let soon = Duration::from_millis(4).saturating_sub(ago);
            if win.ui.moving && !win.dirty && !soon.is_zero() {
                soon
            } else if win.dirty || win.ui.moving || ((win.ui.idle || playing) && ago >= slow) {
                // El dibujo llega en `RedrawRequested`, cuando el escritorio lo pide.
                win.window.request_redraw();
                wait.min(Duration::from_millis(500))
            } else if win.ui.idle || playing {
                wait.min(slow - ago)
            } else {
                wait
            }
        };
        events.set_control_flow(ControlFlow::WaitUntil(Instant::now() + wait));
    }

    fn exiting(&mut self, _: &ActiveEventLoop) {
        atajos::shortcuts(false);
        if let Some(mut win) = self.win.take() {
            win.app.keep();
            win.app.close();
        }
    }
}

/// `quiet`: empieza escondido junto al reloj.
pub fn run(quiet: bool) -> Result<(), Box<dyn Error>> {
    let mut builder = EventLoop::<Call>::with_user_event();
    // En Wayland un programa no puede quedar siempre arriba, esconderse ni elegir su lugar, y el
    // mini reproductor lo necesita. Casi todos los escritorios con Wayland traen también X11.
    let set = |name: &str| std::env::var_os(name).is_some_and(|v| !v.is_empty());
    if set("DISPLAY") && !set("FLUIFY_WAYLAND") {
        builder.with_x11();
    }
    let events = builder.build()?;
    let _ = CALLS.set(events.create_proxy());
    crate::instalador::settle();
    let mut shell = Shell {
        win: None,
        inbox: app::mailbox(|| call(Call::Wake)),
        panel: Panel::new(),
        icon: TrayIcon::default(),
        quiet,
        failure: None,
    };
    events.run_app(&mut shell)?;
    shell.failure.map_or(Ok(()), Err)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn las_esquinas_son_mas_generosas() {
        let at = |x: f32, y: f32| border((x, y), (800, 600), 6.);
        assert_eq!(at(3., 300.), Some(ResizeDirection::West));
        assert_eq!(at(3., 10.), Some(ResizeDirection::NorthWest));
        assert_eq!(at(790., 597.), Some(ResizeDirection::SouthEast));
        assert_eq!(at(400., 300.), None);
    }
}
